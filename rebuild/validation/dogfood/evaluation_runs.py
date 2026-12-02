"""Append-only machine evaluation storage; historical input is never upgraded."""
from pathlib import Path
from typing import NamedTuple

import machine_findings as machine
from evidence_paths import bounded_read, decode_json_object, digest, encoded


# The recorded file map and current policy binding use one inventory.
POLICY_REVISION = "evidence-evaluation-18"
EVALUATOR_FILES = (
    "answer_observations.py", "answer_projection.py", "authority_obligations.py",
    "campaign.py", "campaign_artifacts.py", "cli_observations.py", "codex_events.py", "collection_runs.py",
    "collector_provenance.py", "delivery_checks.py", "document_realization.py",
    "evaluation.json", "evaluation_runs.py", "evidence_paths.py", "evidence_purpose.py",
    "explanation_evidence.py", "harness.py", "human_review.py", "identity_provenance.py", "live_reader_acceptance.py",
    "interaction_diagnostics.py", "machine_findings.py", "machine-policy.json",
    "publication.py", "qualification_policy.py", "qualitative_review.py", "repository_state.py", "resource_observer.py",
    "review_captures.py", "review_explanations.py", "review_operations.py",
    "support_evidence.py", "verification_reconciliation.py", "viewer_observation.py", "work_scope.py", "workload_intents.py",
    "../shared/architecture_owners.py", "../shared/recorded_action_evidence.py", "../shared/execution_evidence.py",
    "../shared/capsule_contract.py", "../shared/final_commands.py",
)


def evaluator_files():
    from harness import sha256

    root = Path(__file__).parent
    return {name: sha256(root / name) for name in EVALUATOR_FILES}


def policy_identity(files=None):
    import qualitative_review
    from harness import load_definition

    return {"revision": POLICY_REVISION, "sha256": machine.digest({
        "files": evaluator_files() if files is None else files,
        "machine_version": machine.POLICY_VERSION,
        "authority": machine.POLICY,
        "rubric": qualitative_review.rubric(load_definition()),
    })}


def historical_reference(path, candidate, evidence):
    return historical_reference_bytes(bounded_read(path), path, candidate, evidence)


def historical_reference_bytes(data, label, candidate, evidence):
    value = decode_json_object(data, label)
    # Historical schemas/policies are opaque comparison inputs, never qualification.
    if (value.get("candidate_head") != candidate or value.get("evidence_set") != evidence
        or value.get("run_id") != machine.digest({k: v for k, v in value.items() if k != "run_id"})):
        raise ValueError("historical evaluation cannot rebind candidate or evidence")
    return {"run_id": value["run_id"], "sha256": digest(data)}


def publish(destination, result):
    from publication import publish_directory
    machine.validate_run(result)
    data = encoded(result)
    receipt = {"kind": "dogfood_evaluation_receipt", "run_id": result["run_id"],
        "evaluation_sha256": digest(data)}
    publish_directory(destination, {"evaluation.json": data, "receipt.json": encoded(receipt)})
    return destination.absolute() / "evaluation.json"


def load(path, *, for_review=False):
    """Review verifies the recorded policy; qualification requires current policy.

    Both use the same current machine schema, finding semantics and publication
    integrity checks. Reading for review cannot attest current-policy equivalence.
    """
    return read_publication(path, for_review=for_review).value


class EvaluationPublication(NamedTuple):
    value: dict
    data: bytes
    receipt: bytes


def read_publication(path, *, for_review=False, read_member=None):
    if path.name != "evaluation.json":
        raise ValueError("evaluation is not a completed immutable run")
    read = bounded_read if read_member is None else read_member
    data = read(path)
    value = decode_json_object(data, path)
    machine.validate_run(value, require_current_policy=not for_review)
    receipt_path = path.with_name("receipt.json")
    receipt_data = read(receipt_path)
    receipt = decode_json_object(receipt_data, receipt_path)
    if receipt != {"kind": "dogfood_evaluation_receipt", "run_id": value["run_id"],
        "evaluation_sha256": digest(data)}:
        raise ValueError("evaluation publication hash/identity changed")
    return EvaluationPublication(value, data, receipt_data)
