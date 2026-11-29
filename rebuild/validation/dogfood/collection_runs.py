"""Candidate-preserving collection identities and copy-on-write reprocessing.

Only the current format is produced. Source observations are copied, never
repaired; Product reads use the observed executable and private Runtime copies.
"""
from contextlib import contextmanager
from contextvars import ContextVar
from datetime import datetime, timezone
import ast
import json
from pathlib import Path
import posixpath
import re
import secrets
import subprocess

import machine_findings as machine
import evidence_paths
from campaign_artifacts import (
    CampaignError, ROOT, copy_exact, load_inventory, read_json_object, register_artifact,
    validate_inventory, verify_inventory, write_json,
)

CONTRACT = "immutable-dogfood-collection-1"
RUNTIMES = ContextVar("collection_runtimes", default={})
PROCESS_ROOT = ContextVar("collection_process_root", default=None)
OWNER_FILES = ("rebuild/docs/design/validation-plan.md",
    "rebuild/docs/design/privacy-and-provider-boundary.md",
    "rebuild/docs/design/failure-and-recovery.md")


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


def record_product_read(meta, stdout, stderr):
    root = PROCESS_ROOT.get()
    if root is not None:
        directory = root / secrets.token_hex(16)
        directory.mkdir(parents=True)
        (directory / "stdout").write_bytes(stdout)
        (directory / "stderr").write_bytes(stderr)
        write_json(directory / "process.json", {**meta, "phase": "post_session_collection"})


def require_publication(root):
    path = root / "collection/publication.json"
    if path.is_file():
        value = read_json_object(path)
        if value.get("collection_state") != "collected":
            raise CampaignError("evidence-set prerequisite not published", diagnostic={
                "kind": "dogfood_prerequisite_not_run", "status": "not_run", "invocation_count": 0,
                "prerequisite": {"path": "collection/publication.json", "sha256": evidence_paths.sha256(path),
                    "collection_run_id": value.get("collection_run_id"), "reason": value.get("blocker")}})


def verify_publication(root):
    """Copied publications verify using bounded retained files, never live state."""
    publication = read_json_object(root / 'collection/publication.json')
    run = read_json_object(root / 'collection/run.json')
    common = {'kind', 'schema_version', 'collection_run_id', 'candidate_head', 'collector_revision',
        'blocker', 'collection_state', 'completed_at', 'evidence_set', 'publication_id'}
    expected_fields = common | ({'dependent_stages'} if publication.get('collection_state') == 'incomplete' else set())
    if (set(publication) != expected_fields or publication.get('kind') != 'dogfood_collection_publication'
        or type(publication.get('schema_version')) is not int or publication['schema_version'] != 1
        or any(publication.get(key) != run.get(other) for key, other in (
            ('collection_run_id', 'run_id'), ('candidate_head', 'candidate_head'), ('collector_revision', 'collector_revision')))
        or publication.get('publication_id') != machine.digest({k: v for k, v in publication.items() if k != 'publication_id'})):
        raise CampaignError('collection publication hash changed')
    verify_inventory(root)
    if publication['collection_state'] == 'collected':
        manifest = read_json_object(root / 'evidence-set.json')
        if manifest.get('schema_version') != 9:
            raise CampaignError('unsupported collection evidence-set schema')
        verify(root, manifest)
        from repository_state import verify_final_repository_states
        verify_final_repository_states(root, manifest, live=False)
    elif publication['collection_state'] == 'incomplete':
        run = read_json_object(root / 'collection/run.json')
        original = read_json_object(root / 'collection/inputs/source/campaign.json')
        normalized = read_json_object(root / 'collection/normalization.json')
        # Verify run provenance against retained source metadata; this ephemeral
        # comparison supplies no evidence-set publication or evaluation authority.
        verify(root, {**original, 'raw_inputs': normalized['raw_inputs'],
            'collection_run': {'path': 'collection/run.json', 'run_id': run['run_id'],
                'sha256': evidence_paths.sha256(root / 'collection/run.json')}}, publication_output=False)
        if (publication.get('evidence_set') is not None or (root / 'evidence-set.json').exists()
            or not isinstance(publication.get('blocker'), dict)
            or publication.get('collection_run_id') != run.get('run_id')
            or normalized.get('collection_run_id') != run['run_id']):
            raise CampaignError('incomplete collection cannot supply evidence-set success')
        expected = {name: {'status': 'not_run', 'invocation_count': 0,
            'prerequisite': {'stage': 'collection', 'run_id': run['run_id'], 'reason': publication['blocker']}}
            for name in ('evaluation', 'cli_observations', 'review', 'qualification', 'result_lineage')}
        if publication.get('dependent_stages') != expected:
            raise CampaignError('dependent stage executed without evidence-set prerequisite')
    else:
        raise CampaignError('unknown collection publication state')
    return {'state': 'verified', 'collection_state': publication['collection_state'],
        'publication_id': publication['publication_id'], 'external_staging_paths_used': False}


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


def recorded_producer_names(root, read_member=evidence_paths.bounded_read):
    """Read static producer declarations, never execute historical code.

    An append-only consumer verifies the producer's actual dependency inventory;
    adding a current test dependency cannot invalidate a historical publication.
    """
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
    base = 'rebuild/validation/dogfood/'
    names = {posixpath.normpath(base + name) for name in declaration(base + 'rehearsal_contract.py', 'PRODUCER_FILES')}
    names.update(declaration(base + 'collection_runs.py', 'OWNER_FILES'))
    names.add(base + 'collection_runs.py')
    if any(not name.startswith('rebuild/') or '..' in name.split('/') for name in names):
        raise CampaignError('unsafe recorded producer dependency')
    return names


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
    value = {"kind": "dogfood_collection_run", "schema_version": 1, "contract": CONTRACT,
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


def verify(root, manifest, *, publication_output=True, revision_proof=None, read_member=None):
    """Verify retained provenance without the source campaign or staging Runtime."""
    read = evidence_paths.bounded_read if read_member is None else read_member
    run_path = root / 'collection/run.json'
    run_data = read(run_path)
    value = evidence_paths.decode_json_object(run_data, run_path)
    fields = {'kind', 'schema_version', 'contract', 'mode', 'source_campaign', 'candidate_head',
        'candidate_artifacts', 'collector_revision', 'run_nonce', 'started_at', 'inputs',
        'rejected_attempts', 'producers', 'policy', 'run_id'}
    if (set(value) != fields or value.get("kind") != "dogfood_collection_run"
        or type(value.get('schema_version')) is not int or value.get("schema_version") != 1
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
    if set(value["producers"]) != recorded_producer_names(root, read):
        raise CampaignError("collection producer dependency inventory changed")
    if revision_proof is not None:
        import collector_provenance
        collector_provenance.verify(root, value, revision_proof)
    elif value["mode"] == "reprocess":
        verify_collector_revision(value)
    def read_original(name):
        path = root / 'collection/inputs' / name
        data = read(path)
        if value['inputs'].get(name) != {'bytes': len(data), 'sha256': evidence_paths.digest(data)}:
            raise CampaignError('collection retained input changed while being read: ' + name)
        return evidence_paths.decode_json_object(data, path)

    original = read_original('source/campaign.json')
    if (value["source_campaign"] != {"campaign_id": original["campaign_id"], "root": original["campaign_root"],
            "sha256": value["inputs"]["source/campaign.json"]["sha256"]}
        or value["candidate_head"] != original["candidate_head"]
        or value["candidate_head"] != manifest["candidate_head"]
        or value["candidate_artifacts"] != original["candidate_artifacts"]
        or value["candidate_artifacts"] != manifest["candidate_artifacts"]
        or original["campaign_id"] != manifest["campaign_id"]
        or original["naturalistic_memory_evidence"] != manifest["naturalistic_memory_evidence"]):
        raise CampaignError("collection source/Product candidate or resource binding changed")
    original_inventory = validate_inventory(read_original('source/evidence-inventory.json'))
    if any(value['inputs'].get('source/' + name) != expected
            for name, expected in original_inventory['artifacts'].items()):
        raise CampaignError('collection omitted an inventoried source artifact')
    if value['mode'] == 'live' and value['candidate_head'] != value['collector_revision']:
        raise CampaignError('live collection must be candidate-owned')
    rejected = sorted(name for name in value["inputs"] if name.startswith("rejected/")
        or rejected_reference(root / 'collection/inputs' / name, read))
    if sorted(value["rejected_attempts"]) != rejected:
        raise CampaignError("historical rejected attempt omitted")
    owners = {name: value["producers"][name] for name in OWNER_FILES}
    if value["policy"] != {"contract": CONTRACT, "sha256": machine.digest(owners)}:
        raise CampaignError("collection policy identity changed")
    retained_raw = sorted(v["sha256"] for n, v in value["inputs"].items() if n.startswith("raw/"))
    if retained_raw != sorted(item["sha256"] for item in manifest["raw_inputs"]):
        raise CampaignError("collection raw input binding changed")
    publication_path = root / "collection/publication.json"
    if publication_output and publication_path.is_file():
        publication = evidence_paths.decode_json_object(read(publication_path), publication_path)
        validate_collected_publication(publication, value, evidence_paths.digest(read(root / 'evidence-set.json')))
    return value


def validate_collected_publication(publication, run, evidence_sha):
    if (publication.get("publication_id") != machine.digest({k: v for k, v in publication.items() if k != "publication_id"})
        or publication.get("collection_run_id") != run["run_id"]
        or publication.get("candidate_head") != run["candidate_head"]
        or publication.get("collector_revision") != run["collector_revision"]
        or publication.get("blocker") is not None
        or publication.get("collection_state") != "collected"
        or publication.get("evidence_set") != {"path": "evidence-set.json", "sha256": evidence_sha}):
        raise CampaignError("collection publication output identity changed")


def tree_identity(root):
    """Runtime copies require every retained authoritative/derived byte, no symlinks."""
    if not root.is_dir():
        raise CampaignError("original candidate Runtime unavailable: " + str(root))
    paths = sorted(root.rglob("*"))
    if any(p.is_symlink() or not (p.is_file() or p.is_dir()) for p in paths):
        raise CampaignError("unsupported original Runtime entry: " + str(root))
    return {p.relative_to(root).as_posix(): binding(p) for p in paths if p.is_file()}


def observed_export(binary, runtime, repository, destination):
    from harness import load_v11
    recorder = load_v11().Recorder(destination.parent / "context-export-process")
    process = recorder.run("post-session-export", [str(binary), "--runtime", str(runtime),
        "--repository", str(repository), "context", "export", "--output", str(destination)],
        __import__("os").environ.copy(), cwd=repository)
    for path in (destination.parent / "context-export-process").rglob("*"):
        if path.is_file():
            register_artifact(destination.parents[2], path)
    if process.get("exit_code") != 0 or process.get("termination") or not destination.is_file():
        raise CampaignError("original-candidate post-session export failed")


def observed_snapshot(binary, runtime, project, destination, locale, language):
    from harness import load_v11
    # Each selected reading has its own create-only process receipts. A new
    # Recorder starts at sequence one, so sharing its root loses later languages.
    process_root = destination.parent / "snapshot-process" / machine.digest({
        "snapshot_destination": destination.name})
    recorder = load_v11().Recorder(process_root)
    process = recorder.run("post-session-viewer", [str(binary.with_name("volicord-viewer")),
        "--runtime", str(runtime), "--project", project, "--locale", locale,
        "--language", language, "--snapshot", str(destination)], __import__("os").environ.copy(), cwd=ROOT)
    for path in process_root.rglob("*"):
        if path.is_file():
            register_artifact(destination.parents[3], path)
    return {"status": "passed" if process.get("exit_code") == 0 and not process.get("termination")
        and destination.is_file() else "failed"}
