"""Structural validation of retained gate capsules, independent of reporting prose."""

from __future__ import annotations

import copy
from pathlib import Path
import re
import runpy
from typing import Any

import gate_evidence
from final_commands import FINAL_COMMANDS, FINAL_COMMAND_LABELS
from execution_evidence import cooperative_cleanup

REHEARSAL = runpy.run_path(str(Path(__file__).resolve().parents[1] / "dogfood/rehearsal_contract.py"))

REQUIRED_TOOLS = ("python", "git", "cargo", "rustc", "codex")
DEPENDENCY_IDENTITIES = ("cargo_lock", "workspace_manifest", "fixture_manifest")
FLOW_KEYS = (
    "final_artifact_produced_by_gate",
    "v11_preflight_consumed_same_gate_final_artifact",
    "official_v11_consumed_same_gate_final_artifact",
)
SHA256 = re.compile(r"[0-9a-f]{64}")
HEAD = re.compile(r"[0-9a-f]{40}")
V11_CONTRACT = runpy.run_path(str(
    Path(__file__).resolve().parents[1] /
    "end-to-end/multi-repository/result_contract.py"
))
PERFORMANCE = runpy.run_path(str(
    Path(__file__).resolve().parents[1] /
    "end-to-end/multi-repository/performance.py"
))


def mapping(value: Any, label: str, errors: list[str]) -> dict[str, Any]:
    if not isinstance(value, dict):
        errors.append(f"capsule field must be an object: {label}")
        return {}
    return value


def sequence(value: Any, label: str, errors: list[str]) -> list[Any]:
    if not isinstance(value, list):
        errors.append(f"capsule field must be an array: {label}")
        return []
    return value


def nonempty_string(value: Any, label: str, errors: list[str]) -> str:
    if not isinstance(value, str) or not value:
        errors.append(f"capsule field must be a nonempty string: {label}")
        return ""
    return value


def digest(value: Any, label: str, errors: list[str], pattern: re.Pattern[str] = SHA256) -> str:
    text = nonempty_string(value, label, errors)
    if text and not pattern.fullmatch(text):
        errors.append(f"capsule field has invalid digest/identity syntax: {label}")
    return text


def optional_digest(
    value: Any,
    label: str,
    errors: list[str],
    pattern: re.Pattern[str] = SHA256,
) -> str | None:
    if value is None:
        return None
    return digest(value, label, errors, pattern)


def capsule_contract_errors(capsule: dict[str, Any]) -> list[str]:
    errors = gate_evidence.capsule_stage_errors(capsule) + gate_evidence.stage_lifecycle_errors(capsule)
    try:
        REHEARSAL["validate_stage"](capsule)
    except (ValueError, TypeError, KeyError, AttributeError) as error:
        errors.append("capsule dogfood_rehearsal: " + str(error))
    if capsule.get("kind") != "validation_handoff_capsule":
        errors.append("capsule kind must be validation_handoff_capsule")
    candidate_head = optional_digest(
        capsule.get("validated_candidate_head"), "validated_candidate_head", errors, HEAD
    )
    admission_status = capsule.get("admission_status")
    blocking = capsule.get("blocking_classification")
    if blocking is not None and (not isinstance(blocking, str) or not blocking):
        errors.append("capsule blocking_classification must be null or a nonempty string")

    admission_checks = sequence(capsule.get("admission_checks"), "admission_checks", errors)
    candidate_check_status = next(
        (
            value.get("status")
            for value in admission_checks
            if isinstance(value, dict)
            and value.get("name") == "candidate_identity_and_clean_worktree"
        ),
        None,
    )
    if (admission_status == "eligible" or candidate_check_status == "passed") and candidate_head is None:
        errors.append("capsule admitted candidate identity is missing")

    environment = mapping(capsule.get("execution_environment"), "execution_environment", errors)
    platform_value = mapping(environment.get("platform"), "execution_environment.platform", errors)
    for key in ("operating_system", "release", "platform_version", "machine", "architecture"):
        nonempty_string(platform_value.get(key), f"execution_environment.platform.{key}", errors)
    runtime = mapping(environment.get("python_runtime"), "execution_environment.python_runtime", errors)
    for key in ("implementation", "version", "executable_basename"):
        nonempty_string(runtime.get(key), f"execution_environment.python_runtime.{key}", errors)
    tools = mapping(environment.get("tools"), "execution_environment.tools", errors)
    for name in REQUIRED_TOOLS:
        tool = mapping(tools.get(name), f"execution_environment.tools.{name}", errors)
        argv = sequence(tool.get("argv"), f"execution_environment.tools.{name}.argv", errors)
        if not argv or not all(isinstance(value, str) and value for value in argv):
            errors.append(f"capsule tool probe argv is incomplete: {name}")
        status = tool.get("status")
        if status not in ("available", "unavailable", "error"):
            errors.append(f"capsule tool probe status is invalid: {name}")
        if status == "available":
            nonempty_string(tool.get("version"), f"execution_environment.tools.{name}.version", errors)
        elif tool.get("version") is not None or not tool.get("error"):
            errors.append(f"capsule tool probe must preserve explicit unavailable/error state: {name}")

    dependencies = mapping(capsule.get("dependency_snapshot"), "dependency_snapshot", errors)
    dependency_head = optional_digest(
        dependencies.get("candidate_head"), "dependency_snapshot.candidate_head", errors, HEAD
    )
    if dependency_head != candidate_head:
        errors.append("capsule dependency candidate HEAD does not match validated_candidate_head")
    for name in DEPENDENCY_IDENTITIES:
        identity = mapping(dependencies.get(name), f"dependency_snapshot.{name}", errors)
        nonempty_string(identity.get("path"), f"dependency_snapshot.{name}.path", errors)
        identity_status = identity.get("status")
        if identity_status not in ("available", "unavailable", "error"):
            errors.append(f"capsule dependency identity status is invalid: {name}")
        if identity_status == "available":
            digest(identity.get("sha256"), f"dependency_snapshot.{name}.sha256", errors)
        elif identity.get("sha256") is not None:
            errors.append(f"capsule unavailable dependency identity has a digest: {name}")
        if admission_status == "eligible" and identity_status != "available":
            errors.append(f"capsule eligible admission requires dependency identity: {name}")

    final = mapping(capsule.get("final_aggregate"), "final_aggregate", errors)
    final_status = nonempty_string(final.get("status"), "final_aggregate.status", errors)
    final_started = final_status != "not_run"
    final_result_error = final.get("result_error")
    summary_write_failed = final_result_error == gate_evidence.SUMMARY_WRITE_FAILED
    command_receipt_failed = final_result_error == gate_evidence.COMMAND_RECEIPT_WRITE_FAILED
    stop = capsule.get("execution_stop")
    stopped_stage = stop.get("stage") if isinstance(stop, dict) else None
    if command_receipt_failed and (stopped_stage != "final" or stop.get("reason") != final_result_error):
        errors.append("capsule Final command receipt failure lacks matching gate stop")
    final_interrupt = gate_evidence.interruption_signal(final.get("stop_cause"))
    command_count = final.get("command_count")
    failure_count = final.get("failure_count")
    if type(command_count) is not int or command_count < 0:
        errors.append("capsule final_aggregate.command_count must be a nonnegative integer")
    if type(failure_count) is not int or failure_count < 0:
        errors.append("capsule final_aggregate.failure_count must be an integer")
    commands = sequence(final.get("commands"), "final_aggregate.commands", errors)
    if len(commands) != command_count:
        errors.append("capsule final command count does not match commands")
    command_failures = 0
    command_names: list[str] = []
    command_vectors: list[tuple[str, ...]] = []
    for index, value in enumerate(commands):
        command = mapping(value, f"final_aggregate.commands[{index}]", errors)
        command_names.append(nonempty_string(
            command.get("name"), f"final_aggregate.commands[{index}].name", errors
        ))
        argv = sequence(command.get("argv"), f"final_aggregate.commands[{index}].argv", errors)
        if not argv or not all(isinstance(part, str) and part for part in argv):
            errors.append(f"capsule final command argv is incomplete: index {index}")
        command_vectors.append(tuple(part for part in argv if isinstance(part, str)))
        outcome = nonempty_string(
            command.get("outcome"), f"final_aggregate.commands[{index}].outcome", errors
        )
        if outcome not in gate_evidence.PROCESS_OUTCOMES:
            errors.append(f"capsule final command outcome is invalid: index {index}")
        if outcome != "succeeded":
            command_failures += 1
        exit_code = command.get("exit_code")
        wrapper_exit_code = command.get("wrapper_exit_code")
        stop_signal = gate_evidence.interruption_signal(command.get("stop_cause"))
        termination = command.get("termination")
        spawn_error = command.get("spawn_error")
        cleanup = command.get("cleanup")
        unclean = gate_evidence.valid_cleanup(cleanup) and not cooperative_cleanup(cleanup)
        if not isinstance(spawn_error, bool):
            errors.append(f"capsule final command spawn_error must be a boolean: index {index}")
        if outcome == "failed" and (
            type(exit_code) is not int or (exit_code == 0 and not unclean
                and gate_evidence.valid_streams(command.get("streams"), complete=True))
            or termination is not None or spawn_error
        ):
            errors.append(f"capsule failed final command has inconsistent process state: index {index}")
        if outcome == "terminated":
            if stop_signal is None:
                termination_valid = exit_code is None and isinstance(termination, dict) and not spawn_error
            else:
                termination_valid = (final_interrupt == stop_signal and index == len(commands) - 1
                    and wrapper_exit_code == 128 + stop_signal
                    and ((exit_code is None and (termination is None or isinstance(termination, dict)))
                         or (type(exit_code) is int and exit_code >= 0 and termination is None))
                    and (not spawn_error or (exit_code is None and termination is None)))
            if not termination_valid:
                errors.append(f"capsule terminated final command has inconsistent process state: index {index}")
        if outcome == "build_boundary_refused" and (
                wrapper_exit_code != 2 or (spawn_error and (exit_code is not None or termination is not None))):
            errors.append(f"capsule Final build-boundary refusal has inconsistent process state: index {index}")
        if outcome == "spawn_failed" and (
            exit_code is not None or termination is not None or spawn_error is not True
        ):
            errors.append(f"capsule spawn-failed final command has inconsistent process state: index {index}")
        if not isinstance(command.get("duration_ms"), (int, float)) or command.get("duration_ms", -1) < 0:
            errors.append(f"capsule final command duration_ms must be numeric: index {index}")
        if not gate_evidence.valid_streams(command.get("streams"), complete=final_status == "succeeded"):
            errors.append(f"capsule Final command lacks valid capture-time stream evidence: index {index}")
    if final_started:
        if admission_status != "eligible":
            errors.append("capsule final commands cannot run after blocked admission")
    if final_started and (final_result_error is None or summary_write_failed or command_receipt_failed):
        errors.extend(gate_evidence.final_timeline_errors({**final, "commands": commands}))
        if final_status not in {"succeeded", "failed", "interrupted"}:
            errors.append("capsule started final aggregate status is invalid")
        if final_status == "interrupted" or command_receipt_failed:
            if ((final_status == "interrupted") != (final_interrupt is not None)
                    or tuple(command_names) != FINAL_COMMAND_LABELS[:len(commands)]
                    or tuple(command_vectors) != FINAL_COMMANDS[:len(commands)]
                    or final.get("unstarted_commands") != [list(argv) for argv in FINAL_COMMANDS[len(commands):]]):
                errors.append("capsule interrupted Final must account for the exact attempted and unstarted commands")
        elif (tuple(command_names) != FINAL_COMMAND_LABELS or tuple(command_vectors) != FINAL_COMMANDS
                or "stop_cause" in final or "unstarted_commands" in final):
            errors.append("capsule started final aggregate must contain the exact final command set")
        if failure_count != command_failures:
            errors.append("capsule final aggregate failure count does not match command outcomes")
        if (not summary_write_failed and not command_receipt_failed and final_status != "interrupted"
                and (final_status == "succeeded") != (failure_count == 0)):
            errors.append("capsule final aggregate status does not match failure count")
        if not summary_write_failed and not command_receipt_failed:
            digest(capsule.get("final_summary_sha256"), "final_summary_sha256", errors)
    elif not final_started and (command_count != 0 or failure_count != 0 or commands or capsule.get("final_summary_sha256") is not None):
        errors.append("capsule final-not-run state contains final execution evidence")

    configuration = mapping(capsule.get("gate_configuration"), "gate_configuration", errors)
    gate_argv = sequence(configuration.get("argv"), "gate_configuration.argv", errors)
    if not gate_argv or not all(isinstance(value, str) and value for value in gate_argv):
        errors.append("capsule gate_configuration.argv is incomplete")
    argv_status = configuration.get("argv_status")
    if argv_status not in ("complete", "unrecognized_authorization_assertion_not_retained"):
        errors.append("capsule gate_configuration.argv_status is invalid")
    if admission_status == "eligible" and argv_status != "complete":
        errors.append("capsule eligible admission requires complete gate argv")
    nonempty_string(
        configuration.get("technical_external_network_assertion"),
        "gate_configuration.technical_external_network_assertion",
        errors,
    )
    authorization_assertion_id = configuration.get("authorization_assertion_id")
    if authorization_assertion_id is not None:
        nonempty_string(
            authorization_assertion_id,
            "gate_configuration.authorization_assertion_id",
            errors,
        )
    if admission_status == "eligible" and authorization_assertion_id is None:
        errors.append("capsule eligible admission requires an authorization assertion ID")
    provider_authorization_assertion_id = configuration.get(
        "provider_authorization_assertion_id"
    )
    if admission_status == "eligible":
        nonempty_string(
            provider_authorization_assertion_id,
            "gate_configuration.provider_authorization_assertion_id",
            errors,
        )
        nonempty_string(
            configuration.get("provider_model"),
            "gate_configuration.provider_model",
            errors,
        )
    transmission = mapping(configuration.get("external_transmission"), "gate_configuration.external_transmission", errors)
    for key in ("destination", "purpose", "source_scope", "authorization_assertion"):
        nonempty_string(transmission.get(key), f"gate_configuration.external_transmission.{key}", errors)
    scopes = sequence(transmission.get("scope"), "gate_configuration.external_transmission.scope", errors)
    scopes_valid = bool(scopes) and all(isinstance(value, str) and value for value in scopes)
    if not scopes_valid:
        errors.append("capsule external transmission target scope is incomplete")
    provider_transmission = mapping(
        configuration.get("provider_external_transmission"),
        "gate_configuration.provider_external_transmission",
        errors,
    )
    for key in ("destination", "purpose", "source_scope", "authorization_assertion"):
        nonempty_string(
            provider_transmission.get(key),
            f"gate_configuration.provider_external_transmission.{key}",
            errors,
        )
    provider_scopes = sequence(
        provider_transmission.get("scope"),
        "gate_configuration.provider_external_transmission.scope",
        errors,
    )
    if len(provider_scopes) != 1 or not all(
        isinstance(value, str) and value for value in provider_scopes
    ):
        errors.append("capsule provider transmission source scope must identify one bounded fixture")
    flow = mapping(configuration.get("same_session_artifact_flow"), "gate_configuration.same_session_artifact_flow", errors)
    for key in FLOW_KEYS:
        if not isinstance(flow.get(key), bool):
            errors.append(f"capsule artifact-flow fact must be a boolean: {key}")

    provider_qualification = mapping(
        capsule.get("live_provider_qualification"),
        "live_provider_qualification",
        errors,
    )
    provider_status = nonempty_string(
        provider_qualification.get("status"),
        "live_provider_qualification.status",
        errors,
    )
    if provider_status not in {"not_run", "passed", "failed"}:
        errors.append("capsule live provider qualification status is invalid")
    provider_evidence = provider_qualification.get("evidence")
    provider_hash = provider_qualification.get("evidence_sha256")
    provider_passed = provider_status == "passed"
    if provider_status == "not_run":
        if provider_hash is not None or provider_evidence is not None:
            errors.append("capsule provider-not-run state contains provider evidence")
    elif provider_passed:
        digest(provider_hash, "live_provider_qualification.evidence_sha256", errors)
    else:
        optional_digest(provider_hash, "live_provider_qualification.evidence_sha256", errors)
    if not provider_passed and provider_evidence is not None:
        errors.append("capsule non-passing provider qualification contains provider evidence")

    official = mapping(capsule.get("official_v11"), "official_v11", errors)
    official_status = nonempty_string(official.get("status"), "official_v11.status", errors)
    official_started = official_status != "not_run"
    official_result_error = official.get("result_error")
    required_step_count = official.get("required_step_count")
    valid_required_count = type(required_step_count) is int and required_step_count >= 0
    if not valid_required_count:
        errors.append("capsule official_v11.required_step_count must be a nonnegative integer")
    counts = mapping(official.get("status_counts"), "official_v11.status_counts", errors)
    valid_counts = all(
        isinstance(key, str) and key and type(value) is int and value >= 0
        for key, value in counts.items()
    )
    if not valid_counts:
        errors.append("capsule official_v11.status_counts is incomplete")
    official_ready = official.get("phase_8_ready")
    if not isinstance(official_ready, bool):
        errors.append("capsule official_v11.phase_8_ready must be a boolean")
    if official_result_error is not None:
        # The technical contract validates the diagnostic and absent coverage.
        optional_digest(official.get("result_sha256"), "official_v11.result_sha256", errors)
    elif official_started:
        if official_status not in {"passed", "failed"}:
            errors.append("capsule started official V11 status is invalid")
        digest(official.get("result_sha256"), "official_v11.result_sha256", errors)
        if (valid_required_count and valid_counts and
                (not counts or required_step_count <= 0 or required_step_count != sum(counts.values()))):
            errors.append("capsule official V11 step count does not match status counts")
        if set(counts) != {
            "passed", "partial", "unsupported", "failed", "environment_blocked", "skipped"
        }:
            errors.append("capsule official V11 status categories are incomplete")
        if official_status == "passed" and official_ready is not True:
            errors.append("capsule passed official V11 must mark its phase ready")
        if official_status != "passed" and official_ready is not False:
            errors.append("capsule failed official V11 cannot mark its phase ready")
        if official_status == "passed" and any(
            status != "passed" and count != 0 for status, count in counts.items()
        ):
            errors.append("capsule passed official V11 contains non-passing step counts")
    elif (
        official.get("result_sha256") is not None
        or required_step_count != 0
        or counts
        or official_ready is not False
    ):
        errors.append("capsule official-V11-not-run state contains official V11 evidence")

    performance = official.get("performance")
    if official_started and performance is None and official_ready is True:
        errors.append("ready V11 lacks performance evidence")
    if performance is not None:
        observed = performance.get("observed") if isinstance(performance, dict) else None
        if (not isinstance(observed, dict)
                or performance != PERFORMANCE["qualify"](observed, PERFORMANCE["maintained_limits"]())
                or (official_ready is True and performance["status"] != "passed")):
            errors.append("V11 performance evidence disagrees with current limits")

    errors.extend("V11 current technical contract: " + error for error in
        V11_CONTRACT["capsule_technical_errors"](official, capsule.get("authenticated_codex_outcomes")))

    identities = mapping(capsule.get("required_identities"), "required_identities", errors)
    identity_head = optional_digest(
        identities.get("candidate_head"), "required_identities.candidate_head", errors, HEAD
    )
    if identity_head != candidate_head:
        errors.append("capsule required identity HEAD does not match validated_candidate_head")
    fixtures = sequence(identities.get("fixtures"), "required_identities.fixtures", errors)
    if admission_status == "eligible" and not fixtures:
        errors.append("capsule required fixture identities are empty")
    for index, value in enumerate(fixtures):
        fixture = mapping(value, f"required_identities.fixtures[{index}]", errors)
        nonempty_string(fixture.get("id"), f"required_identities.fixtures[{index}].id", errors)
        nonempty_string(
            fixture.get("validation_id"),
            f"required_identities.fixtures[{index}].validation_id",
            errors,
        )
        digest(
            fixture.get("content_sha256"),
            f"required_identities.fixtures[{index}].content_sha256",
            errors,
        )

    audit = mapping(capsule.get("credential_retention_audit"), "credential_retention_audit", errors)
    audit_status = nonempty_string(audit.get("status"), "credential_retention_audit.status", errors)
    if audit_status not in ("passed", "failed", "not_run"):
        errors.append("capsule credential audit status is invalid")
    for key in gate_evidence.AUDIT_COUNTS:
        count = audit.get(key)
        if audit_status == "failed" and "execution" in audit and key in audit and count is None:
            continue
        if type(count) is not int or count < 0:
            errors.append(f"capsule credential audit count must be an integer: {key}")
    evidence_archive = mapping(capsule.get("evidence_archive"), "evidence_archive", errors)
    archive_status = evidence_archive.get("status")
    if not isinstance(archive_status, str):
        archive_status = None
    if archive_status not in {
        "not_run", "pending", "creation_failed", "verification_failed", "verified"
    }:
        errors.append("capsule evidence_archive.status is invalid")
    archive_prerequisites = evidence_archive.get("prerequisites_passed")
    if not isinstance(archive_prerequisites, bool):
        errors.append("capsule evidence_archive.prerequisites_passed must be a boolean")
    archive_candidate = optional_digest(
        evidence_archive.get("candidate_head"), "evidence_archive.candidate_head", errors, HEAD
    )
    if archive_candidate != candidate_head:
        errors.append("capsule evidence archive candidate does not match validated_candidate_head")
    archive_verified = archive_status == "verified"
    if archive_status == "pending":
        errors.extend(gate_evidence.pending_archive_errors(capsule))
    if archive_verified:
        filename = nonempty_string(
            evidence_archive.get("filename"), "evidence_archive.filename", errors
        )
        if filename is not None and ("/" in filename or "\\" in filename):
            errors.append("capsule evidence archive filename must be portable")
        digest(evidence_archive.get("sha256"), "evidence_archive.sha256", errors)
        for key in ("size_bytes", "member_count"):
            if type(evidence_archive.get(key)) is not int or evidence_archive[key] <= 0:
                errors.append(f"capsule evidence_archive.{key} must be a positive integer")
        if evidence_archive.get("verification_status") != "passed":
            errors.append("capsule verified evidence archive requires independent verification")
    elif archive_status == "not_run":
        if any(
            evidence_archive.get(key) is not None
            for key in ("filename", "sha256", "size_bytes", "member_count")
        ) or evidence_archive.get("verification_status") != "not_run":
            errors.append("capsule evidence archive not-run state contains archive evidence")
    elif archive_status == "creation_failed":
        if evidence_archive.get("verification_status") != "not_run":
            errors.append("capsule archive creation failure contains verification evidence")
    elif archive_status == "verification_failed":
        if evidence_archive.get("verification_status") != "failed":
            errors.append("capsule archive verification failure lacks failed verification state")
    if "publication_status" in evidence_archive and (
        evidence_archive["publication_status"] != "archive_changed_or_unavailable"
        or archive_status != "verification_failed"
        or "verification_interruption" in evidence_archive
    ):
        errors.append("capsule archive publication failure is inconsistent")
    if "creation_interruption" in evidence_archive:
        interruption = evidence_archive["creation_interruption"]
        if (archive_status != "creation_failed" or not isinstance(interruption, dict)
                or set(interruption) != {"signal", "exit_code"} or type(interruption["signal"]) is not int
                or interruption["signal"] not in (2, 15) or type(interruption["exit_code"]) is not int
                or interruption["exit_code"] != 128 + interruption["signal"]):
            errors.append("capsule archive creation interruption is inconsistent")
    if "verification_interruption" in evidence_archive:
        interruption = evidence_archive["verification_interruption"]
        if (archive_status != "verification_failed" or not gate_evidence.valid_process_view(interruption)
                or interruption["stop_signal"] not in (2, 15) or interruption["stopped"] is not True
                or interruption["outcome"] != "terminated"
                or interruption["wrapper_exit_code"] != 128 + interruption["stop_signal"]):
            errors.append("capsule archive verification interruption is inconsistent")
    phase_8_ready = capsule.get("phase_8_ready")
    if not isinstance(phase_8_ready, bool):
        errors.append("capsule phase_8_ready must be a boolean")
    outcomes = sequence(capsule.get("authenticated_codex_outcomes"), "authenticated_codex_outcomes", errors)
    outcome_targets: list[str] = []
    for index, value in enumerate(outcomes):
        outcome = mapping(value, f"authenticated_codex_outcomes[{index}]", errors)
        for key in ("target", "status", "classification"):
            nonempty_string(
                outcome.get(key),
                f"authenticated_codex_outcomes[{index}].{key}",
                errors,
            )
        target = outcome.get("target")
        if isinstance(target, str):
            outcome_targets.append(target)
            if target not in scopes:
                errors.append(f"capsule authenticated Codex outcome target is out of scope: {target}")
    if len(outcome_targets) != len(set(outcome_targets)):
        errors.append("capsule authenticated Codex outcome targets must be unique")

    pre_final = capsule.get("pre_final_candidate_check")
    if pre_final is not None:
        pre_final = mapping(pre_final, "pre_final_candidate_check", errors)
        nonempty_string(pre_final.get("name"), "pre_final_candidate_check.name", errors)
        nonempty_string(pre_final.get("status"), "pre_final_candidate_check.status", errors)

    if final_started and (not isinstance(pre_final, dict) or pre_final.get("status") != "passed"):
        errors.append("capsule final start requires a passed pre-final candidate check")
    if not final_started and admission_status == "eligible":
        if not isinstance(pre_final, dict) or pre_final.get("status") == "passed":
            errors.append("capsule eligible admission without final requires a failed pre-final check")
        if blocking not in ("candidate_changed", "candidate_worktree_dirty", "candidate_state_unavailable"):
            errors.append("capsule pre-final blocker classification is invalid")
        details = mapping(
            pre_final.get("details") if isinstance(pre_final, dict) else None,
            "pre_final_candidate_check.details",
            errors,
        )
        if blocking == "candidate_changed" and details.get("head_unchanged") is not False:
            errors.append("capsule candidate-changed blocker lacks supporting pre-final evidence")
        if blocking == "candidate_worktree_dirty" and (
            not isinstance(details.get("dirty_entry_count"), int)
            or details.get("dirty_entry_count", 0) <= 0
        ):
            errors.append("capsule dirty-worktree blocker lacks supporting pre-final evidence")

    if official_status == "passed" and (
        not scopes_valid or set(outcome_targets) != set(scopes) or any(
            value.get("status") != "passed" or value.get("classification") != "passed"
            for value in outcomes if isinstance(value, dict)
        )
    ):
        errors.append("capsule passed official V11 requires every authenticated target to pass")

    technical_prerequisites_passed = gate_evidence.technical_prerequisites_passed(capsule)
    fully_passed = (technical_prerequisites_passed and blocking is None and archive_verified
                    and archive_prerequisites is True)
    if phase_8_ready is True and not fully_passed:
        errors.append("capsule phase_8_ready requires a fully passed unified V11 gate")
    if fully_passed and phase_8_ready is not True:
        errors.append("capsule fully passed unified V11 gate must mark phase_8_ready true")
    if not fully_passed and phase_8_ready is not False:
        errors.append("capsule non-passing lifecycle must mark phase_8_ready false")
    if archive_status != "pending":
        errors.extend(gate_evidence.archive_prerequisite_errors(capsule))
    if technical_prerequisites_passed and not archive_verified:
        expected_blocker = {
            "pending": "evidence_archive_pending",
            "creation_failed": "evidence_archive_creation_failed",
            "verification_failed": "evidence_archive_verification_failed",
        }.get(archive_status)
        if expected_blocker is None or blocking != expected_blocker:
            errors.append("capsule post-V11 archive stage lacks its truthful blocker")
    return errors


def stage_evidence_archive(capsule: dict[str, Any]) -> dict[str, Any]:
    staged = copy.deepcopy(capsule)
    prerequisites_passed = gate_evidence.technical_prerequisites_passed(staged)
    if prerequisites_passed != (staged.get("phase_8_ready") is True):
        raise ValueError("gate readiness differs from observed technical prerequisites")
    if prerequisites_passed and not REHEARSAL["validate_stage"](staged):
        raise ValueError("archive readiness requires passed rehearsal")
    staged["evidence_archive"] = {
        "status": "pending",
        "prerequisites_passed": prerequisites_passed,
        "candidate_head": staged.get("validated_candidate_head"),
        "filename": None,
        "sha256": None,
        "size_bytes": None,
        "member_count": None,
        "verification_status": "not_run",
    }
    if prerequisites_passed:
        staged["blocking_classification"] = gate_evidence.ARCHIVE_PENDING_BLOCKER
    staged["phase_8_ready"] = False
    errors = gate_evidence.stage_lifecycle_errors(staged)
    if errors:
        raise ValueError("; ".join(errors))
    return staged


def complete_evidence_archive(
    capsule: dict[str, Any],
    archive_identity: dict[str, Any],
    verification: dict[str, Any],
) -> dict[str, Any]:
    errors = (gate_evidence.pending_archive_errors(capsule) + gate_evidence.capsule_admission_errors(capsule)
              + gate_evidence.stage_lifecycle_errors(capsule))
    if errors:
        raise ValueError("; ".join(errors))
    completed = copy.deepcopy(capsule)
    evidence = completed.get("evidence_archive", {})
    candidate_head = completed.get("validated_candidate_head")
    if (
        archive_identity.get("candidate_head") != candidate_head
        or verification.get("candidate_head") != candidate_head
        or verification.get("status") != "passed"
        or archive_identity.get("sha256") != verification.get("archive_sha256")
        or archive_identity.get("size_bytes") != verification.get("archive_size_bytes")
        or archive_identity.get("member_count") != verification.get("member_count")
    ):
        raise ValueError("evidence archive completion identities are inconsistent")
    prerequisites_passed = evidence.get("prerequisites_passed") is True
    if prerequisites_passed and not REHEARSAL["validate_stage"](completed):
        raise ValueError("archive readiness requires passed rehearsal")
    completed["evidence_archive"] = {
        "status": "verified",
        "prerequisites_passed": prerequisites_passed,
        "candidate_head": candidate_head,
        "filename": Path(str(archive_identity["path"])).name,
        "sha256": archive_identity.get("sha256"),
        "size_bytes": archive_identity.get("size_bytes"),
        "member_count": archive_identity.get("member_count"),
        "verification_status": "passed",
    }
    if prerequisites_passed:
        completed["blocking_classification"] = None
        completed["phase_8_ready"] = True
    return completed


def fail_evidence_archive(capsule: dict[str, Any], stage: str) -> dict[str, Any]:
    if stage not in {"creation", "verification"}:
        raise ValueError("unknown evidence archive failure stage")
    failed = copy.deepcopy(capsule)
    evidence = failed.get("evidence_archive", {})
    prerequisites_passed = evidence.get("prerequisites_passed") is True
    failed["evidence_archive"] = {
        **evidence,
        "status": f"{stage}_failed",
        "verification_status": "failed" if stage == "verification" else "not_run",
    }
    if prerequisites_passed:
        failed["blocking_classification"] = f"evidence_archive_{stage}_failed"
    failed["phase_8_ready"] = False
    return failed
