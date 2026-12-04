"""Candidate-preserving collection identities and copy-on-write reprocessing.

Only the current format is produced. Source observations are copied, never
repaired; Product reads use the observed executable and private Runtime copies.
"""
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass
from datetime import datetime, timezone
import ast
import json
import os
from pathlib import Path
import posixpath
import re
import secrets
import shutil
import subprocess
import sys
import tempfile

import machine_findings as machine
import evidence_paths
from campaign_artifacts import (
    CampaignError, ROOT, copy_exact, inventory_path, load_inventory, read_json_object, register_artifact,
    require_publication_clear, validate_inventory, verify_evidence_set_artifacts, verify_inventory, write_json,
)

sys.path.insert(0, str(ROOT / "validation/shared"))
from execution_evidence import cooperative_cleanup
from process_capture import Recorder, defer_interruptions, install_cli_termination_handler

CONTRACT = "immutable-dogfood-collection-1"
RUN_SCHEMA_VERSION = 2
FIRST_PUBLICATION_PRODUCER = "validation/dogfood/first_publications.py"
PUBLICATION_PATH = "collection/publication.json"
PRODUCT_READS_PATH = "collection/post-session-processes"
PRODUCT_READ_MEMBERS = ("stdout", "stderr", "process.json")
PROCESS_DIAGNOSTICS = ROOT / ".local/post-session-process-diagnostics"
RUNTIMES = ContextVar("collection_runtimes", default={})
PROCESS_ROOT = ContextVar("collection_process_root", default=None)
OWNER_FILES = ("docs/design/validation-plan.md",
    "docs/design/privacy-and-provider-boundary.md",
    "docs/design/failure-and-recovery.md")


def runtime_path(path):
    return RUNTIMES.get().get(str(path), Path(path))


@contextmanager
def runtime_scope(paths, process_root=None):
    token = RUNTIMES.set(paths)
    process_token = PROCESS_ROOT.set(process_root)
    try:
        yield
    finally:
        RUNTIMES.reset(token)
        PROCESS_ROOT.reset(process_token)


class ProductReadReceiptError(CampaignError):
    """A Product read ran but its complete process receipt could not be retained."""


class ProductOutputLimitError(CampaignError):
    """Product output exceeds its retained size limit."""


@contextmanager
def _stage_process_directory(destination):
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".receipt-", dir=destination.parent) as temporary:
        staged = Path(temporary)
        yield staged
        staged.rename(destination)


def _copy_process_stream(source, destination, expected):
    with destination.open("xb") as output:
        evidence_paths.verify_file_binding(source, expected, output=output)


def record_product_read(meta, streams):
    root = PROCESS_ROOT.get()
    if root is None:
        return
    try:
        with _stage_process_directory(root / secrets.token_hex(16)) as staged:
            for name, path in streams.items():
                _copy_process_stream(path, staged / name, meta[name])
            write_json(staged / "process.json", {**meta, "phase": "post_session_collection"})
    except (OSError, ValueError) as error:
        raise ProductReadReceiptError("Product read process receipt could not be retained", diagnostic=meta) from error


@dataclass(frozen=True)
class ProductProcess:
    result: dict
    metadata: dict
    failure: str | None


def _record_metadata(result, argv, command, project):
    metadata = {key: result[key] for key in (
        "duration_ms", "exit_code", "stop_cause", "cleanup", "spawn_error", "outcome",
    )}
    for field in ("started_at", "ended_at"):
        micros = result[field + "_unix_micros"]
        metadata[field] = datetime.fromtimestamp(micros / 1_000_000, timezone.utc).isoformat()
    metadata["termination"] = (result["termination"] or result["stop_cause"]
                               or ("exited" if result["exit_code"] is not None else None))
    metadata.update(result["stream_bindings"] or {name: binding(Path(result[name])) for name in ("stdout", "stderr")})
    metadata["command"] = argv[1:] if command is None else list(command)
    try:
        metadata["candidate_executable_sha256"] = evidence_paths.sha256(Path(argv[0]))
    except OSError:
        metadata["candidate_executable_sha256"] = None
    if project is not None:
        metadata["project_id"] = project
    return metadata


def _process_failure(result):
    if result["outcome"] == "succeeded":
        return None
    if result["stop_cause"]:
        return "stopped due to " + result["stop_cause"]["kind"]
    if result["spawn_error"]:
        return "could not be spawned"
    if result["termination"]:
        return "terminated by signal"
    if not result["cleanup"] or not result["cleanup"]["complete"]:
        return "did not complete process cleanup"
    if result["stream_binding_error"]:
        return "could not seal the captured streams"
    if not cooperative_cleanup(result["cleanup"]):
        return "required forced cleanup of the process group"
    return f'exited {result["exit_code"]}'


def _retain_document_process(result, directory, output_root, metadata):
    destination = output_root / "operations" / directory.name
    if destination.exists():
        raise FileExistsError(destination)
    retained = dict(result)
    with _stage_process_directory(destination) as staged:
        shutil.copyfile(directory / "command.json", staged / "command.json")
        for name in ("stdout", "stderr"):
            path = Path(result[name])
            _copy_process_stream(path, staged / path.name, metadata[name])
            retained[name] = str(destination / path.name)
        write_json(staged / "result.json", retained)
    return retained


def _retain_local_process(directory, metadata):
    identity = secrets.token_hex(16)
    try:
        with _stage_process_directory(PROCESS_DIAGNOSTICS / identity) as staged:
            for path in directory.iterdir():
                shutil.copyfile(path, staged / path.name)
            write_json(staged / "process.json", {**metadata, "local_diagnostic_id": identity})
    except OSError as error:
        metadata["local_diagnostic_failure"] = {"error_kind": type(error).__name__, "errno": error.errno}
    else:
        metadata["local_diagnostic_id"] = identity


@contextmanager
def product_process(label, argv, *, cwd=ROOT, timeout=300, stderr_limit=evidence_paths.MAX_FILE_BYTES,
                    command=None, project=None, document_process_root=None):
    """Run a post-session Product operation and retain its admissible process receipt."""
    with (tempfile.TemporaryDirectory(prefix="volicord-product-process-") as temporary,
          defer_interruptions() as interruption):
        recorder = Recorder(Path(temporary))
        metadata = None
        try:
            result = recorder.run(label, argv, os.environ.copy(), cwd=cwd, timeout=timeout)
            streams = {name: Path(result[name]) for name in ("stdout", "stderr")}
            directory = streams["stdout"].parent
            metadata = _record_metadata(result, argv, command, project)
            failure = _process_failure(result)
            limits = {"stdout": evidence_paths.MAX_FILE_BYTES, "stderr": stderr_limit}
            exceeded = {name: maximum for name, maximum in limits.items() if metadata[name]["bytes"] > maximum}
            if exceeded:
                metadata["output_limit_exceeded"] = exceeded
            if exceeded or (failure and PROCESS_ROOT.get() is None and document_process_root is None):
                _retain_local_process(directory, metadata)
            if exceeded:
                record_product_read(metadata, {})
                failure = "exceeded the retained output size limit"
            elif document_process_root is not None:
                result = _retain_document_process(result, directory, document_process_root, metadata)
            else:
                record_product_read(metadata, streams)
            interruption.check()
            yield ProductProcess(result, metadata, failure)
            interruption.check()
        except BaseException as error:
            recorded = recorder.recorded_result
            stop = (recorded or {}).get("stop_cause") or {}
            interrupted = isinstance(error, (KeyboardInterrupt, SystemExit)) or stop.get("kind") == "interruption"
            if interrupted and recorded is not None and not (metadata or {}).get("local_diagnostic_id"):
                try:
                    diagnostic = _record_metadata(recorded, argv, command, project)
                    _retain_local_process(Path(recorded["stdout"]).parent, diagnostic)
                except (OSError, ValueError) as diagnostic_error:
                    error.add_note(f"Post-session process diagnostic unavailable ({type(diagnostic_error).__name__})")
                else:
                    if failure := diagnostic.get("local_diagnostic_failure"):
                        error.add_note(f'Post-session process diagnostic unavailable ({failure["error_kind"]})')
            raise


def register_product_reads(root):
    receipts = root / PRODUCT_READS_PATH
    if not receipts.is_dir():
        return
    inventory = load_inventory(root)
    artifacts = inventory["artifacts"]
    additions = {}
    for directory in sorted(receipts.iterdir()):
        if directory.name.startswith(".receipt-"):
            continue
        if not directory.is_dir() or directory.is_symlink():
            raise CampaignError("incomplete Product read process receipt")
        metadata_path = directory / "process.json"
        metadata = evidence_paths.decode_json_object(evidence_paths.bounded_read(metadata_path), metadata_path)
        names = ("process.json",) if metadata.get("output_limit_exceeded") else PRODUCT_READ_MEMBERS
        if {member.name for member in directory.iterdir()} != set(names):
            raise CampaignError("incomplete Product read process receipt")
        for name in names:
            path = directory / name
            if not path.is_file() or path.is_symlink():
                raise CampaignError("invalid Product read process receipt member")
            relative_path = path.relative_to(root).as_posix()
            expected = binding(path)
            if expected["bytes"] > evidence_paths.MAX_FILE_BYTES or (
                    name != "process.json" and metadata.get(name) != expected):
                raise CampaignError("invalid Product read process output binding")
            if relative_path not in artifacts:
                additions[relative_path] = expected
            elif artifacts[relative_path] != expected:
                raise CampaignError("sealed Product read process receipt changed")
    if additions:
        artifacts.update(additions)
        write_json(inventory_path(root), inventory)


@dataclass(frozen=True)
class CollectionPublication:
    data: bytes
    value: dict


def read_publication(root, *, read_member=evidence_paths.bounded_read):
    path = root / PUBLICATION_PATH
    if not path.exists() and not path.is_symlink():
        return None
    data = read_member(path)
    publication = evidence_paths.decode_json_object(data, path)
    common = {'kind', 'schema_version', 'collection_run_id', 'candidate_head', 'collector_revision',
        'blocker', 'collection_state', 'completed_at', 'evidence_set', 'publication_id'}
    state = publication.get('collection_state')
    expected_fields = common | ({'dependent_stages'} if state == 'incomplete' else set())
    if (set(publication) != expected_fields or publication.get('kind') != 'dogfood_collection_publication'
        or type(publication.get('schema_version')) is not int or publication['schema_version'] != 1
        or state not in ('collected', 'incomplete')
        or publication.get('publication_id') != machine.digest({k: v for k, v in publication.items() if k != 'publication_id'})):
        raise CampaignError('invalid collection publication format or identity')
    if state == 'incomplete' and (
        publication['evidence_set'] is not None or not isinstance(publication['blocker'], dict)
        or publication['dependent_stages'] != {name: {'status': 'not_run', 'invocation_count': 0,
            'prerequisite': {'stage': 'collection', 'run_id': publication['collection_run_id'],
                'reason': publication['blocker']}}
            for name in ('evaluation', 'cli_observations', 'review', 'qualification', 'result_lineage')}
    ):
        raise CampaignError('incomplete collection cannot supply evidence-set success or dependent stages')
    return CollectionPublication(data, publication)


def require_collected_publication(root):
    receipt = read_publication(root)
    if receipt is not None and receipt.value['collection_state'] == 'incomplete':
        raise CampaignError("evidence-set prerequisite not published", diagnostic={
            "kind": "dogfood_prerequisite_not_run", "status": "not_run", "invocation_count": 0,
            "prerequisite": {"path": PUBLICATION_PATH, "sha256": evidence_paths.digest(receipt.data),
                "collection_run_id": receipt.value['collection_run_id'], "reason": receipt.value['blocker']}})
    return receipt


def verify_publication(root):
    return read_verified_publication(root)[0]


def read_verified_publication(root):
    """Verify a direct collection or separate publication using retained files."""
    require_publication_clear(root)
    receipt = read_publication(root)
    if receipt is None or receipt.value['collection_state'] == 'collected':
        path = root / 'evidence-set.json'
        evidence = evidence_paths.bounded_read(path)
        manifest = evidence_paths.decode_json_object(evidence, path)
        if (manifest.get('kind') != 'dogfood_evidence_set'
            or type(manifest.get('schema_version')) is not int or manifest['schema_version'] != 9):
            raise CampaignError('unsupported collection evidence-set schema')
        verify_evidence_set_artifacts(root, manifest)
        evidence_sha = evidence_paths.digest(evidence)
        run = verify_collected(root, manifest, evidence_sha, receipt)
        if receipt is None:
            campaign_path = root / 'campaign.json'
            campaign = evidence_paths.decode_json_object(evidence_paths.bounded_read(campaign_path), campaign_path)
            if (campaign.get('collection_state') != 'collected'
                or campaign.get('evidence_set') != {'path': 'evidence-set.json', 'sha256': evidence_sha}
                or any(campaign.get(key) != manifest.get(key) for key in ('campaign_id', 'candidate_head'))):
                raise CampaignError('direct collection evidence-set binding changed')
        state = 'collected'
    else:
        verify_inventory(root)
        manifest = None
        run_path = root / 'collection/run.json'
        run_data = evidence_paths.bounded_read(run_path)
        run = evidence_paths.decode_json_object(run_data, run_path)
        original = read_json_object(root / 'collection/inputs/source/campaign.json')
        normalized = read_json_object(root / 'collection/normalization.json')
        # Verify run provenance against retained source metadata; this ephemeral
        # comparison supplies no evidence-set publication or evaluation authority.
        run = verify_run(root, {**original, 'raw_inputs': normalized['raw_inputs'],
            'collection_run': {'path': 'collection/run.json', 'run_id': run['run_id'],
                'sha256': evidence_paths.digest(run_data)}})
        _validate_publication_run(receipt, run)
        if (root / 'evidence-set.json').exists() or normalized.get('collection_run_id') != run['run_id']:
            raise CampaignError('incomplete collection cannot supply evidence-set success')
        state = 'incomplete'
    return {'state': 'verified', 'collection_state': state,
        'collection_run_id': run['run_id'], 'publication_id': receipt.value['publication_id'] if receipt else None,
        'external_staging_paths_used': False}, manifest


def binding(path):
    return {"bytes": path.stat().st_size, "sha256": evidence_paths.sha256(path)}


def rejected_reference(path, read_member=evidence_paths.bounded_read):
    if path.stat().st_size > evidence_paths.MAX_FILE_BYTES:
        return False
    data = read_member(path)
    try:
        value = json.loads(data)
    except (ValueError, UnicodeError):
        return False
    def contains(item):
        if isinstance(item, dict):
            return item.get('collection_state') == 'rejected' or any(contains(v) for v in item.values())
        return isinstance(item, list) and any(contains(v) for v in item)
    return contains(value)


def producer_paths():
    # Reuse the bounded maintained pipeline dependency inventory.
    import rehearsal_contract
    base = Path(__file__).parent
    paths = [(base / name).resolve() for name in rehearsal_contract.PRODUCER_FILES]
    paths += [Path(__file__).resolve(), *(ROOT / name for name in OWNER_FILES)]
    return {path.relative_to(ROOT).as_posix(): path for path in sorted(set(paths))}


def recorded_producer_inventory(root, producer_names, read_member=evidence_paths.bounded_read):
    """Read static producer declarations, never execute historical code.

    An append-only consumer verifies the producer's actual dependency inventory;
    adding a current test dependency cannot invalidate a historical publication.
    """
    anchor = 'validation/dogfood/collection_runs.py'
    layouts = [layout for layout in ('', 'rebuild/') if layout + anchor in producer_names]
    if len(layouts) != 1:
        raise CampaignError('invalid recorded producer layout')
    layout, = layouts
    if any(
        not evidence_paths.valid_producer_name(name)
        or name.startswith('rebuild/') != bool(layout)
        for name in producer_names
    ):
        raise CampaignError('invalid recorded producer layout')
    base = layout + 'validation/dogfood/'
    prefix = root / 'collection/producers'
    def declaration(name, variable):
        try:
            tree = ast.parse(read_member(prefix / name).decode('utf-8'))
        except (SyntaxError, UnicodeError) as error:
            raise CampaignError('recorded producer declaration malformed') from error
        matches = [node.value for node in tree.body if isinstance(node, ast.Assign)
            and any(isinstance(target, ast.Name) and target.id == variable for target in node.targets)]
        if len(matches) != 1:
            raise CampaignError('recorded producer declaration missing or ambiguous')
        value = ast.literal_eval(matches[0])
        if not isinstance(value, tuple) or not value or any(not isinstance(n, str) or not n for n in value):
            raise CampaignError('recorded producer declaration malformed')
        return value
    names = {posixpath.normpath(posixpath.join(base, name))
        for name in declaration(base + 'rehearsal_contract.py', 'PRODUCER_FILES')}
    owners = declaration(base + 'collection_runs.py', 'OWNER_FILES')
    if set(owners) != {layout + name for name in OWNER_FILES}:
        raise CampaignError('recorded collection policy owners changed')
    names.update(owners)
    names.add(base + 'collection_runs.py')
    if any(not evidence_paths.valid_producer_name(name)
           or name.startswith('rebuild/') != bool(layout) for name in names):
        raise CampaignError('unsafe recorded producer dependency')
    return names, owners


def verify_collector_revision(value):
    """Exact immutable Git revision, not a claim that current Product ran chats."""
    for name, expected in value["producers"].items():
        result = subprocess.run(["git", "show", value["collector_revision"] + ":" + name],
            cwd=ROOT, stdin=subprocess.DEVNULL, capture_output=True, check=False)
        if result.returncode or {"bytes": len(result.stdout), "sha256": evidence_paths.digest(result.stdout)} != expected:
            raise CampaignError("collector revision/dependency identity mismatch: " + name)


def source_files(root, raw_paths):
    verify_inventory(root)
    names = set(load_inventory(root)["artifacts"]) | {"campaign.json", "evidence-inventory.json"}
    # Retained observations outside the inventory must not vanish on reprocessing.
    for directory in ("raw-rollouts", "setup-rollouts", "recheck-rollouts", "steward", "operator",
                      "slots", "tasks", "explanations", "resources"):
        names.update(p.relative_to(root).as_posix() for p in (root / directory).rglob("*") if p.is_file())
    files = {"source/" + name: evidence_paths.safe_path(root, name) for name in sorted(names)}
    for index, path in enumerate(sorted(Path(p).resolve() for p in raw_paths)):
        files[f"raw/{index}.jsonl"] = path
    return files


def request(root, raw_paths, campaign, *, mode, rejected=()):
    from harness import git_head
    files = source_files(root, raw_paths)
    for index, path in enumerate(rejected):
        files[f"rejected/{index}"] = Path(path).resolve()
    producers = producer_paths()
    for path in [*files.values(), *producers.values()]:
        if path.is_symlink() or not path.is_file():
            raise CampaignError("collection input must be a retained regular file: " + str(path))
    value = {"kind": "dogfood_collection_run", "schema_version": RUN_SCHEMA_VERSION, "contract": CONTRACT,
        "mode": mode, "source_campaign": {"campaign_id": campaign["campaign_id"],
            "root": str(root.resolve()), "sha256": evidence_paths.sha256(root / "campaign.json")},
        "candidate_head": campaign["candidate_head"], "candidate_artifacts": campaign["candidate_artifacts"],
        "collector_revision": git_head(ROOT), "run_nonce": secrets.token_hex(16),
        "started_at": datetime.now(timezone.utc).isoformat(),
        "inputs": {name: binding(path) for name, path in files.items()},
        "rejected_attempts": sorted(name for name, path in files.items()
            if name.startswith('rejected/') or rejected_reference(path)),
        "producers": {name: binding(path) for name, path in producers.items()},
        "policy": {"contract": CONTRACT, "sha256": machine.digest({name: binding(ROOT / name) for name in OWNER_FILES})}}
    value["run_id"] = machine.digest(value)
    return value, files, producers


def retain(root, value, files, producers):
    for prefix, sources in (("collection/inputs/", files), ("collection/producers/", producers)):
        for name, path in sources.items():
            destination = root / (prefix + name)
            copy_exact(path, destination)
            register_artifact(root, destination)
    write_json(root / "collection/run.json", value)
    register_artifact(root, root / "collection/run.json")


def unchanged(value, files, producers):
    from harness import git_head
    raw_paths = [path for name, path in files.items() if name.startswith('raw/')]
    current = source_files(Path(value['source_campaign']['root']), raw_paths)
    current.update({name: path for name, path in files.items() if name.startswith('rejected/')})
    if ({name: binding(path) for name, path in current.items()} != value["inputs"]
        or {name: binding(path) for name, path in producers.items()} != value["producers"]
        or git_head(ROOT) != value["collector_revision"]):
        raise CampaignError("collection source or collector changed during processing")


def _verify_planned_scope(original, manifest):
    for name, fields in (
        ('journeys', ('journey_id', 'repository_class', 'work_slot_ids')),
        ('works', ('work_slot_id', 'journey_id', 'repository_class', 'work_label')),
    ):
        planned, published = original.get(name), manifest.get(name)
        if (not isinstance(planned, dict) or not planned or not isinstance(published, dict)
            or planned.keys() != published.keys()
            or any(not isinstance(state, dict) or not isinstance(published[slot], dict)
                or any(field not in state or state[field] != published[slot].get(field) for field in fields)
                for slot, state in planned.items())):
            raise CampaignError('collection differs from retained preparation scope: ' + name)


def read_retained_input(root, run, name, read_member):
    path = evidence_paths.safe_path(root / 'collection/inputs', name)
    data = read_member(path)
    if run['inputs'].get(name) != {'bytes': len(data), 'sha256': evidence_paths.digest(data)}:
        raise CampaignError('collection retained input changed while being read: ' + name)
    return evidence_paths.decode_json_object(data, path)


def verify_run(root, manifest, *, revision_proof=None, read_member=evidence_paths.bounded_read):
    """Verify retained provenance without the source campaign or staging Runtime."""
    read = read_member
    run_path = root / 'collection/run.json'
    run_data = read(run_path)
    value = evidence_paths.decode_json_object(run_data, run_path)
    fields = {'kind', 'schema_version', 'contract', 'mode', 'source_campaign', 'candidate_head',
        'candidate_artifacts', 'collector_revision', 'run_nonce', 'started_at', 'inputs',
        'rejected_attempts', 'producers', 'policy', 'run_id'}
    if (set(value) != fields or value.get("kind") != "dogfood_collection_run"
        or type(value.get('schema_version')) is not int or value["schema_version"] not in (1, RUN_SCHEMA_VERSION)
        or value.get("contract") != CONTRACT or value.get("mode") not in {"live", "reprocess"}
        or value.get("run_id") != machine.digest({k: v for k, v in value.items() if k != "run_id"})
        or manifest.get("collection_run") != {"path": "collection/run.json", "run_id": value["run_id"],
            "sha256": evidence_paths.digest(run_data)}
        or re.fullmatch(r"[0-9a-f]{40}", str(value.get("collector_revision"))) is None
        or re.fullmatch(r"[0-9a-f]{32}", str(value.get("run_nonce"))) is None):
        raise CampaignError("invalid collection run identity")
    for key, prefix in (("inputs", "collection/inputs/"), ("producers", "collection/producers/")):
        for name, expected in value[key].items():
            path = evidence_paths.safe_path(root, prefix + name)
            if (not isinstance(expected, dict) or set(expected) != {'bytes', 'sha256'}
                or type(expected['bytes']) is not int or expected['bytes'] < 0
                or path.is_symlink() or binding(path) != expected):
                raise CampaignError("collection retained input/producer changed")
    expected_producers, policy_owners = recorded_producer_inventory(root, value["producers"], read)
    if set(value["producers"]) != expected_producers:
        raise CampaignError("collection producer dependency inventory changed")
    if revision_proof is not None:
        import collector_provenance
        collector_provenance.verify(root, value, revision_proof)
    elif value["mode"] == "reprocess":
        verify_collector_revision(value)
    original = read_retained_input(root, value, 'source/campaign.json', read)
    if (value["source_campaign"] != {"campaign_id": original["campaign_id"], "root": original["campaign_root"],
            "sha256": value["inputs"]["source/campaign.json"]["sha256"]}
        or value["candidate_head"] != original["candidate_head"]
        or value["candidate_head"] != manifest["candidate_head"]
        or value["candidate_artifacts"] != original["candidate_artifacts"]
        or value["candidate_artifacts"] != manifest["candidate_artifacts"]
        or original["campaign_id"] != manifest["campaign_id"]
        or original["naturalistic_memory_evidence"] != manifest["naturalistic_memory_evidence"]):
        raise CampaignError("collection source/Product candidate or resource binding changed")
    _verify_planned_scope(original, manifest)
    original_inventory = validate_inventory(read_retained_input(root, value, 'source/evidence-inventory.json', read))
    if any(value['inputs'].get('source/' + name) != expected
            for name, expected in original_inventory['artifacts'].items()):
        raise CampaignError('collection omitted an inventoried source artifact')
    if value['mode'] == 'live' and value['candidate_head'] != value['collector_revision']:
        raise CampaignError('live collection must be candidate-owned')
    rejected = sorted(name for name in value["inputs"] if name.startswith("rejected/")
        or rejected_reference(root / 'collection/inputs' / name, read))
    if sorted(value["rejected_attempts"]) != rejected:
        raise CampaignError("historical rejected attempt omitted")
    owners = {name: value["producers"][name] for name in policy_owners}
    if value["policy"] != {"contract": CONTRACT, "sha256": machine.digest(owners)}:
        raise CampaignError("collection policy identity changed")
    retained_raw = sorted(v["sha256"] for n, v in value["inputs"].items() if n.startswith("raw/"))
    if retained_raw != sorted(item["sha256"] for item in manifest["raw_inputs"]):
        raise CampaignError("collection raw input binding changed")
    return value


def _validate_publication_run(receipt, run):
    if any(receipt.value[key] != run[other] for key, other in (
        ('collection_run_id', 'run_id'), ('candidate_head', 'candidate_head'),
        ('collector_revision', 'collector_revision')
    )):
        raise CampaignError("collection publication run identity changed")


def _index_result_scope(manifest, result_field, key, expected):
    rows = manifest.get(result_field)
    message = 'collection result coverage differs from preparation: ' + result_field
    if not isinstance(rows, list):
        raise CampaignError(message)
    indexed = {}
    for row in rows:
        identity = row.get(key) if isinstance(row, dict) else None
        if not isinstance(identity, str) or identity not in expected or identity in indexed:
            raise CampaignError(message)
        indexed[identity] = row
    if indexed.keys() != expected.keys():
        raise CampaignError(message)
    return indexed


def _verify_collected_scope(manifest):
    journeys, works = manifest['journeys'], manifest['works']
    finals = _index_result_scope(manifest, 'journey_final_evidence', 'journey_id', journeys)
    entries = _index_result_scope(manifest, 'work_evidence', 'work_slot_id', works)
    slots_by_journey = {identity: set() for identity in journeys}
    for slot, work in works.items():
        entry = entries[slot]
        journey_id = work['journey_id']
        if (not isinstance(journey_id, str) or journey_id not in journeys
            or work['work_slot_id'] != slot
            or any(entry.get(field) != work.get(field) for field in
                ('journey_id', 'repository_class', 'work_label', 'project_id', 'work_item_id'))
            or entry.get('collection_state') != 'collected'):
            raise CampaignError('collection Work result binding changed: ' + slot)
        slots_by_journey[journey_id].add(slot)

    projects = set()
    for identity, journey in journeys.items():
        final = finals[identity]
        project, slots = journey.get('project_id'), journey['work_slot_ids']
        if (journey['journey_id'] != identity or not isinstance(project, str) or not project
            or project in projects or final.get('project_id') != project
            or not isinstance(slots, list) or not slots
            or len(slots) != len(slots_by_journey[identity])
            or not all(isinstance(slot, str) for slot in slots)
            or set(slots) != slots_by_journey[identity]
            or final.get('represented_work_slot_ids') != slots
            or final.get('projection_source_work_slot_id') not in slots
            or any(works[slot].get('project_id') != project
                or works[slot]['repository_class'] != journey['repository_class'] for slot in slots)):
            raise CampaignError('collection Journey result binding changed: ' + identity)
        work_ids = [entries[slot].get('work_item_id') for slot in slots]
        if (not all(isinstance(work, str) and work for work in work_ids)
            or len(set(work_ids)) != len(work_ids) or final.get('ordered_work_item_ids') != work_ids):
            raise CampaignError('collection Journey Work coverage changed: ' + identity)
        projects.add(project)


def verify_collected(root, manifest, evidence_sha, receipt, *, revision_proof=None,
                     read_member=evidence_paths.bounded_read):
    """Check the retained run and the publication binding for a successful evidence set."""
    run = verify_run(root, manifest, revision_proof=revision_proof, read_member=read_member)
    _verify_collected_scope(manifest)
    if receipt is None:
        if run['mode'] == 'reprocess':
            raise CampaignError("reprocessed collection publication receipt is missing")
    else:
        _validate_publication_run(receipt, run)
        publication = receipt.value
        if (publication.get("blocker") is not None
            or publication.get("collection_state") != "collected"
            or publication.get("evidence_set") != {"path": "evidence-set.json", "sha256": evidence_sha}):
            raise CampaignError("collection publication output identity changed")
    from repository_state import verify_final_repository_states
    from first_publications import INDEX_VERSION, read_index
    # The early issuer that sealed first identities already wrote Git observations.
    first_publication_producer = any(name.removeprefix('rebuild/') == FIRST_PUBLICATION_PRODUCER
                                     for name in run['producers'])
    minimum_index_version = (INDEX_VERSION if run['schema_version'] == RUN_SCHEMA_VERSION
        else int(first_publication_producer))
    verify_final_repository_states(root, manifest, live=False, read_member=read_member,
        require_git_observations=bool(minimum_index_version))
    sealed_index = read_index(root, manifest, read_member=read_member, minimum_version=minimum_index_version)
    if sealed_index is not None and run['mode'] == 'reprocess':
        _verify_inherited_first_publication_index(root, run, manifest, sealed_index, read_member)
    return run


def _verify_inherited_first_publication_index(root, run, manifest, sealed_index, read_member):
    from first_publications import INDEX_PATH, inherited_index_bytes, read_index

    source = read_retained_input(root, run, 'source/campaign.json', read_member)
    if source.get('collection_state') == 'pending':
        return
    manifest_name = 'source/evidence-set.json'
    source_manifest = read_retained_input(root, run, manifest_name, read_member)
    if (source.get('collection_state') != 'collected'
            or source.get('evidence_set') != {'path': 'evidence-set.json', 'sha256': run['inputs'][manifest_name]['sha256']}
            or any(source_manifest.get(key) != manifest[key] for key in ('campaign_id', 'candidate_head'))
            or not isinstance(source_manifest.get('artifacts'), dict)
            or source_manifest['artifacts'].get(INDEX_PATH) != run['inputs'].get('source/' + INDEX_PATH)):
        raise CampaignError('retained source first publication index binding changed')
    previous = read_index(root / 'collection/inputs/source', source_manifest, read_member=read_member)
    data, index = sealed_index
    if data != inherited_index_bytes(previous, manifest, version=index['schema_version']):
        raise CampaignError('reprocessed first publication index differs from the retained source')


def tree_identity(root):
    """Runtime copies require every retained authoritative/derived byte, no symlinks."""
    if not root.is_dir():
        raise CampaignError("original candidate Runtime unavailable: " + str(root))
    paths = sorted(root.rglob("*"))
    if any(p.is_symlink() or not (p.is_file() or p.is_dir()) for p in paths):
        raise CampaignError("unsupported original Runtime entry: " + str(root))
    return {p.relative_to(root).as_posix(): binding(p) for p in paths if p.is_file()}
