"""Shared V11 evidence rules used by the local producer and the official gate."""
from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import re
from typing import Any, Callable, NamedTuple

import gate_evidence
import mcp_frames
import process_capture
from execution_evidence import clean_process_exit, cooperative_cleanup

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
INSTALLER = ROOT / "rebuild/install.sh"
DECISION_REGISTER_PATH = gate_evidence.DECISION_REGISTER_PATH


def _load_sibling(name):
    spec = importlib.util.spec_from_file_location(f"v11_evidence_{name}", HERE / f"{name}.py")
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


result_contract = _load_sibling("result_contract")
performance_module = _load_sibling("performance")


ALLOWED_STATUS = {
    "passed",
    "partial",
    "unsupported",
    "failed",
    "environment_blocked",
    "skipped",
}
OFFICIAL_REVISIT_ASSESSMENT = gate_evidence.REVISIT_ASSESSMENT
FAILED_REVISIT_ASSESSMENT = gate_evidence.FAILED_REVISIT_ASSESSMENT


def process_exited(operation: Any) -> bool:
    """Check whether a recorded process exited normally with cooperative cleanup."""
    if not isinstance(operation, dict) or type(operation.get("exit_code")) is not int:
        return False
    return (
        operation["exit_code"] >= 0
        and all(field in operation and operation[field] is None
                for field in ("termination", "stop_cause", "spawn_error"))
        and cooperative_cleanup(operation.get("cleanup"))
    )


def process_succeeded(operation: Any) -> bool:
    return (process_exited(operation) and operation["exit_code"] == 0
            and operation.get("outcome") == "succeeded")


def mcp_cleanup_confirmed(receipt: Any) -> bool:
    cleanup = receipt.get("cleanup") if isinstance(receipt, dict) else None
    return isinstance(cleanup, dict) and cleanup.get("complete") is True


def mcp_session_succeeded(receipt: Any) -> bool:
    """A close receipt describes a session that successfully started."""
    return (isinstance(receipt, dict)
            and clean_process_exit(receipt.get("exit_code"), receipt.get("cleanup"))
            and all(key in receipt and receipt[key] is None for key in ("termination", "stop_cause"))
            and receipt.get("spawn_error") is None)


def healthy_runtime(health: Any, runtime: Path) -> bool:
    return (isinstance(health, dict) and health.get("connection") == "connected"
            and health.get("capability_state") == "healthy"
            and health.get("canonical_available") is True and health.get("repository_available") is True
            and health.get("issues") == [] and health.get("runtime_root") == str(runtime))


def direct_mcp_connection_succeeded(evidence: Any, runtime: Path) -> bool:
    if not isinstance(evidence, dict) or evidence.get("health_ok") is not True:
        return False
    closed = evidence.get("cleanup")
    return healthy_runtime(evidence.get("health"), runtime) and mcp_session_succeeded(closed)


class RequiredCommand(NamedTuple):
    argv: list[str]
    cwd: Path


REQUIRED_CLI_EVIDENCE = {
    "clean_install": {"operation": "install", "repository_activation": "codex-enable"},
    "project_binding": {"operation": "project-init"},
    "repository_analysis": {"operation": "analyze"},
    "parser_failure": {"operation": "parser-degradation"},
    "derived_index_recovery": {"repair_operation": "derived-repair"},
    "restart_recall": {"cli_operation": "recall", "cli_full_reading_operation": "restart-full-reading"},
    "portable_clone": {"export_operation": "bundle-export", "clone_operation": "clone-target",
                       "import_operation": "bundle-import", "bind_operation": "clone-bind"},
}
ANALYSIS_RESULTS = {"analyze": ("repository_analysis", "result"),
                    "parser-degradation": ("parser_failure", "result"),
                    "derived-repair": ("derived_index_recovery", "repair")}
CANDIDATE_FAULTS = ("unsupported", "corrupt", "unavailable")
MAX_OPERATION_RECEIPT_BYTES = 64 * 1024
MAX_PROJECT_BINDING_STDOUT_BYTES = 1024 * 1024
MAX_AUTHENTICATED_PROBE_STDOUT_BYTES = 32 * 1024 * 1024


def required_cli_commands(target: str, run_root: Path, project_id: str | None,
                          *, installer: Path = INSTALLER) -> dict[str, RequiredCommand]:
    target_root = run_root / "work" / target
    prefix = target_root / "prefix"
    runtime = target_root / "runtime"
    repository = target_root / "repository"
    clone = target_root / "clone"
    clone_runtime = target_root / "clone-runtime"
    bundle = target_root / "base.volicord.json"
    cli = str(prefix / "bin/volicord")
    cli_json_argv = [cli, "--json"]
    clone_cli = [*cli_json_argv, "--runtime", str(clone_runtime)]
    commands = {
        "install": RequiredCommand([str(installer), "--prefix", str(prefix), "--runtime-dir", str(runtime)], ROOT),
        "codex-enable": RequiredCommand([cli, "--repository", str(repository), "codex", "enable"], repository),
        "project-init": RequiredCommand([*cli_json_argv, "init", f"V11 {target}"], repository),
        "analyze": RequiredCommand([*cli_json_argv, "analyze", "--summary"], repository),
        "parser-degradation": RequiredCommand([*cli_json_argv, "analyze", "--summary"], repository),
        "derived-repair": RequiredCommand([*cli_json_argv, "doctor", "repair"], repository),
        "recall": RequiredCommand([*cli_json_argv, "recall"], repository),
        "restart-full-reading": RequiredCommand([*cli_json_argv, "status"], repository),
        "bundle-export": RequiredCommand([*cli_json_argv, "context", "export", "--output", str(bundle)], repository),
        "clone-target": RequiredCommand(["git", "clone", "--quiet", "--no-hardlinks", str(repository), str(clone)], ROOT),
        "bundle-import": RequiredCommand([*clone_cli, "context", "import", "--input", str(bundle)], ROOT),
    }
    if project_id is not None:
        commands["clone-bind"] = RequiredCommand(
            [*clone_cli, "--project", project_id, "--repository", str(clone), "bind"], ROOT)
        project_cli = [*cli_json_argv, "--project", project_id, "advanced"]
        for fault in CANDIDATE_FAULTS:
            commands[f"candidate-{fault}-cli"] = RequiredCommand([*project_cli, "candidates"], ROOT)
            commands[f"candidate-{fault}-canonical"] = RequiredCommand(
                [*project_cli, "records", "list"], ROOT)
    return commands


def project_binding(value: dict[str, Any] | None, repository: Path) -> tuple[str | None, str | None]:
    if value is None:
        return None, "initialization_response_unavailable"
    project_id = value.get("project_id")
    if not isinstance(project_id, str) or re.fullmatch(r"[0-9a-f]{32}", project_id) is None:
        return None, "invalid_project_id"
    binding = value.get("binding")
    if not isinstance(binding, dict) or not isinstance(binding.get("path"), str):
        return None, "invalid_clone_binding"
    if binding["path"] != str(repository.resolve()):
        return None, "clone_binding_path_mismatch"
    return project_id, None


def portable_binding_error(value: Any, project_id: str, clone: Path) -> str | None:
    if value is None:
        return "binding_response_unavailable"
    if not isinstance(value, dict) or value.get("operation") != "project_bind":
        return "invalid_binding_response"
    if value.get("project_id") != project_id:
        return "clone_binding_project_mismatch"
    if value.get("path") != str(clone):
        return "clone_binding_path_mismatch"
    return None


def authenticated_probe_argv(codex: str, model: str, repository: Path, project_id: str) -> list[str]:
    prompt = (
        "This is a bounded MCP connectivity probe, not repository work. Call only this "
        "repository's Volicord MCP server project_health tool for Project "
        f"{project_id} exactly once. Do not repeat or retry the call, including to "
        "confirm a successful result or recover from a failure. After that one result, "
        "end the turn with its connection and capability state, or its failure; "
        "do not make another tool call. Do not call project_resolve, Recall, context_record, "
        "repository_analyze, another tool, or the shell. Report the returned connection "
        "and capability state."
    )
    return [
        codex, "--dangerously-bypass-hook-trust", "--ask-for-approval", "never", "--config",
        'mcp_servers.volicord.tools.project_health.approval_mode="approve"',
        "exec", "--model", model, "--ephemeral", "--json", "--sandbox", "read-only",
        "--skip-git-repo-check", "-C", str(repository), prompt,
    ]


def validate_codex_probe(stdout: str, project_id: str, runtime: Path) -> dict[str, Any]:
    """Validate codex exec --json items, rather than dogfood rollout envelopes.

    CLI items use snake-case structured_content and may omit isError; the
    rollout helper handles a different ItemCompleted/CallToolResult shape.
    Both result representations must agree when supplied.
    """
    started = None
    completed = None
    turn_started = False
    turn_completed = False
    for line in stdout.splitlines():
        if not line.strip():
            continue
        try:
            event = gate_evidence.decode_json_value(line)
        except (ValueError, RecursionError) as error:
            raise ValueError("Codex probe contains malformed JSON events") from error
        if not isinstance(event, dict) or turn_completed:
            raise ValueError("Codex probe contains invalid or post-turn events")
        kind = event.get("type")
        if kind == "thread.started":
            if turn_started or not isinstance(event.get("thread_id"), str):
                raise ValueError("Codex probe has invalid thread identity")
        elif kind == "turn.started":
            if turn_started:
                raise ValueError("Codex probe contains additional turns")
            turn_started = True
        elif kind == "turn.completed":
            if not turn_started or completed is None:
                raise ValueError("Codex probe turn lacks successful tool completion")
            turn_completed = True
        elif kind in {"item.started", "item.completed"}:
            item = event.get("item")
            if not isinstance(item, dict):
                raise ValueError("Codex probe has malformed item evidence")
            item_kind = item.get("type")
            if item_kind in {"agent_message", "reasoning", "error"}:
                continue  # Non-action items never count as tool evidence.
            if item_kind != "mcp_tool_call" or not turn_started:
                raise ValueError("Codex probe contains forbidden additional activity")
            if (item.get("server") != "volicord" or item.get("tool") != "project_health"
                or item.get("arguments") != {"project_id": project_id}
                or not isinstance(item.get("id"), str) or not item["id"]):
                raise ValueError("Codex probe tool or Project identity is invalid")
            if kind == "item.started":
                if started is not None or completed is not None or item.get("status") != "in_progress":
                    raise ValueError("Codex probe must contain exactly one tool call")
                started = item
                continue
            if (started is None or completed is not None or item["id"] != started["id"]
                or item.get("status") != "completed" or item.get("error") is not None):
                raise ValueError("Codex probe tool did not complete successfully")
            result = item.get("result")
            if not isinstance(result, dict) or (
                "isError" in result and result["isError"] is not False
            ) or ("is_error" in result and result["is_error"] is not False):
                raise ValueError("Codex probe returned an invalid or error result")
            content = result.get("content")
            if not isinstance(content, list) or len(content) != 1 or not isinstance(content[0], dict):
                raise ValueError("Codex probe lacks a typed health result")
            if content[0].get("type") != "text" or not isinstance(content[0].get("text"), str):
                raise ValueError("Codex probe health content is invalid")
            health = result.get("structured_content")
            if "structured_content" in result and not isinstance(health, dict):
                raise ValueError("Codex probe structured health result is invalid")
            try:
                text_health = gate_evidence.decode_json_value(content[0]["text"])
            except RecursionError as error:
                raise ValueError("Codex probe health result exceeds JSON nesting limits") from error
            except json.JSONDecodeError as error:
                if health is None or content[0]["text"].lstrip().startswith(("{", "[", '"')):
                    raise ValueError("Codex probe health result is not complete structured JSON") from error
            else:
                if not isinstance(text_health, dict):
                    raise ValueError("Codex probe JSON health copy is not an object")
                if health is not None and health != text_health:
                    raise ValueError("Codex probe health result representations disagree")
                health = text_health
            if not healthy_runtime(health, runtime):
                raise ValueError("Codex probe does not confirm a healthy bound Runtime")
            completed = {"item_id": item["id"], "server": "volicord", "tool": "project_health",
                         "project_id": project_id, "status": "completed", "health": health}
        else:
            raise ValueError("Codex probe contains failed or unsupported events")
    if not turn_completed or completed is None:
        raise ValueError("Codex probe lacks a completed successful project_health turn")
    return completed


def command_evidence_usable(operation: Any) -> bool:
    return process_succeeded(operation) and "output_error" not in operation


def mcp_connection_passed(repository: dict[str, Any], run_root: Path, expected_model: str) -> bool:
    """Check direct cleanup and replay the authenticated probe for this Project."""
    try:
        project_id = repository["project_id"]
        if not isinstance(project_id, str) or not project_id:
            return False
        binding = repository["steps"]["project_binding"]["evidence"]
        if binding["project_id"] != project_id or binding.get("binding_error") is not None:
            return False
        connection = repository["steps"]["codex_mcp_connection"]["evidence"]
        target = run_root / "work" / repository["class"]
        runtime = target / "runtime"
        cleanup = repository.get("mcp_target_cleanup", [])
        if (not direct_mcp_connection_succeeded(connection.get("direct"), runtime) or not isinstance(cleanup, list)
                or not all(mcp_cleanup_confirmed(receipt) for receipt in cleanup)):
            return False
        authenticated = connection["authenticated"]
        operation = authenticated["evidence"]["operation"]
        if (authenticated["status"] != "passed"
                or not retained_command_matches(operation, "authenticated-codex", run_root)):
            return False
        argv = operation["argv"]
        if (not isinstance(argv, list) or not argv or not isinstance(argv[0], str)
                or Path(argv[0]).name != "codex" or operation["working_directory"] != str(ROOT)
                or argv != authenticated_probe_argv(argv[0], expected_model, target / "repository", project_id)):
            return False
        proof = validate_codex_probe(verified_stdout(operation, MAX_AUTHENTICATED_PROBE_STDOUT_BYTES),
                                     project_id, runtime)
        return proof == authenticated["evidence"]["probe"]
    except (KeyError, TypeError, ValueError, OSError):
        return False


def retained_command_matches(operation: Any, label: str, run_root: Path) -> bool:
    if not command_evidence_usable(operation):
        return False
    try:
        stdout = Path(operation["stdout"])
        directory = stdout.parent
        stderr = directory / "stderr.log"
        receipt = directory / "result.json"
        if (directory.parent != run_root / "operations"
                or re.fullmatch(r"[0-9]{3,}-" + re.escape(label), directory.name) is None
                or stdout.name != "stdout.log" or operation["stderr"] != str(stderr)
                or any(path.resolve() != path or not path.is_file() for path in (stdout, stderr, receipt))):
            return False
        recorded = gate_evidence.decode_json_object(
            gate_evidence.bounded_artifact_bytes(receipt, MAX_OPERATION_RECEIPT_BYTES))
        if not command_evidence_usable(recorded) or recorded != operation:
            return False
        bindings = recorded.get("stream_bindings")
        return (isinstance(bindings, dict) and set(bindings) == {"stdout", "stderr"}
                and all(binding_matches(bindings[name], process_capture.stream_binding(path))
                        for name, path in (("stdout", stdout), ("stderr", stderr))))
    except (KeyError, TypeError, ValueError, OSError, RuntimeError):
        return False


def binding_matches(expected: Any, actual: dict[str, Any]) -> bool:
    return (isinstance(expected, dict) and type(expected.get("bytes")) is int and expected == actual)


def verified_stdout(operation: dict[str, Any], limit: int) -> str:
    """Use the exact bytes checked against the receipt for semantic replay."""
    data = gate_evidence.bounded_artifact_bytes(Path(operation["stdout"]), limit)
    bindings = operation.get("stream_bindings")
    if not isinstance(bindings, dict) or not binding_matches(bindings.get("stdout"), gate_evidence.bytes_identity(data)):
        raise ValueError("captured stdout does not match its bounded receipt")
    return data.decode("utf-8")


class CliOutputError(ValueError):
    """The step-level diagnostic for a rejected captured CLI response."""


def cli_stdout_limit(label):
    if label in ("project-init", "clone-bind"):
        return MAX_PROJECT_BINDING_STDOUT_BYTES
    return gate_evidence.MAX_RESULT_BYTES


def verified_cli_output(operation, maximum):
    try:
        text = verified_stdout(operation, maximum)
    except UnicodeDecodeError as error:
        raise CliOutputError("invalid_utf8") from error
    except OSError as error:
        raise CliOutputError("stdout_unavailable") from error
    except gate_evidence.EvidenceByteLimitExceeded as error:
        raise CliOutputError("stdout_size_limit") from error
    except (KeyError, TypeError, ValueError) as error:
        raise CliOutputError("stdout_receipt_mismatch") from error
    try:
        value = gate_evidence.decode_json_value(text)
    except RecursionError as error:
        raise CliOutputError("json_nesting_limit") from error
    except ValueError as error:
        raise CliOutputError("invalid_json") from error
    if not isinstance(value, dict):
        raise CliOutputError("expected_json_object")
    return value


def analysis_response_error(value: dict[str, Any]) -> str | None:
    if not isinstance(value.get("state"), str):
        return "invalid_analysis_state"
    snapshot = value.get("analysis_snapshot")
    reports = value.get("capability_reports")
    if (not isinstance(snapshot, str) or not re.fullmatch(r"[0-9a-f]{64}", snapshot)
            or not isinstance(value.get("stored_at"), str)
            or not Path(value["stored_at"]).is_absolute()
            or not isinstance(reports, list) or not reports
            or any(not isinstance(report, dict) or not isinstance(report.get("coverage"), dict)
                   for report in reports)
            or any(not isinstance(value.get(field), list)
                   or any(not isinstance(item, str) for item in value[field])
                   for field in ("partial_scopes", "failed_scopes"))):
        return "invalid_analysis_evidence"
    return None


def parser_degradation_status(result: dict[str, Any] | None) -> str:
    if (result and result.get("state") == "partial"
            and any(scope.startswith("Structural:")
                    for scope in result.get("partial_scopes", []) + result.get("failed_scopes", []))):
        return "passed"
    return "failed"


def candidate_failure_case_passed(case: dict[str, Any]) -> bool:
    """Use the same observed fault response and close receipt live and on replay."""
    try:
        fault, cli, mcp, closed = (case[name] for name in ("fault", "cli", "mcp", "cleanup"))
        request = case["mcp_request_id"]
        if (fault not in CANDIDATE_FAULTS or not mcp_session_succeeded(closed)
                or type(request) is not int or request <= 0
                or cli.get("health") != "degraded" or cli.get("candidates") != []
                or case.get("canonical_usable") is not True
                or mcp.get("health") != fault or mcp.get("candidates") != []
                or not any(issue.get("scope") == "candidate_inspection"
                           and fault in issue.get("kind", "") for issue in mcp.get("issues", []))):
            return False
        frame = closed["stdout"].removesuffix("\n").rpartition("\n")[2]
        if len(frame.encode("utf-8")) >= mcp_frames.MAX_FRAME_BYTES:
            return False
        response = mcp_frames.successful_response(frame, request, float("inf"))["result"]
        return response.get("isError") is False and response.get("structuredContent") == mcp
    except (AttributeError, KeyError, TypeError, ValueError, RuntimeError):
        return False


def replay_cli_command(operation, label, command, run_root):
    if (not retained_command_matches(operation, label, run_root)
            or operation.get("argv") != command.argv
            or operation.get("working_directory") != str(command.cwd)):
        raise ValueError("retained command does not match its V11 invocation")
    if "--json" in command.argv:
        return verified_cli_output(operation, cli_stdout_limit(label))
    return None


def candidate_dependency_evidence_passes(cases, commands, run_root) -> bool:
    try:
        if not isinstance(cases, list) or [case.get("fault") for case in cases] != list(CANDIDATE_FAULTS):
            return False
        for case in cases:
            if case.get("status") != "passed" or not candidate_failure_case_passed(case):
                return False
            fault = case["fault"]
            cli_label, canonical_label = f"candidate-{fault}-cli", f"candidate-{fault}-canonical"
            cli = replay_cli_command(case["cli_operation"], cli_label, commands[cli_label], run_root)
            canonical = replay_cli_command(
                case["canonical_operation"], canonical_label, commands[canonical_label], run_root)
            if cli != case["cli"] or not isinstance(canonical.get("records"), list) or not canonical["records"]:
                return False
        return True
    except (AttributeError, KeyError, TypeError, ValueError, OSError, RecursionError):
        return False


def required_cli_processes_succeeded(repository: dict[str, Any], run_root: Path) -> bool:
    project_id = repository.get("project_id")
    if not isinstance(project_id, str) or not project_id:
        return False
    commands = required_cli_commands(repository["class"], run_root, project_id)
    try:
        outputs = {}
        for step_name, fields in REQUIRED_CLI_EVIDENCE.items():
            evidence = repository["steps"][step_name].get("evidence", {})
            for field, label in fields.items():
                operation, command = evidence.get(field), commands[label]
                outputs[label] = replay_cli_command(operation, label, command, run_root)
        for label, (step, field) in ANALYSIS_RESULTS.items():
            output = outputs[label]
            if (analysis_response_error(output) is not None
                    or output["state"] not in {"succeeded", "partial"}
                    or Path(output["stored_at"]) != run_root / "work" / repository["class"]
                        / "runtime" / "derived" / "analysis" / project_id / f'{output["analysis_snapshot"]}.json'
                    or output != repository["steps"][step]["evidence"].get(field)):
                return False
        if parser_degradation_status(outputs["parser-degradation"]) != "passed":
            return False
        candidate_evidence = repository["steps"]["candidate_boundary"]["evidence"]
        if not candidate_dependency_evidence_passes(
                candidate_evidence.get("dependency_failure_qualification"), commands, run_root):
            return False
        observed_project, error = project_binding(outputs["project-init"], commands["project-init"].cwd)
        if error is not None or observed_project != project_id:
            return False
        portable = repository["steps"]["portable_clone"]["evidence"]
        rebound = outputs["clone-bind"]
        clone = run_root / "work" / repository["class"] / "clone"
        return (portable.get("binding_error") is None
                and portable_binding_error(rebound, project_id, clone) is None
                and rebound == portable.get("binding"))
    except (AttributeError, KeyError, TypeError, ValueError, OSError, RecursionError):
        return False


def v11_readiness(
    repositories: list[dict[str, Any]], assessment: dict[str, Any], performance: dict[str, Any] | None,
    run_root: Path | None, expected_model: str | None,
) -> bool:
    if run_root is None or not isinstance(expected_model, str) or not expected_model.strip():
        return False
    run_root = run_root.resolve()
    return bool(
        len(repositories) == 3
        and [repository.get("class") for repository in repositories]
        == ["volicord", "small-python", "polyglot-medium"]
        and all(set(repository.get("steps", {})) == set(
            result_contract.required_steps_for_target(repository["class"]))
                and all(value.get("status") == "passed" for value in repository["steps"].values())
                and required_cli_processes_succeeded(repository, run_root)
                and mcp_connection_passed(repository, run_root, expected_model) for repository in repositories)
        and gate_evidence.no_active_revisit_triggers(assessment)
        and performance_module.accepted(performance)
    )


def validate_qualification(qualification: Any, candidate_head: str, final_artifact: str) -> bool:
    if qualification is None:
        return False
    if not isinstance(qualification, dict) or qualification.get("final_artifact") != final_artifact:
        raise AssertionError("V11 qualification does not identify the recorded Final artifact")
    view = gate_evidence.v11_qualification_view(qualification, candidate_head, final_artifact)
    errors = gate_evidence.v11_qualification_errors(
        view, candidate_head, qualification.get("gate_invocation"), qualification.get("final_sha256"))
    if errors:
        raise AssertionError("; ".join(errors))
    return view["status"] == "passed"


def validate_result(result: dict[str, Any], *, run_root: Path | None = None,
                    expected_model: str | None = None) -> None:
    workload_ready = validate_workload(result, run_root, expected_model)
    qualified = validate_qualification(result.get("qualification"), result.get("validated_production_head"),
                                        result.get("final_gate_artifact"))
    expected_ready = workload_ready and qualified
    if (result.get("phase_8_ready") is not expected_ready
        or result.get("status") != ("passed" if expected_ready else "failed")):
        raise AssertionError("V11 aggregate verdict disagrees with required leaf evidence")


def validate_workload(result: dict[str, Any], run_root: Path | None, expected_model: str | None) -> bool:
    if (result.get("schema_version") != result_contract.SCHEMA_VERSION
        or result.get("technical_contract") != result_contract.TECHNICAL_CONTRACT
        or result.get("workload_identity") != result_contract.WORKLOAD_IDENTITY
        or result.get("required_by_target") != result_contract.required_counts()
        or result.get("validation_id") != "V11"):
        raise AssertionError("result must use the maintained V11 schema")
    if not re.fullmatch(r"[0-9a-f]{40}", str(result.get("validated_production_head"))):
        raise AssertionError("V11 result has invalid exact candidate identity")
    repositories = result.get("repositories")
    if not isinstance(repositories, list) or len(repositories) != 3:
        raise AssertionError("V11 result must contain three repositories")
    if [repository.get("class") for repository in repositories] != [
        "volicord", "small-python", "polyglot-medium"
    ]:
        raise AssertionError("V11 result has the wrong repository target contract")
    statuses: list[str] = []
    for repository in repositories:
        steps = repository.get("steps")
        if not isinstance(steps, dict) or set(steps) != set(
            result_contract.required_steps_for_target(repository["class"])
        ):
            raise AssertionError(f"incomplete V11 steps for {repository.get('class')}")
        for value in steps.values():
            if (not isinstance(value, dict) or not isinstance(value.get("evidence"), dict)
                    or value.get("status") not in ALLOWED_STATUS):
                raise AssertionError("invalid per-step status or evidence")
            statuses.append(value["status"])
        project_id = repository.get("project_id")
        if project_id is not None and (not isinstance(project_id, str) or not project_id):
            raise AssertionError("invalid V11 target Project identity")
        connection = steps["codex_mcp_connection"]["evidence"]
        if "authenticated" in connection:
            authenticated = connection["authenticated"]
            if not isinstance(authenticated, dict) or authenticated.get("status") not in ALLOWED_STATUS:
                raise AssertionError("invalid V11 authenticated probe status")
    volicord = repositories[0]
    lifecycle = volicord["steps"]["multi_work_continuity"]
    if lifecycle["status"] == "passed":
        proof = lifecycle.get("evidence", {}).get("proof")
        errors = result_contract.lifecycle_errors(proof)
        if errors:
            raise AssertionError(f"V11 lifecycle proof is inconsistent: {errors}")
        if proof["project_id"] != volicord.get("project_id"):
            raise AssertionError("V11 lifecycle proof Project differs from target")
        raw = volicord.get("multi_work_rehearsal")
        if isinstance(raw, dict):
            checks = result_contract.verify_rehearsal(
                raw, volicord["steps"]["restart_recall"].get("evidence", {}).get("expected_state", {}),
                raw.get("portable_status"))
            if (not all(checks.values()) or lifecycle["evidence"].get("checks") != checks
                    or result_contract.make_lifecycle_proof(
                        raw, volicord["steps"]["restart_recall"]["evidence"]) != proof):
                raise AssertionError("V11 lifecycle proof disagrees with raw public-operation evidence")
    elif lifecycle.get("evidence", {}).get("proof") is not None:
        raise AssertionError("non-passing V11 lifecycle contains a passing proof")
    expected_counts = {status: statuses.count(status) for status in sorted(ALLOWED_STATUS)}
    if (result.get("counts") != expected_counts
        or any(type(value) is not int for value in result.get("counts", {}).values())):
        raise AssertionError("V11 result status counts do not match repository steps")
    assessment = result.get("decision_revisit_trigger_assessment")
    if assessment == OFFICIAL_REVISIT_ASSESSMENT:
        if not gate_evidence.revisit_assessment_complete(result):
            raise AssertionError("official V11 revisit evidence is not grounded in its Decision source")
    elif not gate_evidence.failed_revisit_assessment_valid(result):
        raise AssertionError("unassessable V11 revisit evidence must preserve an unknown trigger state")
    performance = result.get("performance")
    if performance is not None:
        qualified = performance_module.qualify(performance.get("observed", {}), performance_module.maintained_limits())
        if qualified != performance:
            raise AssertionError("V11 performance evidence is inconsistent")
    return v11_readiness(repositories, result, performance, run_root, expected_model)


def make_v11_result(
    *,
    validated_production_head: str,
    final_gate_artifact: str,
    duration_ms: float,
    repositories: list[dict[str, Any]],
    revisit_assessment: dict[str, Any],
    performance: dict[str, Any] | None = None,
    qualification: dict[str, Any] | None = None,
    observe_publication: Callable[[], dict[str, Any]] | None = None,
    run_root: Path | None = None,
    expected_model: str | None = None,
) -> dict[str, Any]:
    statuses = [
        value["status"]
        for repository in repositories
        for value in repository.get("steps", {}).values()
    ]
    result = {
        "schema_version": result_contract.SCHEMA_VERSION,
        "technical_contract": result_contract.TECHNICAL_CONTRACT,
        "workload_identity": result_contract.WORKLOAD_IDENTITY,
        "required_by_target": result_contract.required_counts(),
        "validation_id": "V11",
        "validated_production_head": validated_production_head,
        "final_gate_artifact": final_gate_artifact,
        "duration_ms": duration_ms,
        "repositories": repositories,
        "counts": {status: statuses.count(status) for status in sorted(ALLOWED_STATUS)},
        **revisit_assessment,
    }
    if performance is not None:
        result["performance"] = performance
    workload_ready = validate_workload(result, run_root, expected_model)
    if observe_publication is not None:
        # Observe after all workload evidence and recorded probe streams have been checked.
        assert qualification is not None
        qualification = {**qualification, "publication": observe_publication()}
        qualification["status"] = ("passed" if all(qualification[boundary]["status"] == "passed"
            for boundary in gate_evidence.V11_QUALIFICATION_BOUNDARIES) else "failed")
    if qualification is not None:
        result["qualification"] = qualification
    qualified = validate_qualification(qualification, validated_production_head, final_gate_artifact)
    result["phase_8_ready"] = workload_ready and qualified
    result["status"] = "passed" if result["phase_8_ready"] else "failed"
    return result
