#!/usr/bin/env python3
"""Run the clean Linux/Codex portion of the maintained V08 journey."""

from __future__ import annotations

import atexit
from copy import deepcopy
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import stat
import subprocess
import sys
import tempfile
import time
import tomllib
from typing import Any


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "validation/shared"))
from session_start_assertions import checked_session_start

_frames_spec = importlib.util.spec_from_file_location("validation_mcp_frames", ROOT / "validation/shared/mcp_frames.py")
assert _frames_spec is not None and _frames_spec.loader is not None
mcp_frames = importlib.util.module_from_spec(_frames_spec)
_frames_spec.loader.exec_module(mcp_frames)
MCP_RESPONSE_TIMEOUT = 60.0

INSTALLER = ROOT / "install.sh"
EXPECTED_TOOLS = [
    "project_resolve",
    "project_initialize",
    "project_health",
    "recall",
    "repository_understanding",
    "repository_analyze",
    "work_source",
    "work_explanation",
    "decision_explanation",
    "explanation_read",
    "engineering_choice_discovery",
    "materiality_review",
    "learning_deliberation",
    "inquiry_frontier",
    "decision_record",
    "context_record",
    "checkpoint_record",
    "canonical_inspect",
    "canonical_mutate",
    "candidate_inspect",
    "question_candidate",
    "candidate_manage",
    "candidate_collection",
    "privacy_status",
    "expiry_cleanup",
    "semantic_annotation_delete",
    "background_semantic_operation",
    "document_preview",
    "guarded_interaction",
]
ENGINEERING_EFFECT_CATEGORIES = (
    "public_api_shape_or_semantics",
    "compatibility",
    "failure_or_error_semantics",
    "persistence_or_lifetime",
    "privacy_or_disclosure",
    "security",
    "user_visible_behavior_or_default",
    "performance_or_resource_behavior",
    "concurrency_or_operability",
    "maintenance_or_support",
    "implementation_internal",
)


def outside_interactions(choices, source_ids):
    """Isolated qualification choices do not alter these interactions."""
    return [{"axis": axis, "outcomes": [{
        "outcome_id": "fixture-" + axis,
        "scenario": "The bounded fixture leaves existing " + axis + " behavior unchanged",
        "credible_outcomes": [{"result_id": "unchanged", "description": "Existing interaction result is preserved"}],
        "affected_choice_ids": [], "source_basis": [source_ids],
        "conclusion": {"result_id": "unchanged", "state": "no_independent_fork", "basis": "outside_affected_scope",
            "rationale": "The maintained fixture Source limits this isolated authority test; these interaction results are unchanged"},
    }]} for axis in ("reference_basis", "composition_and_precedence", "multi_item_effects", "failure_and_recovery", "temporal_and_lifetime")]


def material_boundary_review(
    choices: list[dict[str, Any]], source_id: str
) -> list[dict[str, Any]]:
    reviews = []
    for category in ENGINEERING_EFFECT_CATEGORIES:
        choice_ids = [
            choice["choice_id"]
            for choice in choices
            if category in choice["effect_categories"]
        ]
        reviews.append({
            "effect_category": category,
            "reviewed_outcomes": [f"Fixture observable behavior within {category}"],
            "conclusion": (
                {"state": "represented_by_choices", "choice_ids": choice_ids}
                if choice_ids
                else {
                    "state": "no_independent_fork",
                    "basis": "outside_affected_scope",
                    "rationale": f"The installed-path source exposes no independent {category} fork.",
                }
            ),
            "source_ids": [source_id],
        })
    return reviews


def require(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def require_codex_stdio_registration(
    configuration: dict[str, Any],
    *,
    command: Path,
    arguments: list[str],
    environment: dict[str, str],
    context: str,
) -> None:
    require(configuration.get("name") == "volicord", f"{context} server name mismatch")
    expected_transport = {
        "type": "stdio",
        "command": str(command),
        "args": arguments,
        "env": environment,
        "env_vars": [],
        "cwd": None,
    }
    require(
        configuration.get("transport") == expected_transport,
        f"{context} transport mismatch: {configuration.get('transport')!r}",
    )


def run(
    arguments: list[str], env: dict[str, str], *, expected: int = 0
) -> subprocess.CompletedProcess[str]:
    print(f"$ {shlex.join(arguments)}", flush=True)
    result = subprocess.run(
        arguments,
        cwd=ROOT,
        env=env,
        check=False,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    if result.stdout:
        print(result.stdout, end="", file=sys.stdout)
    if result.stderr:
        print(result.stderr, end="", file=sys.stderr)
    if result.returncode != expected:
        raise RuntimeError(
            f"expected exit {expected}, got {result.returncode}: {shlex.join(arguments)}"
        )
    return result


def rpc(
    process: subprocess.Popen[str], request_id: int, method: str, params: dict[str, Any]
) -> dict[str, Any]:
    require(process.stdin is not None and process.stdout is not None, "MCP pipes unavailable")
    message = {"jsonrpc": "2.0", "id": request_id, "method": method, "params": params}
    os.set_blocking(process.stdin.fileno(), False)
    os.set_blocking(process.stdout.fileno(), False)
    buffer = getattr(process, "_volicord_rpc_buffer", None)
    if buffer is None:
        buffer = process._volicord_rpc_buffer = bytearray()
    deadline = time.monotonic() + MCP_RESPONSE_TIMEOUT
    line = mcp_frames.exchange(process.stdin, process.stdout, message, deadline, buffer)
    return mcp_frames.successful_response(line, request_id, deadline)


def tool(
    process: subprocess.Popen[str], request_id: int, name: str, arguments: dict[str, Any]
) -> dict[str, Any]:
    response = rpc(
        process,
        request_id,
        "tools/call",
        {"name": name, "arguments": arguments},
    )
    result = response["result"]
    require(result["isError"] is False, f"{name} failed: {result}")
    return result["structuredContent"]


def tool_result(
    process: subprocess.Popen[str], request_id: int, name: str, arguments: dict[str, Any]
) -> dict[str, Any]:
    return rpc(
        process,
        request_id,
        "tools/call",
        {"name": name, "arguments": arguments},
    )["result"]


def schema_variants(schema: dict[str, Any]) -> list[dict[str, Any]]:
    variants = schema.get("oneOf")
    return variants if isinstance(variants, list) else [schema]


def assert_concrete_schema_node(
    name: str, schema: dict[str, Any], *, description_required: bool = True
) -> None:
    if description_required:
        require(isinstance(schema.get("description"), str), f"{name} is undescribed")
    variants = schema.get("oneOf")
    if isinstance(variants, list):
        require(bool(variants), f"{name} advertises no usable variants")
        for index, variant in enumerate(variants):
            require(isinstance(variant, dict), f"{name}.oneOf[{index}] is not concrete")
            assert_concrete_schema_node(
                f"{name}.oneOf[{index}]", variant, description_required=False
            )
        return
    kind = schema.get("type")
    require(
        kind in {"string", "integer", "boolean", "array", "object", "null"},
        f"{name} uses an unsupported client-visible type",
    )
    if kind == "array":
        items = schema.get("items")
        require(isinstance(items, dict), f"{name} has no item schema")
        assert_concrete_schema_node(f"{name}[]", items, description_required=False)
    elif kind == "object":
        require(schema.get("additionalProperties") is False, f"{name} permits undocumented properties")
        properties = schema.get("properties")
        required = schema.get("required")
        require(isinstance(properties, dict) and properties, f"{name} has no properties")
        require(isinstance(required, list), f"{name} has no required-field declaration")
        require(set(required) <= set(properties), f"{name} requires an undocumented property")
        for field, child in properties.items():
            require(isinstance(child, dict), f"{name}.{field} schema is not concrete")
            assert_concrete_schema_node(f"{name}.{field}", child)


def assert_concrete_schema(name: str, schema: dict[str, Any]) -> None:
    variants = schema_variants(schema)
    require(bool(variants), f"{name} advertises no usable input shape")
    for variant in variants:
        require(variant.get("type") == "object", f"{name} input is not an object")
        require(
            variant.get("additionalProperties") is False,
            f"{name} input permits undocumented properties",
        )
        properties = variant.get("properties")
        required = variant.get("required")
        require(isinstance(properties, dict) and properties, f"{name} has no properties")
        require(isinstance(required, list), f"{name} has no required-field declaration")
        require(set(required) <= set(properties), f"{name} requires an undocumented property")
        for field, child in properties.items():
            require(isinstance(child, dict), f"{name}.{field} schema is not concrete")
            assert_concrete_schema_node(f"{name}.{field}", child)


def schema_error(schema: dict[str, Any], value: Any, path: str = "arguments") -> str | None:
    variants = schema.get("oneOf")
    if isinstance(variants, list):
        matches = [variant for variant in variants if schema_error(variant, value, path) is None]
        return None if len(matches) == 1 else f"{path} must match exactly one shape"
    kind = schema.get("type")
    if kind == "null":
        return None if value is None else f"{path} must be null"
    if kind == "object":
        if not isinstance(value, dict):
            return f"{path} must be an object"
        properties = schema.get("properties", {})
        if schema.get("additionalProperties") is False:
            unknown = next((field for field in value if field not in properties), None)
            if unknown is not None:
                return f"{path}.{unknown} is not allowed"
        for field in schema.get("required", []):
            if field not in value:
                return f"{path}.{field} is required"
        for field, child in value.items():
            if field in properties:
                error = schema_error(properties[field], child, f"{path}.{field}")
                if error:
                    return error
        return None
    if kind == "string":
        if not isinstance(value, str):
            return f"{path} must be a string"
        if len(value) < schema.get("minLength", 0):
            return f"{path} is too short"
        if len(value) > schema.get("maxLength", len(value)):
            return f"{path} is too long"
        if "enum" in schema and value not in schema["enum"]:
            return f"{path} is not an allowed value"
        if "pattern" in schema and re.fullmatch(schema["pattern"], value) is None:
            return f"{path} does not match its pattern"
        return None
    if kind == "boolean":
        if not isinstance(value, bool):
            return f"{path} must be a boolean"
        if "enum" in schema and value not in schema["enum"]:
            return f"{path} is not an allowed boolean"
        return None
    if kind == "integer":
        if not isinstance(value, int) or isinstance(value, bool):
            return f"{path} must be an integer"
        if value < schema.get("minimum", value):
            return f"{path} is too small"
        return None
    if kind == "array":
        if not isinstance(value, list):
            return f"{path} must be an array"
        for index, item in enumerate(value):
            error = schema_error(schema["items"], item, f"{path}[{index}]")
            if error:
                return error
        return None
    return f"{path} uses an unsupported schema"


def value_from_schema(schema: dict[str, Any], context: dict[str, Any]) -> Any:
    variants = schema.get("oneOf")
    if isinstance(variants, list) and variants:
        return value_from_schema(variants[0], context)
    kind = schema.get("type")
    description = str(schema.get("description", "")).lower()
    if kind == "null":
        return None
    if kind == "string":
        if "enum" in schema:
            return schema["enum"][0]
        pattern = schema.get("pattern")
        if pattern == "^[0-9a-fA-F]{32}$":
            if "guarded confirmation" in description:
                return context["confirmation_request_id"]
            if "goal context" in description:
                return context["goal_context_id"]
            return context["project_id"]
        if pattern == "^[0-9a-fA-F]{64}$":
            return context["baseline_analysis_snapshot_id"]
        if pattern == "^sha256:[0-9a-f]{64}$":
            return context["effect_fingerprint"]
        if "user turn" in description:
            return "Explicit V08 schema-driven user turn"
        if "goal" in description:
            return "Validate discoverable MCP contracts"
        if "next meaningful step" in description:
            return "Continue Phase 7 validation"
        minimum = int(schema.get("minLength", 1))
        return "schema-client".ljust(minimum, "x")
    if kind == "boolean":
        return schema.get("enum", [False])[0]
    if kind == "integer":
        if "request revision" in description:
            return context["request_revision"]
        return int(schema.get("minimum", 0))
    if kind == "array":
        return []
    if kind == "object":
        return {
            field: value_from_schema(schema["properties"][field], context)
            for field in schema.get("required", [])
        }
    raise AssertionError(f"cannot interpret advertised schema: {schema}")


def arguments_from_schema(
    schema: dict[str, Any], context: dict[str, Any], *, fullest: bool = False
) -> dict[str, Any]:
    variants = schema_variants(schema)
    variant = max(variants, key=lambda value: len(value.get("required", []))) if fullest else variants[0]
    value = value_from_schema(variant, context)
    require(isinstance(value, dict), "advertised tool input did not produce an object")
    require(schema_error(schema, value) is None, f"schema-generated arguments are invalid: {value}")
    return value


HOST_PROCESSES = {}


def cleanup_hosts():
    for process, stderr in HOST_PROCESSES.items():
        if process.poll() is None:
            if process.stdin is not None and not process.stdin.closed:
                process.stdin.close()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait(timeout=5)
        stderr.close()


atexit.register(cleanup_hosts)


def start_host(binary: Path, env: dict[str, str]) -> subprocess.Popen[str]:
    stderr = tempfile.TemporaryFile()
    try:
        process = subprocess.Popen(
            [str(binary)],
            cwd=ROOT,
            env=env,
            text=True,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=stderr,
        )
    except BaseException:
        stderr.close()
        raise
    HOST_PROCESSES[process] = stderr
    return process


def stop_host(process: subprocess.Popen[str]) -> None:
    require(process.stdin is not None, "MCP stdin unavailable")
    process.stdin.close()
    return_code = process.wait(timeout=10)
    with HOST_PROCESSES.pop(process) as stderr_file:
        maximum = 64 * 1024
        size = stderr_file.seek(0, os.SEEK_END)
        omitted = max(0, size - maximum)
        stderr_file.seek(omitted)
        stderr = stderr_file.read(maximum).decode(errors="replace")
        if omitted:
            stderr = f"[{omitted} earlier stderr bytes omitted]\n{stderr}"
    require(return_code == 0, f"MCP host did not clean up at EOF: {return_code}: {stderr}")
    require(process.poll() == 0, "MCP host remains live after EOF")


def initialize_host(process: subprocess.Popen[str], request_id: int) -> list[dict[str, Any]]:
    initialized = rpc(
        process,
        request_id,
        "initialize",
        {"protocolVersion": "2025-06-18", "capabilities": {}},
    )
    require(initialized["result"]["serverInfo"]["name"] == "volicord", "wrong MCP server")
    catalog = rpc(process, request_id + 1, "tools/list", {})["result"]["tools"]
    names = [entry["name"] for entry in catalog]
    require(names == EXPECTED_TOOLS, f"high-level MCP catalog differs from the expected order: {names}")
    instructions = initialized["result"].get("instructions", "")
    require(
        "Project work starts with project_resolve" in instructions,
        "Project resolution bootstrap missing",
    )
    require(
        "workflow.required_next_action" in instructions
        and "never bypass a blocker" in instructions,
        "tool-driven workflow boundary missing",
    )
    for concise_safety_boundary in (
        "explicit current-host responses",
        "separate authorization",
        "observed outcomes",
    ):
        require(
            concise_safety_boundary in instructions,
            f"concise safety boundary missing: {concise_safety_boundary}",
        )
    for choreography in (
        "submit a Question Candidate",
        "attach source-grounded repository research",
        "mark it ready",
        "explicitly promote it",
        "read the resulting inquiry frontier",
    ):
        require(
            choreography not in instructions,
            f"server instructions duplicate tool choreography: {choreography}",
        )
    descriptions = {entry["name"]: entry.get("description", "") for entry in catalog}
    annotations = {entry["name"]: entry.get("annotations", {}) for entry in catalog}
    for rule in (
        "first complete the bounded scratch experiment actually supporting the conclusion",
        "Ad-hoc diagnostics may precede that terminal experiment",
        "only read-only inspection/reporting that does not supersede or obscure its execution basis",
        "If later substantive executable diagnostics occur, establish a later bounded exploratory execution with observed numeric completion",
        "do not reuse an earlier superseded experiment",
        "Truthfully record no repository changed paths",
        "include the terminal bounded experiment in verification facts",
        "actual numeric exit/termination from the same execution",
        "Never claim success from prose or output alone",
        "preserve failed or indeterminate experiments as such",
        "never promote arbitrary successful commands to repository validation or use exploration to certify repository mutations",
        "Do not run meaningless extra repository validation merely to create a Checkpoint",
    ):
        require(rule in descriptions["checkpoint_record"], f"installed exploratory guidance missing: {rule}")
    require(
        "typed pre-work Materiality Review" in descriptions["materiality_review"]
        and "changelog/release-note" in descriptions["materiality_review"]
        and "revise Materiality first" in descriptions["materiality_review"],
        "materiality_review no longer exposes the owned authority boundary",
    )
    require(
        "discovery, not authority or a user Decision" in descriptions["engineering_choice_discovery"]
        and "never creates or resolves a canonical Decision" in descriptions["learning_deliberation"],
        "choice and learning tools no longer preserve their authority boundaries",
    )
    require(
        "attach source-grounded repository research" in descriptions["question_candidate"]
        and "mark sufficient research ready" in descriptions["question_candidate"]
        and "explicitly promote a reviewed ready Candidate" in descriptions["question_candidate"],
        "question_candidate no longer exposes Question Candidate lifecycle guidance",
    )
    require(
        annotations["question_candidate"].get("readOnlyHint") is False
        and annotations["question_candidate"].get("destructiveHint") is False
        and annotations["candidate_manage"].get("destructiveHint") is True,
        "Question Candidate creation and destructive Candidate management must keep separate annotations",
    )
    require(
        "presentation_receipt_id" in descriptions["inquiry_frontier"]
        and "exact revision" in descriptions["inquiry_frontier"],
        "inquiry_frontier no longer owns Question presentation guidance",
    )
    require(
        "explicit current-host user response" in descriptions["decision_record"]
        and "current Question revision" in descriptions["decision_record"],
        "decision_record no longer owns response linkage guidance",
    )
    return catalog


def exercise_discovered_tool_contracts(
    process: subprocess.Popen[str], catalog: list[dict[str, Any]], project_id: str,
    guarded: dict[str, Any], goal_context_id: str, baseline_analysis_snapshot_id: str
) -> dict[str, Any]:
    context = {
        "project_id": project_id,
        "confirmation_request_id": guarded["confirmation_request_identity"],
        "request_revision": guarded["request_revision"],
        "effect_fingerprint": guarded["effect_fingerprint"],
        "goal_context_id": goal_context_id,
        "baseline_analysis_snapshot_id": baseline_analysis_snapshot_id,
    }
    by_name = {entry["name"]: entry for entry in catalog}
    request_id = 100
    for name, entry in by_name.items():
        schema = entry.get("inputSchema")
        require(isinstance(schema, dict), f"{name} has no advertised inputSchema")
        assert_concrete_schema(name, schema)

        unknown = {"unexpected_v08_field": True}
        require(schema_error(schema, unknown) is not None, f"{name} locally accepted an unknown field")
        rejected = tool_result(process, request_id, name, unknown)
        request_id += 1
        require(rejected["isError"] is True, f"{name} server accepted an unknown field")
        require(
            f"invalid {name} arguments" in rejected["structuredContent"]["error"],
            f"{name} unknown-field failure bypassed advertised validation",
        )

        variant = max(schema_variants(schema), key=lambda value: len(value.get("required", [])))
        required = variant.get("required", [])
        if required:
            complete = value_from_schema(variant, context)
            missing = dict(complete)
            missing.pop(required[-1])
            require(schema_error(schema, missing) is not None, f"{name} locally accepted a missing field")
            rejected = tool_result(process, request_id, name, missing)
            request_id += 1
            require(rejected["isError"] is True, f"{name} server accepted a missing field")
            require(
                f"invalid {name} arguments" in rejected["structuredContent"]["error"],
                f"{name} missing-field failure bypassed advertised validation",
            )

    recall_args = arguments_from_schema(by_name["recall"]["inputSchema"], context)
    recall = tool(process, request_id, "recall", recall_args)
    request_id += 1
    require(recall["project_id"] == project_id and recall["read_only"] is True, "schema-built Recall failed")

    checkpoint_args = {"verification_basis": {"state": "ordinary_change"},
        "project_id": project_id,
        "goal_context_id": goal_context_id,
        "baseline_analysis_snapshot_id": baseline_analysis_snapshot_id,
        "kind": "pause",
        "work_state": "paused",
        "applied_decision_ids": [],
        "verification": [{"state": "not_run"}],
        "next_step": "Continue the schema-driven integration journey",
    }
    require(
        schema_error(by_name["checkpoint_record"]["inputSchema"], checkpoint_args) is None,
        "grounded schema-built Checkpoint arguments are invalid",
    )
    checkpoint = tool(process, request_id, "checkpoint_record", checkpoint_args)
    request_id += 1
    require(checkpoint.get("checkpoint_id"), "schema-built Checkpoint failed")

    guarded_args = arguments_from_schema(
        by_name["guarded_interaction"]["inputSchema"], context, fullest=True
    )
    guarded_result = tool(process, request_id, "guarded_interaction", guarded_args)
    require(
        guarded_result["confirmation_request_id"] == context["confirmation_request_id"]
        and guarded_result["request_revision"] == context["request_revision"],
        "schema-built Guarded response lost exact identity or revision",
    )
    return {
        "advertised_tools": len(catalog),
        "schema_invalid_calls": request_id - 100,
        "schema_built_calls": ["recall", "checkpoint_record", "guarded_interaction"],
    }


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def portable_tables(path: Path) -> tuple[dict[str, list[dict[str, Any]]], dict[str, str]]:
    envelope = json.loads(path.read_text(encoding="utf-8"))
    payload = envelope["payload"]
    tables: dict[str, list[dict[str, Any]]] = {}
    for table in payload["tables"]:
        columns = table["columns"]
        rows = []
        for encoded_row in table["rows"]:
            decoded = []
            for value in encoded_row:
                decoded.append(None if value["type"] == "null" else value["value"])
            rows.append(dict(zip(columns, decoded, strict=True)))
        tables[table["name"]] = rows
    return tables, payload["lineage"]


def export_canonical(cli: Path, env: dict[str, str], repository: Path, path: Path) -> None:
    run([str(cli), "--repository", str(repository), "context", "export", "--output", str(path)], env)


def assert_canonical_continuity(before: Path | dict[str, Any], after: Path) -> None:
    # Compare the complete typed product representation, including format, Project,
    # every table/revision/relation/Source and lineage; omit no canonical fields.
    require(
        (json.loads(before.read_text()) if isinstance(before, Path) else before)
        == json.loads(after.read_text()),
        "reinstall changed logical canonical context",
    )


def repository_files(repository: Path) -> dict[str, str]:
    return {
        path.relative_to(repository).as_posix(): sha256(path)
        for path in repository.rglob("*")
        if path.is_file() and ".git" not in path.relative_to(repository).parts
    }


def resume_evidence(full: dict[str, Any]) -> dict[str, Any]:
    """Project the complete Work facts into the public Resume Brief profile."""
    evidence = {key: deepcopy(full[key]) for key in ("result_observed_at", "source_status")}
    for key in ("goal", "result", "next_step"):
        value = full[key]
        evidence[key] = None if value is None else {
            field: deepcopy(content) for field, content in value.items()
            if field not in {"display_english", "display_korean"}
        }
    for key, field in (("latest_state", "work_state"), ("verification", "verification"),
                       ("review", "user_review"), ("acceptance", "user_acceptance")):
        value = full[key]
        if value is None:
            evidence[key] = None
            continue
        observation = {name: deepcopy(value[name]) for name in (
            "checkpoint_id", "checkpoint_revision", "observed_at_unix_micros",
            "later_changed_checkpoint_ids")}
        observation["detail_inspection"] = {**value["detail_inspection"], "field": field, "offset": 0}
        observation[field] = deepcopy(value[field])
        if field == "work_state":
            observation["work_source_basis"] = deepcopy(value["work_source_basis"])
        elif field == "verification":
            observation[field] = [
                {"state": fact["state"], "source_id": fact["source_id"], "verification_index": index,
                 "outcome_recorded": fact["outcome"] is not None,
                 "scoped_run_recorded": fact["scoped_run"] is not None}
                for index, fact in enumerate(value[field])
            ]
        evidence[key] = observation
    # Resume requests the no-code projection.
    evidence.update(analysis_snapshot_ids=[], repository_snapshot_ids=[], code_availability="unknown")
    return evidence


def assert_reinstall_recall(
    before: dict[str, Any], after: dict[str, Any],
    files_before: dict[str, str], files_after: dict[str, str],
    work_before: dict[str, Any], work_after: dict[str, Any],
) -> None:
    removed = {".codex/config.toml", ".codex/volicord-integration.json"}
    require(removed <= files_before.keys(), "baseline lacks owned integration files")
    require(
        files_after == {key: value for key, value in files_before.items() if key not in removed},
        "reinstall repository delta is not exactly owned integration removal",
    )
    require(len(before["snapshots"]) == len(after["snapshots"]) == 1, "reinstall lost analysis")
    prior = before["snapshots"][0]
    observed = after["snapshots"][0]["freshness"]
    repository_snapshot = prior["repository_snapshot"]
    require(prior["freshness"] == {
        "state": "current", "repository_snapshot": repository_snapshot,
        "compared_repository_snapshot": None, "reason": None,
    }, "pre-disable analysis was not current")
    compared = observed["compared_repository_snapshot"]
    reason = "the repository has changed since this analysis; refresh analysis before using current code facts"
    require(
        isinstance(compared, str) and re.fullmatch(r"[0-9a-f]{64}", compared) is not None
        and compared != repository_snapshot,
        "stale analysis lacks a distinct current repository basis",
    )
    freshness = {
        "state": "stale", "repository_snapshot": repository_snapshot,
        "compared_repository_snapshot": compared, "reason": reason,
    }
    expected = deepcopy(before)
    # Complete CLI status owns the independent Work facts. Compare the bounded
    # Recall fields with the corresponding purpose-specific projection.
    require(work_before == work_after, "reinstall changed complete selected Work facts")
    for brief, work in [(before, work_before), (after, work_after)]:
        selected = brief["selected_work"]
        require(brief["reading_profile"] == selected["reading_profile"] == "resume"
                and selected["work_item_id"] == work["work_item_id"],
                "Recall read profile or canonical Work binding changed")
        assert_transport_view(selected["evidence"], resume_evidence(work["evidence"]))
    expected["selected_work"]["evidence"] = after["selected_work"]["evidence"]
    snapshot = expected["snapshots"][0]
    snapshot["freshness"] = freshness
    included_paths = {
        area["path"] for capability in snapshot["capabilities"]
        for area in capability["coverage"]["included"]
    }
    require(removed <= included_paths, "prior analysis did not cover removed integration files")
    for capability in snapshot["capabilities"]:
        require(capability["freshness"] == prior["freshness"], "baseline capability was not current")
        capability["freshness"] = freshness
        if capability["state"] == "available":
            capability["state"] = "stale"
            capability["reason"] = reason
            capability["coverage"]["stale"] = capability["coverage"]["included"]
    # Exact expected transition, not a field-name filter: unknown drift, including
    # arbitrary coverage/reason/next-step changes, fails this fixture.
    assert_transport_view(after, expected)


def assert_transport_view(view: Any, original: Any) -> None:
    """Verify a bounded read against an independently read complete CLI value."""
    if view == original:
        return
    if isinstance(view, dict) and isinstance(original, dict):
        visible = {k: v for k, v in view.items() if k != "transport_omission"}
        require(visible.keys() <= original.keys(), "transport invented a Work field")
        omitted = original.keys() - visible.keys()
        marker = view.get("transport_omission")
        if omitted:
            require(isinstance(marker, dict) and marker.get("reason") == "serialized_byte_budget",
                    "missing Work fields lack an explicit budget omission")
            require(set(marker) <= {"reason", "basis", "omitted_field_count", "exact_json_bytes"},
                    "unknown Work field omission")
            if "omitted_field_count" in marker:
                require(marker["omitted_field_count"] == len(omitted), "wrong omitted Work field count")
            else:
                exact = len(json.dumps(original, ensure_ascii=False, separators=(",", ":")).encode())
                require(marker.get("exact_json_bytes") == exact, "wrong omitted Work field bytes")
        else:
            require(marker is None, "spurious Work field omission")
        for key, value in visible.items():
            assert_transport_view(value, original[key])
        return
    if isinstance(view, list) and isinstance(original, list):
        visible = view
        if view and isinstance(view[-1], dict) and set(view[-1]) == {"transport_omission"}:
            marker = view[-1]["transport_omission"]
            visible = view[:-1]
            require(marker.get("reason") == "serialized_byte_budget"
                    and marker.get("omitted_count") == len(original) - len(visible)
                    and marker["omitted_count"] > 0, "wrong omitted Work suffix")
            require(set(marker) <= {"reason", "basis", "omitted_count", "first_omitted_identity"},
                    "unknown suffix omission metadata")
            first = original[len(visible)]
            identity = next((first[k] for k in ("identity", "candidate_id", "choice_id", "analysis_snapshot")
                             if isinstance(first, dict) and k in first), None)
            if len(json.dumps(identity, ensure_ascii=False, separators=(",", ":"))) > 128:
                identity = None
            require(marker.get("first_omitted_identity") == identity, "wrong omitted suffix identity")
        else:
            require(len(view) == len(original), "missing Work suffix lacks an explicit omission")
        for value, full in zip(visible, original):
            assert_transport_view(value, full)
        return
    require(False, "bounded Work value differs from complete CLI evidence")


def require_rejected(check, message: str) -> None:
    try:
        check()
    except AssertionError:
        return
    raise AssertionError(message)


def exercise_reinstall_negative_checks(
    cli: Path, env: dict[str, str], repository: Path, runtime: Path,
    temporary: Path, checkpoint_id: str, before: dict[str, Any], after: dict[str, Any],
    files_before: dict[str, str], files_after: dict[str, str],
    work_before: dict[str, Any], work_after: dict[str, Any],
) -> None:
    # Real supported canonical deletion in an isolated copy, while the latest
    # Checkpoint and Goal still make Recall usable. No direct SQLite mutation.
    copied_runtime = temporary / "negative-runtime"
    shutil.copytree(runtime, copied_runtime)
    copied_env = env | {"VOLICORD_RUNTIME_DIR": str(copied_runtime)}
    source = json.loads(run([
        str(cli), "--json", "--repository", str(repository), "advanced", "records", "source",
        "--host", "v08-fixture", "--session", "negative-deletion",
        "--text", "Forget the earlier fixture Checkpoint in this disposable copy",
    ], copied_env).stdout)
    negative_before = temporary / "negative-before.json"
    negative_after = temporary / "negative-after.json"
    export_canonical(cli, copied_env, repository, negative_before)
    # Forgetting sanitizes earlier exported files as well as the copied store.
    original_canonical = json.loads(negative_before.read_text())
    old_tables, _ = portable_tables(negative_before)
    run([
        str(cli), "--json", "--repository", str(repository), "advanced", "records", "forget",
        "checkpoint", checkpoint_id, "--source", source["identity"],
    ], copied_env)
    usable = json.loads(run([
        str(cli), "--json", "--repository", str(repository), "recall",
    ], copied_env).stdout)
    require(usable["goals"] == before["goals"] and usable["checkpoint"] == before["checkpoint"],
            "negative fixture lost usable Recall context")
    export_canonical(cli, copied_env, repository, negative_after)
    new_tables, _ = portable_tables(negative_after)
    require(any(row["record_id"] == checkpoint_id and row["record_kind"] == "checkpoint"
                for row in new_tables["tombstones"]) and new_tables != old_tables,
            "negative fixture did not forget a canonical Checkpoint")
    require_rejected(lambda: assert_canonical_continuity(original_canonical, negative_after),
                     "canonical deletion escaped reinstall validation")
    for field in ("next_step", "project_name"):
        changed = deepcopy(after)
        changed[field] = "unjustified freshness drift"
        require_rejected(lambda: assert_reinstall_recall(before, changed, files_before, files_after, work_before, work_after),
                         f"arbitrary Recall {field} drift escaped validation")
    changed = deepcopy(after)
    changed["snapshots"][0]["freshness"]["reason"] = "unrelated provider failure"
    require_rejected(lambda: assert_reinstall_recall(before, changed, files_before, files_after, work_before, work_after),
                     "arbitrary freshness reason escaped validation")
    changed = deepcopy(after)
    changed["snapshots"][0]["capabilities"][0]["coverage"]["covered_file_count"] += 1
    require_rejected(lambda: assert_reinstall_recall(before, changed, files_before, files_after, work_before, work_after),
                     "arbitrary coverage drift escaped validation")
    require_rejected(lambda: assert_reinstall_recall(before, after, files_before, files_before, work_before, work_after),
                     "stale Recall without integration removal escaped validation")
    changed = deepcopy(after)
    changed["selected_work"]["work_item_id"] = "00" * 16
    require_rejected(lambda: assert_reinstall_recall(before, changed, files_before, files_after, work_before, work_after),
                     "foreign Work identity escaped transport validation")
    changed = deepcopy(after)
    changed["selected_work"]["evidence"].pop("goal")
    require_rejected(lambda: assert_reinstall_recall(before, changed, files_before, files_after, work_before, work_after),
                     "silently omitted Resume Goal escaped validation")
    changed = deepcopy(after)
    changed["selected_work"]["evidence"]["review"]["detail_inspection"]["field"] = "verification"
    require_rejected(lambda: assert_reinstall_recall(before, changed, files_before, files_after, work_before, work_after),
                     "incorrect Resume review inspection route escaped validation")
    require_rejected(lambda: assert_transport_view({"text": "changed"}, {"text": "original"}),
                     "changed visible evidence escaped transport validation")
    require_rejected(lambda: assert_transport_view({}, {"text": "original"}),
                     "silent missing evidence escaped transport validation")
    require_rejected(lambda: assert_transport_view({"transport_omission": {
        "reason": "serialized_byte_budget", "omitted_field_count": 2}}, {"text": "original"}),
                     "wrong omitted field count escaped transport validation")
    require_rejected(lambda: assert_transport_view([{"transport_omission": {
        "reason": "serialized_byte_budget", "omitted_count": 2}}], ["original"]),
                     "wrong omitted suffix escaped transport validation")


def repository_sources(path: Path) -> list[dict[str, Any]]:
    tables, _ = portable_tables(path)
    return [row for row in tables["sources"] if row["source_kind"] == "repository_snapshot"]


def current_analysis_metadata(path: Path) -> dict[str, Any]:
    # Reuse the maintained current-only decoder; no historical analysis fallback.
    sys.path.insert(0, str(ROOT / "validation/end-to-end/multi-repository"))
    from analysis_metadata import read_metadata
    manifest = json.loads(path.read_text(encoding="utf-8"))
    require(manifest.get("storage_format") == "volicord.normalized_analysis.v2",
            "unsupported current Analysis storage")
    metadata = read_metadata(path, manifest["metadata_blob"])
    for key in ("format_kind", "format_version", "identity", "project", "generated_at_unix_micros"):
        require(metadata[key] == manifest[key], f"Analysis manifest/metadata {key} mismatch")
    return metadata


def analysis_lineage(
    path: Path,
    project_id: str,
    analysis_snapshot: str,
    bundle: Path,
) -> dict[str, str]:
    analysis = current_analysis_metadata(path)
    source = analysis["repository_source"]
    source_basis = source["basis"]
    require(analysis["identity"] == analysis_snapshot, "CLI and stored Analysis Snapshot disagree")
    require(source["project"] == project_id, "Analysis repository Source belongs to another Project")
    require(source_basis["kind"] == "snapshot", "Analysis repository Source lacks snapshot basis")
    rows = [row for row in repository_sources(bundle) if row["id"] == source["identity"]]
    require(len(rows) == 1, "Analysis repository Source is absent or ambiguous in canonical state")
    require(
        rows[0]["snapshot_basis"] == source_basis["value"],
        "Analysis repository Source basis disagrees with canonical provenance",
    )
    return {
        "analysis_snapshot": analysis["identity"],
        "repository_snapshot": analysis["repository_snapshot"],
        "repository_source": source["identity"],
        "source_basis": source_basis["value"],
    }


def assert_only_repository_observation_added(
    before: Path, after: Path, current_source: str
) -> None:
    before_tables, before_lineage = portable_tables(before)
    after_tables, after_lineage = portable_tables(after)
    require(before_tables.keys() == after_tables.keys(), "portable table set changed during analysis")
    for name in before_tables:
        if name != "sources":
            require(
                before_tables[name] == after_tables[name],
                f"analysis changed user-owned canonical table {name}",
            )
    before_sources = before_tables["sources"]
    after_sources = after_tables["sources"]
    require(
        all(row in after_sources for row in before_sources),
        "analysis rewrote or removed a historical canonical Source",
    )
    additions = [row for row in after_sources if row not in before_sources]
    require(len(additions) == 1, "analysis canonical delta was not one repository observation")
    require(
        additions[0]["id"] == current_source
        and additions[0]["source_kind"] == "repository_snapshot",
        "analysis canonical delta was not its current repository Source",
    )
    require(before_lineage != after_lineage, "portable lineage did not record canonical provenance change")


def record_settled_fixture_review(
    host: subprocess.Popen[str], request_id: int, project_id: str,
    discovery_id: str, choice: dict[str, Any], paths: list[str], contract: str,
) -> dict[str, Any]:
    accounts = []
    for index, alternative in enumerate(choice["alternatives"]):
        account = {
            "choice_id": choice["choice_id"], "alternative_id": alternative["alternative_id"],
            "status": "selected" if index == 0 else "eliminated_by_accepted_contract",
            "rationale": "The maintained fixture contract selects the deterministic first treatment.",
            "source_ids": choice["source_ids"],
        }
        if index:
            account["contract_reference"] = contract
        accounts.append(account)
    review = tool(host, request_id, "materiality_review", {
        "action": "record", "project_id": project_id,
        "engineering_choice_discovery_candidate_id": discovery_id,
        "rationale": "The maintained fixture settles its exact bounded treatment.",
        "behavioral_context_basis": {
            "context_item_ids": [],
            "completeness_rationale": "No non-Goal behavioral Context changes this deterministic fixture.",
        },
        "learning_participation": {"state": "inactive"},
        "judgments": [{
            "choice_id": choice["choice_id"], "disposition": "settled_authority",
            "basis_summary": contract,
            "authority_counterfactual": "The fixture contract selects this exact treatment independently of a broad Goal.",
            "materially_varying_outcomes": choice["technical_consequences"],
            "contains_user_owned_outcome": False, "user_owned_outcomes": [],
            "ownership_rationale": "This is deterministic fixture machinery within settled product behavior.",
            "bounded_implementation_discretion_rationale": "No user-owned product policy varies within this maintained fixture.",
            "discretion_counterfactuals": [{
                "choice_id": choice["choice_id"], "alternative_id": alternative,
                "externally_observable": False,
                "observation_rationale": "The fixture preserves caller behavior; the alternatives vary private organization only.",
                "source_id": choice["source_ids"][0],
                "source_supported_boundary": "The current fixture source fixes caller results and leaves internal record organization unconstrained.",
            } for alternative in [a["alternative_id"] for a in accounts]],
            "ownership_source_ids": choice["source_ids"],
            "alternative_accounting": accounts,
            "authority_source_evidence": [{
                "source_id": choice["source_ids"][0],
                "role": {"kind": "accepted_contract", "contract_reference": contract},
                "rationale": "The maintained fixture contract explicitly selects the first deterministic treatment.",
            }],
            "authority_coverage": choice["summary"],
            "unique_outcome_rationale": "The maintained test contract requires the first deterministic treatment.",
            "contract_basis": [contract],
            "learning_authority": {"state": "inactive"},
            "learning_value": {"state": "routine", "rationale": "The deterministic fixture introduces no meaningful learning fork."},
        }],
    })
    categories = ("implementation", "focused_tests", "public_or_internal_documentation", "changelog_or_release_notes", "schema_snapshot_or_generated_artifact", "other_repository_owned_artifact")
    return tool(host, request_id + 1000, "materiality_review", {
        "action": "inspect", "project_id": project_id,
        "review_candidate_id": review["review_candidate_id"], "paths": paths,
        "goal_context_id": review["goal_context_id"],
        "baseline_analysis_snapshot_id": review["baseline_analysis_snapshot_id"],
        "coupled_artifact_review": {
            "assessments": [{
                "category": category,
                "disposition": {"state": "included", "repository_paths": paths} if category == "focused_tests" else {"state": "no_coupled_artifact"},
                "basis_summary": "Inspection bounds this installed integration fixture to its test artifacts.",
            } for category in categories],
            "materiality_closure": {"state": "no_new_material_outcome", "commitments": [{"commitment_id": "private-fixture", "description": "Private fixture change preserves the entire current reviewed material outcome graph", "repository_paths": paths, "temporal_effect": {"state": "no_temporal_change", "outcome_id": "fixture-temporal_and_lifetime", "result_id": "unchanged", "rationale": "This fixture preserves temporal results without choosing timestamp or lifetime behavior."}, "outcome_binding": {"state": "private_equivalent", "equivalence_rationale": "The fixture introduces no new material result; all server-bound current dimensions and interactions remain unchanged"}}], "rationale": "The bounded fixture artifacts introduce no additional product outcome."},
        },
    })


def exercise_analysis_recovery(
    cli: Path, env: dict[str, str], temporary: Path, runtime: Path
) -> dict[str, Any]:
    first_repository = temporary / "repair-repository"
    second_repository = temporary / "unrelated-repository"
    (first_repository / "src").mkdir(parents=True)
    second_repository.mkdir()
    (first_repository / "src/main.py").write_text("VALUE = 1\n", encoding="utf-8")
    (second_repository / "main.go").write_text("package main\n", encoding="utf-8")
    first = json.loads(
        run(
            [
                str(cli), "--json", "--repository", str(first_repository),
                "init", "Repair Project",
            ],
            env,
        ).stdout
    )["project_id"]
    second = json.loads(
        run(
            [
                str(cli), "--json", "--repository", str(second_repository),
                "init", "Unrelated Project",
            ],
            env,
        ).stdout
    )["project_id"]
    first_analysis = json.loads(run(
        [str(cli), "--json", "--repository", str(first_repository), "analyze"], env
    ).stdout)
    second_analysis = json.loads(run(
        [str(cli), "--json", "--repository", str(second_repository), "analyze"], env
    ).stdout)
    first_path = Path(first_analysis["stored_at"])
    second_path = Path(second_analysis["stored_at"])
    first_value = current_analysis_metadata(first_path)
    second_bytes = second_path.read_bytes()

    stable_source = json.loads(run(
        [
            str(cli),
            "--json", "--repository", str(first_repository),
            "advanced", "records", "source",
            "--host", "v08-recovery",
            "--session", "canonical-preservation",
            "--text", "Preserve this canonical state across derived recovery",
        ],
        env,
    ).stdout)
    recovery_host = start_host(cli.parent / "volicord-mcp", env)
    initialize_host(recovery_host, 300)
    recovery_goal = tool(
        recovery_host,
        302,
        "context_record",
        {
            "project_id": first,
            "user_turn": "Preserve user-owned recovery meaning",
            "role": "goal",
            "statement": "Preserve user-owned recovery meaning",
        },
    )
    recovery_baseline = tool(
        recovery_host,
        303,
        "repository_analyze",
        {"project_id": first},
    )
    recovery_choices = [
        {
            "choice_id": "derived-analysis-recovery",
            "summary": "Rebuild derived analysis while preserving canonical meaning",
            "affected_scope": ["derived-analysis"],
            "alternatives": [
                {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [recovery_baseline["repository_source_id"]]}}, "alternative_id": "repair", "summary": "Repair the current derived snapshot", "technical_consequences": ["Retains compatible derived state where possible"]},
                {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [recovery_baseline["repository_source_id"]]}}, "alternative_id": "reindex", "summary": "Discard and rebuild derived state", "technical_consequences": ["Recomputes derived state from current canonical and repository Sources"]},
            ],
            "technical_consequences": ["The treatment changes only rebuildable derived state"],
            "source_ids": [recovery_baseline["repository_source_id"]],
            "effect_categories": ["maintenance_or_support"],
            "relationship": {"state": "independent"},
            "evidence_state": "sufficient",
        }
    ]
    recovery_discovery = tool(
        recovery_host,
        304,
        "engineering_choice_discovery",
        {
            "project_id": first,
            "goal_context_id": recovery_goal["context_item_id"],
            "baseline_analysis_snapshot_id": recovery_baseline["analysis_snapshot_id"],
            "source_operation": "V08 recovery engineering-choice discovery",
            "summary": "Discover the derived-analysis recovery treatment",
            "choices": recovery_choices,
            "interaction_review": outside_interactions(
                recovery_choices, recovery_baseline["repository_source_id"]
            ), "material_boundary_review": material_boundary_review(
                recovery_choices, recovery_baseline["repository_source_id"]
            ),
        },
    )
    recovery_review = record_settled_fixture_review(
        recovery_host, 305, first, recovery_discovery["discovery_candidate_id"],
        recovery_choices[0], ["src/main.py"], "V08 derived-analysis recovery contract",
    )
    require(
        recovery_review["workflow"]["stage"] == "ready_for_work",
        "recovery fixture did not resolve work authority",
    )
    recovery_checkpoint = tool(
        recovery_host,
        306,
        "checkpoint_record",
        {"verification_basis": {"state": "ordinary_change"},
            "project_id": first,
            "goal_context_id": recovery_goal["context_item_id"],
            "baseline_analysis_snapshot_id": recovery_baseline["analysis_snapshot_id"],
            "kind": "pause",
            "work_state": "paused",
            "applied_decision_ids": [],
            "verification": [{"state": "not_run"}],
            "state_change": "Established canonical recovery control before testing derived-state corruption",
            "next_step": "Repair and reindex from fresh repository observations",
        },
    )
    require(recovery_checkpoint.get("checkpoint_id"), "recovery Checkpoint was not grounded")
    stop_host(recovery_host)
    disposable_source = json.loads(run(
        [
            str(cli),
            "--json", "--repository", str(first_repository),
            "advanced", "records", "source",
            "--host", "v08-recovery",
            "--session", "forgetting-state",
            "--text", "Forget this disposable source before recovery",
        ],
        env,
    ).stdout)
    run(
        [
            str(cli),
            "--json", "--repository", str(first_repository),
            "advanced", "records", "forget", "source",
            disposable_source["identity"],
            "--source", stable_source["identity"],
        ],
        env,
    )
    before_bundle = temporary / "repair-before.json"
    after_repair_bundle = temporary / "repair-after.json"
    after_reindex_bundle = temporary / "reindex-after.json"
    second_bundle = temporary / "unrelated-before.json"
    run([
        str(cli), "--repository", str(first_repository),
        "context", "export", "--output", str(before_bundle),
    ], env)
    run([
        str(cli), "--repository", str(second_repository),
        "context", "export", "--output", str(second_bundle),
    ], env)
    second_bundle_bytes = second_bundle.read_bytes()
    initial_lineage = analysis_lineage(
        first_path,
        first,
        first_analysis["analysis_snapshot"],
        before_bundle,
    )
    require(
        initial_lineage["repository_snapshot"] == first_analysis["repository_snapshot"],
        "initial Repository Snapshot identity disagrees across the CLI boundary",
    )

    (first_repository / "src/repair-current.py").write_text(
        "REPAIRED_CURRENT = True\n", encoding="utf-8"
    )
    first_path.write_bytes(b"{ controlled corrupt derived analysis")
    degraded = json.loads(run([
        str(cli), "--json", "--repository", str(first_repository), "doctor", "check",
    ], env).stdout)
    require(degraded["state"] == "degraded", "corrupt analysis was not observable as degraded")
    require(
        any(
            issue["kind"] == "corrupt" and issue["scope"] == f"derived_analysis:{first}"
            for issue in degraded["issues"]
        ),
        "corrupt Project analysis scope was not diagnosed",
    )

    repaired = json.loads(run([
        str(cli), "--json", "--repository", str(first_repository), "doctor", "repair",
    ], env).stdout)
    require(repaired["kind"] == "derivedanalysisrepair", "repair used the wrong recovery kind")
    require(
        repaired["discarded_entries"] >= 1,
        "repair did not detach the corrupt owned entry",
    )
    require(Path(repaired["stored_at"]).is_file(), "repair did not publish a fresh analysis")
    repaired_path = Path(repaired["stored_at"])
    repaired_value = current_analysis_metadata(repaired_path)
    require(repaired_value, "repair output is unreadable")
    require(
        "src/repair-current.py" in json.dumps(repaired_value),
        "repair did not read current repository content",
    )
    require(json.loads(run([
        str(cli), "--json", "--repository", str(first_repository), "doctor", "check",
    ], env).stdout)["state"] == "healthy", "repair did not restore health")
    run([
        str(cli), "--repository", str(first_repository),
        "context", "export", "--output", str(after_repair_bundle),
    ], env)
    repaired_lineage = analysis_lineage(
        repaired_path,
        first,
        repaired["analysis_snapshot"],
        after_repair_bundle,
    )
    require(
        repaired_lineage["repository_snapshot"] != initial_lineage["repository_snapshot"]
        and repaired_lineage["analysis_snapshot"] != initial_lineage["analysis_snapshot"]
        and repaired_lineage["repository_source"] != initial_lineage["repository_source"],
        "repair reused stale repository provenance",
    )
    assert_only_repository_observation_added(
        before_bundle, after_repair_bundle, repaired_lineage["repository_source"]
    )
    require(
        any(
            row["id"] == initial_lineage["repository_source"]
            and row["snapshot_basis"] == initial_lineage["source_basis"]
            for row in repository_sources(after_repair_bundle)
        ),
        "repair rewrote the initial repository Source instead of preserving history",
    )
    require(second_path.read_bytes() == second_bytes, "repair changed another Project's derived state")
    run([
        str(cli), "--repository", str(second_repository), "context", "export",
        "--output", str(temporary / "unrelated-after-repair.json"),
    ], env)
    require(
        (temporary / "unrelated-after-repair.json").read_bytes() == second_bundle_bytes,
        "repair changed another Project's canonical state",
    )

    retained_after_repair = set(repaired_path.parent.glob("*.json"))
    require(not first_path.exists(), "repair retained the corrupt manifest")
    (first_repository / "src/current.py").write_text("CURRENT = True\n", encoding="utf-8")
    reindexed = json.loads(run([
        str(cli), "--json", "--repository", str(first_repository), "doctor", "reindex",
    ], env).stdout)
    require(reindexed["kind"] == "derivedrebuild", "reindex used the wrong recovery kind")
    require(
        reindexed["analysis_snapshot"] != repaired["analysis_snapshot"],
        "reindex did not force a fresh Analysis Snapshot",
    )
    reindexed_path = Path(reindexed["stored_at"])
    require(reindexed_path.is_file(), "reindex did not publish replacement analysis")
    reindexed_value = current_analysis_metadata(reindexed_path)
    require(
        "src/current.py" in json.dumps(reindexed_value),
        "reindex did not observe current authoritative repository input",
    )
    run([
        str(cli), "--repository", str(first_repository),
        "context", "export", "--output", str(after_reindex_bundle),
    ], env)
    reindexed_lineage = analysis_lineage(
        reindexed_path,
        first,
        reindexed["analysis_snapshot"],
        after_reindex_bundle,
    )
    require(
        reindexed_lineage["repository_snapshot"] != repaired_lineage["repository_snapshot"]
        and reindexed_lineage["repository_source"] != repaired_lineage["repository_source"],
        "reindex reused repair's repository provenance",
    )
    assert_only_repository_observation_added(
        after_repair_bundle, after_reindex_bundle, reindexed_lineage["repository_source"]
    )
    require(
        first_value["repository_source"]["identity"]
        == initial_lineage["repository_source"],
        "captured initial analysis provenance changed in memory",
    )
    require(second_path.read_bytes() == second_bytes, "reindex changed another Project's derived state")
    run([
        str(cli), "--repository", str(second_repository), "context", "export",
        "--output", str(temporary / "unrelated-after-reindex.json"),
    ], env)
    require(
        (temporary / "unrelated-after-reindex.json").read_bytes() == second_bundle_bytes,
        "reindex changed another Project's canonical state",
    )

    analysis_root = runtime / "derived" / "analysis"
    project_analysis = analysis_root / first
    require(
        set(project_analysis.glob("*.json")) == retained_after_repair | {reindexed_path}
        and not first_path.exists(),
        "repair/reindex lost valid immutable history or retained the corrupt manifest",
    )
    require(
        all(path.is_dir() for path in analysis_root.iterdir()),
        "recovery required an old top-level derived-storage file path",
    )
    unsupported_before = (
        after_reindex_bundle.read_bytes(),
        reindexed_path.read_bytes(),
        second_path.read_bytes(),
        second_bundle_bytes,
    )
    unsupported = run([
        str(cli), "--repository", str(first_repository), "doctor", "repair", "canonical",
    ], env, expected=2)
    require("Usage:" in unsupported.stderr, "removed repair scope did not fail at the parser")
    run([
        str(cli), "--repository", str(first_repository), "context", "export",
        "--output", str(temporary / "unsupported-after.json"),
    ], env)
    run([
        str(cli), "--repository", str(second_repository), "context", "export",
        "--output", str(temporary / "unrelated-after-unsupported.json"),
    ], env)
    unsupported_after = (
        (temporary / "unsupported-after.json").read_bytes(),
        reindexed_path.read_bytes(),
        second_path.read_bytes(),
        (temporary / "unrelated-after-unsupported.json").read_bytes(),
    )
    require(unsupported_before == unsupported_after, "unsupported repair mutated owned state")
    return {
        "canonical_delta": "repository observations only",
        "cross_project_isolation": True,
        "initial_lineage": initial_lineage,
        "repair_lineage": repaired_lineage,
        "reindex_lineage": reindexed_lineage,
        "user_owned_canonical_meaning_preserved": True,
        "unsupported_scope_rejected": True,
    }


def exercise_installed_exploration(
    host: subprocess.Popen[str], env: dict[str, str], repository: Path,
    project_id: str, goal_id: str, baseline_id: str,
) -> list[dict[str, Any]]:
    """Follow the installed guidance using actual bounded executions and public Checkpoints."""
    evidence = []
    with tempfile.TemporaryDirectory(prefix="volicord-exploration-") as directory:
        scratch = Path(directory)
        first = scratch / "probe.py"
        later = scratch / "final-probe.py"
        for path in (first, later):
            path.write_text("values = [1, 2, 3]\nassert sum(values) == 6\nprint('bounded experiment complete')\n")
        run(["git", "-C", str(repository), "diff", "--stat"], env)
        run(["python3", "-c", "print(2 ** 10)"], env)
        for index, path in enumerate((first, later)):
            if index:
                # Further executable investigation makes the previous experiment nonterminal.
                run(["python3", "-c", "print(sum(range(10)))"], env)
            invocation = shlex.join(["python3", str(path)])
            execution = run(shlex.split(invocation), env)
            # Inspection/reporting can follow; it does not become validation evidence.
            run(["git", "-C", str(repository), "diff", "--stat"], env)
            checkpoint = tool(host, 800 + index, "checkpoint_record", {
                "project_id": project_id, "goal_context_id": goal_id,
                "baseline_analysis_snapshot_id": baseline_id,
                "kind": "pause", "work_state": "paused",
                "state_change": "Completed bounded scratch exploration before repository implementation",
                "applied_decision_ids": [], "verification_basis": {"state": "ordinary_change"},
                "verification": [{"state": "passed", "command_label": "bounded scratch experiment",
                    "command_invocation": invocation, "exit_code": execution.returncode,
                    "termination": "exited", "outcome": "Observed scratch arithmetic assertions completed"}],
                "next_step": "Apply the maintained repository fixture after this exploration",
                "known_limits": ["Scratch evidence does not validate repository implementation"],
            })
            require(checkpoint["changed_paths"] == [], "scratch exploration claimed repository changes")
            require(len(checkpoint["verification_source_ids"]) == 1, "terminal experiment Source missing")
            evidence.append({"checkpoint_id": checkpoint["checkpoint_id"],
                "source_id": checkpoint["verification_source_ids"][0],
                "fingerprint": "sha256:" + hashlib.sha256(invocation.encode()).hexdigest(),
                "exit_code": execution.returncode})
    return evidence


def main() -> int:
    codex = shutil.which("codex")
    if codex is None:
        print(json.dumps({"status": "skipped", "reason": "real codex executable unavailable"}))
        return 77

    base_env = os.environ.copy()
    original_home = Path.home()
    with tempfile.TemporaryDirectory(prefix="volicord-v08-") as directory:
        temporary = Path(directory)
        home = temporary / "home"
        prefix = temporary / "prefix with spaces"
        runtime = temporary / "runtime with spaces"
        repository = temporary / "repository with spaces"
        unauthorized_repository = temporary / "unauthorized-repository"
        legacy = temporary / "legacy-runtime"
        codex_home = home / ".codex"
        for path in (home, repository, unauthorized_repository, legacy, codex_home):
            path.mkdir(parents=True)
        (repository / "README.md").write_text("# V08 clean repository\n", encoding="utf-8")
        for git_repository in (repository, unauthorized_repository):
            run(["git", "-C", str(git_repository), "init", "--quiet"], base_env)
        legacy_sentinel = legacy / "DO-NOT-READ"
        legacy_sentinel.write_text("legacy sentinel\n", encoding="utf-8")
        legacy_before = (legacy_sentinel.stat().st_mtime_ns, sha256(legacy_sentinel))
        env = base_env | {
            "HOME": str(home),
            "XDG_DATA_HOME": str(home / ".local/share"),
            "CODEX_HOME": str(codex_home),
            "VOLICORD_HOME": str(legacy),
            "VOLICORD_RUNTIME_DIR": str(runtime),
            "PATH": f"{prefix / 'bin'}:{base_env.get('PATH', '')}",
        }
        env.setdefault("CARGO_HOME", str(original_home / ".cargo"))
        env.setdefault("RUSTUP_HOME", str(original_home / ".rustup"))
        require(not runtime.exists(), "replacement runtime existed before install")

        version = run([codex, "--version"], env).stdout.strip()
        require(version.startswith("codex-cli "), "unexpected Codex executable")
        install = run(
            [
                str(INSTALLER),
                "--prefix",
                str(prefix),
                "--runtime-dir",
                str(runtime),
            ],
            env,
        )
        require("Installed Volicord executables" in install.stdout, "install result missing")

        binaries = [prefix / "bin" / name for name in ("volicord", "volicord-viewer", "volicord-mcp")]
        for binary in binaries:
            mode = binary.stat().st_mode
            require(mode & stat.S_IXUSR != 0, f"binary is not owner-executable: {binary.name}")
            require(os.access(binary, os.X_OK), f"binary is not executable: {binary.name}")
            require(shutil.which(binary.name, path=env["PATH"]) == str(binary), f"PATH misses {binary.name}")
        runtime_files = {path.name for path in runtime.iterdir()}
        require(
            {"canonical.sqlite3", "candidates.sqlite3", "privacy.sqlite3", "guarded.sqlite3"}
            <= runtime_files,
            "clean replacement runtime schemas were not initialized",
        )

        codex_list = json.loads(run([codex, "mcp", "list", "--json"], env).stdout)
        listed_registrations = [entry for entry in codex_list if entry.get("name") == "volicord"]
        require(not listed_registrations, "binary installation created a global Volicord MCP entry")

        cli = prefix / "bin" / "volicord"
        repository_status_before_enable = run(
            ["git", "-C", str(repository), "status", "--short"], env
        ).stdout
        enabled = json.loads(
            run([
                str(cli), "--json", "--repository", str(repository), "codex", "enable",
            ], env).stdout
        )
        require(enabled["project_trust"] == "user_controlled", "Volicord claimed project trust")
        project_config = (repository / ".codex/config.toml").read_text(encoding="utf-8")
        require("[mcp_servers.volicord]" in project_config, "project MCP table missing")
        require(str(prefix / "bin/volicord-mcp") in project_config, "project MCP path mismatch")
        require(str(runtime) in project_config, "project Runtime Home mismatch")
        require("required = true" in project_config, "project MCP server is not required")
        require("[[hooks.SessionStart]]" in project_config, "SessionStart hook missing")
        require("startup|resume|clear|compact" in project_config, "SessionStart matcher incomplete")
        # Execute the exact installed hook command for every supported event, without
        # trusting a source-code literal or asking Codex to run an authenticated turn.
        handler = tomllib.loads(project_config)["hooks"]["SessionStart"][0]["hooks"][0]
        for source in ("startup", "resume", "clear", "compact"):
            hook = subprocess.run(shlex.split(handler["command"]), env=env, cwd=repository,
                input=json.dumps({"hook_event_name": "SessionStart", "session_id": "v08-exploration",
                    "cwd": str(repository), "source": source, "model": "fixture",
                    "permission_mode": "default", "transcript_path": None}),
                text=True, capture_output=True, timeout=handler["timeout"], check=True)
            checked_session_start(hook.stdout, binary=cli, runtime=runtime, repository=repository)
        require(
            not (unauthorized_repository / ".codex").exists(),
            "unauthorized repository received project-local Codex state",
        )
        require(
            run(["git", "-C", str(repository), "status", "--short"], env).stdout
            == repository_status_before_enable,
            "Volicord-created project integration is visible to Git",
        )
        initialized = json.loads(
            run(
                [
                    str(cli), "--json", "--repository", str(repository),
                    "init", "V08 Project",
                ],
                env,
            ).stdout
        )
        # Actual installed guidance and conflicting login/non-login tool shells.
        import launch_readiness
        shadow = temporary / "shadow bin"
        shadow.mkdir()
        (shadow / "volicord").write_text("#!/bin/sh\nexit 64\n")
        (shadow / "volicord").chmod(0o755)
        probe_args = [sys.executable, str(Path(launch_readiness.__file__)),
            "--binary", str(cli), "--runtime", str(runtime), "--repository", str(repository),
            "--cli-sha256", launch_readiness.digest(cli),
            "--mcp-sha256", launch_readiness.digest(prefix / "bin/volicord-mcp")]
        for flags in ("-c", "-lc"):
            # Set only fixture PATH inside the shell, after its startup handling.
            command = "PATH=" + shlex.quote(str(shadow) + ":" + env["PATH"]) + " " + shlex.join(probe_args)
            ready = json.loads(run(["/bin/sh", flags, command], env).stdout)
            require(ready["status"] == "ready" and not ready["bare_matches_candidate"], "shadow was hidden")
            require(ready["project_id"] == initialized["project_id"], "probe used foreign Runtime")
        zsh = shutil.which("zsh")
        require(zsh is not None, "current zsh login/non-login control unavailable")
        startup = temporary / "fixture shell startup"; startup.mkdir()
        (startup / ".zprofile").write_text("export PATH=" + shlex.quote(str(shadow) + ":" + env["PATH"]) + "\n")
        for flags, matches in (("-c", True), ("-lc", False)):
            ready = json.loads(run([zsh, flags, shlex.join(probe_args)], env | {"ZDOTDIR":str(startup)}).stdout)
            require(ready["bare_matches_candidate"] is matches and ready["status"] == "ready",
                "isolated login startup drift did not retain the explicit candidate route")
        for wrong in ((shadow / "volicord", runtime), (cli, temporary / "wrong runtime")):
            try:
                launch_readiness.probe(wrong[0], wrong[1], repository,
                    launch_readiness.digest(cli), launch_readiness.digest(prefix / "bin/volicord-mcp"))
            except (ValueError, OSError):
                pass
            else:
                raise AssertionError("wrong route became candidate-ready")
        project_id = initialized["project_id"]
        require(initialized["binding"]["path"] == str(repository.resolve()), "Project binding mismatch")

        host = start_host(prefix / "bin" / "volicord-mcp", env)
        catalog = initialize_host(host, 1)
        resolved = tool(host, 90, "project_resolve", {"repository": str(repository)})
        require(
            resolved.get("status") == "found"
            and resolved.get("project_id") == project_id
            and resolved.get("binding", {}).get("canonical_repository_path")
            == str(repository.resolve()),
            "repository-bound Project resolution mismatch",
        )
        require(
            resolved["workflow"]["stage"] == "recall"
            and resolved["workflow"]["required_next_action"]["tool"] == "recall"
            and resolved["workflow"]["blocks_ordinary_work"] is True,
            "found Project did not require Recall",
        )
        health = tool(host, 3, "project_health", {"project_id": project_id})
        require(health["connection"] == "connected", "MCP connection not reported connected")
        require(health["capability_state"] == "healthy", "clean Project is not healthy")
        recall = tool(host, 4, "recall", {"project_id": project_id})
        require(recall["project_id"] == project_id and recall["read_only"] is True, "Recall mismatch")
        require(
            recall["workflow"]["stage"] == "goal"
            and recall["workflow"]["required_next_action"]["tool"] == "context_record",
            "Recall did not guide the missing current-host Goal",
        )
        goal = tool(
            host,
            5,
            "context_record",
            {
                "project_id": project_id,
                "user_turn": "Validate Linux and Codex integration through the current product path.",
                "role": "goal",
                "statement": "Validate Linux and Codex integration",
            },
        )
        require(
            goal["workflow"]["stage"] == "repository_baseline"
            and goal["workflow"]["required_next_action"]["tool"] == "repository_analyze",
            "Goal did not guide pre-work repository grounding",
        )
        baseline = tool(host, 6, "repository_analyze", {"project_id": project_id})
        require(baseline.get("analysis_snapshot_id"), "analysis did not expose its stable identity")
        require(
            baseline["workflow"]["stage"] == "engineering_choice_discovery"
            and baseline["workflow"]["disposition"] == "engineering_choice_discovery_required"
            and baseline["workflow"]["required_next_action"]
            == {"tool": "engineering_choice_discovery", "action": "draft"},
            "pre-work analysis did not expose Engineering Choice Discovery",
        )
        checkpoint_choices = [
            {
                "choice_id": "checkpoint-fixture-path",
                "summary": "Apply the maintained fixture filename and content",
                "affected_scope": ["grounded-checkpoint.txt"],
                "alternatives": [
                    {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [baseline["repository_source_id"]]}}, "alternative_id": "maintained", "summary": "Use the maintained V08 fixture", "technical_consequences": ["Matches the deterministic installed-path contract"]},
                    {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [baseline["repository_source_id"]]}}, "alternative_id": "ad-hoc", "summary": "Use an ad-hoc fixture", "technical_consequences": ["Would diverge from the maintained deterministic contract"]},
                ],
                "technical_consequences": ["The choice controls deterministic Checkpoint evidence"],
                "source_ids": [baseline["repository_source_id"]],
                "effect_categories": ["maintenance_or_support"],
                "relationship": {"state": "independent"},
                "evidence_state": "sufficient",
            }
        ]
        discovery = tool(
            host,
            7,
            "engineering_choice_discovery",
            {
                "project_id": project_id,
                "goal_context_id": goal["context_item_id"],
                "baseline_analysis_snapshot_id": baseline["analysis_snapshot_id"],
                "source_operation": "V08 installed MCP choice discovery",
                "summary": "Discover the maintained fixture output choice",
                "choices": checkpoint_choices,
                "interaction_review": outside_interactions(
                    checkpoint_choices, baseline["repository_source_id"]
                ), "material_boundary_review": material_boundary_review(
                    checkpoint_choices, baseline["repository_source_id"]
                ),
            },
        )
        require(
            discovery["workflow"]["stage"] == "materiality_review"
            and discovery["workflow"]["input_guidance"]["draft_call"]["action"] == "draft",
            "choice discovery did not guide the Materiality draft path",
        )
        review_draft = tool(
            host,
            8,
            "materiality_review",
            {
                "action": "draft",
                "project_id": project_id,
                "engineering_choice_discovery_candidate_id": discovery["discovery_candidate_id"],
            },
        )
        require(
            [judgment["choice_id"] for judgment in review_draft["record_request"]["skeleton"]["judgments"]]
            == ["checkpoint-fixture-path"],
            "Materiality draft did not prefill the discovered choice identity",
        )
        review = record_settled_fixture_review(
            host, 9, project_id, discovery["discovery_candidate_id"],
            checkpoint_choices[0], ["grounded-checkpoint.txt"], "V08 deterministic installed-MCP fixture",
        )
        require(
            review["workflow"]["stage"] == "ready_for_work"
            and review["workflow"]["blocks_ordinary_work"] is False
            and review["workflow"]["required_next_action"]["tool"] == "checkpoint_record",
            f"settled no-question review did not reach ready-for-work: {review}",
        )
        exploration = exercise_installed_exploration(host, env, repository, project_id,
            goal["context_item_id"], baseline["analysis_snapshot_id"])
        (repository / "grounded-checkpoint.txt").write_text(
            "ordinary work after the baseline\n", encoding="utf-8"
        )
        checkpoint = tool(
            host,
            10,
            "checkpoint_record",
            {"verification_basis": {"state": "ordinary_change"},
                "project_id": project_id,
                "goal_context_id": goal["context_item_id"],
                "baseline_analysis_snapshot_id": baseline["analysis_snapshot_id"],
                "kind": "handoff",
                "work_state": "paused",
                "applied_decision_ids": [],
                "verification": [{"state": "not_run"}],
                "next_step": "Restart the host",
                "known_limits": ["V11 remains independent"],
                "handoff_to": "next Codex session",
            },
        )
        require(checkpoint.get("checkpoint_id"), "Checkpoint call did not create identity")
        require(
            checkpoint["workflow"]["stage"] == "checkpoint"
            and checkpoint["workflow"]["disposition"] == "checkpoint_recorded",
            "Checkpoint did not consume the resolved work-authority basis",
        )
        require(
            checkpoint.get("changed_paths") == ["grounded-checkpoint.txt"],
            "Checkpoint did not derive the ordinary-work path",
        )

        expiration = str(time.time_ns() // 1_000 + 600_000_000)
        guarded = json.loads(
            run(
                [
                    str(cli),
                    "--json", "--repository", str(repository),
                    "advanced", "guarded", "request", "external-publication",
                    "--action", "publish schema fixture",
                    "--target", "registry/schema-fixture",
                    "--effect", "publish a public schema fixture",
                    "--risk", "public artifact",
                    "--expires", expiration,
                    "--scope", "release:schema-fixture",
                ],
                env,
            ).stdout
        )
        schema_evidence = exercise_discovered_tool_contracts(
            host,
            catalog,
            project_id,
            guarded,
            goal["context_item_id"],
            baseline["analysis_snapshot_id"],
        )
        stop_host(host)

        restarted = start_host(prefix / "bin" / "volicord-mcp", env)
        initialize_host(restarted, 10)
        restarted_health = tool(restarted, 12, "project_health", {"project_id": project_id})
        require(restarted_health["capability_state"] == "healthy", "restart did not reconnect")
        resumed_resolve = tool(restarted, 13, "project_resolve", {"repository": str(repository)})
        require(
            resumed_resolve["workflow"]["stage"] == "recall"
            and resumed_resolve["workflow"]["blocks_ordinary_work"] is True,
            "fresh host restart did not require Recall",
        )
        resumed_recall = tool(restarted, 14, "recall", {"project_id": project_id})
        require(
            resumed_recall["workflow"]["stage"] == "repository_baseline"
            and resumed_recall["workflow"]["required_next_action"]["tool"]
            == "repository_analyze",
            "resume Recall did not require a fresh pre-work baseline",
        )
        resumed_baseline = tool(restarted, 15, "repository_analyze", {"project_id": project_id})
        require(
            resumed_baseline["analysis_snapshot_id"] != baseline["analysis_snapshot_id"]
            and resumed_baseline["workflow"]["stage"] == "engineering_choice_discovery"
            and resumed_baseline["workflow"]["disposition"] == "engineering_choice_discovery_required",
            "resume trusted stale Checkpoint or Materiality Review authority",
        )
        stop_host(restarted)

        unavailable_repository = temporary / "repository-unavailable"
        repository.rename(unavailable_repository)
        degraded_host = start_host(prefix / "bin" / "volicord-mcp", env)
        initialize_host(degraded_host, 20)
        degraded = tool(degraded_host, 22, "project_health", {"project_id": project_id})
        require(degraded["connection"] == "connected", "degradation was misreported as disconnect")
        require(degraded["capability_state"] == "degraded", "missing repository not degraded")
        require(degraded["repository_available"] is False, "missing repository reported available")
        stop_host(degraded_host)
        unavailable_repository.rename(repository)

        try:
            subprocess.Popen([str(temporary / "missing-mcp")], env=env)
        except FileNotFoundError:
            connection_failure = "launch_failed"
        else:
            raise AssertionError("missing MCP executable unexpectedly launched")

        canonical_before = temporary / "reinstall-before.json"
        canonical_after = temporary / "reinstall-after.json"
        export_canonical(cli, env, repository, canonical_before)
        files_before = repository_files(repository)
        recall_before = json.loads(run([
            str(cli), "--json", "--repository", str(repository), "recall",
        ], env).stdout)
        work_before = json.loads(run([
            str(cli), "--json", "--repository", str(repository), "status",
        ], env).stdout)["selected_work"]
        canonical = runtime / "canonical.sqlite3"
        disabled = json.loads(
            run([
                str(cli), "--json", "--repository", str(repository), "codex", "disable",
            ], env).stdout
        )
        require(disabled["changed"] is True, "repository Codex integration was not disabled")
        require(not (repository / ".codex/config.toml").exists(), "disable left owned config")
        run(
            [
                str(INSTALLER),
                "--prefix",
                str(prefix),
                "--runtime-dir",
                str(runtime),
                "--uninstall",
            ],
            env,
        )
        require(not any(binary.exists() for binary in binaries), "uninstall left a product binary")
        require(canonical.is_file() and canonical.stat().st_size > 0, "uninstall removed canonical storage")
        run(
            [
                str(INSTALLER),
                "--prefix",
                str(prefix),
                "--runtime-dir",
                str(runtime),
            ],
            env,
        )
        recall_after = json.loads(run([
            str(cli), "--json", "--repository", str(repository), "recall",
        ], env).stdout)
        work_after = json.loads(run([
            str(cli), "--json", "--repository", str(repository), "status",
        ], env).stdout)["selected_work"]
        export_canonical(cli, env, repository, canonical_after)
        assert_canonical_continuity(canonical_before, canonical_after)
        files_after = repository_files(repository)
        assert_reinstall_recall(recall_before, recall_after, files_before, files_after, work_before, work_after)
        require(recall_after["project_id"] == project_id, "reinstall resolved another Project")
        tables, _ = portable_tables(canonical_after)
        require(len(tables["projects"]) == 1 and len(tables["context_items"]) == 1
                and len(tables["checkpoints"]) == 2 + len(exploration) and tables["context_item_revisions"]
                and tables["checkpoint_source_relations"] and tables["sources"],
                "reinstall fixture lost its canonical continuity subjects")
        for evidence in exploration:
            source = next(row for row in tables["sources"] if row["id"] == evidence["source_id"])
            require(source["detail_one"] == evidence["fingerprint"]
                    and source["exit_code"] == evidence["exit_code"] and source["termination"] == "exited",
                    "installed Checkpoint lost the terminal experiment fingerprint or numeric outcome")
            facts = [row for row in tables["checkpoint_verifications"]
                     if row["checkpoint_id"] == evidence["checkpoint_id"]]
            require(len(facts) == 1 and facts[0]["source_id"] == evidence["source_id"],
                    "installed Checkpoint reused an earlier experiment Source")
        require(recall_after["goal_basis"][0]["identity"] == goal["context_item_id"]
                and recall_after["checkpoint"]["identity"] in {row["id"] for row in tables["checkpoints"]},
                "Recall lost canonical Goal or Checkpoint identity")
        reenabled = json.loads(run([
            str(cli), "--json", "--repository", str(repository), "codex", "enable",
        ], env).stdout)
        require(reenabled == enabled and reenabled["project_trust"] == "user_controlled",
                "re-enable claimed trust or failed to restore integration")
        require((repository / ".codex/config.toml").read_text() == project_config,
                "re-enable did not restore required MCP and SessionStart configuration")
        require(repository_files(repository) == files_before, "re-enable did not restore owned files")
        require(not (unauthorized_repository / ".codex").exists(), "re-enable touched another repository")
        registrations = json.loads(run([codex, "mcp", "list", "--json"], env).stdout)
        require(not any(entry.get("name") == "volicord" for entry in registrations),
                "reinstall/re-enable created global registration")

        # A fresh host must resolve the same local binding, Recall durable context,
        # then explicitly observe a baseline before current-fact work can resume.
        refresh_host = start_host(prefix / "bin/volicord-mcp", env)
        initialize_host(refresh_host, 200)
        refresh_resolve = tool(refresh_host, 202, "project_resolve", {"repository": str(repository)})
        require(refresh_resolve["project_id"] == project_id
                and refresh_resolve["binding"] == resolved["binding"], "reinstall changed local binding")
        refresh_recall = tool(refresh_host, 203, "recall", {"project_id": project_id})
        require(refresh_recall["workflow"]["stage"] == "repository_baseline"
                and refresh_recall["workflow"]["blocks_ordinary_work"] is True
                and refresh_recall["workflow"]["required_next_action"]["tool"] == "repository_analyze",
                "fresh host did not require supported current baseline recovery")
        before_refresh = temporary / "reinstall-before-refresh.json"
        export_canonical(cli, env, repository, before_refresh)
        assert_canonical_continuity(canonical_before, before_refresh)
        fresh = tool(refresh_host, 204, "repository_analyze", {"project_id": project_id})
        require(fresh["workflow"]["stage"] == "engineering_choice_discovery",
                "fresh baseline did not resume supported pre-work guidance")
        stop_host(refresh_host)
        refreshed = json.loads(run([
            str(cli), "--json", "--repository", str(repository), "recall",
        ], env).stdout)
        require(len(refreshed["snapshots"]) == 1, "refresh lost the analysis baseline")
        current = refreshed["snapshots"][0]
        require(current["analysis_snapshot"] == fresh["analysis_snapshot_id"]
                and current["repository_snapshot"] == fresh["repository_snapshot_id"]
                and current["freshness"]["state"] == "current"
                and all(capability["freshness"]["state"] == "current" for capability in current["capabilities"]),
                "supported repository analysis did not restore current freshness")
        # Fresh analysis contributes exactly one new repository observation Source.
        # Everything outside the named analysis/source projection remains stable.
        for key in recall_before.keys() | refreshed.keys():
            if key not in {"snapshots", "source_details", "used_sources"}:
                require(refreshed.get(key) == recall_before.get(key), f"refresh changed Recall {key}")
        replaced_source = resumed_baseline["repository_source_id"]
        require(replaced_source not in recall_before["checkpoint"]["source_basis"]
                and all(replaced_source not in item["source_ids"] for item in recall_before["goal_basis"]),
                "refresh fixture observation is also canonical Recall grounding")
        require(set(refreshed["used_sources"])
                == (set(recall_before["used_sources"]) - {replaced_source}) | {fresh["repository_source_id"]}, "refresh invented unrelated Recall Sources")
        after_refresh = temporary / "reinstall-after-refresh.json"
        export_canonical(cli, env, repository, after_refresh)
        assert_only_repository_observation_added(canonical_before, after_refresh, fresh["repository_source_id"])
        fresh_tables, _ = portable_tables(after_refresh)
        fresh_source = next(row for row in fresh_tables["sources"] if row["id"] == fresh["repository_source_id"])
        expected_details = [row for row in recall_before["source_details"]
                            if row["identity"] != replaced_source] + [{
            "identity": fresh["repository_source_id"], "availability": "available", "freshness": "current",
            "actor": {"identity": "local-repository-observer", "kind": "Repository"},
            "observer": {"identity": "volicord-local-operations", "kind": "Agent"},
            "snapshot_basis": fresh_source["snapshot_basis"],
        }]
        require(sorted(refreshed["source_details"], key=lambda row: row["identity"])
                == sorted(expected_details, key=lambda row: row["identity"]),
                "refresh changed historical Source details or invented provenance")
        preserved_after_refresh = json.loads(after_refresh.read_text())
        print(json.dumps({"reinstall_canonical_tables": {name: len(rows) for name, rows in tables.items()},
                          "reinstall_removed_paths": sorted(set(files_before) - set(files_after)),
                          "reinstall_prior_snapshot": recall_before["snapshots"][0]["analysis_snapshot"],
                          "reinstall_stale_basis": recall_after["snapshots"][0]["freshness"],
                          "reinstall_fresh_snapshot": fresh["analysis_snapshot_id"]}, sort_keys=True))

        exercise_reinstall_negative_checks(
            cli, env, repository, runtime, temporary, checkpoint["checkpoint_id"],
            recall_before, recall_after, files_before, files_after,
            work_before, work_after,
        )

        export_canonical(cli, env, repository, after_refresh)
        assert_canonical_continuity(preserved_after_refresh, after_refresh)

        recovery_evidence = exercise_analysis_recovery(cli, env, temporary, runtime)

        legacy_after = (legacy_sentinel.stat().st_mtime_ns, sha256(legacy_sentinel))
        require(legacy_after == legacy_before, "clean journey touched the legacy runtime sentinel")

        print(
            json.dumps(
                {
                    "binaries": [binary.name for binary in binaries],
                    "codex": version,
                    "codex_activation": "repository_scoped",
                    "connection_failure": connection_failure,
                    "degraded_capability": degraded["capability_state"],
                    "legacy_runtime": "untouched",
                    "mcp_tools": len(catalog),
                    "mcp_schema_contract": schema_evidence,
                    "process_cleanup": "passed",
                    "project_id": project_id,
                    "repair_reindex": recovery_evidence,
                    "reinstall_canonical_continuity": "complete typed portable export equality",
                    "reinstall_freshness": "current to stale after owned integration removal",
                    "reinstall_negative_checks": "passed",
                    "reinstall_fresh_baseline": "current; only one repository Source added",
                    "runtime_schemas": sorted(runtime_files),
                    "installation_created_global_registration": False,
                    "unauthorized_repository": "unchanged",
                    "status": "passed",
                },
                indent=2,
                sort_keys=True,
            )
        )
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (AssertionError, OSError, RuntimeError, ValueError, json.JSONDecodeError) as error:
        print(f"V08 harness failed: {error}", file=sys.stderr)
        raise SystemExit(1)
