"""Durable, self-contained discovery lineage for immutable Dogfood results."""
from __future__ import annotations

import evidence_purpose
from pathlib import Path
import re
import tempfile

import evaluation_runs
import machine_findings as machine
import qualification_policy
import qualitative_review as review
import review_operations as operations
from evidence_paths import (MAX_CAPTURE_BYTES, MAX_FILE_BYTES, bounded_read,
                            decode_json_object, verify_file_binding)
from publication import SealedFile, ensure_directory, publish_directory
from campaign_artifacts import ROOT, verify_evidence_set_artifacts


SCHEMA_VERSION = 2


def _binding(data):
    if isinstance(data, SealedFile):
        return data.binding
    return {"bytes": len(data), "sha256": operations.digest(data)}


def lineage_artifact_limit(name):
    # Only private, retained capture inputs use the collector's capture bound.
    capture = name.startswith('source/') and name.endswith('.jsonl')
    return MAX_CAPTURE_BYTES if capture else MAX_FILE_BYTES


def read_lineage_artifact(root, name):
    return bounded_read(operations.safe_path(root, name), lineage_artifact_limit(name))


def sealed_member(root, name, binding, *, limit=None):
    return SealedFile(operations.safe_path(root, name), binding,
                      lineage_artifact_limit(name) if limit is None else limit)


def verify_member(root, name, binding):
    member = sealed_member(root, name, binding)
    verify_file_binding(member.path, member.binding, member.maximum)


class LineageMembers:
    """Admit exactly the bytes named in an immutable lineage receipt."""

    def __init__(self, root, inventory):
        self.root = root
        self.inventory = inventory

    def require_binding(self, name, data):
        review.require(self.inventory.get(name) == _binding(data),
                       f'result lineage artifact changed: {name}')

    def read(self, path, maximum=None):
        name = path.relative_to(self.root).as_posix()
        limit = lineage_artifact_limit(name)
        if maximum is not None:
            limit = min(limit, maximum)
        bound = self.inventory.get(name)
        review.require(isinstance(bound, dict) and type(bound.get('bytes')) is int,
                       f'result lineage member is unbound: {name}')
        data = operations.bounded_read(operations.safe_path(self.root, name), min(limit, bound['bytes']))
        self.require_binding(name, data)
        return data


def _evaluation_specs(evaluation):
    """Reconstruct current naturalistic scope without campaign/source access.

    Naturalistic selection has no preassigned authority obligations; reviewers
    declare additional actual outcomes in their recorded reviews. All other
    criterion-generating fields are already preserved in the machine run.
    """
    import harness
    qualification_policy.validate_topology(evaluation)
    index = {
        "samples": [{"sample_id": work["work_slot_id"],
            "resume_pair": work["resume_pair"], "workload_intent": work["workload_intent"],
            "authority_obligations": []} for work in evaluation["works"]],
        "journey_samples": [{"sample_id": journey["journey_id"]}
            for journey in evaluation["journeys"]],
        "cli_samples": [{"sample_id": kind} for kind in harness.CLASSES],
        "live_viewer_sample": "journey-volicord",
    }
    return review.criterion_specs(index, review.rubric(harness.load_definition()))


def publish(campaign_root, evaluation_path, review_roots, qualification_path,
            output=None, approval_path=None, previous_evaluation=None, *, collector_repository=ROOT):
    """Copy exact immutable results into a discoverable sibling package."""
    import campaign
    import collection_runs

    campaign_root = campaign_root.resolve()
    inventory_path = campaign_root / 'evidence-inventory.json'
    inventory_data = operations.bounded_read(inventory_path)
    inventory_value = decode_json_object(inventory_data, inventory_path)
    collected = campaign.read_collected_evidence(campaign_root, inventory=inventory_value)
    manifest, evidence_data = collected.manifest, collected.data
    evidence_sha = operations.digest(evidence_data)
    evaluation_path = evaluation_path.resolve()
    evaluation, evaluation_data, evaluation_receipt = evaluation_runs.read_publication(evaluation_path)
    evidence_purpose.require_same(manifest, evaluation)
    review.require(evaluation["candidate_head"] == manifest["candidate_head"]
        and evaluation["evidence_set"] == {"path": "evidence-set.json", "sha256": evidence_sha},
        "evaluation does not bind the campaign candidate/evidence set")

    qualification_path = qualification_path.resolve()
    qualification, qualification_data, _ = qualification_policy.read_qualification(qualification_path)
    review.require(qualification["candidate_head"] == manifest["candidate_head"]
        and qualification["evidence_set"] == evaluation["evidence_set"]
        and qualification["evaluation_run"] == {"run_id": evaluation["run_id"],
            "sha256": operations.digest(evaluation_data)},
        "qualification does not bind the selected campaign/evaluation")

    files = {
        "source/evidence-set.json": evidence_data,
        "evaluation/evaluation.json": evaluation_data,
        "evaluation/receipt.json": evaluation_receipt,
        "qualification/qualification.json": qualification_data,
    }
    import collector_provenance
    collector_proof_path = 'provenance/collector-revision-proof.json'
    run_path = campaign_root / 'collection/run.json'
    run_data = operations.bounded_read(run_path)
    review.require(operations.digest(run_data) == manifest['collection_run']['sha256'],
        'collection run changed before lineage publication')
    run = decode_json_object(run_data, run_path)
    collector_proof = operations.encoded(collector_provenance.create(campaign_root, run, collector_repository))
    files[collector_proof_path] = collector_proof
    # Retain exact immutable replay inputs, including raw conversations. This is
    # the private lineage, never the reviewer-safe package or technical archive.
    for name, binding in manifest['artifacts'].items():
        member = 'source/' + name
        files[member] = sealed_member(campaign_root, name, binding, limit=lineage_artifact_limit(member))
    # Lifecycle preparation discovery is inventory-owned. Its absence must not
    # silently turn retained steward history into an empty list in a copy.
    files['source/evidence-inventory.json'] = inventory_data
    if evaluation['previous_evaluation'] is not None:
        review.require(previous_evaluation is not None,
            'historical comparison requires the exact previous evaluation bytes')
        data = operations.bounded_read(previous_evaluation)
        review.require(evaluation_runs.historical_reference_bytes(data, previous_evaluation,
            manifest['candidate_head'], evaluation['evidence_set']) == evaluation['previous_evaluation'],
            'historical evaluation reference changed')
        files['evaluation/previous-evaluation.json'] = data
    else:
        review.require(previous_evaluation is None, 'unexpected historical evaluation input')
    if collected.publication is not None:
        files['source/' + collection_runs.PUBLICATION_PATH] = collected.publication.data
    reviews, observed_references, review_snapshots = [], [], []
    for review_root in review_roots:
        review_root = review_root.resolve()
        preparation, preparation_sha, package, snapshot = operations.verified_package_bytes(review_root)
        recorded = operations.recorded_files(review_root, preparation, preparation_sha)
        review.require(recorded, "result lineage accepts only immutable recorded reviews")
        value = operations.decode_review_json(recorded["recorded/review.json"])
        run_id = value["reviewer"]["run_id"]
        prefix = f"reviews/{run_id}"
        review_snapshots.append((review_root, snapshot, recorded))
        for name, data in snapshot.items():
            files[f"{prefix}/{name}"] = data
        for name, data in recorded.items():
            files[f"{prefix}/{name}"] = data
        reference = {"run_id": run_id, "kind": value["reviewer"]["kind"],
            "review_sha256": operations.digest(recorded["recorded/review.json"]),
            "preparation_sha256": preparation_sha}
        observed_references.append(reference)
        reviews.append({**reference, "root": prefix,
            "review_path": f"{prefix}/recorded/review.json",
            "receipt_path": f"{prefix}/recorded/receipt.json",
            "package_id": package["package_id"]})
    observed_references.sort(key=lambda item: item["run_id"])
    review.require(observed_references == qualification["qualitative_review_runs"],
        "published review set differs from qualification inputs")

    approval = None
    if approval_path is not None:
        approval_path = approval_path.resolve()
        approval_value, approval_data = qualification_policy.read_approval(approval_path, qualification, qualification_data)
        files["approval/approval.json"] = approval_data
        files["approval/qualification.json"] = qualification_data
        approval = {"run_id": approval_value["run_id"], "path": "approval/approval.json",
            "sha256": operations.digest(approval_data),
            "qualification_run_id": approval_value["qualification_run_id"],
            "operator_approval": approval_value["operator_approval"]}

    index_without_id = {"kind": "dogfood_result_lineage", "schema_version": SCHEMA_VERSION,
        "candidate_head": manifest["candidate_head"], "evidence_purpose": manifest["evidence_purpose"],
        "campaign": {"campaign_id": manifest["campaign_id"],
            "evidence_set_path": "source/evidence-set.json", "evidence_set_sha256": evidence_sha},
        "collector_revision_proof": {"path": collector_proof_path,
            "sha256": operations.digest(collector_proof)},
        "evaluation": {"run_id": evaluation["run_id"], "path": "evaluation/evaluation.json",
            "sha256": operations.digest(evaluation_data), "receipt_path": "evaluation/receipt.json",
            "evaluator_revision": evaluation["evaluator_revision"], "policy": evaluation["policy"]},
        "qualitative_reviews": sorted(reviews, key=lambda item: item["run_id"]),
        "qualification": {"run_id": qualification["run_id"],
            "path": "qualification/qualification.json", "sha256": operations.digest(qualification_data),
            "policy": qualification["policy"],
            "replacement_qualification": qualification["replacement_qualification"],
            "phase_9_ready": qualification["phase_9_ready"]},
        "approval": approval,
        "discovery": {"default_root": "<campaign-parent>/results/<qualification-run-id>",
            "external_staging_paths_required": False}}
    lineage_id = machine.digest(index_without_id)
    index = {**index_without_id, "lineage_id": lineage_id}
    index_data = operations.encoded(index)
    inventory = {name: _binding(data) for name, data in sorted(files.items())}
    receipt = {"kind": "dogfood_result_lineage_receipt", "schema_version": SCHEMA_VERSION,
        "lineage_id": lineage_id, "index_sha256": operations.digest(index_data),
        "artifacts": inventory}
    files.update({"index.json": index_data, "receipt.json": operations.encoded(receipt)})
    destination = (output.absolute() if output is not None else
        campaign_root.parent / "results" / qualification["run_id"])
    review.require(not destination.resolve().is_relative_to(campaign_root),
        "result lineage must not mutate the immutable campaign")

    # Recheck every source identity immediately before create-only publication.
    current = campaign.read_collected_evidence(campaign_root)
    review.require(current.data == evidence_data and current.publication == collected.publication
        and operations.bounded_read(inventory_path) == inventory_data
        and operations.bounded_read(evaluation_path) == evaluation_data
        and operations.bounded_read(evaluation_path.with_name("receipt.json")) == evaluation_receipt
        and operations.bounded_read(qualification_path) == qualification_data,
        "result source changed during lineage publication")
    for root, snapshot, recorded in review_snapshots:
        prep, sha, _, current_bytes = operations.verified_package_bytes(root)
        review.require(current_bytes == snapshot and operations.recorded_files(root, prep, sha) == recorded,
            "review input changed during lineage publication")
    publish_directory(destination, files)
    return {"state": "published", "lineage_root": str(destination),
        "lineage_id": lineage_id, "candidate_head": manifest["candidate_head"],
        "qualification_run_id": qualification["run_id"],
        "approval_run_id": approval["run_id"] if approval else None}


def retain_collector_provenance(root, output, *, collector_repository=ROOT):
    """Append a locally proved witness in a new package; never rewrite history."""
    import collector_provenance
    root = root.resolve()
    output = output.absolute()
    review.require(not output.exists() and not output.resolve().is_relative_to(root),
        'collector provenance requires a separate new output')
    index_data = operations.bounded_read(root / 'index.json')
    receipt_data = operations.bounded_read(root / 'receipt.json')
    index = decode_json_object(index_data, 'lineage index')
    receipt = decode_json_object(receipt_data, 'lineage receipt')
    review.require(index.get('kind') == 'dogfood_result_lineage'
        and index.get('schema_version') == SCHEMA_VERSION
        and 'collector_revision_proof' not in index,
        'lineage is not missing the current collector proof')
    review.require(index['lineage_id'] == machine.digest({k: v for k, v in index.items() if k != 'lineage_id'})
        and receipt.get('kind') == 'dogfood_result_lineage_receipt'
        and receipt.get('schema_version') == SCHEMA_VERSION
        and receipt.get('lineage_id') == index['lineage_id']
        and receipt.get('index_sha256') == operations.digest(index_data),
        'original lineage index/receipt changed')
    inventory = receipt.get('artifacts')
    review.require(isinstance(inventory, dict) and inventory, 'original lineage inventory empty')
    review.require({p.relative_to(root).as_posix() for p in root.rglob('*') if p.is_file()}
        == {*inventory, 'index.json', 'receipt.json'}, 'original lineage inventory differs')
    files = {name: sealed_member(root, name, binding) for name, binding in inventory.items()}
    run_name = 'source/collection/run.json'
    run_data = read_lineage_artifact(root, run_name)
    review.require(_binding(run_data) == inventory.get(run_name), 'original lineage payload changed')
    run = decode_json_object(run_data, run_name)
    proof_path = 'provenance/collector-revision-proof.json'
    review.require(proof_path not in files, 'unbound proof already present')
    proof_data = operations.encoded(collector_provenance.create(root / 'source', run, collector_repository))
    files[proof_path] = proof_data
    revised = {k: v for k, v in index.items() if k != 'lineage_id'}
    revised['collector_revision_proof'] = {'path': proof_path, 'sha256': operations.digest(proof_data)}
    revised['lineage_id'] = machine.digest(revised)
    revised_data = operations.encoded(revised)
    files['index.json'] = revised_data
    files['receipt.json'] = operations.encoded({'kind': 'dogfood_result_lineage_receipt',
        'schema_version': SCHEMA_VERSION, 'lineage_id': revised['lineage_id'],
        'index_sha256': operations.digest(revised_data),
        'artifacts': {name: _binding(data) for name, data in files.items() if name != 'index.json'}})
    # Full current verification occurs before publication. A provenance witness
    # cannot repair a different source, review, evaluation or qualification defect.
    ensure_directory(output.parent)
    with tempfile.TemporaryDirectory(prefix='volicord-lineage-provenance-', dir=output.parent) as temp:
        provisional = Path(temp) / 'lineage'
        publish_directory(provisional, files)
        verify(provisional)
    review.require(operations.bounded_read(root / 'index.json') == index_data
        and operations.bounded_read(root / 'receipt.json') == receipt_data,
        'original lineage changed during proof retention')
    publish_directory(output, files)
    return {'state': 'published', 'lineage_root': str(output), 'lineage_id': revised['lineage_id'],
        'original_lineage_id': index['lineage_id'], 'original_receipt_sha256': operations.digest(receipt_data),
        'source_evaluation_reviews_qualification_unchanged': True}


def verify(root):
    """Verify a copied package without consulting original campaign/staging paths."""
    try:
        return _verify(root)
    except (KeyError, TypeError, AttributeError) as error:
        raise ValueError('invalid result lineage metadata fields') from error


def _verify(root):
    root = root.resolve()
    index_data = operations.bounded_read(root / "index.json")
    index = decode_json_object(index_data, 'lineage index')
    receipt_data = operations.bounded_read(root / "receipt.json")
    receipt = decode_json_object(receipt_data, 'lineage receipt')
    review.require(isinstance(index, dict) and index.get("kind") == "dogfood_result_lineage"
        and index.get("schema_version") == SCHEMA_VERSION
        and re.fullmatch(r"[0-9a-f]{64}", str(index.get("lineage_id", ""))),
        "invalid result lineage index")
    expected_id = machine.digest({key: value for key, value in index.items() if key != "lineage_id"})
    review.require(index["lineage_id"] == expected_id
        and receipt.get("kind") == "dogfood_result_lineage_receipt"
        and receipt.get("schema_version") == SCHEMA_VERSION
        and receipt.get("lineage_id") == expected_id
        and receipt.get("index_sha256") == operations.digest(index_data),
        "result lineage index/receipt identity changed")
    inventory = receipt.get("artifacts")
    review.require(isinstance(inventory, dict) and inventory, "result lineage inventory is empty")
    actual_names = {path.relative_to(root).as_posix() for path in root.rglob("*") if path.is_file()}
    review.require(actual_names == {*inventory, "index.json", "receipt.json"},
        "result lineage contains missing or unindexed files")
    for name, binding in inventory.items():
        try:
            verify_member(root, name, binding)
        except (ValueError, OSError) as error:
            raise ValueError(f"result lineage artifact changed: {name}") from error
    members = LineageMembers(root, inventory)

    evidence_data = members.read(operations.safe_path(
        root, index["campaign"]["evidence_set_path"]))
    review.require(operations.digest(evidence_data) == index["campaign"]["evidence_set_sha256"],
        "result lineage evidence-set binding changed")
    evidence_set = decode_json_object(evidence_data, 'lineage evidence set')
    review.require(evidence_set.get("kind") == "dogfood_evidence_set"
        and evidence_set.get("schema_version") == 9
        and evidence_set.get("candidate_head") == index["candidate_head"],
        "result lineage evidence-set identity changed")
    import collection_runs
    import campaign
    try:
        source_inventory = root / 'source/evidence-inventory.json'
        verify_evidence_set_artifacts(root / 'source', evidence_set,
            decode_json_object(members.read(source_inventory), source_inventory))
    except (ValueError, OSError) as error:
        raise ValueError(f'copied source inventory binding changed: {error}') from error
    proof_binding = index.get('collector_revision_proof')
    review.require(isinstance(proof_binding, dict) and set(proof_binding) == {'path', 'sha256'}
        and proof_binding['path'] == 'provenance/collector-revision-proof.json',
        'copied collector revision proof missing; retain a proof in a separate new lineage')
    proof_data = members.read(operations.safe_path(root, proof_binding['path']))
    review.require(operations.digest(proof_data) == proof_binding['sha256'],
        'copied collector revision proof changed')
    collection_receipt = collection_runs.read_publication(root / 'source', read_member=members.read)
    collection = collection_runs.verify_collected(
        root / 'source', evidence_set, operations.digest(evidence_data), collection_receipt,
        revision_proof=decode_json_object(proof_data, 'collector revision proof'), read_member=members.read)
    import explanation_evidence
    from types import SimpleNamespace
    def copied_capture(slot):
        name = 'slots/' + evidence_set['works'][campaign.work_key(*slot[:2])]['work_slot_id'] \
            + '/evidence/' + slot[2] + '.rollout.jsonl'
        data = members.read(root / 'source' / name)
        review.require(evidence_set['artifacts'].get(name) == _binding(data),
            'copied raw observation source binding changed')
        from codex_events import parse_codex_capture
        return SimpleNamespace(capture=parse_codex_capture(data))
    mapped = {slot: copied_capture(slot) for slot in campaign.harness.current_session_slots()}
    current_explanations = explanation_evidence.verify_collection_index(root / 'source', mapped,
        evidence_set['explanation_evidence'], collection['producers'])
    evaluation_path = operations.safe_path(root, index["evaluation"]["path"])
    evaluation, evaluation_data, _ = evaluation_runs.read_publication(
        evaluation_path, for_review=True, read_member=members.read)
    previous_path = root / 'evaluation/previous-evaluation.json'
    if evaluation['previous_evaluation'] is not None:
        review.require(evaluation_runs.historical_reference_bytes(members.read(previous_path), previous_path,
            evaluation['candidate_head'], evaluation['evidence_set']) == evaluation['previous_evaluation'],
            'copied historical evaluation reference changed')
    else:
        review.require(not previous_path.exists(), 'unexpected copied historical evaluation')
    evidence_purpose.require_same(index, evidence_set, evaluation)
    review.require(index["evaluation"] == {"run_id": evaluation["run_id"],
        "path": "evaluation/evaluation.json", "sha256": operations.digest(evaluation_data),
        "receipt_path": "evaluation/receipt.json", "evaluator_revision": evaluation["evaluator_revision"],
        "policy": evaluation["policy"]}, "result lineage evaluation binding changed")
    review.require(evaluation["candidate_head"] == index["candidate_head"]
        and evaluation["evidence_set"] == {"path": "evidence-set.json",
            "sha256": index["campaign"]["evidence_set_sha256"]}
        and evidence_set.get("campaign_id") == index["campaign"]["campaign_id"],
        "result lineage evaluation candidate/evidence changed")

    specs = _evaluation_specs(evaluation)
    review_refs, review_values = [], []
    for item in index["qualitative_reviews"]:
        review_root = operations.safe_path(root, item["root"] + "/package.json").parent
        preparation, sha, package, contents = operations.verified_package_bytes(
            review_root, read_member=members.read)
        operations.verify_campaign_work_scope(preparation["index"], evidence_set)
        import review_explanations
        import review_captures
        for entry in preparation['index']['evidence'].values():
            content = contents[entry['path']]
            if entry['surface'] == 'live_viewer_observation':
                import viewer_observation
                observed = decode_json_object(content, entry['path'])
                for display in observed['contexts']:
                    viewer_observation.for_manifest(evidence_set, display, entry['locale'], observed['scope']['subjects'])
            if entry['surface'] == review_explanations.SURFACE:
                lifecycle = review_explanations.validate(content)
                review_explanations.verify_manifest(lifecycle, evidence_set)
            if entry['surface'] in review_captures.CAPTURE_SURFACES:
                capture = review_captures.validate(content)
                origin = capture['origin']
                review.require(evidence_set['artifacts'].get(origin['path']) == {
                    'bytes': origin['raw_bytes'], 'sha256': origin['raw_sha256']},
                    'copied returned answer source binding changed')
                raw = members.read(operations.safe_path(root / 'source', origin['path']),
                    maximum=review_captures.LIMITS['source_bytes'])
                expected, _ = review_captures.project(raw, origin=origin,
                    role=capture['role'], session_id=capture['session_id'],
                    candidate_head=capture['candidate_head'], evidence_set_sha256=capture['evidence_set_sha256'])
                review.require(content == expected, 'copied conversation projection differs from immutable source')
                for returned in capture['records']:
                    if (returned['semantic_role'] != 'volicord_operation'
                            or returned['body']['state'] != 'retained'):
                        continue
                    meaning = returned['body']['value']['returned_meaning']
                    if meaning is None or returned['transport'] == 'mcp' and returned['outcome'] != 'succeeded':
                        continue
                    observed = [v for v in current_explanations['measured_observations']
                        if v['raw_capture_sha256'] == origin['raw_sha256']
                        and v['sequence'] == returned['sequence'] and v['call_id'] == returned['call_id']
                        and v['transport'] == returned['transport']]
                    meaning_sha = operations.digest(campaign.json_bytes(meaning))
                    review.require(observed and all(v['review_meaning_sha256'] == meaning_sha
                        and v['operation'] == returned['operation'] and v['turn_id'] == returned['turn_id']
                        and v['requested_language'] == returned['requested_language'] for v in observed),
                        'copied returned meaning differs from observed source index')
        recorded = operations.recorded_files(review_root, preparation, sha)
        review.require(recorded, "result lineage requires recorded review evidence")
        for name, data in recorded.items():
            members.require_binding(f'{item["root"]}/{name}', data)
        value = operations.decode_review_json(recorded["recorded/review.json"])
        binding = value["binding"]
        evidence_purpose.require_same(index, binding)
        review.require(binding["candidate_head"] == index["candidate_head"]
            and binding["evidence_set"] == {"sha256": index["campaign"]["evidence_set_sha256"]},
            "result lineage review candidate/evidence changed")
        if binding["machine_evaluation"] is not None:
            review.require(binding["machine_evaluation"] == {
                "run_id": evaluation["run_id"], "sha256": index["evaluation"]["sha256"],
                "recorded_policy": evaluation["policy"],
                "policy_verification": "recorded_identity_not_current_equivalence"},
                "result lineage review binds a different machine run")
        review.require(operations.encoded(sorted(
            review.criterion_specs(preparation["index"], preparation["rubric"]),
            key=lambda spec: spec["criterion_id"])) == operations.encoded(sorted(
                specs, key=lambda spec: spec["criterion_id"])),
            "result lineage review criterion coverage differs from evaluation")
        review_values.append(value)
        expected = {"run_id": value["reviewer"]["run_id"], "kind": value["reviewer"]["kind"],
            "review_sha256": operations.digest(recorded["recorded/review.json"]),
            "preparation_sha256": sha}
        review_refs.append(expected)
        review.require(item == {**expected, "root": item["root"],
            "review_path": item["root"] + "/recorded/review.json",
            "receipt_path": item["root"] + "/recorded/receipt.json",
            "package_id": package["package_id"]}, "result lineage review binding changed")
    consumed_ids = {item["run_id"] for item in review_refs}
    review.require(len(consumed_ids) == len(review_refs), "duplicate result lineage review run")
    for value in review_values:
        review.require(all(set(ids) <= consumed_ids for ids in value["resolves_review_runs"].values()),
            "result lineage human resolution references an unconsumed review run")

    qualification_path = operations.safe_path(root, index["qualification"]["path"])
    qualification_data = members.read(qualification_path)
    qualification = decode_json_object(qualification_data, qualification_path)
    qualification_policy.validate_result(qualification, for_archive=True)
    evidence_purpose.require_same(index, evidence_set, evaluation, qualification)
    review.require(qualification["candidate_head"] == index["candidate_head"]
        and qualification["evidence_set"]["sha256"] == index["campaign"]["evidence_set_sha256"]
        and qualification["naturalistic_evidence"]["naturalistic_resource"]
            == evidence_set.get("naturalistic_memory_evidence")
        and evidence_set.get("live_evidence_obligations", {}).get("naturalistic_resource")
            == evidence_set.get("naturalistic_memory_evidence")
        and qualification["evaluation_run"] == {"run_id": evaluation["run_id"],
            "sha256": operations.digest(evaluation_data)}
        and qualification["qualitative_review_runs"] == sorted(review_refs, key=lambda item: item["run_id"]),
        "result lineage qualification inputs changed")
    expected_qualification = {"run_id": qualification["run_id"],
        "path": "qualification/qualification.json", "sha256": operations.digest(qualification_data),
        "policy": qualification["policy"],
        "replacement_qualification": qualification["replacement_qualification"],
        "phase_9_ready": qualification["phase_9_ready"]}
    review.require(index["qualification"] == expected_qualification,
        "result lineage qualification binding changed")
    # Replay the derived semantics, retaining the separately verified technical
    # summary as input. This checks internal agreement, not review truth or
    # external authentication, and never exercises operator authorization.
    import resource_observer
    resource_observer.validate(evidence_set["naturalistic_memory_evidence"],
        evidence_set["candidate_artifacts"]["volicord-mcp"]["sha256"])
    resource_observer.validate_bindings(evidence_set["naturalistic_memory_evidence"], evidence_set["journeys"])
    repository_input = decode_json_object(members.read(root / "source/repository-input.json"),
        "copied repository input")
    replayed = qualification_policy.combine(evaluation, specs, review_values,
        qualification["technical_gate"], evidence_validity=qualification["evidence_validity"],
        naturalistic_resource=evidence_set.get("naturalistic_memory_evidence"),
        required_reader_locales=qualification_policy.reader_locale_scope(repository_input,
            evidence_set["live_evidence_obligations"]))
    review.require(operations.encoded(replayed) == operations.encoded({
        key: qualification[key] for key in replayed}),
        "result lineage qualification contradicts evaluation and recorded reviews")

    approval = index["approval"]
    if approval is not None:
        approval_data = members.read(operations.safe_path(root, approval["path"]))
        value = decode_json_object(approval_data, 'lineage approval')
        expected = qualification_policy.approval_value(qualification, qualification_data,
            value.get("operator", {}).get("identity"), "approve-phase-9")
        review.require(qualification["replacement_qualification"] == "qualified"
            and value.get("phase_9_ready") is True
            and value == expected and approval == {"run_id": value["run_id"],
            "path": "approval/approval.json", "sha256": operations.digest(approval_data),
            "qualification_run_id": value["qualification_run_id"],
            "operator_approval": value["operator_approval"]}
            and members.read(root / "approval/qualification.json") == qualification_data,
            "result lineage approval binding changed")
    # Recompute with the same observation engine, never outer verdict labels.
    # No Product execution, provider, Runtime or mutable staging path is used.
    for name, binding in evidence_set['artifacts'].items():
        verify_member(root, 'source/' + name, binding)
    review.require(operations.encoded(campaign.evaluate_works(root / 'source', evidence_set, read_member=members.read))
            == operations.encoded(evaluation['works'])
        and operations.encoded(campaign.evaluate_journeys(evidence_set))
            == operations.encoded(evaluation['journeys']),
        'copied evaluation differs from recomputed immutable observations')
    review.require(operations.bounded_read(root / 'index.json') == index_data
        and operations.bounded_read(root / 'receipt.json') == receipt_data,
        'result lineage index or receipt changed during verification')
    return {"state": "verified", "lineage_id": index["lineage_id"],
        "candidate_head": index["candidate_head"], "evaluation_run_id": evaluation["run_id"],
        "review_run_ids": [item["run_id"] for item in review_refs],
        "qualification_run_id": qualification["run_id"],
        "approval_run_id": approval["run_id"] if approval else None,
        "policy_verification": "recorded_identity_not_current_equivalence",
        "external_staging_paths_used": False}
