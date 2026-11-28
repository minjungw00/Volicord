"""Append-only machine evaluation storage; historical input is never upgraded."""
import json
from pathlib import Path

import machine_findings as machine


# The recorded file map and current policy binding use one inventory.
POLICY_REVISION = "evidence-evaluation-18"
EVALUATOR_FILES = (
    "answer_observations.py", "answer_projection.py", "authority_obligations.py",
    "campaign.py", "campaign_artifacts.py", "cli_observations.py", "codex_events.py", "collection_runs.py",
    "collector_provenance.py", "delivery_checks.py", "document_realization.py",
    "evaluation.json", "evaluation_runs.py", "evidence_paths.py", "evidence_purpose.py",
    "explanation_evidence.py", "harness.py", "identity_provenance.py",
    "interaction_diagnostics.py", "machine_findings.py", "machine-policy.json",
    "publication.py", "qualification_policy.py", "qualitative_review.py", "repository_state.py", "resource_observer.py",
    "review_captures.py", "review_explanations.py", "review_operations.py",
    "support_evidence.py", "verification_reconciliation.py", "work_scope.py", "workload_intents.py",
    "../shared/architecture_owners.py", "../shared/recorded_action_evidence.py",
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
    from evidence_paths import bounded_read, digest
    data = bounded_read(path)
    value = json.loads(data)
    # Historical schemas/policies are opaque comparison inputs, never qualification.
    if (value.get("candidate_head") != candidate or value.get("evidence_set") != evidence
        or value.get("run_id") != machine.digest({k: v for k, v in value.items() if k != "run_id"})):
        raise ValueError("historical evaluation cannot rebind candidate or evidence")
    return {"run_id": value["run_id"], "sha256": digest(data)}


def publish(destination, result):
    from evidence_paths import encoded, digest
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
    from evidence_paths import bounded_read, digest
    if path.name != "evaluation.json":
        raise ValueError("evaluation is not a completed immutable run")
    data = bounded_read(path)
    value = json.loads(data)
    machine.validate_run(value, require_current_policy=not for_review)
    receipt = json.loads(bounded_read(path.with_name("receipt.json")))
    if receipt != {"kind": "dogfood_evaluation_receipt", "run_id": value["run_id"],
        "evaluation_sha256": digest(data)}:
        raise ValueError("evaluation publication hash/identity changed")
    return value
