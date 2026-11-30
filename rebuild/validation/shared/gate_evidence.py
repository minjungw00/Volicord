"""Retained stage evidence shared by the gate and its portable consumers."""

import hashlib
import json
from pathlib import Path
import re
from typing import NamedTuple


AUDIT_KIND = "v11_credential_retention_audit"
AUDIT_COUNTS = ("auth_named_file_count", "credential_content_match_count", "scan_error_count")
PROCESS_OUTCOMES = ("succeeded", "failed", "terminated", "spawn_failed", "build_boundary_refused")


def encoded(value) -> bytes:
    return (json.dumps(value, indent=2, sort_keys=True, allow_nan=False) + "\n").encode("utf-8")


def evidence_sha256(value) -> str:
    return hashlib.sha256(encoded(value)).hexdigest()


class ArtifactResult(NamedTuple):
    value: dict | None
    sha256: str | None
    error: str | None


def read_artifact(path: Path) -> ArtifactResult:
    try:
        body = path.read_bytes()
    except FileNotFoundError:
        return ArtifactResult(None, None, "missing_result")
    except OSError:
        return ArtifactResult(None, None, "unreadable_result")
    digest = hashlib.sha256(body).hexdigest()
    try:
        value = json.loads(body.decode("utf-8"))
    except (ValueError, RecursionError):
        return ArtifactResult(None, digest, "invalid_result")
    if not isinstance(value, dict):
        return ArtifactResult(None, digest, "invalid_result")
    return ArtifactResult(value, digest, None)


def _integer(value):
    return value if type(value) is int and value >= 0 else None


def process_view(execution):
    """Retain numeric process observations without paths, streams or messages."""
    termination = execution.get("termination")
    stop = execution.get("stop_cause")
    cleanup = execution.get("cleanup")
    outcome = execution.get("outcome")
    return {
        "exit_code": _integer(execution.get("exit_code")),
        "wrapper_exit_code": _integer(execution.get("wrapper_exit_code", execution.get("exit_code"))),
        "outcome": outcome if outcome in PROCESS_OUTCOMES else None,
        "termination_signal": _integer(termination.get("number")) if isinstance(termination, dict) else None,
        "stop_signal": _integer(stop.get("signal")) if isinstance(stop, dict) else None,
        "cleanup_complete": cleanup["complete"] if isinstance(cleanup, dict)
            and type(cleanup.get("complete")) is bool else None,
    }


def process_passed(observed):
    return (type(observed.get("exit_code")) is int and observed["exit_code"] == 0
            and type(observed.get("wrapper_exit_code")) is int and observed["wrapper_exit_code"] == 0
            and observed.get("outcome") in (None, "succeeded")
            and observed.get("termination_signal") is None and observed.get("stop_signal") is None
            and observed.get("cleanup_complete") is not False)


def command_passed(execution):
    cleanup = execution.get("cleanup")
    return (process_passed(process_view(execution))
            and all(execution.get(key) is None for key in ("stop_cause", "spawn_error", "termination"))
            and (cleanup is None or isinstance(cleanup, dict) and cleanup.get("complete") is True
                 and cleanup.get("signals_sent") == [] and cleanup.get("error_kinds") == []))


def stage_view(accepted, reported_status, execution):
    return {"status": "passed" if accepted else "failed", "reported_status": reported_status,
            "execution": process_view(execution)}


def audit_passed(value):
    return (isinstance(value, dict) and value.get("kind") == AUDIT_KIND
            and value.get("status") == "passed"
            and all(type(value.get(key)) is int and value[key] == 0 for key in AUDIT_COUNTS))


def audit_view(value, execution=None):
    if execution is None:
        return {"status": "not_run", **dict.fromkeys(AUDIT_COUNTS, 0)}
    value = value if isinstance(value, dict) else {}
    reported = value.get("status")
    receipt = stage_view(audit_passed(value) and command_passed(execution),
                         reported if reported in ("passed", "failed") else None, execution)
    return {**receipt, **{key: _integer(value.get(key)) for key in AUDIT_COUNTS}}


def final_artifact_errors(stage, digest):
    if not isinstance(stage, dict) or "result_error" not in stage:
        return []
    error = stage["result_error"]
    without_digest = error in ("missing_result", "unreadable_result")
    known = without_digest or error in ("invalid_result", "result_mismatch", "binding_failed")
    digest_valid = (digest is None if without_digest else
                    isinstance(digest, str) and re.fullmatch(r"[0-9a-f]{64}", digest) is not None)
    if (not known or not digest_valid or stage.get("status") != "failed"
            or any(type(stage.get(key)) is not int or stage[key] != 0 for key in ("command_count", "failure_count"))
            or stage.get("commands") != [] or "stop_cause" in stage or "unstarted_commands" in stage):
        return ["unusable Final result has inconsistent failure evidence"]
    return []


def interruption_signal(cause):
    if (isinstance(cause, dict) and set(cause) == {"kind", "signal"}
            and cause["kind"] == "interruption" and type(cause["signal"]) is int and cause["signal"] in (2, 15)):
        return cause["signal"]
    return None


def capsule_stage_errors(capsule):
    errors = final_artifact_errors(capsule.get("final_aggregate"), capsule.get("final_summary_sha256"))
    archive = capsule.get("evidence_archive")
    ready = capsule.get("phase_8_ready") is True or (
        isinstance(archive, dict) and archive.get("prerequisites_passed") is True)
    for name in ("live_provider_qualification", "official_v11", "credential_retention_audit"):
        stage = capsule.get(name)
        if ready and (not isinstance(stage, dict) or stage.get("status") != "passed"):
            errors.append(f"gate readiness requires a passed {name}")
        if not isinstance(stage, dict):
            continue
        status = stage.get("status")
        if "execution" in stage or "reported_status" in stage:
            execution = stage.get("execution")
            if (status not in ("passed", "failed") or "reported_status" not in stage
                    or stage["reported_status"] not in (None, "passed", "failed")
                    or not isinstance(execution, dict) or set(execution) != set(process_view({}))
                    or any(value is not None and _integer(value) is None for key, value in execution.items()
                           if key in ("exit_code", "wrapper_exit_code", "termination_signal", "stop_signal"))
                    or execution["outcome"] not in (None, *PROCESS_OUTCOMES)
                    or (execution["cleanup_complete"] is not None and type(execution["cleanup_complete"]) is not bool)):
                errors.append(f"invalid {name} execution receipt")
            elif status == "passed" and (stage["reported_status"] != "passed" or not process_passed(execution)):
                errors.append(f"{name} passed without successful execution and reported evidence")
        if name == "credential_retention_audit" and status == "passed" and not all(
                type(stage.get(key)) is int and stage[key] == 0 for key in AUDIT_COUNTS):
            errors.append("passed credential audit requires explicit zero counts")
        if name == "live_provider_qualification" and status == "passed":
            evidence = stage.get("evidence")
            try:
                bound = isinstance(evidence, dict) and evidence_sha256(evidence) == stage.get("evidence_sha256")
            except (ValueError, TypeError, RecursionError):
                bound = False
            if not bound or stage.get("result_error") is not None:
                errors.append("passed provider evidence digest does not bind the reported result")
    return errors
