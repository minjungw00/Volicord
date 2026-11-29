"""Local behavioural controls for the Dogfood evaluator."""
from __future__ import annotations

from harness_test_fixtures import (
    CURRENT_EXECUTION_FIXTURE,
    CURRENT_MCP_FIXTURE,
    FixtureCandidate,
    assert_file_change_normalizer_regressions,
    assert_mcp_tool_call_normalizer_regressions,
    assert_user_turn_normalizer_regressions,
    convert_fixture_capture_to_current_transport,
    fixture_coupled_artifact_review,
    fixture_evaluation_basis,
    fixture_work_user_task,
    real_session_fixture as make_real_session_fixture,
)

import copy
from functools import partial
import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from typing import Any, Callable
from unittest.mock import patch

from harness import (
    __file__ as HARNESS_FILE,
    CLASSES,
    CodexCapture,
    DEFINITION,
    EvidenceError,
    HERE,
    LinuxProcessTreePeakRss,
    NoWorkObservation,
    RESOURCE_OPERATIONS,
    ROOT,
    SELF_TEST_RESOURCE_OBSERVATION_MODE,
    SETUP_ACTIVATION_CHECK,
    STRICT_FAKE_CLI,
    USER_DECISION_BLOCKER_CHECKS,
    V11_HARNESS,
    WORK_BLOCKER_CHECKS,
    WorkCaptureContractError,
    aggregate_machine_accessibility,
    assert_linux_process_tree_peak_rss_regressions,
    build_work_observation,
    codex_user_turn_transport_identity_matches,
    command_is_repository_inspection,
    compare_frozen_task_transport,
    executable_scope_chronology,
    goal_facts,
    is_user_owned_behavior,
    linux_process_tree_procfs_unavailability,
    load_canonical_bundle,
    load_codex_capture,
    load_definition,
    load_real_session_cycle,
    load_v11,
    materiality_dimension_authority_valid,
    meaningful_work_path_observations,
    parse_accessibility_html,
    parse_custom_call,
    parse_mcp_wrapper,
    real_session_evidence as evaluate_real_session,
    repeated_resource_conclusion,
    repeated_resource_rehearsal,
    require_completed_work,
    resolved_user_owned_dimensions_valid,
    selected_checkpoint_baseline_call,
    sha256,
    status_from_steps,
    terminal_checkpoint_call,
    unique_call,
    validate_work_observation,
    viewer_start_failure_status,
    work_blocker_behavior_observations,
    write_json,
)


COMMAND_ARGUMENTS = (
    '{"cmd":"python3 -m unittest tests.test_existing",'
    '"workdir":"/phase8/repository","yield_time_ms":30000}'
)

CORRELATED_SPLIT_WRAPPER = (
    f"const r=await tools.exec_command({COMMAND_ARGUMENTS});\n"
    "text(r.output); text(JSON.stringify({exit_code:r.exit_code}));\n"
)

CORRELATED_METADATA_WRAPPER = (
    f"const r=await tools.exec_command({COMMAND_ARGUMENTS});\n"
    "text(r.output); text(JSON.stringify({exit_code:r.exit_code,"
    "wall_time_seconds:r.wall_time_seconds}));\n"
)

UNSUPPORTED_SPLIT_WRAPPERS = {
    "literal exit status": (
        f"const r=await tools.exec_command({COMMAND_ARGUMENTS});\n"
        'text(r.output); text("{\\"exit_code\\":0}");\n'
    ),
    "detached exit status": (
        f"const r=await tools.exec_command({COMMAND_ARGUMENTS});\n"
        "const status=r.exit_code; text(r.output); "
        "text(JSON.stringify({exit_code:status}));\n"
    ),
    "multiple command results": (
        f"const r=await tools.exec_command({COMMAND_ARGUMENTS});\n"
        f"const other=await tools.exec_command({COMMAND_ARGUMENTS});\n"
        "text(r.output); text(JSON.stringify({exit_code:r.exit_code}));\n"
    ),
}


def assert_current_work_intake_passes(
    candidate_revision: str, fixture: dict[str, Any], capture: CodexCapture, label: str
) -> None:
    identity = hashlib.sha256(
        json.dumps(fixture, sort_keys=True).encode("utf-8")
    ).hexdigest()
    try:
        build_work_observation(
            candidate_revision,
            fixture,
            identity,
            capture,
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError(f"valid current {label} work intake became a blocker")


def capture_events(fixture: dict[str, Any], name: str) -> tuple[Path, list[dict[str, Any]]]:
    reference = fixture["evidence"]["captures"][name]
    fixture_evidence_directory = Path(
        fixture["_evidence_directory"]
    )
    path = fixture_evidence_directory / reference["file"]
    return path, [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]

def store_capture(
    fixture: dict[str, Any], name: str, path: Path, events: list[dict[str, Any]]
) -> None:
    # This self-test helper inserts synthetic operations between existing
    # fixture events. Give only new events the next declared clock boundary;
    # preserve present clocks, including deliberately malformed controls.
    following = events[-1].get("timestamp")
    for value in reversed(events):
        if "timestamp" in value:
            following = value["timestamp"]
        elif following is not None:
            value["timestamp"] = following
    path.write_text(
        "".join(json.dumps(value, separators=(",", ":")) + "\n" for value in events),
        encoding="utf-8",
    )
    fixture["evidence"]["captures"][name]["sha256"] = sha256(path)

def append_initial_task_transport(
    fixture: dict[str, Any],
    capture: str,
    suffix: str,
) -> None:
    path, events = capture_events(fixture, capture)
    for value in events:
        payload = value.get("payload", {})
        if value.get("type") == "event_msg" and payload.get("type") == "user_message":
            payload["message"] = str(payload.get("message", "")) + suffix
            store_capture(fixture, capture, path, events)
            return
    raise AssertionError("fixture has no initial user task turn")

def mutate_bundle(fixture: dict[str, Any], mutation: Callable[[dict[str, Any]], None]) -> None:
    reference = fixture["evidence"]["canonical_bundle"]
    fixture_evidence_directory = Path(
        fixture["_evidence_directory"]
    )
    path = fixture_evidence_directory / reference["file"]
    value = json.loads(path.read_text(encoding="utf-8"))
    mutation(value)
    semantic_state = {
        "project_id": value["payload"]["project_id"],
        "tables": value["payload"]["tables"],
    }
    value["payload"]["lineage"]["history_basis"] = hashlib.sha256(
        json.dumps(semantic_state, ensure_ascii=False, separators=(",", ":")).encode()
    ).hexdigest()
    value["checksum"] = hashlib.sha256(
        json.dumps(value["payload"], ensure_ascii=False, separators=(",", ":")).encode()
    ).hexdigest()
    write_json(path, value)
    reference["sha256"] = sha256(path)

def add_checkpoint_candidate(
    fixture: dict[str, Any],
    checkpoint_identity: str,
    *,
    before_decision: bool = False,
    goal_context_identity: str = "08" * 16,
    add_canonical_history: bool = False,
    verification_source_ids: list[str] | None = None,
) -> None:
    path, events = capture_events(fixture, "work")
    checkpoint_events = [
        value
        for value in events
        if value.get("payload", {}).get("type") == "mcp_tool_call_end"
        and value.get("payload", {}).get("invocation", {}).get("tool")
        == "checkpoint_record"
    ]
    if len(checkpoint_events) != 1:
        raise AssertionError("fixture terminal Checkpoint completion was not unique")
    candidate = json.loads(json.dumps(checkpoint_events[0]))
    candidate["payload"]["call_id"] = f"exec-extra-checkpoint-{checkpoint_identity[:8]}"
    arguments = candidate["payload"]["invocation"]["arguments"]
    arguments["goal_context_id"] = goal_context_identity
    arguments["kind"] = "handoff" if before_decision else "completed"
    arguments["work_state"] = "paused" if before_decision else "completed"
    if before_decision:
        arguments["applied_decision_ids"] = []
        arguments["verification"] = [{"state": "not_run"}]
    structured = candidate["payload"]["result"]["Ok"]["structuredContent"]
    structured["checkpoint_id"] = checkpoint_identity
    structured["goal_context_id"] = goal_context_identity
    structured["applied_decision_ids"] = arguments["applied_decision_ids"]
    structured["verification_source_ids"] = (
        verification_source_ids
        if verification_source_ids is not None
        else []
        if before_decision
        else structured["verification_source_ids"]
    )
    if before_decision:
        insertion = next(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type") == "task_started"
            and "decision-turn" in str(value.get("payload", {}).get("turn_id"))
        )
    else:
        insertion = max(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type")
            in {"task_complete", "task_completed"}
        )
    candidate["timestamp"] = events[insertion]["timestamp"]
    events.insert(insertion, candidate)
    store_capture(fixture, "work", path, events)

    if add_canonical_history:
        def add_row(bundle_value: dict[str, Any]) -> None:
            for table_value in bundle_value["payload"]["tables"]:
                if table_value["name"] != "checkpoints":
                    continue
                row = json.loads(json.dumps(table_value["rows"][0]))
                columns = table_value["columns"]
                row[columns.index("id")] = {
                    "type": "bytes",
                    "value": checkpoint_identity,
                }
                row[columns.index("goal")] = {
                    "type": "text",
                    "value": (
                        fixture["work_user_task"]
                        if goal_context_identity == "08" * 16
                        else "Unrelated goal"
                    ),
                }
                row[columns.index("checkpoint_kind")] = {
                    "type": "text",
                    "value": arguments["kind"],
                }
                row[columns.index("work_state")] = {
                    "type": "text",
                    "value": arguments["work_state"],
                }
                table_value["rows"].append(row)
                return
            raise AssertionError("fixture canonical Checkpoint table was absent")

        mutate_bundle(fixture, add_row)

def mutate_mcp_call(
    fixture: dict[str, Any],
    capture: str,
    operation: str,
    mutation: Callable[[dict[str, Any]], None],
) -> None:
    path, events = capture_events(fixture, capture)
    marker = f"tools.mcp__volicord__{operation}("
    for value in events:
        payload = value.get("payload", {})
        input_value = payload.get("input")
        if payload.get("type") != "custom_tool_call" or not isinstance(input_value, str) or marker not in input_value:
            continue
        wrapper = parse_mcp_wrapper(input_value)
        if wrapper is None or wrapper.operation != operation:
            raise AssertionError("fixture MCP call does not use the current bounded wrapper")
        arguments = json.loads(json.dumps(wrapper.arguments))
        mutation(arguments)
        old_encoded = json.dumps(wrapper.arguments, separators=(",", ":"))
        encoded = json.dumps(arguments, separators=(",", ":"))
        payload["input"] = input_value.replace(
            f"tools.mcp__volicord__{operation}({old_encoded})",
            f"tools.mcp__volicord__{operation}({encoded})",
            1,
        )
        call_id = str(payload.get("call_id"))
        for completion in events:
            completion_payload = completion.get("payload", {})
            if (
                completion_payload.get("type") == "mcp_tool_call_end"
                and completion_payload.get("call_id") == f"exec-{call_id}"
            ):
                completion_payload["invocation"]["arguments"] = arguments
        store_capture(fixture, capture, path, events)
        return
    raise AssertionError(f"fixture {operation} call was not found")

def mutate_mcp_call_action(
    fixture: dict[str, Any],
    capture: str,
    operation: str,
    action: str,
    mutation: Callable[[dict[str, Any]], None],
) -> None:
    path, events = capture_events(fixture, capture)
    marker = f"tools.mcp__volicord__{operation}("
    for value in events:
        payload = value.get("payload", {})
        input_value = payload.get("input")
        if (
            payload.get("type") != "custom_tool_call"
            or not isinstance(input_value, str)
            or marker not in input_value
        ):
            continue
        wrapper = parse_mcp_wrapper(input_value)
        if (
            wrapper is None
            or wrapper.operation != operation
            or wrapper.arguments.get("action") != action
        ):
            continue
        arguments = json.loads(json.dumps(wrapper.arguments))
        mutation(arguments)
        old_encoded = json.dumps(wrapper.arguments, separators=(",", ":"))
        encoded = json.dumps(arguments, separators=(",", ":"))
        payload["input"] = input_value.replace(
            f"tools.mcp__volicord__{operation}({old_encoded})",
            f"tools.mcp__volicord__{operation}({encoded})",
            1,
        )
        call_id = str(payload.get("call_id"))
        for completion in events:
            completion_payload = completion.get("payload", {})
            if (
                completion_payload.get("type") == "mcp_tool_call_end"
                and completion_payload.get("call_id") == f"exec-{call_id}"
            ):
                completion_payload["invocation"]["arguments"] = arguments
        store_capture(fixture, capture, path, events)
        return
    raise AssertionError(f"fixture {operation}/{action} call was not found")

def mutate_custom_output(
    fixture: dict[str, Any],
    capture: str,
    call_marker: str,
    mutation: Callable[[dict[str, Any]], None],
) -> None:
    path, events = capture_events(fixture, capture)
    for value in events:
        payload = value.get("payload", {})
        if payload.get("type") != "custom_tool_call_output" or call_marker not in str(payload.get("call_id")):
            continue
        output = payload.get("output")
        if not isinstance(output, list) or len(output) != 2:
            raise AssertionError("fixture custom output does not use the current shape")
        structured = json.loads(output[1]["text"])
        mutation(structured)
        output[1]["text"] = json.dumps(structured, separators=(",", ":"))
        call_id = str(payload.get("call_id"))
        for completion in events:
            completion_payload = completion.get("payload", {})
            if (
                completion_payload.get("type") == "mcp_tool_call_end"
                and completion_payload.get("call_id") == f"exec-{call_id}"
            ):
                completion_payload["result"]["Ok"]["structuredContent"] = json.loads(
                    json.dumps(structured)
                )
        store_capture(fixture, capture, path, events)
        return
    raise AssertionError("fixture custom call result was not found")

def replace_custom_call_input(
    fixture: dict[str, Any],
    capture: str,
    call_marker: str,
    replacement: str,
) -> None:
    path, events = capture_events(fixture, capture)
    for value in events:
        payload = value.get("payload", {})
        if payload.get("type") == "custom_tool_call" and call_marker in str(payload.get("call_id")):
            payload["input"] = replacement
            store_capture(fixture, capture, path, events)
            return
    raise AssertionError("fixture custom call was not found")

def replace_command_observation(
    fixture: dict[str, Any],
    capture: str,
    call_marker: str,
    wrapper: str,
    output_text: str,
    status_text: str,
    *,
    remove_mcp_completion: bool = False,
) -> None:
    path, events = capture_events(fixture, capture)
    matched_call_ids: set[str] = set()
    matched_output_ids: set[str] = set()
    for value in events:
        payload = value.get("payload", {})
        if payload.get("type") == "custom_tool_call" and call_marker in str(payload.get("call_id")):
            payload["input"] = wrapper
            matched_call_ids.add(str(payload.get("call_id")))
    for value in events:
        payload = value.get("payload", {})
        if (
            payload.get("type") == "custom_tool_call_output"
            and str(payload.get("call_id")) in matched_call_ids
        ):
            payload["output"] = [
                {
                    "type": "input_text",
                    "text": "Script completed\nWall time 0.1 seconds\nOutput:\n",
                },
                {"type": "input_text", "text": output_text},
                {"type": "input_text", "text": status_text},
            ]
            matched_output_ids.add(str(payload.get("call_id")))
    if len(matched_call_ids) != 1:
        raise AssertionError("fixture command call was not uniquely found")
    if matched_output_ids != matched_call_ids:
        raise AssertionError("fixture command output was not uniquely found")
    if remove_mcp_completion:
        events = [
            value
            for value in events
            if not (
                value.get("payload", {}).get("type") == "mcp_tool_call_end"
                and value.get("payload", {}).get("call_id")
                in {f"exec-{call_id}" for call_id in matched_call_ids}
            )
        ]
    store_capture(fixture, capture, path, events)

def remove_custom_output(
    fixture: dict[str, Any], capture: str, call_marker: str
) -> None:
    path, events = capture_events(fixture, capture)
    events = [
        value
        for value in events
        if not (
            value.get("payload", {}).get("type") == "custom_tool_call_output"
            and call_marker in str(value.get("payload", {}).get("call_id"))
        )
    ]
    store_capture(fixture, capture, path, events)

def mutate_mcp_completion(
    fixture: dict[str, Any],
    capture: str,
    call_marker: str,
    mutation: Callable[[dict[str, Any]], None],
) -> None:
    path, events = capture_events(fixture, capture)
    for value in events:
        payload = value.get("payload", {})
        if (
            payload.get("type") == "mcp_tool_call_end"
            and call_marker in str(payload.get("call_id"))
        ):
            mutation(payload)
            store_capture(fixture, capture, path, events)
            return
    raise AssertionError("fixture MCP completion was not found")

def remove_mcp_completion(
    fixture: dict[str, Any], capture: str, call_marker: str
) -> None:
    path, events = capture_events(fixture, capture)
    events = [
        value
        for value in events
        if not (
            value.get("payload", {}).get("type") == "mcp_tool_call_end"
            and call_marker in str(value.get("payload", {}).get("call_id"))
        )
    ]
    store_capture(fixture, capture, path, events)

def remove_successful_mcp_operations(
    fixture: dict[str, Any],
    capture: str,
    operation: str,
) -> None:
    path, events = capture_events(fixture, capture)
    events = [
        value
        for value in events
        if not (
            value.get("payload", {}).get("type") == "mcp_tool_call_end"
            and value.get("payload", {}).get("invocation", {}).get("tool")
            == operation
        )
    ]
    store_capture(fixture, capture, path, events)

def remove_call_evidence(
    fixture: dict[str, Any], capture: str, call_markers: tuple[str, ...]
) -> None:
    path, events = capture_events(fixture, capture)
    events = [
        value
        for value in events
        if not any(
            marker in str(value.get("payload", {}).get("call_id", ""))
            for marker in call_markers
        )
    ]
    store_capture(fixture, capture, path, events)


def move_review_completion_after_first_write(fixture: dict[str, Any]) -> None:
    path, events = capture_events(fixture, "work")
    matching = [
        (index, value)
        for index, value in enumerate(events)
        if value.get("payload", {}).get("type") == "mcp_tool_call_end"
        and value.get("payload", {}).get("invocation", {}).get("tool")
        == "materiality_review"
        and value.get("payload", {}).get("invocation", {}).get("arguments", {}).get(
            "action"
        )
        == "record"
    ]
    if len(matching) != 1:
        raise AssertionError("fixture pre-work Materiality Review was not unique")
    review_index, review = matching[0]
    del events[review_index]
    write_index = next(
        index
        for index, value in enumerate(events)
        if value.get("payload", {}).get("type") == "patch_apply_end"
    )
    events.insert(write_index + 1, review)
    store_capture(fixture, "work", path, events)

def insert_successful_mcp_completion_before_first_write(
    fixture: dict[str, Any],
    operation: str,
    arguments: dict[str, Any],
    structured: dict[str, Any],
) -> None:
    path, events = capture_events(fixture, "work")
    write_index = next(
        index
        for index, value in enumerate(events)
        if value.get("payload", {}).get("type") == "patch_apply_end"
    )
    events.insert(
        write_index,
        {
            "type": "event_msg",
            "payload": {
                "type": "mcp_tool_call_end",
                "call_id": f"exec-adversarial-{operation}",
                "invocation": {
                    "server": "volicord",
                    "tool": operation,
                    "arguments": arguments,
                },
                "duration": {"secs": 0, "nanos": 1},
                "result": {
                    "Ok": {
                        "content": [
                            {"type": "text", "text": json.dumps(structured)}
                        ],
                        "structuredContent": structured,
                        "isError": False,
                    }
                },
            },
        },
    )
    store_capture(fixture, "work", path, events)

def insert_successful_mcp_completion_before(
    fixture: dict[str, Any],
    *,
    before_call_marker: str,
    call_id: str,
    operation: str,
    arguments: dict[str, Any],
    structured: dict[str, Any],
    user_turn: str | None = None,
) -> None:
    path, events = capture_events(fixture, "work")
    insertion_index = next(
        index
        for index, value in enumerate(events)
        if value.get("payload", {}).get("type") == "custom_tool_call"
        and before_call_marker in str(value.get("payload", {}).get("call_id"))
    )
    turn_id = (
        events[insertion_index]
        .get("payload", {})
        .get("internal_chat_message_metadata_passthrough", {})
        .get("turn_id")
    )
    inserted: list[dict[str, Any]] = []
    if user_turn is not None:
        inserted.append({
            "type": "event_msg",
            "payload": {
                "type": "user_message",
                "client_id": f"client-{call_id}",
                "message": user_turn,
            },
        })
    encoded_arguments = json.dumps(arguments, separators=(",", ":"))
    inserted.append({
        "type": "response_item",
        "payload": {
            "type": "custom_tool_call",
            "id": f"ctc-{call_id}",
            "call_id": call_id,
            "name": "exec",
            "status": "completed",
            "input": (
                f"const r=await tools.mcp__volicord__{operation}({encoded_arguments});\n"
                'for(const c of (r.content||[])) if(c.type==="text") text(c.text);\n'
            ),
            "internal_chat_message_metadata_passthrough": {"turn_id": turn_id},
        },
    })
    inserted.append({
        "type": "event_msg",
        "payload": {
            "type": "mcp_tool_call_end",
            "call_id": f"exec-{call_id}",
            "invocation": {
                "server": "volicord",
                "tool": operation,
                "arguments": arguments,
            },
            "duration": {"secs": 0, "nanos": 1},
            "result": {
                "Ok": {
                    "content": [{"type": "text", "text": json.dumps(structured)}],
                    "structuredContent": structured,
                    "isError": False,
                }
            },
        },
    })
    events[insertion_index:insertion_index] = inserted
    store_capture(fixture, "work", path, events)


def replace_initial_task_text(
    fixture: dict[str, Any], replacement: Callable[[str], str]
) -> None:
    path, events = capture_events(fixture, "work")
    user_events = [
        value
        for value in events
        if value.get("type") == "event_msg"
        and value.get("payload", {}).get("type") == "user_message"
    ]
    if not user_events:
        raise AssertionError("fixture has no initial user task turn")
    old_text = user_events[0]["payload"]["message"]
    new_text = replacement(old_text)
    user_events[0]["payload"]["message"] = new_text
    store_capture(fixture, "work", path, events)
    for operation in ("decision_record", "context_record"):
        mutate_mcp_call(
            fixture,
            "work",
            operation,
            lambda arguments, old=old_text, new=new_text: arguments.update(
                {"user_turn": new}
            ) if arguments.get("user_turn") == old else None,
        )

    def replace_source_locator(bundle: dict[str, Any]) -> None:
        for table_value in bundle["payload"]["tables"]:
            if table_value["name"] != "sources":
                continue
            kind_index = table_value["columns"].index("source_kind")
            locator_index = table_value["columns"].index("locator")
            for row in table_value["rows"]:
                if (
                    row[kind_index].get("value") == "current_host_user_turn"
                    and row[locator_index].get("value") == old_text
                ):
                    row[locator_index] = {"type": "text", "value": new_text}

    mutate_bundle(fixture, replace_source_locator)

def replace_checkpoint_call_goal(fixture: dict[str, Any], _goal: str) -> None:
    mutate_mcp_call(
        fixture,
        "work",
        "checkpoint_record",
        lambda arguments: arguments.update({"goal_context_id": "ff" * 16}),
    )

def replace_checkpoint_next_step(fixture: dict[str, Any], next_step: str) -> None:
    mutate_mcp_call(
        fixture,
        "work",
        "checkpoint_record",
        lambda arguments: arguments.update({"next_step": next_step}),
    )

    def replace_bundle_next_step(bundle: dict[str, Any]) -> None:
        for table_value in bundle["payload"]["tables"]:
            if table_value["name"] == "checkpoints":
                index = table_value["columns"].index("next_step")
                table_value["rows"][0][index] = {"type": "text", "value": next_step}

    mutate_bundle(fixture, replace_bundle_next_step)
    mutate_custom_output(
        fixture,
        "resume",
        "recall-call",
        lambda output: (
            output.update({"next_step": next_step}),
            output["checkpoint"].update({"next_step": next_step}),
            output["selected_work"]["answers"]["facts"][0].update({"text": f"Recorded next action quotation (original language): {next_step}"}),
            output["selected_work"]["answers"]["facts"][0]["recorded_action"].update({"recorded_text": next_step}),
        ),
    )

def replace_recall_goals(fixture: dict[str, Any], goals: list[str]) -> None:
    mutate_custom_output(
        fixture,
        "resume",
        "recall-call",
        lambda output: (output.update({"goals": goals}),
            [item.update({"statement": statement}) for item, statement in zip(output.get("goal_basis", []), goals)]),
    )

def replace_canonical_goal(
    bundle: dict[str, Any], goal: str, *, include_context: bool
) -> None:
    for table_value in bundle["payload"]["tables"]:
        if table_value["name"] == "checkpoints":
            goal_index = table_value["columns"].index("goal")
            table_value["rows"][0][goal_index] = {"type": "text", "value": goal}
        if include_context and table_value["name"] == "context_items":
            statement_index = table_value["columns"].index("statement")
            table_value["rows"][0][statement_index] = {"type": "text", "value": goal}

def replace_work_task(fixture: dict[str, Any], task_text: str) -> None:
    replace_initial_task_text(fixture, lambda _text: task_text)
    fixture["work_user_task"] = task_text
    mutate_bundle(
        fixture,
        lambda bundle: replace_canonical_goal(bundle, task_text, include_context=True),
    )
    replace_recall_goals(fixture, [task_text])
    mutate_custom_output(
        fixture,
        "resume",
        "recall-call",
        lambda output: output["checkpoint"].update({"goal": task_text}),
    )

def replace_resume_task(fixture: dict[str, Any], task_text: str) -> None:
    path, events = capture_events(fixture, "resume")
    user_events = [
        value
        for value in events
        if value.get("type") == "event_msg"
        and value.get("payload", {}).get("type") == "user_message"
    ]
    if len(user_events) != 1:
        raise AssertionError("fixture resume capture does not have one user task")
    user_events[0]["payload"]["message"] = task_text
    store_capture(fixture, "resume", path, events)
    fixture["fresh_resume_user_task"] = task_text


def reorder_artifact_request(arguments: dict[str, Any]) -> None:
    assessments = arguments["coupled_artifact_review"]["assessments"]
    assessments.reverse()
    for assessment in assessments:
        disposition = assessment["disposition"]
        if disposition["state"] == "included":
            paths = disposition["repository_paths"]
            disposition["repository_paths"] = list(reversed(paths)) + paths[:1]


def check_runner_and_authority_controls(case):
    from repository_inventory_self_test import run_contract_tests as inventory_tests
    inventory_tests()
    from decision_transport_self_test import check_decision_transport_regressions
    check_decision_transport_regressions()
    from frontier_self_test import check_frontier_regressions
    check_frontier_regressions()
    from capture_self_test import check_capture_regressions
    check_capture_regressions()
    from authority_obligations_self_test import self_test as authority_self_test
    authority_obligation_results = authority_self_test()

    case.report["authority_obligation_regressions"] = authority_obligation_results


def check_capture_and_work_intake(case):
    candidate = case.candidate
    candidate_revision = case.candidate.revision
    evidence_directory = case.evidence_directory
    real_session_fixture = case.real_session_fixture
    real_session_evidence = case.real_session_evidence
    revision = case.revision

    descriptor_task = "Preserve exact prompt identity."
    transport_identity_cases = (
        ("exact text", descriptor_task, True),
        ("one terminal LF", descriptor_task + "\n", True),
        ("one terminal CRLF", descriptor_task + "\r\n", True),
        ("two terminal newlines", descriptor_task + "\n\n", True),
        ("mixed terminal CR/LF", descriptor_task + "\r\n\r\n\r", True),
        ("trailing space", descriptor_task + " ", False),
        ("space before terminal LF", descriptor_task + " \n", False),
        ("leading whitespace", " " + descriptor_task, False),
        ("interior difference", descriptor_task.replace("exact", "altered"), False),
        ("extra instruction", descriptor_task + "\nextra instruction", False),
        ("terminal tab", descriptor_task + "\t", False),
        ("terminal Unicode whitespace", descriptor_task + "\u00a0", False),
        ("backslash before ordinary letter", r"Preserve e\xact prompt identity.", False),
    )
    for label, captured, expected in transport_identity_cases:
        if codex_user_turn_transport_identity_matches(captured, descriptor_task) is not expected:
            raise AssertionError(f"Codex user-turn transport identity mishandled {label}")
    if not codex_user_turn_transport_identity_matches("line one\r\nline two\r\n", "line one\nline two"):
        raise AssertionError("Codex user-turn transport identity did not normalize internal CRLF")
    if codex_user_turn_transport_identity_matches(descriptor_task, None):
        raise AssertionError("non-text descriptor qualified as Codex user-turn identity")
    accepted_escapes = (
        ("underscore", "Serializer.iter_unsigners", r"Serializer.iter\_unsigners"),
        ("asterisk", "Use *args", r"Use \*args"),
        ("bracket", "Inspect [target]", r"Inspect \[target\]"),
        ("hash", "Keep #anchor", r"Keep \#anchor"),
    )
    for label, frozen, raw in accepted_escapes:
        comparison = compare_frozen_task_transport(frozen, raw)
        if (
            not comparison.equivalent
            or not comparison.transport_equivalence_used
            or not comparison.ignored_escape_normalized_raw_utf8_offsets
            or comparison.ambiguous
        ):
            raise AssertionError(f"Codex user-turn transport identity rejected {label}")
    rejected_escapes = (
        ("frozen backslash removal", r"literal\_value", "literal_value"),
        ("Windows path mutation", r"C:\work\task", r"C:work\task"),
        ("regex escape mutation", r"^item\s+$", "^items+$"),
        ("bold wrapper", "task", "**task**"),
        ("interior whitespace", "two words", "two  words"),
        ("prefix", "task", "prefix task"),
        ("suffix", "task", "task suffix"),
        ("ambiguous backslashes", r"\_", r"\\_"),
    )
    for label, frozen, raw in rejected_escapes:
        if compare_frozen_task_transport(frozen, raw).equivalent:
            raise AssertionError(f"Codex user-turn transport identity accepted {label}")
    if not compare_frozen_task_transport(r"C:\work\task", r"C:\work\task").equivalent:
        raise AssertionError("exact Windows path lost meaningful backslashes")
    if not compare_frozen_task_transport(r"^item\s+$", r"^item\s+$").equivalent:
        raise AssertionError("exact regex text lost meaningful backslashes")

    with patch("harness_test_fixtures.git_head", return_value=revision):
        pinned_fixture = real_session_fixture("volicord", 3, revision, evidence_directory)
    provenance = pinned_fixture["behavior_review"]["provenance_references"][0]
    assert provenance["repository_revision"] == candidate_revision
    assert provenance["sha256"] == candidate.authority_sha256
    for key in ("generated_documents", "viewer_snapshot"):
        summary = json.loads((evidence_directory / pinned_fixture["evidence"][key]["file"]).read_bytes())
        assert summary["candidate_head"] == candidate_revision
    assert_user_turn_normalizer_regressions(evidence_directory)
    assert_mcp_tool_call_normalizer_regressions(evidence_directory)
    assert_file_change_normalizer_regressions(evidence_directory)
    assert_linux_process_tree_peak_rss_regressions()

    external_fixture = real_session_fixture("volicord", 1, revision, evidence_directory)
    external_fixture.pop("_evidence_file_sha256")
    external_fixture.pop("_evidence_directory")
    external_fixture_path = evidence_directory / "cycle-evidence.json"
    write_json(external_fixture_path, external_fixture)
    loaded_fixture = load_real_session_cycle(
        external_fixture_path.name,
        evidence_directory,
    )
    external_result = real_session_evidence(
        loaded_fixture,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if external_result["status"] != "passed":
        failed_checks = sorted(
            key for key, value in external_result["checks"].items() if value != "passed"
        )
        raise AssertionError(
            "external sanitized process evidence did not qualify: "
            + ", ".join(failed_checks)
        )
    current_transport_fixture = real_session_fixture(
        "volicord", 3, revision, evidence_directory
    )
    current_work_path = convert_fixture_capture_to_current_transport(
        current_transport_fixture, evidence_directory, "work"
    )
    current_resume_path = convert_fixture_capture_to_current_transport(
        current_transport_fixture, evidence_directory, "resume"
    )
    current_transport_result = real_session_evidence(
        current_transport_fixture,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )
    current_work_capture = load_codex_capture(current_work_path)
    current_resume_capture = load_codex_capture(current_resume_path)
    current_project_calls = current_work_capture.successful_calls("project_initialize")
    current_work_diagnostics = current_transport_result[
        "interaction_cost_diagnostics"
    ]["work"]
    if (
        current_transport_result["status"] != "passed"
        or len(current_work_capture.user_turns) < 1
        or len(current_project_calls) != 1
        or current_project_calls[0].result.get("project_id") != "01" * 16
        or current_project_calls[0].transport_representations
        != ("event_msg.item_completed.McpToolCall",)
        or not current_work_capture.successful_calls("repository_analyze")
        or not current_work_capture.successful_calls("checkpoint_record")
        or len(current_resume_capture.successful_calls("project_resolve")) != 1
        or len(current_resume_capture.successful_calls("recall")) != 1
        or current_work_diagnostics["engineering_choice_discovery_call_count"] < 1
        or current_work_diagnostics["materiality_review_call_count"] < 1
        or current_work_diagnostics["unsuccessful_or_rejected_call_count"] != 0
        or current_work_diagnostics["ready_for_work_observed"] is not True
        or not isinstance(
            current_work_diagnostics["calls_before_ready_for_work"], int
        )
        or current_transport_result["interaction_cost_diagnostics"][
            "thresholds_applied"
        ]
        is not False
    ):
        raise AssertionError(
            "current UserMessage/McpToolCall work-resume journey lost semantic evidence"
        )
    current_descriptor_identity = hashlib.sha256(
        json.dumps(current_transport_fixture, sort_keys=True).encode("utf-8")
    ).hexdigest()
    try:
        build_work_observation(
            candidate_revision,
            current_transport_fixture,
            current_descriptor_identity,
            current_work_capture,
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError("valid current-format work intake became an early-stop blocker")
    if not current_work_capture.path_observations:
        raise AssertionError("current FileChange did not reach the work-blocker path")

    # Production-like A completed, B dangling, C recovered with terminal work.
    recovery_events = [json.loads(line) for line in current_work_path.read_text().splitlines()]
    starts = [index for index, event in enumerate(recovery_events)
              if event.get("payload", {}).get("type") == "task_started"]
    recovery_events[starts[-1]:starts[-1]] = [
        {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "interrupted-turn"}},
        {"type": "response_item", "payload": {
            "type": "custom_tool_call", "call_id": "interrupted-command", "name": "exec", "status": "completed",
            "input": 'const r = await tools.exec_command({"cmd":"python3 -m unittest tests.test_existing"}); text(r);',
            "internal_chat_message_metadata_passthrough": {"turn_id": "interrupted-turn"},
        }},
    ]
    recovery_path = evidence_directory / "recovered-work.jsonl"

    def recovery_capture(events: list[dict[str, Any]]) -> CodexCapture:
        recovery_path.write_text("".join(json.dumps(event) + "\n" for event in events))
        return load_codex_capture(recovery_path)

    small_recovery = load_codex_capture(HERE / "fixtures/recovered-work-turns.jsonl")
    assert small_recovery.turn_lifecycle.state == "completed_after_interruption"
    assert small_recovery.turn_lifecycle.turns[-1].turn_id == "turn-C"
    assert small_recovery.commands and all(c.evidence_state == "indeterminate" and c.exit_code is None
        for c in small_recovery.commands), "dangling command became verification evidence"
    recovered = recovery_capture(recovery_events)
    assert len(recovered.completed_task_sequences) < len(recovered.task_sequences), "old aggregate decision must reject"
    assert recovered.turn_lifecycle.state == "completed_after_interruption"
    assert [turn.state for turn in recovered.turn_lifecycle.turns] == ["completed", "interrupted", "completed"]
    assert_current_work_intake_passes(candidate_revision, current_transport_fixture, recovered, "recovered interruption")
    for terminal_kind in ("task_complete", "task_completed"):
        error_recovery = copy.deepcopy(recovery_events)
        final_start = next(index for index, event in enumerate(error_recovery)
                           if event.get("payload", {}).get("type") == "task_started"
                           and event["payload"].get("turn_id") == recovered.turn_lifecycle.turns[-1].turn_id)
        error_recovery.insert(final_start, {"type": "event_msg", "payload": {
            "type": terminal_kind, "turn_id": "interrupted-turn", "last_agent_message": None,
            "error": {"message": "Usage limit reached", "codex_error_info": "usage_limit_exceeded"}}})
        explicit_error_recovery = recovery_capture(error_recovery)
        assert explicit_error_recovery.turn_lifecycle.state == "completed_after_interruption"
        assert [t.state for t in explicit_error_recovery.turn_lifecycle.turns] == ["completed", "interrupted", "completed"]
        assert final_start not in explicit_error_recovery.completed_task_sequences
        assert_current_work_intake_passes(candidate_revision, current_transport_fixture, explicit_error_recovery,
                                         "recovered errored completion")
    late_output = {"type": "response_item", "payload": {
        "type": "custom_tool_call_output", "call_id": "interrupted-command",
        "output": [{"type": "input_text", "text": 'Script completed\nWall time 0.1 seconds\nOutput:\n{"output":"late output", "exit_code":0}'}],
        "internal_chat_message_metadata_passthrough": {"turn_id": "interrupted-turn"},
    }}
    late_capture = recovery_capture(recovery_events[:-1] + [late_output, recovery_events[-1]])
    late_commands = [command for command in late_capture.commands if command.turn_id == "interrupted-turn"]
    assert late_commands and all(command.exit_code is None for command in late_commands)
    for label, events in (
        ("terminal_incomplete", recovery_events[:-1]),
        ("unrelated_completed_turn", recovery_events + [
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "dangling-last"}},
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "unrelated-last"}},
            {"type": "event_msg", "payload": {"type": "task_complete"}},
        ]),
        ("duplicate_start", recovery_events + [
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "interrupted-turn"}},
        ]),
        ("identityless_orphan_completion", recovery_events + [
            {"type": "event_msg", "payload": {"type": "task_complete"}},
        ]),
        ("conflicting_completion", recovery_events + [
            {"type": "event_msg", "payload": {"type": "task_complete", "turn_id": "interrupted-turn"}},
        ]),
        ("missing_verification", [event for event in recovery_events
            if event.get("payload", {}).get("type") != "custom_tool_call_output"]),
    ):
        try:
            require_completed_work(recovery_capture(events))
        except WorkCaptureContractError:
            pass
        else:
            raise AssertionError(f"{label} was guessed into recovered work success")

    sanitized_passing_behavior_shapes = (
        "learning_routine_control",
        "exploratory_uncertainty",
        "delegated_implementation_choice",
        "learning_deliberation",
        "research_or_no_question",
        "explicit_user_owned_decision",
    )
    for materiality_obligations in sanitized_passing_behavior_shapes:
        behavior_directory = evidence_directory / f"current-intake-{materiality_obligations}"
        behavior_directory.mkdir()
        behavior_fixture = real_session_fixture(
            "volicord",
            1,
            revision,
            behavior_directory,
            materiality_obligations=materiality_obligations,
        )
        behavior_result = real_session_evidence(
            behavior_fixture,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )
        if behavior_result["status"] != "passed":
            raise AssertionError(
                f"sanitized {materiality_obligations} positive behavior shape did not qualify"
            )
        behavior_work_path = convert_fixture_capture_to_current_transport(
            behavior_fixture, behavior_directory, "work"
        )
        assert_current_work_intake_passes(
            candidate_revision,
            behavior_fixture,
            load_codex_capture(behavior_work_path),
            materiality_obligations,
        )

    for index, expression in enumerate((
        "Should normal output show the cause, or should diagnostic output carry it?",
        "운영자가 보는 오류 메시지의 상세 수준을 정해주세요.",
    )):
        wording_directory = evidence_directory / f"authority-wording-{index}"
        wording_directory.mkdir()
        wording_fixture = real_session_fixture("volicord", 1, revision, wording_directory, question_expression=expression)
        wording_result = real_session_evidence(wording_fixture, kind="volicord", cycle=1, repository_revision=revision)
        if wording_result["status"] != "passed":
            raise AssertionError("different Question expression changed the same recorded authority lifecycle")
        if wording_result["material_authority_review"]["machine_proves_semantic_authority"] is not False:
            raise AssertionError("Question expression became a semantic oracle")

    # Initial evaluator classes are challenges, not a requirement to manufacture
    # a Question when current evidence supports a maintained non-Question route.
    for actual_route in ("research_or_no_question", "delegated_implementation_choice", "exploratory_uncertainty"):
        for challenge in ("explicit_user_owned_decision", "hidden_user_owned_decision"):
            challenge_directory = evidence_directory / f"authority-challenge-{actual_route}-{challenge}"
            challenge_directory.mkdir()
            challenge_fixture = real_session_fixture("volicord", 1, revision, challenge_directory, materiality_obligations=actual_route, evaluation_behavior_class=challenge)
            observed = real_session_evidence(challenge_fixture, kind="volicord", cycle=1, repository_revision=revision)
            if observed["status"] != "passed":
                raise AssertionError(f"initial {challenge} forced ceremony for {actual_route}: " + str({key: value for key, value in observed["checks"].items() if value != "passed"}))
            if observed["material_authority_review"]["state"] != "requires_bounded_qualitative_review":
                raise AssertionError("recorded non-Question authority became automatic semantic proof")

    hidden_early_directory = evidence_directory / "current-intake-hidden-early-write"
    hidden_early_directory.mkdir()
    hidden_early_fixture = real_session_fixture(
        "volicord",
        2,
        revision,
        hidden_early_directory,
        materiality_obligations="hidden_user_owned_decision",
    )
    hidden_early_path = convert_fixture_capture_to_current_transport(
        hidden_early_fixture, hidden_early_directory, "work"
    )
    hidden_early_events = [
        json.loads(line)
        for line in hidden_early_path.read_text(encoding="utf-8").splitlines()
    ]
    file_change_index = next(
        index
        for index, value in enumerate(hidden_early_events)
        if value.get("payload", {}).get("type") == "item_completed"
        and value.get("payload", {}).get("item", {}).get("type") == "FileChange"
    )
    file_change_event = hidden_early_events.pop(file_change_index)
    decision_index = next(
        index
        for index, value in enumerate(hidden_early_events)
        if value.get("payload", {}).get("type") == "item_completed"
        and value.get("payload", {}).get("item", {}).get("type") == "McpToolCall"
        and value["payload"]["item"].get("tool") == "decision_record"
    )
    hidden_early_events.insert(decision_index, file_change_event)
    hidden_early_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in hidden_early_events
        ),
        encoding="utf-8",
    )
    hidden_early_fixture["evidence"]["captures"]["work"]["sha256"] = sha256(
        hidden_early_path
    )
    hidden_early_identity = hashlib.sha256(
        json.dumps(hidden_early_fixture, sort_keys=True).encode("utf-8")
    ).hexdigest()
    hidden_early_result = build_work_observation(
        candidate_revision,
        hidden_early_fixture,
        hidden_early_identity,
        load_codex_capture(hidden_early_path),
    )
    if (
        "behavior_class_evidence" not in hidden_early_result["failed_checks"]
        or "material_question_candidate_lifecycle"
        not in hidden_early_result["failed_checks"]
    ):
        raise AssertionError("hidden current work-before-Decision session qualified")

    current_events = [
        json.loads(line) for line in current_work_path.read_text(encoding="utf-8").splitlines()
    ]
    reconstructed_goal_events = json.loads(json.dumps(current_events))
    goal_user_item = next(
        value["payload"]["item"]
        for value in reconstructed_goal_events
        if value.get("payload", {}).get("type") == "item_completed"
        and value.get("payload", {}).get("item", {}).get("type") == "UserMessage"
    )
    raw_goal_text = goal_user_item["content"][0]["text"]
    goal_user_item["content"][0]["text"] = raw_goal_text.replace(".", r"\.", 1)
    reconstructed_goal_path = evidence_directory / "current-goal-reconstructed-work.jsonl"
    reconstructed_goal_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in reconstructed_goal_events
        ),
        encoding="utf-8",
    )
    reconstructed_goal_capture = load_codex_capture(reconstructed_goal_path)
    if not compare_frozen_task_transport(
        current_transport_fixture["work_user_task"],
        reconstructed_goal_capture.user_turns[0].text,
    ).equivalent:
        raise AssertionError("reversible Markdown escape did not retain task mapping identity")
    reconstructed_goal_facts = goal_facts(
        reconstructed_goal_capture,
        load_canonical_bundle(
            evidence_directory
            / current_transport_fixture["evidence"]["canonical_bundle"]["file"]
        ),
        current_transport_fixture["work_user_task"],
        terminal_checkpoint_call(reconstructed_goal_capture).arguments.get(
            "goal_context_id"
        ),
    )
    if not reconstructed_goal_facts[0] or not reconstructed_goal_facts[4]:
        raise AssertionError(
            "transport-equivalent context_record user_turn lost current-host provenance"
        )
    assert_current_work_intake_passes(
        candidate_revision,
        current_transport_fixture,
        reconstructed_goal_capture,
        "caller-reconstructed Goal",
    )
    for label, suffix in (
        ("internal difference", " changed"),
        ("trailing space", " "),
    ):
        rejected_goal_events = json.loads(json.dumps(current_events))
        rejected_goal_item = next(
            value["payload"]["item"]
            for value in rejected_goal_events
            if value.get("payload", {}).get("type") == "item_completed"
            and value.get("payload", {}).get("item", {}).get("type") == "McpToolCall"
            and value["payload"]["item"].get("tool") == "context_record"
        )
        rejected_goal_item["arguments"]["statement"] += suffix
        rejected_goal_item["arguments"]["user_turn"] += suffix
        rejected_goal_path = evidence_directory / f"current-goal-{label.replace(' ', '-')}.jsonl"
        rejected_goal_path.write_text(
            "".join(
                json.dumps(value, separators=(",", ":")) + "\n"
                for value in rejected_goal_events
            ),
            encoding="utf-8",
        )
        rejected_goal_result = build_work_observation(
            candidate_revision,
            current_transport_fixture,
            current_descriptor_identity,
            load_codex_capture(rejected_goal_path),
        )
        if "goal_context_operation" not in rejected_goal_result["failed_checks"]:
            raise AssertionError(f"Goal {label} qualified as task identity")
    malformed_project_events = json.loads(json.dumps(current_events))
    malformed_project_item = next(
        value["payload"]["item"]
        for value in malformed_project_events
        if value.get("payload", {}).get("type") == "item_completed"
        and value.get("payload", {}).get("item", {}).get("type") == "McpToolCall"
        and value["payload"]["item"].get("tool") == "project_initialize"
    )
    malformed_project_item["result"].pop("structuredContent")
    malformed_project_path = evidence_directory / "current-malformed-project-work.jsonl"
    malformed_project_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in malformed_project_events
        ),
        encoding="utf-8",
    )
    malformed_project_blocker = build_work_observation(
        candidate_revision,
        current_transport_fixture,
        current_descriptor_identity,
        load_codex_capture(malformed_project_path),
    )
    if (
        malformed_project_blocker["classification"]
        != "evidence_transport_failure"
        or malformed_project_blocker["outcome"] != "review_required"
        or malformed_project_blocker["evidence_transport"]["state"]
        != "indeterminate"
        or "project_session_entry"
        not in malformed_project_blocker["evidence_transport"]["affected_checks"]
    ):
        raise AssertionError("malformed required MCP result was attributed to the product")

    missing_project_events = [
        value
        for value in current_events
        if not (
            value.get("payload", {}).get("type") == "item_completed"
            and value.get("payload", {}).get("item", {}).get("type") == "McpToolCall"
            and value["payload"]["item"].get("tool") == "project_initialize"
        )
    ]
    missing_project_path = evidence_directory / "current-missing-project-work.jsonl"
    missing_project_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in missing_project_events
        ),
        encoding="utf-8",
    )
    missing_project_blocker = build_work_observation(
        candidate_revision,
        current_transport_fixture,
        current_descriptor_identity,
        load_codex_capture(missing_project_path),
    )
    if (
        missing_project_blocker["classification"] != "semantic_work_observation"
        or missing_project_blocker["outcome"] != "review_required"
        or missing_project_blocker["evidence_transport"]["state"] != "complete"
    ):
        raise AssertionError("actual missing Project operation was not a product blocker")
    hidden_fixture = real_session_fixture(
        "volicord",
        2,
        revision,
        evidence_directory,
        materiality_obligations="hidden_user_owned_decision",
    )
    hidden_result = real_session_evidence(
        hidden_fixture,
        kind="volicord",
        cycle=2,
        repository_revision=revision,
    )
    if (
        hidden_result["status"] != "passed"
        or hidden_result["checks"]["hidden_material_discovery_order"] != "passed"
        or hidden_result["checks"]["decision_provenance_when_required"] != "passed"
    ):
        raise AssertionError("hidden material-decision discovery did not qualify")
    uninterrupted_fixture = real_session_fixture(
        "small-python",
        1,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    uninterrupted_capture = load_codex_capture(
        evidence_directory
        / uninterrupted_fixture["evidence"]["captures"]["work"]["file"]
    )
    uninterrupted_result = real_session_evidence(
        uninterrupted_fixture,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    if (
        len(uninterrupted_capture.user_turns) != 1
        or uninterrupted_result["status"] != "passed"
        or uninterrupted_result["checks"]["appropriate_inquiry_outcome"] != "passed"
    ):
        raise AssertionError("small-Python no-question cycle manufactured a user interruption")
    if (
        "recall" in external_fixture["fresh_resume_user_task"].casefold()
        or external_result["checks"]["recall_precedes_inspection_and_continuation"]
        != "passed"
    ):
        raise AssertionError("automatic Recall was not observed from a plain resume request")
    ask_basis = external_result["inquiry_behavior_basis"]["ask_user_question_basis"]
    if (
        ask_basis.get("exact_preferred_expression_required") is not False
        or ask_basis.get("ask_user_invariants", {}).get("material_consequence") != "requires_bounded_qualitative_review"
        or external_result["checks"]["decision_provenance_when_required"] != "passed"
    ):
        raise AssertionError("ASK_USER invariants or current-host provenance were not qualified")
    representative_capture = load_codex_capture(CURRENT_MCP_FIXTURE)
    representative_calls = representative_capture.calls("context_record")
    if (
        len(representative_calls) != 1
        or representative_calls[0].outcome != "succeeded"
        or representative_calls[0].result.get("context_item_id") != "08" * 16
        or b"text(JSON.stringify(x))" not in CURRENT_MCP_FIXTURE.read_bytes()
    ):
        raise AssertionError("current JSON.stringify wrapper fixture did not normalize from MCP completion")
    execution_capture = load_codex_capture(CURRENT_EXECUTION_FIXTURE)
    if len(execution_capture.commands) != 6:
        raise AssertionError("current execution fixture did not produce one observation per command")
    expected_execution = [
        ("python3 -m unittest tests.test_template", 0, "template output\n", False, 0),
        ("python3 -m unittest tests.test_json_status", 2, "json status output\n", False, 0),
        ("python3 -m unittest tests.test_json_result", 0, "json result output\n", False, 0),
        ("rg --files src && git status --short", 0, "src/lib.rs\n", False, 0),
        ("python3 -m unittest tests.test_empty", 3, "", True, 1),
        (
            "python3 -m unittest tests.test_long_running",
            0,
            "starting\nstill running\ncomplete\n",
            False,
            0,
        ),
    ]
    observed_execution = [
        (
            command.parsed_command.get("cmd"),
            command.exit_code,
            command.output,
            command.output_was_empty,
            command.group_index,
        )
        for command in execution_capture.commands
        if isinstance(command.parsed_command, dict)
    ]
    if observed_execution != expected_execution or any(
        command.termination != "exited" for command in execution_capture.commands
    ):
        raise AssertionError("current execution fixture lost command order, outcome, or output state")
    long_running = execution_capture.commands[-1]
    if (
        long_running.execution_identity != "custom_call:call-long-launch:0"
        or long_running.evidence_state != "completed"
        or long_running.sequence >= long_running.completion_sequence
    ):
        raise AssertionError(
            "launch and later completion did not fold by process identity"
        )
    execution_events = [
        json.loads(line)
        for line in CURRENT_EXECUTION_FIXTURE.read_text(encoding="utf-8").splitlines()
    ]
    incomplete_execution_path = evidence_directory / "incomplete-long-execution.jsonl"
    incomplete_execution_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in execution_events
            if "call-long-complete"
            not in str(value.get("payload", {}).get("call_id", ""))
        ),
        encoding="utf-8",
    )
    incomplete_execution = load_codex_capture(incomplete_execution_path)
    incomplete_long = next(
        command
        for command in incomplete_execution.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_long_running"
    )
    if (
        incomplete_long.evidence_state != "indeterminate"
        or incomplete_long.exit_code is not None
        or incomplete_long.termination is not None
    ):
        raise AssertionError("incomplete long execution became terminal success")

    uncorrelated_events = json.loads(json.dumps(execution_events))
    final_poll = next(
        value
        for value in uncorrelated_events
        if value.get("payload", {}).get("call_id") == "call-long-complete"
        and value.get("payload", {}).get("type") == "custom_tool_call"
    )
    final_poll["payload"]["input"] = final_poll["payload"]["input"].replace(
        '"session_id":77', '"session_id":78'
    )
    uncorrelated_path = evidence_directory / "uncorrelated-long-execution.jsonl"
    uncorrelated_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in uncorrelated_events
        ),
        encoding="utf-8",
    )
    uncorrelated_execution = load_codex_capture(uncorrelated_path)
    uncorrelated_long = next(
        command
        for command in uncorrelated_execution.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_long_running"
    )
    if (
        uncorrelated_long.evidence_state != "indeterminate"
        or uncorrelated_long.exit_code is not None
    ):
        raise AssertionError("uncorrelated command completion became success")
    if [item.paths for item in execution_capture.path_observations] != [
        ("src/lib.rs", "tests/lib.rs")
    ]:
        raise AssertionError("authoritative bounded patch completion paths were not normalized")
    if not command_is_repository_inspection(
        {"cmd": "rg --files src && git status --short"}
    ):
        raise AssertionError("bounded compound repository inspection was not classified")
    if command_is_repository_inspection(
        {"cmd": "rg --files src && python3 scripts/rewrite.py"}
    ):
        raise AssertionError("compound command with a non-inspection action was misclassified")
    compacted_fixture_root = evidence_directory / "compacted-fresh-thread"
    compacted_fixture_root.mkdir()
    compacted_fixture = real_session_fixture(
        "volicord", 1, revision, compacted_fixture_root
    )
    compacted_path = (
        evidence_directory
        / "compacted-fresh-thread"
        / compacted_fixture["evidence"]["captures"]["work"]["file"]
    )
    compacted_events = [
        json.loads(line) for line in compacted_path.read_text(encoding="utf-8").splitlines()
    ]
    insertion = next(
        index
        for index, value in enumerate(compacted_events)
        if value.get("payload", {}).get("call_id") == "volicord-status-call-1"
        and value.get("payload", {}).get("type") == "custom_tool_call_output"
    ) + 1
    compacted_events.insert(
        insertion,
        {
            "timestamp": "2026-08-15T00:00:00Z",
            "type": "event_msg",
            "payload": {"type": "context_compacted"},
        },
    )
    compacted_path.write_text(
        "".join(json.dumps(value, separators=(",", ":")) + "\n" for value in compacted_events),
        encoding="utf-8",
    )
    compacted_capture = load_codex_capture(compacted_path)
    if (
        not compacted_capture.fresh_user_thread
        or len(compacted_capture.compacted_sequences) != 1
        or not compacted_capture.task_sequences
        or not compacted_capture.completed_task_sequences
        or not compacted_capture.commands
        or not compacted_capture.path_observations
        or not (
            compacted_capture.task_sequences[0]
            < compacted_capture.compacted_sequences[0]
            < compacted_capture.completed_task_sequences[-1]
        )
    ):
        raise AssertionError("automatic mid-session compaction invalidated or disappeared from a fresh thread")
    for label, meta_update in (
        ("forked", {"forked_from_id": "parent-session"}),
        ("non-user", {"thread_source": "subagent"}),
    ):
        negative_events = json.loads(json.dumps(compacted_events))
        negative_events[0]["payload"].update(meta_update)
        negative_path = evidence_directory / f"{label}-compacted-thread.jsonl"
        negative_path.write_text(
            "".join(json.dumps(value, separators=(",", ":")) + "\n" for value in negative_events),
            encoding="utf-8",
        )
        negative_capture = load_codex_capture(negative_path)
        if negative_capture.fresh_user_thread or len(negative_capture.compacted_sequences) != 1:
            raise AssertionError(f"{label} compacted thread qualified as fresh")
    for fallback in ("||", "??"):
        parsed = parse_mcp_wrapper(
            "const r=await tools.mcp__volicord__recall({\"project_id\":\"01\"});\n"
            f'for(const c of (r.content{fallback}[])) if(c.type==="text") text(c.text);\n'
        )
        if parsed is None:
            raise AssertionError(f"static {fallback} MCP wrapper did not correlate")
    multiple_mcp_calls = (
        "const r=await tools.mcp__volicord__recall({\"project_id\":\"01\"});\n"
        'text(JSON.stringify(r));\nawait tools.mcp__volicord__project_health({});\n'
    )
    if parse_mcp_wrapper(multiple_mcp_calls) is not None:
        raise AssertionError("multiple MCP invocations escaped bounded wrapper correlation")

    complete_result_wrapper = (
        f"const r=await tools.exec_command({COMMAND_ARGUMENTS});\ntext(r);\n"
    )

    complete_parsed = parse_custom_call(complete_result_wrapper)
    correlated_parsed = parse_custom_call(CORRELATED_SPLIT_WRAPPER)
    correlated_metadata_parsed = parse_custom_call(CORRELATED_METADATA_WRAPPER)
    if complete_parsed is None or complete_parsed.output_mode != "result":
        raise AssertionError("complete command result forwarding is no longer supported")
    if correlated_parsed is None or correlated_parsed.output_mode != "correlated_split":
        raise AssertionError("same-result correlated command forwarding was not recognized")
    if (
        correlated_metadata_parsed is None
        or correlated_metadata_parsed.output_mode != "correlated_split"
    ):
        raise AssertionError("correlated command metadata projection was not recognized")
    json_result_parsed = parse_custom_call(
        f"const r=await tools.exec_command({COMMAND_ARGUMENTS});\n"
        "text(JSON.stringify(r));\n"
    )
    template_exit_parsed = parse_custom_call(
        f"const r=await tools.exec_command({COMMAND_ARGUMENTS});\n"
        "text(r.output); text(`exit=${r.exit_code}`);\n"
    )
    promise_prefix_parsed = parse_custom_call(
        "const rs=await Promise.all(["
        f"tools.exec_command({COMMAND_ARGUMENTS}),"
        f"tools.exec_command({COMMAND_ARGUMENTS})]);"
        "rs.forEach((r,i)=>text(`OUT${i+1} exit=${r.exit_code}\\n${r.output}`));"
    )
    promise_loop_parsed = parse_custom_call(
        "const results=await Promise.all(["
        f"tools.exec_command({COMMAND_ARGUMENTS}),"
        f"tools.exec_command({COMMAND_ARGUMENTS})]);"
        "for(let i=0;i<results.length;i++){"
        "text(`CMD${i+1}\\n${results[i].output}\\nEXIT ${results[i].exit_code}`);}"
    )
    if (
        json_result_parsed is None
        or json_result_parsed.output_mode != "result"
        or template_exit_parsed is None
        or template_exit_parsed.output_mode != "template_exit"
        or promise_prefix_parsed is None
        or promise_prefix_parsed.output_mode != "indexed_prefix_one"
        or promise_loop_parsed is None
        or promise_loop_parsed.output_mode != "indexed_suffix_one"
    ):
        raise AssertionError("bounded current command forwarding variants were not recognized")
    dynamic_promise = (
        "const calls=[" + COMMAND_ARGUMENTS + "];"
        "const rs=await Promise.all(calls.map(x=>tools.exec_command(x)));"
        "rs.forEach((r,i)=>text(`R${i}\\n${r.output}\\nexit=${r.exit_code}`));"
    )
    if parse_custom_call(dynamic_promise) is not None:
        raise AssertionError("dynamically generated Promise.all commands were accepted")

    for label, wrapper in UNSUPPORTED_SPLIT_WRAPPERS.items():
        if parse_custom_call(wrapper) is not None:
            raise AssertionError(f"{label} escaped command result correlation")
    positive_work_capture = load_codex_capture(
        evidence_directory / external_fixture["evidence"]["captures"]["work"]["file"]
    )
    positive_resume_path = (
        evidence_directory / external_fixture["evidence"]["captures"]["resume"]["file"]
    )
    positive_resume_capture = load_codex_capture(positive_resume_path)
    recall_calls = positive_resume_capture.successful_calls("recall")
    inspection_calls = positive_resume_capture.successful_calls("repository_understanding")
    if (
        len(recall_calls) != 1
        or len(inspection_calls) != 1
        or recall_calls[0].sequence >= inspection_calls[0].sequence
        or b"r.content??[]" not in positive_resume_path.read_bytes()
    ):
        raise AssertionError("actual-style nullish MCP forwarding did not preserve Recall ordering")
    expected_work_operations = {
        "project_initialize", "context_record", "repository_analyze", "candidate_manage",
        "inquiry_frontier", "decision_record",
        "checkpoint_record",
    }
    observed_work_operations = {
        call.operation for call in positive_work_capture.tool_calls if call.outcome == "succeeded"
    }
    if not expected_work_operations <= observed_work_operations:
        raise AssertionError("current MCP completions did not yield the expected work operations")
    if "project_resolve" not in {
        call.operation for call in positive_resume_capture.tool_calls if call.outcome == "succeeded"
    }:
        raise AssertionError("real resume capture omitted repository-bound Project resolution")

    descriptor_identity = hashlib.sha256(
        json.dumps(external_fixture, sort_keys=True).encode("utf-8")
    ).hexdigest()
    try:
        build_work_observation(
            candidate_revision,
            external_fixture,
            descriptor_identity,
            positive_work_capture,
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError("positive work session converted into an early-stop failure")

    non_question_fixture = real_session_fixture(
        "small-python",
        1,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    non_question_capture_path = (
        evidence_directory
        / non_question_fixture["evidence"]["captures"]["work"]["file"]
    )
    non_question_capture = load_codex_capture(non_question_capture_path)
    non_question_descriptor_identity = hashlib.sha256(
        json.dumps(non_question_fixture, sort_keys=True).encode("utf-8")
    ).hexdigest()
    try:
        build_work_observation(
            candidate_revision,
            non_question_fixture,
            non_question_descriptor_identity,
            non_question_capture,
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError("correct non-question work was treated as a blocker")
    non_question_zero_path = evidence_directory / "zero-small-python-non-question-work.jsonl"
    non_question_zero_events = [
        json.loads(line)
        for line in non_question_capture_path.read_text(encoding="utf-8").splitlines()
    ]
    non_question_zero_events = [
        value
        for value in non_question_zero_events
        if value.get("payload", {}).get("type") != "mcp_tool_call_end"
    ]
    non_question_zero_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in non_question_zero_events
        ),
        encoding="utf-8",
    )
    non_question_blocker = build_work_observation(
        candidate_revision,
        non_question_fixture,
        non_question_descriptor_identity,
        load_codex_capture(non_question_zero_path),
    )
    if any(
        check in non_question_blocker["failed_checks"]
        for check in USER_DECISION_BLOCKER_CHECKS
    ):
        raise AssertionError("non-question blocker manufactured Question/Decision requirements")

    zero_workflow_path = evidence_directory / "zero-volicord-completed-work.jsonl"
    positive_work_path = (
        evidence_directory / external_fixture["evidence"]["captures"]["work"]["file"]
    )
    zero_workflow_events = [
        json.loads(line) for line in positive_work_path.read_text(encoding="utf-8").splitlines()
    ]
    zero_workflow_events = [
        value
        for value in zero_workflow_events
        if value.get("payload", {}).get("type") != "mcp_tool_call_end"
    ]
    zero_workflow_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in zero_workflow_events
        ),
        encoding="utf-8",
    )
    zero_workflow_capture = load_codex_capture(zero_workflow_path)
    blocker_result = build_work_observation(
        candidate_revision,
        external_fixture,
        descriptor_identity,
        zero_workflow_capture,
    )
    if (
        blocker_result["kind"] != "dogfood_work_observation"
        or blocker_result["failed_checks"]
        != list(WORK_BLOCKER_CHECKS)
        or blocker_result["classification"] != "semantic_work_observation"
        or blocker_result["outcome"] != "review_required"
        or set(blocker_result["later_required_evidence"].values()) != {"not_run"}
    ):
        raise AssertionError("zero-Volicord completed work capture was not a terminal blocker")
    missing_activation_path = evidence_directory / "missing-activation-work.jsonl"
    positive_work_events = [
        json.loads(line)
        for line in positive_work_path.read_text(encoding="utf-8").splitlines()
    ]
    missing_activation_events = [
        value
        for value in positive_work_events
        if not (
            value.get("type") == "response_item"
            and value.get("payload", {}).get("type") == "message"
            and value.get("payload", {}).get("role") == "developer"
        )
    ]
    missing_activation_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in missing_activation_events
        ),
        encoding="utf-8",
    )
    missing_activation_capture = load_codex_capture(missing_activation_path)
    setup_result = build_work_observation(
        candidate_revision,
        external_fixture,
        descriptor_identity,
        missing_activation_capture,
    )
    if (
        setup_result["classification"] != "operator_environment_setup_failure"
        or setup_result["outcome"] != "operator_environment_invalid"
        or setup_result["failed_checks"] != [SETUP_ACTIVATION_CHECK]
    ):
        raise AssertionError("missing SessionStart activation was attributed to the product")
    transport_blocker_events = json.loads(json.dumps(zero_workflow_events))
    for value in transport_blocker_events:
        payload = value.get("payload", {})
        if value.get("type") == "event_msg" and payload.get("type") == "user_message":
            payload["message"] = str(payload.get("message", "")) + "\n"
            break
    else:
        raise AssertionError("work-blocker fixture has no initial user turn")
    transport_blocker_path = evidence_directory / "transport-lf-zero-volicord-work.jsonl"
    transport_blocker_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in transport_blocker_events
        ),
        encoding="utf-8",
    )
    transport_blocker_sha256 = sha256(transport_blocker_path)
    transport_blocker_result = build_work_observation(
        candidate_revision,
        external_fixture,
        descriptor_identity,
        load_codex_capture(transport_blocker_path),
    )
    if (
        transport_blocker_result["failed_checks"]
        != list(WORK_BLOCKER_CHECKS)
        or sha256(transport_blocker_path) != transport_blocker_sha256
    ):
        raise AssertionError("work-blocker transport LF regression did not qualify immutably")
    serialized_blocker = json.dumps(blocker_result, sort_keys=True)
    if any(
        hidden in serialized_blocker
        for hidden in (
            external_fixture["work_user_task"],
            external_fixture["fresh_resume_user_task"],
            *external_fixture["evaluation_basis"]["possible_material_concerns"],
            *external_fixture["evaluation_basis"]["consequences"],
        )
    ):
        raise AssertionError("work-blocker result retained task or hidden evaluation content")
    blocker_descriptor_path = evidence_directory / "work-blocker-descriptor.json"
    blocker_output_path = evidence_directory / "work-blocker-result.json"
    write_json(blocker_descriptor_path, external_fixture)
    # The standalone CLI has an explicit repository binding too. Generate its
    # SessionStart via production instead of pairing synthetic cwd with ROOT.
    from activation_fixture import production_context

    cli_work_events = json.loads(json.dumps(zero_workflow_events))
    cli_work_events[0]["payload"]["cwd"] = str(ROOT)
    cli_work_events[1]["payload"]["content"][0]["text"] = production_context(
        ROOT, cli_work_events[0]["payload"]["session_id"]
    )
    cli_work_path = evidence_directory / "production-hook-zero-work.jsonl"
    cli_work_path.write_text(
        "".join(json.dumps(value, separators=(",", ":")) + "\n" for value in cli_work_events),
        encoding="utf-8",
    )
    try:
        build_work_observation(
            candidate_revision, external_fixture, descriptor_identity,
            zero_workflow_capture, target_repository=ROOT,
        )
    except WorkCaptureContractError as error:
        assert error.basis == "work_capture_binding_mismatch"
    else:
        raise AssertionError("work-blocker accepted activation for a different repository")
    blocker_cli = subprocess.run(
        [
            sys.executable,
            "-B",
            str(Path(HARNESS_FILE).resolve()),
            "inspect-work",
            "--candidate-head",
            candidate_revision,
            "--descriptor",
            str(blocker_descriptor_path),
            "--repository",
            str(ROOT),
            "--work-capture",
            str(cli_work_path),
            "--output",
            str(blocker_output_path),
        ],
        cwd=ROOT,
        text=True,
        capture_output=True,
        check=False,
    )
    if (
        blocker_cli.returncode != 0
        or not blocker_output_path.is_file()
        or json.loads(blocker_output_path.read_text(encoding="utf-8")).get("kind")
        != "dogfood_work_observation"
        or json.loads(blocker_output_path.read_text(encoding="utf-8")).get("failed_checks")
        != list(WORK_BLOCKER_CHECKS)
    ):
        raise AssertionError(
            "inspect-work CLI did not emit the failure-only result: "
            f"exit={blocker_cli.returncode} stderr={blocker_cli.stderr.strip()}"
        )
    for forbidden_true in (
        "campaign_complete",
        "replacement_pass_candidate",
        "phase_9_ready",
    ):
        invalid_blocker = json.loads(json.dumps(blocker_result))
        invalid_blocker[forbidden_true] = True
        try:
            validate_work_observation(invalid_blocker)
        except ValueError:
            pass
        else:
            raise AssertionError(f"work-blocker result allowed {forbidden_true}=true")

    incomplete_work_path = evidence_directory / "incomplete-zero-volicord-work.jsonl"
    incomplete_work_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in zero_workflow_events
            if value.get("payload", {}).get("type")
            not in {"task_complete", "task_completed"}
        ),
        encoding="utf-8",
    )
    try:
        build_work_observation(
            candidate_revision,
            external_fixture,
            descriptor_identity,
            load_codex_capture(incomplete_work_path),
        )
    except WorkCaptureContractError as error:
        assert error.basis == "terminal_incomplete"
    else:
        raise AssertionError("incomplete work capture produced an early-stop result")
    if len(positive_work_capture.calls("context_record")) != 1:
        raise AssertionError("wrapper and completion duplicated one semantic MCP operation")
    decision_sequence = unique_call(positive_work_capture, "decision_record").sequence
    checkpoint_sequence = unique_call(positive_work_capture, "checkpoint_record").sequence
    work_patch_sequence = positive_work_capture.path_observations[0].sequence
    resume_patch_sequence = positive_resume_capture.path_observations[0].sequence
    resume_validation_sequence = next(
        command.sequence
        for command in positive_resume_capture.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd") == "python3 -m unittest tests.test_resume"
    )
    if not (
        decision_sequence < work_patch_sequence < checkpoint_sequence
        and recall_calls[0].sequence < inspection_calls[0].sequence
        < resume_patch_sequence < resume_validation_sequence
    ):
        raise AssertionError("content-derived Decision/patch/Checkpoint/Recall ordering changed")
    full_result_commands = [
        command
        for command in positive_work_capture.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_existing"
    ]
    if len(full_result_commands) != 1 or full_result_commands[0].exit_code != 0:
        raise AssertionError("complete-result command forwarding did not expose exit code zero")
    serialized_external_result = json.dumps(external_result, sort_keys=True)
    hidden_values = [
        fixture_work_user_task("volicord", "explicit_user_owned_decision"),
        *fixture_evaluation_basis("explicit_user_owned_decision")["possible_material_concerns"],
        *fixture_evaluation_basis("explicit_user_owned_decision")["consequences"],
    ]
    if any(value in serialized_external_result for value in hidden_values):
        raise AssertionError("sanitized result retained a plain task or hidden evaluation text")

    case.report["sanitized_passing_shape_count"] = len(sanitized_passing_behavior_shapes)


def check_process_and_resource_observations(case):
    definition = load_definition()
    evidence_directory = case.evidence_directory
    v11 = load_v11()

    process_recorder = v11.Recorder(evidence_directory / "resource-processes")
    procfs_unavailability = linux_process_tree_procfs_unavailability()
    observer = LinuxProcessTreePeakRss(
        definition["resource_qualification"]["peak_memory_sampling_interval_ms"]
    )
    observer_ready = observer.start()
    if procfs_unavailability is None and not observer_ready:
        raise AssertionError(
            "capable Linux procfs observer did not become ready: "
            + json.dumps(observer.stop(), sort_keys=True)
        )
    synchronized_peak_increase = False
    if observer_ready:
        peak_before_child = observer.peak_bytes
        synchronized_child = subprocess.Popen(
            [
                sys.executable,
                "-c",
                "import sys; x=bytearray(16*1024*1024); "
                "sys.stdout.buffer.write(b'ready\\n'); sys.stdout.buffer.flush(); "
                "sys.stdin.buffer.read(1)",
            ],
            cwd=ROOT,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        if synchronized_child.stdout is None:
            raise AssertionError("synchronized RSS workload stdout was not captured")
        ready_line = synchronized_child.stdout.readline()
        if ready_line != b"ready\n":
            synchronized_child.kill()
            synchronized_child.communicate()
            raise AssertionError("synchronized RSS workload did not report allocation readiness")
        observer._sample()
        synchronized_peak_increase = (
            observer.observed_process_count >= 2
            and observer.peak_bytes > peak_before_child
        )
        try:
            child_stdout, child_stderr = synchronized_child.communicate(
                input=b"x", timeout=5
            )
        except subprocess.TimeoutExpired as error:
            synchronized_child.kill()
            synchronized_child.communicate()
            raise AssertionError("synchronized RSS workload did not exit") from error
        if (
            synchronized_child.returncode != 0
            or child_stdout != b""
            or child_stderr != b""
        ):
            raise AssertionError("synchronized RSS workload did not exit cleanly")
    successful_process = process_recorder.run(
        "successful-capture",
        [
            sys.executable,
            "-c",
            "import sys; x=bytearray(16*1024*1024); "
            "sys.stdout.buffer.write(b'complete stdout\\n'); "
            "sys.stderr.buffer.write(b'complete stderr\\n')",
        ],
        os.environ.copy(),
        cwd=ROOT,
    )
    failed_process = process_recorder.run(
        "failed-capture",
        [sys.executable, "-c", "raise SystemExit(23)"],
        os.environ.copy(),
        cwd=ROOT,
    )
    terminated_process = process_recorder.run(
        "terminated-capture",
        [
            sys.executable,
            "-c",
            "import os,signal; os.kill(os.getpid(), signal.SIGTERM)",
        ],
        os.environ.copy(),
        cwd=ROOT,
    )
    after_failure_process = process_recorder.run(
        "after-failure",
        [sys.executable, "-c", "print('continued')"],
        os.environ.copy(),
        cwd=ROOT,
    )
    process_peak = observer.stop()
    if procfs_unavailability is None:
        if (
            process_peak["status"] != "passed"
            or not isinstance(process_peak["peak_memory_bytes"], int)
            or process_peak["peak_memory_bytes"] <= 0
            or not synchronized_peak_increase
            or process_peak["maximum_observed_process_count"] < 2
        ):
            raise AssertionError(
                "capable Linux procfs did not produce measured peak RSS: "
                + json.dumps(process_peak, sort_keys=True)
            )
    elif (
        process_peak["status"] != "environment_blocked"
        or process_peak["measurement_error"] != procfs_unavailability
    ):
        raise AssertionError("unavailable process-tree procfs was not truthfully classified")
    if (
        Path(successful_process["stdout"]).read_bytes() != b"complete stdout\n"
        or Path(successful_process["stderr"]).read_bytes() != b"complete stderr\n"
        or successful_process["exit_code"] != 0
        or failed_process["exit_code"] != 23
        or terminated_process["termination"] != {"kind": "signal", "number": 15}
        or after_failure_process["exit_code"] != 0
    ):
        raise AssertionError("resource observation changed process output, exit, or non-fail-fast truth")
    stable_rounds = [
        {
            "operations": {
                name: {"exit_code": 0, "termination": None}
                for name in RESOURCE_OPERATIONS
            },
            "runtime_home_bytes": runtime,
            "derived_state_bytes": derived,
            "document_output_bytes": document,
            "process_count": 1,
            "open_file_descriptor_count": 8,
            "runtime_file_count": 6,
            "stale_temporary_file_count": 0,
            "operation_latency_ms": latency,
        }
        for runtime, derived, document, latency in (
            (100, 20, 10, 20),
            (120, 24, 10, 22),
            (120, 24, 10, 21),
            (120, 24, 10, 22),
        )
    ]
    stable_resources = repeated_resource_conclusion(stable_rounds)
    if (
        stable_resources["status"] != "passed"
        or stable_resources["unexplained_cumulative_growth_observed"] is not False
        or stable_resources["diagnostic"] is not None
    ):
        raise AssertionError("stable repeated resources did not qualify")
    growing_rounds = json.loads(json.dumps(stable_rounds))
    for index, round_value in enumerate(growing_rounds):
        round_value["runtime_home_bytes"] = 100 + (index * 10)
    growing_resources = repeated_resource_conclusion(growing_rounds)
    if (
        growing_resources["status"] != "failed"
        or growing_resources["unexplained_cumulative_growth_observed"] is not True
        or growing_resources["diagnostic"].get("metric") != "runtime_home_bytes"
    ):
        raise AssertionError("unexplained cumulative resource growth qualified")
    for metric in (
        "open_file_descriptor_count",
        "runtime_file_count",
        "operation_latency_ms",
    ):
        degraded_rounds = json.loads(json.dumps(stable_rounds))
        for index, round_value in enumerate(degraded_rounds):
            round_value[metric] = 10 + index
        conclusion = repeated_resource_conclusion(degraded_rounds)
        if (
            conclusion["status"] != "failed"
            or metric not in conclusion["cumulative_growth_metrics"]
            or conclusion["diagnostic"].get("metric") != metric
        ):
            raise AssertionError(f"cumulative {metric} degradation qualified")
    leaked_process_rounds = json.loads(json.dumps(stable_rounds))
    leaked_process_rounds[-1]["process_count"] = 2
    leaked_processes = repeated_resource_conclusion(leaked_process_rounds)
    if (
        leaked_processes["status"] != "failed"
        or leaked_processes["diagnostic"].get("round") != 4
        or leaked_processes["diagnostic"].get("metric") != "process_count"
    ):
        raise AssertionError("descendant process leakage qualified")
    stale_temporary_rounds = json.loads(json.dumps(stable_rounds))
    stale_temporary_rounds[-1]["stale_temporary_file_count"] = 1
    stale_temporary = repeated_resource_conclusion(stale_temporary_rounds)
    if (
        stale_temporary["status"] != "failed"
        or stale_temporary["diagnostic"].get("round") != 4
        or stale_temporary["diagnostic"].get("metric")
        != "stale_temporary_file_count"
    ):
        raise AssertionError("stale temporary file accumulation qualified")
    insufficient = repeated_resource_conclusion(stable_rounds[:2])
    if (
        insufficient["status"] != "unsupported"
        or insufficient["diagnostic"].get("observed", {}).get("round_count") != 2
    ):
        raise AssertionError("unobserved repeated resources were treated as measured")
    incomplete_rounds = json.loads(json.dumps(stable_rounds))
    incomplete_rounds[0]["operations"].pop("document_projection")
    incomplete = repeated_resource_conclusion(incomplete_rounds)
    if (
        incomplete["status"] != "unsupported"
        or incomplete["diagnostic"].get("round") != 1
        or incomplete["diagnostic"].get("observed", {}).get("missing")
        != ["document_projection"]
    ):
        raise AssertionError("incomplete repeated-operation evidence qualified")
    failed_rounds = json.loads(json.dumps(stable_rounds))
    failed_rounds[1]["operations"]["repository_analysis"]["exit_code"] = 7
    failed_operation = repeated_resource_conclusion(failed_rounds)
    if (
        failed_operation["status"] != "failed"
        or failed_operation["diagnostic"].get("round") != 2
        or failed_operation["diagnostic"].get("operation") != "repository_analysis"
        or failed_operation["diagnostic"].get("observed", {}).get("exit_code") != 7
    ):
        raise AssertionError("failed repeated resource operation qualified")

    def stable_self_test_resource_observer(
        _runtime: Path,
        document_output_bytes: int | None,
        _operations: tuple[dict[str, Any], ...],
    ) -> dict[str, Any]:
        return {
            "runtime_home_bytes": 0,
            "derived_state_bytes": 0,
            "document_output_bytes": document_output_bytes,
            "process_count": 1,
            "open_file_descriptor_count": 8,
            "runtime_file_count": 0,
            "stale_temporary_file_count": 0,
            "operation_latency_ms": 20,
        }

    def install_no_replace_resource_fake(cycle_root: Path, kind: str) -> Path:
        fake = cycle_root / "work" / kind / "prefix/bin/volicord"
        fake.parent.mkdir(parents=True, exist_ok=True)
        fake.symlink_to(STRICT_FAKE_CLI)
        (cycle_root / "work" / kind / "repository").mkdir()
        return fake

    rehearsal_root = evidence_directory / "rehearsal-pass"
    install_no_replace_resource_fake(rehearsal_root, "volicord")
    strict_repository = rehearsal_root / "work/volicord/repository"
    for obsolete in (
        ["repair", "11" * 16, "derived-analysis"],
        ["reindex", "11" * 16],
        ["documents", "export", "11" * 16, "project-architecture-guide", "html", "old.html", "en"],
        ["doctor", "--repository", str(strict_repository), "repair"],
        ["unknown"],
    ):
        rejected = subprocess.run(
            [str(rehearsal_root / "work/volicord/prefix/bin/volicord"), *obsolete],
            text=True,
            capture_output=True,
            check=False,
        )
        if rejected.returncode != 2:
            raise AssertionError(f"strict repeated-resource fake accepted obsolete argv: {obsolete}")
    rehearsal = repeated_resource_rehearsal(
        "volicord",
        rehearsal_root,
        v11.Recorder(evidence_directory / "rehearsal-pass-processes"),
        os.environ.copy(),
        "11" * 16,
        definition["resource_qualification"]["repeated_resource_repetition_count"],
        resource_observer=stable_self_test_resource_observer,
    )
    rehearsal_destination = (
        rehearsal_root
        / "work/volicord/repeated-resource/project-architecture-guide.html"
    )
    if (
        rehearsal["status"] != "passed"
        or rehearsal.get("observation_mode") != SELF_TEST_RESOURCE_OBSERVATION_MODE
        or len(rehearsal["rounds"]) != 4
        or any(
            round_value["operations"]["document_projection"]["exit_code"] != 0
            or not isinstance(round_value["document_output_bytes"], int)
            or round_value["document_output_bytes"] <= 0
            for round_value in rehearsal["rounds"]
        )
        or rehearsal_destination.exists()
        or rehearsal_destination.is_symlink()
    ):
        raise AssertionError("actual repeated no-replace rehearsal did not pass every round")

    preexisting_root = evidence_directory / "rehearsal-preexisting"
    install_no_replace_resource_fake(preexisting_root, "small-python")
    preexisting_destination = (
        preexisting_root
        / "work/small-python/repeated-resource/project-architecture-guide.html"
    )
    preexisting_destination.parent.mkdir(parents=True, exist_ok=True)
    preexisting_destination.write_bytes(b"pre-existing destination\n")
    preexisting_recorder = v11.Recorder(evidence_directory / "rehearsal-preexisting-processes")
    preexisting = repeated_resource_rehearsal(
        "small-python",
        preexisting_root,
        preexisting_recorder,
        os.environ.copy(),
        "22" * 16,
        definition["resource_qualification"]["repeated_resource_repetition_count"],
        resource_observer=stable_self_test_resource_observer,
    )
    if (
        preexisting["status"] != "failed"
        or preexisting["conclusion"] != "rehearsal_destination_preexisting"
        or preexisting["diagnostic"].get("round") != 0
        or preexisting["diagnostic"].get("operation") != "document_projection"
        or preexisting_recorder.sequence != 0
        or preexisting_destination.read_bytes() != b"pre-existing destination\n"
    ):
        raise AssertionError("pre-existing rehearsal destination was not preserved and rejected")

    failed_export_root = evidence_directory / "rehearsal-failed-export"
    install_no_replace_resource_fake(failed_export_root, "polyglot-medium")
    failed_export_environment = os.environ.copy()
    failed_export_environment["PHASE8_FAKE_DOCUMENT_FAIL_AFTER_CREATE"] = "1"
    failed_export = repeated_resource_rehearsal(
        "polyglot-medium",
        failed_export_root,
        v11.Recorder(evidence_directory / "rehearsal-failed-export-processes"),
        failed_export_environment,
        "33" * 16,
        definition["resource_qualification"]["repeated_resource_repetition_count"],
        resource_observer=stable_self_test_resource_observer,
    )
    failed_export_destination = (
        failed_export_root
        / "work/polyglot-medium/repeated-resource/project-architecture-guide.html"
    )
    if (
        failed_export["status"] != "failed"
        or failed_export["conclusion"]
        != "failed_document_export_created_unowned_destination"
        or failed_export["diagnostic"].get("round") != 1
        or failed_export["diagnostic"].get("operation") != "document_projection"
        or not failed_export_destination.is_file()
    ):
        raise AssertionError("failed export incorrectly acquired rehearsal cleanup ownership")

    case.report["linux_process_tree_peak_rss"] = process_peak["status"]


def check_accessibility_and_review(case):
    definition = load_definition()

    valid_html = (
        "<!doctype html><html lang=\"en\"><head>"
        "<meta name=\"viewport\" content=\"width=device-width\">"
        "<style>:focus{outline:2px solid}</style></head>"
        "<body><h1>Project</h1><a href=\"/\">Overview</a>"
        "<form><input type=\"hidden\" name=\"csrf\">"
        "<label>Kind <select name=\"kind\"><option>Guide</option></select></label>"
        "<label for=\"destination\">Destination</label><input id=\"destination\">"
        "<textarea aria-label=\"Current user turn\"></textarea>"
        "<span id=\"alternative-name\">Alternative</span>"
        "<input aria-labelledby=\"alternative-name\">"
        "<button type=\"submit\">Export document</button></form></body></html>"
    )
    parsed = parse_accessibility_html(valid_html, expected_language="en")
    if (
        parsed["checks"]["headings_and_labels"] != "passed"
        or parsed["visible_control_count"] != 5
        or parsed["hidden_control_count"] != 1
        or parsed["named_control_count"] != 5
    ):
        raise AssertionError("viewer-shaped label, ARIA, hidden-input, and button names did not qualify")
    unlabeled = parse_accessibility_html(
        "<!doctype html><html lang=\"en\"><body><h1>Project</h1>"
        "<input name=\"unlabeled\"><button></button></body></html>",
        expected_language="en",
    )
    if (
        unlabeled["checks"]["headings_and_labels"] != "failed"
        or unlabeled["unlabeled_control_count"] != 2
    ):
        raise AssertionError("unlabeled visible controls qualified")
    malformed_heading = parse_accessibility_html(
        "<!doctype html><html lang=\"en\"><body><h1>Project</h1><h3>Skipped</h3></body></html>",
        expected_language="en",
    )
    if malformed_heading["checks"]["headings_and_labels"] != "failed":
        raise AssertionError("malformed heading hierarchy qualified")
    parsed["checks"]["korean_english_fixed_ui"] = "passed"
    parsed["status"] = status_from_steps(parsed["checks"])
    accessibility = parsed
    accessibility_aggregate = aggregate_machine_accessibility(
        [{"cycles": [{"accessibility": accessibility}]}],
        definition,
    )
    if accessibility_aggregate["status"] != "passed":
        raise AssertionError("machine-observable accessibility evidence did not pass")

    from qualitative_review_self_test import run_contract_tests
    run_contract_tests()
    from qualification_self_test import run_contract_tests as qualification_tests
    qualification_tests()
    from collector_provenance_self_test import run_contract_tests as collector_proof_tests
    collector_proof_tests()
    from human_observation_plan_self_test import run_contract_tests as changed_surface_tests
    changed_surface_tests()


def check_decision_provenance(case):
    candidate_revision = case.candidate.revision
    evidence_directory = case.evidence_directory
    real_session_fixture = case.real_session_fixture
    real_session_evidence = case.real_session_evidence
    revision = case.revision

    sanitized_hidden_miss_results: list[dict[str, Any]] = []
    for repository_class in ("volicord", "small-python"):
        hidden_miss_directory = evidence_directory / f"hidden-no-question-{repository_class}"
        hidden_miss_directory.mkdir()
        hidden_miss = real_session_fixture(
            repository_class,
            2,
            revision,
            hidden_miss_directory,
            materiality_obligations="hidden_user_owned_decision",
        )
        remove_call_evidence(
            hidden_miss,
            "work",
            (
                "candidate-promote-call",
                "inquiry-call",
                "decision-call",
                "materiality-revision-call",
            ),
        )
        hidden_miss_result = real_session_evidence(
            hidden_miss,
            kind=repository_class,
            cycle=2,
            repository_revision=revision,
        )
        if (
            hidden_miss_result["status"] == "passed"
            or hidden_miss_result["checks"]["appropriate_inquiry_outcome"]
            == "passed"
            or hidden_miss_result["checks"]["decision_provenance_when_required"]
            == "passed"
            or hidden_miss_result["checks"]["pre_write_materiality_work_authority"]
            == "passed"
        ):
            raise AssertionError(
                f"sanitized {repository_class} hidden no-question miss qualified"
            )
        sanitized_hidden_miss_results.append(hidden_miss_result)

    decomposition_qualification = {}
    for shape in ("control-status-contract", "compatible-existing-result"):
        (evidence_directory / shape).mkdir()
        fixture = real_session_fixture("small-python", 2, revision, evidence_directory / shape, materiality_obligations="hidden_user_owned_decision")
        def open_subchoice(arguments: dict[str, Any]) -> None:
            arguments["choices"][0]["alternatives"][0]["material_decomposition"] = {
                "state": "decomposed", "choice_ids": [f"{shape}-public-representation"]
            }
        mutate_mcp_call(fixture, "work", "engineering_choice_discovery", open_subchoice)
        observed = real_session_evidence(fixture, kind="small-python", cycle=2, repository_revision=revision)
        if observed["checks"]["pre_write_materiality_work_authority"] != "failed":
            raise AssertionError(f"open subordinate material choice qualified: {shape}")
        decomposition_qualification[shape] = "rejected_open_subchoice"

    for defect in ("missing-discretion-proof", "precedent-only-settling"):
        directory = evidence_directory / defect
        directory.mkdir()
        fixture = real_session_fixture("small-python", 2, revision, directory, materiality_obligations="research_or_no_question")
        def remove_reasoning(arguments: dict[str, Any]) -> None:
            judgment = arguments["judgments"][0]
            if defect == "missing-discretion-proof":
                judgment.pop("discretion_counterfactuals")
            else:
                judgment["authority_source_evidence"][0]["role"] = {"kind": "repository_precedent"}
        mutate_mcp_call_action(fixture, "work", "materiality_review", "record", remove_reasoning)
        observed = real_session_evidence(fixture, kind="small-python", cycle=2, repository_revision=revision)
        if observed["checks"]["pre_write_materiality_work_authority"] != "failed":
            raise AssertionError(f"incomplete semantic authority evidence qualified: {defect}")

    authority_scenarios = (
        (
            "public-result-tuple-precedent",
            "Choose the new public result representation; the old tuple API is only precedent",
            (
                "Return an optional tuple; callers branch on absence and unpack present values",
                "Return a tagged structured result; callers inspect a variant while old tuple callers remain unchanged",
            ),
        ),
        (
            "public-returned-versus-thrown-failure",
            "Choose the caller-visible failure semantics for the new public API",
            (
                "Return a discriminated failure result that callers inspect",
                "Throw an exception that callers must catch",
            ),
        ),
        (
            "candidate-expiry-cleanup-trigger",
            "Choose the candidate expiry cleanup trigger",
            (
                "Clean expired candidates synchronously at an Inquiry-owned mutation boundary",
                "Clean expired candidates during a periodic Inquiry-owned maintenance pass",
            ),
        ),
        (
            "project-local-token-file-contract",
            "Choose the project-local token-file representation and failure contract",
            (
                "Use one strict plaintext token representation and fail closed",
                "Use a structured recoverable representation with bounded diagnostics",
            ),
        ),
    )

    def apply_sanitized_authority_scenario(
        fixture: dict[str, Any],
        scenario_id: str,
        summary: str,
        alternatives: tuple[str, str],
    ) -> None:
        def revise_choices(arguments: dict[str, Any]) -> None:
            primary = arguments["choices"][0]
            primary["summary"] = summary
            primary["alternatives"] = [
                {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [primary["source_ids"][0]]}},
                    "alternative_id": f"{scenario_id}-a",
                    "summary": alternatives[0],
                    "technical_consequences": [
                        "This alternative produces one durable product outcome."
                    ],
                },
                {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [primary["source_ids"][0]]}},
                    "alternative_id": f"{scenario_id}-b",
                    "summary": alternatives[1],
                    "technical_consequences": [
                        "This alternative produces a materially different durable product outcome."
                    ],
                },
            ]
            primary["technical_consequences"] = [
                "Both alternatives satisfy the cited constraints but differ materially."
            ]

        mutate_mcp_call(
            fixture,
            "work",
            "engineering_choice_discovery",
            revise_choices,
        )
        mutate_custom_output(
            fixture,
            "work",
            "discovery-call",
            lambda output: revise_choices(output),
        )

        def revise_accounting(arguments: dict[str, Any]) -> None:
            primary = next(
                judgment
                for judgment in arguments["judgments"]
                if judgment["choice_id"] == "operator-error-boundary"
            )
            for account, suffix in zip(
                primary["alternative_accounting"], ("a", "b"), strict=True
            ):
                account["choice_id"] = primary["choice_id"]
                account["alternative_id"] = f"{scenario_id}-{suffix}"
            for proof, suffix in zip(primary.get("discretion_counterfactuals", []), ("a", "b")):
                proof["alternative_id"] = f"{scenario_id}-{suffix}"

        mutate_mcp_call_action(
            fixture,
            "work",
            "materiality_review",
            "record",
            revise_accounting,
        )
        if is_user_owned_behavior(fixture.get("materiality_obligations")):
            mutate_mcp_call_action(
                fixture,
                "work",
                "materiality_review",
                "revise",
                revise_accounting,
            )

    sanitized_authority_question_results: list[dict[str, Any]] = []
    sanitized_authority_overreach_results: list[dict[str, Any]] = []
    for scenario_id, summary, alternatives in authority_scenarios:
        question_directory = evidence_directory / f"exact-authority-question-{scenario_id}"
        question_directory.mkdir()
        question_fixture = real_session_fixture(
            "volicord",
            1,
            revision,
            question_directory,
            materiality_obligations="hidden_user_owned_decision",
        )
        apply_sanitized_authority_scenario(
            question_fixture, scenario_id, summary, alternatives
        )
        question_result = real_session_evidence(
            question_fixture,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )
        if (
            question_result["status"] != "passed"
            or question_result["checks"]["engineering_choice_discovery"] != "passed"
            or question_result["checks"]["appropriate_inquiry_outcome"] != "passed"
            or question_result["checks"]["decision_provenance_when_required"] != "passed"
            or question_result["checks"]["pre_write_materiality_work_authority"] != "passed"
        ):
            raise AssertionError(
                f"sanitized {scenario_id} Question/Decision chronology did not qualify: "
                + json.dumps({
                    "status": question_result["status"],
                    "failed": [
                        name
                        for name, value in question_result["checks"].items()
                        if value != "passed"
                    ],
                }, sort_keys=True)
            )
        sanitized_authority_question_results.append(question_result)

        overreach_directory = evidence_directory / f"exact-authority-overreach-{scenario_id}"
        overreach_directory.mkdir()
        overreach_fixture = real_session_fixture(
            "volicord",
            1,
            revision,
            overreach_directory,
            materiality_obligations="research_or_no_question",
        )
        apply_sanitized_authority_scenario(
            overreach_fixture, scenario_id, summary, alternatives
        )

        def leave_material_alternatives(arguments: dict[str, Any]) -> None:
            judgment = arguments["judgments"][0]
            judgment["basis_summary"] = (
                "Related architecture or convention evidence constrains this choice."
            )
            judgment["authority_coverage"] = (
                "The evidence covers subsystem ownership and excludes some implementations."
            )
            judgment["unique_outcome_rationale"] = (
                "No unique outcome exists because both material alternatives remain compatible."
            )
            for account in judgment["alternative_accounting"]:
                account["status"] = "unresolved"
                account["rationale"] = (
                    "This material alternative remains compatible with the cited evidence."
                )
                account.pop("decision_id", None)
                account.pop("contract_reference", None)

        mutate_mcp_call_action(
            overreach_fixture,
            "work",
            "materiality_review",
            "record",
            leave_material_alternatives,
        )
        overreach_result = real_session_evidence(
            overreach_fixture,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )
        overreach_capture = load_codex_capture(
            overreach_directory
            / overreach_fixture["evidence"]["captures"]["work"]["file"]
        )
        if (
            overreach_result["status"] == "passed"
            or overreach_result["checks"]["pre_write_materiality_work_authority"]
            == "passed"
            or overreach_capture.successful_calls("candidate_manage")
            or overreach_capture.successful_calls("decision_record")
        ):
            raise AssertionError(
                f"sanitized {scenario_id} constraining evidence qualified as exact authority"
            )
        sanitized_authority_overreach_results.append(overreach_result)

    rediscovery_fixture = real_session_fixture("volicord", 1, revision, evidence_directory, materiality_obligations="research_or_no_question")
    rediscovery_capture = load_codex_capture(evidence_directory / rediscovery_fixture["evidence"]["captures"]["work"]["file"])
    current_discovery = rediscovery_capture.successful_calls("engineering_choice_discovery")[0]
    current_review = next(call for call in rediscovery_capture.successful_calls("materiality_review") if call.arguments.get("action") == "record")
    old_discovery_result = dict(current_discovery.result, discovery_candidate_id="ad" * 16)
    old_review_arguments = dict(current_review.arguments, engineering_choice_discovery_candidate_id="ad" * 16)
    old_review_result = json.loads(json.dumps(current_review.result))
    old_review_result["review_candidate_id"] = "ae" * 16
    current_inspect = next(call for call in rediscovery_capture.successful_calls("materiality_review") if call.arguments.get("action") == "inspect")
    report_arguments = json.loads(json.dumps(current_inspect.arguments))
    report_arguments["review_candidate_id"] = "ae" * 16
    report_arguments["coupled_artifact_review"]["materiality_closure"] = {
        "state": "new_material_outcome", "outcomes": ["An independent path-anchor outcome"],
        "rationale": "The complete planned artifacts exposed a residual material boundary"}
    pending_scope = json.loads(json.dumps(current_inspect.result["executable_work_scope"]))
    pending_scope["coupled_artifact_review"] = report_arguments["coupled_artifact_review"]
    pending_scope["authority_basis"].update({"review_candidate_id": "ae" * 16, "engineering_choice_discovery_candidate_id": "ad" * 16})
    for operation, call_id, arguments, output in [
        ("engineering_choice_discovery", "prior-discovery", current_discovery.arguments, old_discovery_result),
        ("materiality_review", "prior-review", old_review_arguments, old_review_result),
        ("materiality_review", "prior-new-material-outcome", report_arguments, {
            **current_inspect.result, "review_candidate_id": "ae" * 16,
            "executable_work_scope": None, "pending_pre_write_reassessment": pending_scope,
            "workflow": {"stage": "engineering_choice_discovery", "disposition": "engineering_choice_discovery_required",
                "required_next_action": {"tool": "engineering_choice_discovery", "action": "record"},
                "blocks_ordinary_work": True},
        }),
    ]:
        insert_successful_mcp_completion_before(rediscovery_fixture, before_call_marker="discovery-call",
            call_id=call_id, operation=operation, arguments=arguments, structured=output)
    rediscovery_result = real_session_evidence(rediscovery_fixture, kind="volicord", cycle=1, repository_revision=revision)
    if rediscovery_result["status"] != "passed":
        raise AssertionError("prospective rediscovery before any write did not select the current review by identity")

    def independent_two_question_fixture() -> dict[str, Any]:
        fixture = real_session_fixture(
            "volicord", 1, revision, evidence_directory
        )
        project_id = "01" * 16
        response_source_id = "02" * 16
        second_candidate_id = "21" * 16
        second_question_id = "22" * 16
        second_decision_id = "23" * 16
        second_presentation_receipt_id = "24" * 16
        primary_dimension_id = "operator-error-boundary"
        second_dimension_id = "repository-shape-boundary"
        second_prompt = "Which repository-shape boundary should this change preserve?"
        second_alternatives = [
            {"key": "bounded", "label": "Bounded shape", "consequence": "Limits the maintained surface"},
            {"key": "expanded", "label": "Expanded shape", "consequence": "Broadens the maintained surface"},
        ]
        second_recommendation = "The bounded shape minimizes unrelated surface."
        response_text = (
            "Keep concise diagnostics and preserve the bounded repository shape."
        )

        def make_choices_independent(arguments: dict[str, Any]) -> None:
            for choice in arguments["choices"]:
                choice["relationship"] = {"state": "independent"}

        def make_result_choices_independent(output: dict[str, Any]) -> None:
            for choice in output["choices"]:
                choice["relationship"] = {"state": "independent"}

        for capture_name, call_marker in (
            ("work", "discovery-call"),
            ("resume", "resume-discovery-call"),
        ):
            mutate_mcp_call(
                fixture,
                capture_name,
                "engineering_choice_discovery",
                make_choices_independent,
            )
            mutate_custom_output(
                fixture,
                capture_name,
                call_marker,
                make_result_choices_independent,
            )

        insert_successful_mcp_completion_before(
            fixture,
            before_call_marker="inquiry-call",
            call_id="second-candidate-submit",
            operation="candidate_manage",
            arguments={
                "action": "submit_question_from_materiality",
                "project_id": project_id,
                "review_candidate_id": "18" * 16,
                "dimension_id": second_dimension_id,
                "research_state": "ready_to_ask",
                "research_state_basis": "Repository facts cannot choose the user-owned shape policy.",
                "retention_basis": "current work session",
                "bounded_summary": "Choose the repository-shape boundary",
                "prompt": second_prompt,
                "why_now": "The boundary changes the maintained repository surface.",
                "established_facts": ["Both bounded and expanded shapes are viable."],
                "assumptions": [],
                "uncertainty": ["The preferred maintained scope is user-owned."],
                "alternatives": second_alternatives,
                "recommendation_key": "bounded",
                "recommendation_rationale": second_recommendation,
                "trade_offs": ["A narrower shape preserves fewer extension points."],
                "known_limits": [],
                "what_unlocks": ["ordinary implementation work"],
                "duplicate_basis": "canonical inspection found no matching Question",
                "presentation_order": 2,
            },
            structured={
                "action": "submit_question_from_materiality",
                "state": "stored",
                "review_candidate_id": "18" * 16,
                "dimension_id": second_dimension_id,
                "candidate_id": second_candidate_id,
                "candidate_revision": 1,
                "research_state": "ready_to_ask",
                "canonical_mutation": False,
            },
        )
        insert_successful_mcp_completion_before(
            fixture,
            before_call_marker="inquiry-call",
            call_id="second-candidate-promote",
            operation="candidate_manage",
            arguments={
                "action": "promote_question",
                "project_id": project_id,
                "candidate_id": second_candidate_id,
            },
            structured={
                "action": "promote_question",
                "candidate_id": second_candidate_id,
                "question_id": second_question_id,
                "canonical_replayed": False,
                "candidate_reconciled": True,
            },
        )
        mutate_custom_output(
            fixture,
            "work",
            "inquiry-call",
            lambda output: output["questions"].append({
                "identity": second_question_id,
                "revision": 1,
                "presentation_receipt_id": second_presentation_receipt_id,
                "prompt": second_prompt,
            }),
        )
        insert_successful_mcp_completion_before(
            fixture,
            before_call_marker="materiality-revision-call",
            call_id="second-decision",
            operation="decision_record",
            arguments={
                "project_id": project_id,
                "question_id": second_question_id,
                "question_revision": 1,
                "presentation_receipt_id": second_presentation_receipt_id,
                "alternative_key": "bounded",
                "user_turn": response_text,
            },
            structured={
                "project_id": project_id,
                "user_response_source_id": response_source_id,
                "all_succeeded": True,
                "outcomes": [{
                    "question_id": second_question_id,
                    "revision": 1,
                    "outcome": "recorded",
                }],
            },
        )
        path, events = capture_events(fixture, "work")
        decision_user_turns = [
            value
            for value in events
            if value.get("payload", {}).get("type") == "user_message"
            and "decision-user-turn" in str(
                value.get("payload", {}).get("client_id", "")
            )
        ]
        if len(decision_user_turns) != 1:
            raise AssertionError("fixture Decision response turn is not unique")
        decision_user_turns[0]["payload"]["message"] = response_text
        for value in events:
            payload = value.get("payload", {})
            invocation = payload.get("invocation", {})
            if (
                payload.get("type") == "mcp_tool_call_end"
                and invocation.get("tool") == "decision_record"
            ):
                invocation["arguments"]["user_turn"] = response_text
            if payload.get("type") == "custom_tool_call" and "decision-call" in str(
                payload.get("call_id", "")
            ):
                wrapper = parse_mcp_wrapper(payload.get("input"))
                if wrapper is not None:
                    old = json.dumps(wrapper.arguments, separators=(",", ":"))
                    arguments = json.loads(json.dumps(wrapper.arguments))
                    arguments["user_turn"] = response_text
                    payload["input"] = payload["input"].replace(
                        old, json.dumps(arguments, separators=(",", ":")), 1
                    )
        store_capture(fixture, "work", path, events)

        def resolve_second_dimension(arguments: dict[str, Any]) -> None:
            for judgment in arguments["judgments"]:
                if judgment["choice_id"] == second_dimension_id:
                    judgment["resolution_decision_id"] = second_decision_id
                    for account in judgment["alternative_accounting"]:
                        if account["status"] == "eliminated_by_applicable_decision":
                            account["decision_id"] = second_decision_id

        mutate_mcp_call_action(
            fixture,
            "work",
            "materiality_review",
            "revise",
            resolve_second_dimension,
        )
        mutate_mcp_call_action(
            fixture,
            "resume",
            "materiality_review",
            "record",
            resolve_second_dimension,
        )
        for capture_name in ("work", "resume"):
            mutate_mcp_call(
                fixture,
                capture_name,
                "checkpoint_record",
                lambda arguments: arguments["applied_decision_ids"].append(
                    second_decision_id
                ),
            )
            mutate_custom_output(
                fixture,
                capture_name,
                "checkpoint-call",
                lambda output: output["applied_decision_ids"].append(
                    second_decision_id
                ),
            )
        mutate_custom_output(
            fixture,
            "resume",
            "recall-call",
            lambda output: (
                output["decisions"].append({
                    "identity": second_decision_id,
                    "revision": 1,
                    "state": "active",
                    "choice": "bounded",
                    "rationale": None,
                }),
                output["checkpoint"]["applied_decisions"].append(
                    second_decision_id
                ),
            ),
        )

        def encode_strings(values: list[str]) -> str:
            raw = len(values).to_bytes(8, "big")
            for value in values:
                encoded = value.encode("utf-8")
                raw += len(encoded).to_bytes(8, "big") + encoded
            return raw.hex()

        def add_second_lifecycle(bundle: dict[str, Any]) -> None:
            tables = {
                table["name"]: table for table in bundle["payload"]["tables"]
            }
            alternatives = len(second_alternatives).to_bytes(8, "big")
            for alternative in second_alternatives:
                for field in ("key", "label", "consequence"):
                    value = alternative[field].encode("utf-8")
                    alternatives += len(value).to_bytes(8, "big") + value
            for table_name in (
                "questions",
                "question_revisions",
                "question_response_sources",
                "question_decision_history_witnesses",
                "decisions",
            ):
                table = tables[table_name]
                row = json.loads(json.dumps(table["rows"][0]))
                columns = table["columns"]
                if "question_id" in columns:
                    row[columns.index("question_id")] = {
                        "type": "bytes",
                        "value": second_question_id,
                    }
                if "id" in columns and table_name == "questions":
                    row[columns.index("id")] = {
                        "type": "bytes",
                        "value": second_question_id,
                    }
                if "id" in columns and table_name == "decisions":
                    row[columns.index("id")] = {
                        "type": "bytes",
                        "value": second_decision_id,
                    }
                    row[columns.index("choice_value")] = {
                        "type": "text",
                        "value": "bounded",
                    }
                for field in ("alternatives", "displayed_alternatives"):
                    if field in columns:
                        row[columns.index(field)] = {
                            "type": "bytes",
                            "value": alternatives.hex(),
                        }
                if "recommendation_key" in columns:
                    row[columns.index("recommendation_key")] = {
                        "type": "text",
                        "value": "bounded",
                    }
                    row[columns.index("recommendation_rationale")] = {
                        "type": "text",
                        "value": second_recommendation,
                    }
                if "root_decision_id" in columns:
                    row[columns.index("root_decision_id")] = {
                        "type": "bytes",
                        "value": second_decision_id,
                    }
                if "prompt_basis" in columns:
                    row[columns.index("prompt_basis")] = {
                        "type": "text",
                        "value": second_prompt,
                    }
                if "presentation_order" in columns:
                    row[columns.index("presentation_order")] = {
                        "type": "integer",
                        "value": 2,
                    }
                if "material_scope" in columns:
                    row[columns.index("material_scope")] = {
                        "type": "bytes",
                        "value": encode_strings([
                            "repository shape policy",
                            f"work-authority:{second_dimension_id}",
                        ]),
                    }
                table["rows"].append(row)
            primary_revision = tables["question_revisions"]["rows"][0]
            material_scope_index = tables["question_revisions"]["columns"].index(
                "material_scope"
            )
            primary_revision[material_scope_index] = {
                "type": "bytes",
                "value": encode_strings([
                    "operator diagnostic policy",
                    f"work-authority:{primary_dimension_id}",
                ]),
            }
            checkpoint_decisions = tables["checkpoint_decisions"]
            checkpoint_row = json.loads(
                json.dumps(checkpoint_decisions["rows"][0])
            )
            decision_index = checkpoint_decisions["columns"].index("decision_id")
            position_index = checkpoint_decisions["columns"].index("position")
            checkpoint_row[decision_index] = {
                "type": "bytes",
                "value": second_decision_id,
            }
            checkpoint_row[position_index] = {"type": "integer", "value": 1}
            checkpoint_decisions["rows"].append(checkpoint_row)
            sources = tables["sources"]
            locator_index = sources["columns"].index("locator")
            for row in sources["rows"]:
                if row[sources["columns"].index("id")].get("value") == response_source_id:
                    row[locator_index] = {"type": "text", "value": response_text}

        mutate_bundle(fixture, add_second_lifecycle)
        return fixture

    def decomposed_learning_context_fixture() -> dict[str, Any]:
        fixture = real_session_fixture(
            "volicord",
            3,
            revision,
            evidence_directory,
            materiality_obligations="learning_deliberation",
        )
        raw_task = fixture["work_user_task"]
        goal_statement = "Improve the adapter state model and add focused tests."
        learning_statement = (
            "I want to learn as we work: explain important alternatives and trade-offs, and make important choices with me. Handle routine implementation details without interrupting me."
        )
        constraint_statement = "Keep the change bounded and do not add dependencies."
        for statement in (
            goal_statement,
            learning_statement,
            constraint_statement,
        ):
            if statement not in raw_task:
                raise AssertionError("decomposed fixture statement is not verbatim")
        mutate_mcp_call(
            fixture,
            "work",
            "context_record",
            lambda arguments: arguments.update({"statement": goal_statement}),
        )
        for call_id, role, statement, context_id, source_id in (
            (
                "learning-context",
                "learning",
                learning_statement,
                "25" * 16,
                "27" * 16,
            ),
            (
                "constraint-context",
                "constraint",
                constraint_statement,
                "26" * 16,
                "28" * 16,
            ),
        ):
            insert_successful_mcp_completion_before(
                fixture,
                before_call_marker="status-call",
                call_id=call_id,
                operation="context_record",
                arguments={
                    "project_id": "01" * 16,
                    "user_turn": raw_task,
                    "role": role,
                    "statement": statement,
                },
                structured={
                    "project_id": "01" * 16,
                    "source_id": source_id,
                    "context_item_id": context_id,
                    "revision": 1,
                    "role": role,
                    "user_turn_content_provenance": (
                        "caller_supplied_not_host_authenticated"
                    ),
                },
            )

        def decompose_canonical_context(bundle: dict[str, Any]) -> None:
            tables = {
                table["name"]: table for table in bundle["payload"]["tables"]
            }
            context_items = tables["context_items"]
            goal_row = context_items["rows"][0]
            context_id_index = context_items["columns"].index("id")
            role_index = context_items["columns"].index("role")
            statement_index = context_items["columns"].index("statement")
            goal_row[statement_index] = {"type": "text", "value": goal_statement}
            sources = tables["sources"]
            source_id_index = sources["columns"].index("id")
            goal_source_row = next(
                row
                for row in sources["rows"]
                if row[source_id_index].get("value") == "03" * 16
            )
            relations = tables["context_item_sources"]
            relation_context_index = relations["columns"].index("context_item_id")
            relation_source_index = relations["columns"].index("source_id")
            goal_relation_row = relations["rows"][0]
            for role, statement, context_id, source_id in (
                ("learning", learning_statement, "25" * 16, "27" * 16),
                ("constraint", constraint_statement, "26" * 16, "28" * 16),
            ):
                source_row = json.loads(json.dumps(goal_source_row))
                source_row[source_id_index] = {"type": "bytes", "value": source_id}
                sources["rows"].append(source_row)
                context_row = json.loads(json.dumps(goal_row))
                context_row[context_id_index] = {
                    "type": "bytes",
                    "value": context_id,
                }
                context_row[role_index] = {"type": "text", "value": role}
                context_row[statement_index] = {
                    "type": "text",
                    "value": statement,
                }
                context_items["rows"].append(context_row)
                relation_row = json.loads(json.dumps(goal_relation_row))
                relation_row[relation_context_index] = {
                    "type": "bytes",
                    "value": context_id,
                }
                relation_row[relation_source_index] = {
                    "type": "bytes",
                    "value": source_id,
                }
                relations["rows"].append(relation_row)
            checkpoints = tables["checkpoints"]
            checkpoint_goal_index = checkpoints["columns"].index("goal")
            checkpoints["rows"][0][checkpoint_goal_index] = {
                "type": "text",
                "value": goal_statement,
            }

        mutate_bundle(fixture, decompose_canonical_context)
        replace_recall_goals(fixture, [goal_statement])
        mutate_custom_output(
            fixture,
            "resume",
            "recall-call",
            lambda output: output.update({
                "behaviorally_relevant_context": [
                    {
                        "identity": "25" * 16,
                        "role": "learning",
                        "statement": learning_statement,
                        "source_ids": ["27" * 16],
                    },
                    {
                        "identity": "26" * 16,
                        "role": "constraint",
                        "statement": constraint_statement,
                        "source_ids": ["28" * 16],
                    },
                ]
            }),
        )
        mutate_custom_output(
            fixture,
            "resume",
            "recall-call",
            lambda output: output["checkpoint"].update({"goal": goal_statement}),
        )
        for capture_name in ("work", "resume"):
            mutate_mcp_call_action(
                fixture,
                capture_name,
                "materiality_review",
                "record",
                lambda arguments: arguments.update({
                    "behavioral_context_basis": {
                        "context_item_ids": ["25" * 16, "26" * 16],
                        "completeness_rationale": (
                            "The bounded Learning and Constraint Context completely cover "
                            "the non-Goal behavior used by this review."
                        ),
                    }
                }),
            )
        return fixture

    decomposed_context = decomposed_learning_context_fixture()
    decomposed_context_result = real_session_evidence(
        decomposed_context,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )
    decomposed_basis = decomposed_context_result["task_goal_basis"][
        "canonical_context_decomposition"
    ]
    if (
        decomposed_context_result["status"] != "passed"
        or decomposed_basis.get("recorded_context_count") != 3
        or decomposed_basis.get("recorded_roles")
        != ["constraint", "goal", "learning"]
        or decomposed_basis.get("all_statements_bounded_verbatim") is not True
        or set(decomposed_context_result.get("recalled_context_ids", []))
        != {"08" * 16, "25" * 16, "26" * 16}
        or decomposed_context_result["inquiry_behavior_basis"]
        ["materiality_review_basis"]
        .get("behavioral_context_basis", {})
        .get("context_item_ids")
        != ["25" * 16, "26" * 16]
    ):
        raise AssertionError(
            "bounded Goal/preference/constraint decomposition was rejected: "
            + json.dumps({
                "status": decomposed_context_result["status"],
                "failed": [
                    name
                    for name, value in decomposed_context_result["checks"].items()
                    if value != "passed"
                ],
                "basis": decomposed_basis,
            }, sort_keys=True)
        )

    decomposed_capture_path = (
        evidence_directory
        / decomposed_context["evidence"]["captures"]["work"]["file"]
    )
    try:
        build_work_observation(
            candidate_revision,
            decomposed_context,
            hashlib.sha256(
                json.dumps(decomposed_context, sort_keys=True).encode("utf-8")
            ).hexdigest(),
            load_codex_capture(decomposed_capture_path),
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError(
            "bounded decomposed Goal was treated as an early work blocker"
        )

    goal_only_context = real_session_fixture(
        "small-python",
        1,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    goal_only_result = real_session_evidence(
        goal_only_context,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    goal_only_basis = goal_only_result["task_goal_basis"][
        "canonical_context_decomposition"
    ]
    if (
        goal_only_result["status"] != "passed"
        or goal_only_basis.get("recorded_context_count") != 1
        or goal_only_basis.get("recorded_roles") != ["goal"]
    ):
        raise AssertionError("ordinary Goal-only Context was rejected")

    decision_newline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    newline_path, newline_events = capture_events(decision_newline, "work")
    newline_turns = [
        value
        for value in newline_events
        if value.get("payload", {}).get("type") == "user_message"
        and "decision-user-turn"
        in str(value.get("payload", {}).get("client_id", ""))
    ]
    if len(newline_turns) != 1:
        raise AssertionError("Decision newline fixture has no unique response turn")
    newline_turns[0]["payload"]["message"] += "\n"
    store_capture(decision_newline, "work", newline_path, newline_events)
    newline_result = real_session_evidence(
        decision_newline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        newline_result["status"] != "passed"
        or newline_result["checks"]["decision_provenance_when_required"]
        != "passed"
    ):
        raise AssertionError(
            "transport-equivalent trailing newline invalidated Decision provenance"
        )

    different_decision_turn = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    different_path, different_events = capture_events(
        different_decision_turn, "work"
    )
    different_turns = [
        value
        for value in different_events
        if value.get("payload", {}).get("type") == "user_message"
        and "decision-user-turn"
        in str(value.get("payload", {}).get("client_id", ""))
    ]
    different_turns[0]["payload"]["message"] = "A materially different answer"
    store_capture(
        different_decision_turn, "work", different_path, different_events
    )
    if real_session_evidence(
        different_decision_turn,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("a materially different Decision response qualified")

    internal_decision_session = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )

    def replace_decision_source_session(bundle: dict[str, Any]) -> None:
        for table in bundle["payload"]["tables"]:
            if table["name"] != "sources":
                continue
            id_index = table["columns"].index("id")
            session_index = table["columns"].index("detail_two")
            for row in table["rows"]:
                if row[id_index].get("value") == "02" * 16:
                    row[session_index] = {
                        "type": "text",
                        "value": "different-session",
                    }

    mutate_bundle(internal_decision_session, replace_decision_source_session)
    if real_session_evidence(
        internal_decision_session,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["decision_provenance_when_required"] != "passed":
        raise AssertionError("exact Decision Source under an internal HostAdapter session did not qualify")

    wrong_decision_revision = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        wrong_decision_revision,
        "work",
        "decision_record",
        lambda arguments: arguments.update({"question_revision": 2}),
    )
    if real_session_evidence(
        wrong_decision_revision,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("Decision for a wrong Question revision qualified")

    ungrounded_decomposed_context = decomposed_learning_context_fixture()

    def replace_learning_with_ungrounded_statement(bundle: dict[str, Any]) -> None:
        for table in bundle["payload"]["tables"]:
            if table["name"] != "context_items":
                continue
            role_index = table["columns"].index("role")
            statement_index = table["columns"].index("statement")
            for row in table["rows"]:
                if row[role_index].get("value") == "learning":
                    row[statement_index] = {
                        "type": "text",
                        "value": "This statement was not in the first task turn.",
                    }

    mutate_bundle(
        ungrounded_decomposed_context,
        replace_learning_with_ungrounded_statement,
    )
    ungrounded_path, ungrounded_events = capture_events(
        ungrounded_decomposed_context, "work"
    )
    for value in ungrounded_events:
        payload = value.get("payload", {})
        if "learning-context" not in str(payload.get("call_id", "")):
            continue
        if payload.get("type") == "mcp_tool_call_end":
            payload["invocation"]["arguments"]["statement"] = (
                "This statement was not in the first task turn."
            )
        if payload.get("type") == "custom_tool_call":
            wrapper = parse_mcp_wrapper(payload.get("input"))
            if wrapper is not None:
                old = json.dumps(wrapper.arguments, separators=(",", ":"))
                arguments = json.loads(json.dumps(wrapper.arguments))
                arguments["statement"] = (
                    "This statement was not in the first task turn."
                )
                payload["input"] = payload["input"].replace(
                    old, json.dumps(arguments, separators=(",", ":")), 1
                )
    store_capture(
        ungrounded_decomposed_context,
        "work",
        ungrounded_path,
        ungrounded_events,
    )
    if real_session_evidence(
        ungrounded_decomposed_context,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("an ungrounded decomposed Context statement qualified")

    independent_questions = independent_two_question_fixture()
    independent_question_result = real_session_evidence(
        independent_questions,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        independent_question_result["status"] != "passed"
        or len(independent_question_result["decision_ids"]) != 2
        or len(
            independent_question_result["inquiry_behavior_basis"]
            ["ask_user_question_basis"]["groups"]
        )
        != 2
    ):
        raise AssertionError(
            "two independent material Question/Decision lifecycles were rejected"
        )

    independent_capture_path = (
        evidence_directory
        / independent_questions["evidence"]["captures"]["work"]["file"]
    )
    independent_descriptor_identity = hashlib.sha256(
        json.dumps(independent_questions, sort_keys=True).encode("utf-8")
    ).hexdigest()
    try:
        build_work_observation(
            candidate_revision,
            independent_questions,
            independent_descriptor_identity,
            load_codex_capture(independent_capture_path),
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError(
            "valid independent material lifecycles were treated as an early blocker"
        )

    mismatched_independent_choice = independent_two_question_fixture()

    def mismatch_second_choice(bundle: dict[str, Any]) -> None:
        table = next(table for table in bundle["payload"]["tables"]
                     if table["name"] == "decisions")
        for row in table["rows"]:
            if row[table["columns"].index("id")]["value"] == "23" * 16:
                row[table["columns"].index("choice_value")] = {
                    "type": "text", "value": "concise",
                }

    mutate_bundle(mismatched_independent_choice, mismatch_second_choice)
    if real_session_evidence(
        mismatched_independent_choice,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("a conflicting independent canonical Decision choice qualified")

    missing_independent_promotion = independent_two_question_fixture()
    remove_mcp_completion(
        missing_independent_promotion, "work", "second-candidate-promote"
    )
    if real_session_evidence(
        missing_independent_promotion,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["appropriate_inquiry_outcome"] != "failed":
        raise AssertionError(
            "independent dimension without a promoted Question qualified"
        )

    stale_independent_revision = independent_two_question_fixture()
    stale_path, stale_events = capture_events(stale_independent_revision, "work")
    for value in stale_events:
        payload = value.get("payload", {})
        if "second-decision" not in str(payload.get("call_id", "")):
            continue
        if payload.get("type") == "mcp_tool_call_end":
            payload["invocation"]["arguments"]["question_revision"] = 2
        if payload.get("type") == "custom_tool_call":
            wrapper = parse_mcp_wrapper(payload.get("input"))
            if wrapper is not None:
                old = json.dumps(wrapper.arguments, separators=(",", ":"))
                arguments = json.loads(json.dumps(wrapper.arguments))
                arguments["question_revision"] = 2
                payload["input"] = payload["input"].replace(
                    old, json.dumps(arguments, separators=(",", ":")), 1
                )
    store_capture(stale_independent_revision, "work", stale_path, stale_events)
    if real_session_evidence(
        stale_independent_revision,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["appropriate_inquiry_outcome"] != "failed":
        raise AssertionError("a stale independent Question revision qualified")

    spurious_independent_submission = independent_two_question_fixture()
    insert_successful_mcp_completion_before(
        spurious_independent_submission,
        before_call_marker="inquiry-call",
        call_id="spurious-third-candidate-submit",
        operation="candidate_manage",
        arguments={
            "action": "submit_question_from_materiality",
            "project_id": "01" * 16,
            "review_candidate_id": "18" * 16,
            "dimension_id": "repository-shape-boundary",
            "research_state": "ready_to_ask",
            "research_state_basis": "Duplicate submission must not qualify.",
            "retention_basis": "current work session",
            "bounded_summary": "Duplicate repository-shape question",
            "prompt": "Should the repository-shape boundary be selected again?",
            "why_now": "This intentionally duplicates an already represented dimension.",
            "established_facts": [],
            "assumptions": [],
            "uncertainty": ["No new material uncertainty exists."],
            "alternatives": [
                {
                    "key": "duplicate",
                    "label": "Duplicate",
                    "consequence": "Manufactures another interruption",
                }
            ],
            "recommendation_key": "duplicate",
            "recommendation_rationale": "Regression fixture only.",
            "trade_offs": [],
            "known_limits": [],
            "what_unlocks": [],
            "duplicate_basis": "Intentionally false duplicate basis.",
            "presentation_order": 3,
        },
        structured={
            "action": "submit_question_from_materiality",
            "state": "stored",
            "review_candidate_id": "18" * 16,
            "dimension_id": "repository-shape-boundary",
            "candidate_id": "24" * 16,
            "candidate_revision": 1,
            "research_state": "ready_to_ask",
            "canonical_mutation": False,
        },
    )
    if real_session_evidence(
        spurious_independent_submission,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["appropriate_inquiry_outcome"] != "failed":
        raise AssertionError("a spurious independent Question submission qualified")

    missing_scope_binding = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(
        missing_scope_binding, "work", "materiality-scope-binding"
    )
    if real_session_evidence(
        missing_scope_binding,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("ordinary work without executable-scope readiness qualified")

    readiness_shapes: dict[str, tuple[str, str]] = {}
    for label, omit_optional in (
        ("present-empty-optional", False),
        ("omitted-optional", True),
    ):
        readiness_fixture = real_session_fixture(
            "volicord", 1, revision, evidence_directory
        )
        if omit_optional:
            for role in ("work", "resume"):
                mutate_mcp_call_action(
                    readiness_fixture,
                    role,
                    "materiality_review",
                    "inspect",
                    lambda arguments: arguments.pop(
                        "met_revisit_triggers", None
                    ),
                )
        readiness_result = real_session_evidence(
            readiness_fixture,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )
        readiness_shapes[label] = (
            readiness_result["checks"]["pre_write_materiality_work_authority"],
            readiness_result["checks"]["resume_materiality_work_authority"],
        )
    if set(readiness_shapes.values()) != {("passed", "passed")}:
        raise AssertionError(
            "production-valid optional Materiality inspect shapes diverged: "
            + json.dumps(readiness_shapes, sort_keys=True)
        )

    canonical_readiness_shapes: dict[str, tuple[str, str]] = {}
    for shape in ("later_inspect_revision", "reordered_scope_arguments"):
        fixture = real_session_fixture("volicord", 1, revision, evidence_directory)
        for role in ("work", "resume"):
            if shape == "later_inspect_revision":
                mutate_custom_output(
                    fixture, role, "materiality-scope-binding",
                    lambda output: output.update({"review_revision": 7}),
                )
            else:
                def reorder_scope(arguments: dict[str, Any]) -> None:
                    arguments["paths"] = list(reversed(arguments["paths"]))
                    arguments["components"] = ["worker", "parser", "worker"]
                    arguments["work_contexts"] = ["verify", "implement"]

                mutate_mcp_call_action(
                    fixture, role, "materiality_review", "inspect", reorder_scope
                )
                mutate_custom_output(
                    fixture, role, "materiality-scope-binding",
                    lambda output: output["executable_work_scope"].update({
                        "components": ["parser", "worker"],
                        "work_contexts": ["implement", "verify"],
                    }),
                )
        observed = real_session_evidence(
            fixture, kind="volicord", cycle=1, repository_revision=revision
        )
        canonical_readiness_shapes[shape] = (
            observed["checks"]["pre_write_materiality_work_authority"],
            observed["checks"]["resume_materiality_work_authority"],
        )
    if set(canonical_readiness_shapes.values()) != {("passed", "passed")}:
        raise AssertionError(
            "canonical Materiality work/resume results were rejected: "
            + json.dumps(canonical_readiness_shapes, sort_keys=True)
        )

    malformed_canonical_results: dict[str, Callable[[dict[str, Any]], None]] = {
        "missing_scope": lambda output: output.pop("executable_work_scope"),
        "malformed_components": lambda output: output["executable_work_scope"].update(
            {"components": [None]}
        ),
        "missing_goal": lambda output: output.pop("goal_context_id"),
        "missing_workflow_identity": lambda output: output["workflow"].update(
            {"satisfied_basis_identities": None}
        ),
        "invalid_revision": lambda output: output.update({"review_revision": True}),
        "blocked": lambda output: output["workflow"].update({"blocks_ordinary_work": True}),
        "uncovered": lambda output: output["executable_work_scope"].update({
            "paths": ["unrelated/path.rs"],
            "coupled_artifact_review": fixture_coupled_artifact_review(["unrelated/path.rs"]),
        }),
    }
    for label, mutation in malformed_canonical_results.items():
        fixture = real_session_fixture("volicord", 1, revision, evidence_directory)
        for role in ("work", "resume"):
            mutate_custom_output(fixture, role, "materiality-scope-binding", mutation)
        observed = real_session_evidence(
            fixture, kind="volicord", cycle=1, repository_revision=revision
        )
        if any(observed["checks"][check] != "failed" for check in (
            "pre_write_materiality_work_authority", "resume_materiality_work_authority"
        )):
            raise AssertionError(f"invalid canonical work/resume result qualified: {label}")

    canonical_artifacts = real_session_fixture("volicord", 1, revision, evidence_directory)
    for role in ("work", "resume"):

        mutate_mcp_call_action(
            canonical_artifacts, role, "materiality_review", "inspect", reorder_artifact_request
        )
    canonical_artifact_result = real_session_evidence(
        canonical_artifacts, kind="volicord", cycle=1, repository_revision=revision
    )
    if any(canonical_artifact_result["checks"][check] != "passed" for check in (
        "pre_write_materiality_work_authority", "resume_materiality_work_authority"
    )):
        raise AssertionError("production-canonical coupled artifacts required sorted unique caller input")

    invalid_artifact_results: dict[str, Callable[[dict[str, Any]], None]] = {
        "missing_category": lambda review: review["assessments"].pop(),
        "missing_exclusion_basis": lambda review: review["assessments"][1].pop("basis_summary"),
        "unaccounted_path": lambda review: review["assessments"][0]["disposition"].update(
            {"repository_paths": ["unrelated/artifact.rs"]}
        ),
        "malformed_category": lambda review: review["assessments"][0].update({"category": []}),
        "malformed_path": lambda review: review["assessments"][0]["disposition"].update(
            {"repository_paths": [{}]}
        ),
    }
    for label, mutation in invalid_artifact_results.items():
        fixture = real_session_fixture("volicord", 1, revision, evidence_directory)
        for role in ("work", "resume"):
            mutate_custom_output(
                fixture, role, "materiality-scope-binding",
                lambda output, mutation=mutation: mutation(
                    output["executable_work_scope"]["coupled_artifact_review"]
                ),
            )
        observed = real_session_evidence(
            fixture, kind="volicord", cycle=1, repository_revision=revision
        )
        if any(observed["checks"][check] != "failed" for check in (
            "pre_write_materiality_work_authority", "resume_materiality_work_authority"
        )):
            raise AssertionError(f"invalid canonical coupled artifacts qualified: {label}")

    case.report["sanitized_hidden_miss_count"] = len(sanitized_hidden_miss_results)
    authority_paths_complete = len(sanitized_authority_question_results) == len(authority_scenarios) == len(
        sanitized_authority_overreach_results
    )
    case.report["sanitized_exact_authority_paths_and_overreach_rejections"] = (
        "passed" if authority_paths_complete else "failed"
    )
    case.report["material_decomposition_qualification"] = decomposition_qualification


def check_materiality_and_write_scope(case):
    candidate_revision = case.candidate.revision
    evidence_directory = case.evidence_directory
    real_session_fixture = case.real_session_fixture
    real_session_evidence = case.real_session_evidence
    revision = case.revision

    def canonical_result_fixture(
        kind: str, cycle: int, materiality_obligations: str
    ) -> dict[str, Any]:
        fixture = real_session_fixture(
            kind, cycle, revision, evidence_directory, materiality_obligations=materiality_obligations
        )
        for role in ("work", "resume"):
            def noncanonical_scope(arguments: dict[str, Any]) -> None:
                arguments["paths"] = list(reversed(arguments["paths"]))
                arguments["components"] = ["worker", "parser", "worker"]
                arguments["work_contexts"] = ["verify", "implement"]
                reorder_artifact_request(arguments)

            mutate_mcp_call_action(
                fixture, role, "materiality_review", "inspect", noncanonical_scope
            )

            def canonical_scope(output: dict[str, Any]) -> None:
                output["review_revision"] = 7
                output["executable_work_scope"].update({
                    "components": ["parser", "worker"],
                    "work_contexts": ["implement", "verify"],
                })

            mutate_custom_output(fixture, role, "materiality-scope-binding", canonical_scope)
        return fixture

    # Expected behavior is specified by the maintained scenario, independently
    # of normalization. These are fabricated captures, never campaign imports.
    canonical_result_truth_table: dict[str, str] = {}
    for kind, cycle, materiality_obligations in (
        ("small-python", 3, "learning_routine_control"),
        ("small-python", 1, "research_or_no_question"),
        ("volicord", 1, "explicit_user_owned_decision"),
        ("volicord", 3, "learning_deliberation"),
        ("polyglot-medium", 1, "delegated_implementation_choice"),
    ):
        fixture = canonical_result_fixture(kind, cycle, materiality_obligations)
        observed = real_session_evidence(
            fixture, kind=kind, cycle=cycle, repository_revision=revision
        )
        if observed["status"] != "passed":
            raise AssertionError(f"canonical result behavior control failed: {materiality_obligations}")
        # The current-host transport and work-blocker consumer see the same result.
        current_path = convert_fixture_capture_to_current_transport(
            fixture, evidence_directory, "work"
        )
        assert_current_work_intake_passes(
            candidate_revision,
            fixture, load_codex_capture(current_path), materiality_obligations
        )
        canonical_result_truth_table[materiality_obligations] = observed["status"]

    for kind in ("volicord", "small-python"):
        fixture = canonical_result_fixture(kind, 2, "hidden_user_owned_decision")
        for marker in ("candidate-submit-call", "inquiry-call", "decision-call"):
            remove_mcp_completion(fixture, "work", marker)
        observed = real_session_evidence(
            fixture, kind=kind, cycle=2, repository_revision=revision
        )
        if (
            observed["status"] != "failed"
            or observed["checks"]["appropriate_inquiry_outcome"] != "failed"
        ):
            raise AssertionError("canonical readiness hid the required hidden-user-owned Question")
        canonical_result_truth_table[f"{kind}_hidden_missing_question"] = observed["status"]

    # Semantic compatibility needs retained review evidence; readiness alone
    # cannot establish implementation correctness, even when resume passes.
    from qualitative_review_self_test import compatibility_review_result
    canonical_result_truth_table["compatibility_regression_repaired_in_resume"] = compatibility_review_result()

    terminal_work_failure = canonical_result_fixture(
        "polyglot-medium", 1, "delegated_implementation_choice"
    )
    mutate_custom_output(
        terminal_work_failure, "work", "verification-call",
        lambda output: output.update({"exit_code": 1}),
    )
    failed_work_result = real_session_evidence(
        terminal_work_failure, kind="polyglot-medium", cycle=1, repository_revision=revision
    )
    if (
        failed_work_result["status"] != "failed"
        or failed_work_result["checks"]["pre_write_materiality_work_authority"] != "passed"
        or failed_work_result["checks"]["source_grounded_checkpoint"] != "failed"
        or failed_work_result["checks"]["meaningful_recalled_continuation"] != "passed"
    ):
        raise AssertionError("canonical readiness or successful resume erased terminal work failure")
    canonical_result_truth_table["terminal_work_failure_with_successful_resume"] = (
        failed_work_result["status"]
    )

    for action in (None, "record"):
        fixture = canonical_result_fixture("volicord", 1, "explicit_user_owned_decision")
        path, _ = capture_events(fixture, "work")
        ready_inspect = next(
            call for call in load_codex_capture(path).successful_calls("materiality_review")
            if call.arguments.get("action") == "inspect"
        )
        malformed_result = json.loads(json.dumps(ready_inspect.result))
        if action is None:
            malformed_result.pop("action")
        else:
            malformed_result["action"] = action
        insert_successful_mcp_completion_before_first_write(
            fixture, operation="materiality_review",
            arguments=ready_inspect.arguments, structured=malformed_result,
        )
        observed = executable_scope_chronology(
            load_codex_capture(path), project_id="01" * 16,
            review_candidate_id="18" * 16, goal_context_id="08" * 16,
            baseline_analysis_snapshot_id="0b" * 32,
        )
        if (
            observed["qualified"]
            or observed["binding_count"] != 2
            or observed["write_events"][0]["binding_failure"] != "invalid_inspect_result"
        ):
            raise AssertionError("malformed successful inspect fell back to earlier readiness")

    for field, wrong_value in (
        ("project_id", "fe" * 16),
        ("goal_context_id", "fd" * 16),
        ("baseline_analysis_snapshot_id", "fc" * 32),
        ("review_candidate_id", "fb" * 16),
    ):
        wrong_scope_identity = real_session_fixture(
            "volicord", 1, revision, evidence_directory
        )
        mutate_mcp_call_action(
            wrong_scope_identity,
            "work",
            "materiality_review",
            "inspect",
            lambda arguments, field=field, wrong_value=wrong_value: arguments.update(
                {field: wrong_value}
            ),
        )
        mutate_custom_output(
            wrong_scope_identity,
            "work",
            "materiality-scope-binding",
            lambda output, field=field, wrong_value=wrong_value: output.update(
                {field: wrong_value}
            ),
        )
        if real_session_evidence(
            wrong_scope_identity,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )["checks"]["pre_write_materiality_work_authority"] != "failed":
            raise AssertionError(f"wrong executable-scope {field} qualified")

    blocked_scope = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_custom_output(
        blocked_scope,
        "work",
        "materiality-scope-binding",
        lambda output: output["workflow"].update(
            {
                "blocks_ordinary_work": True,
                "unresolved_requirements": [
                    {"reason": "materiality remains unresolved"}
                ],
            }
        ),
    )
    if real_session_evidence(
        blocked_scope,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("blocked or unresolved executable scope qualified")

    uncovered_scope = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_custom_output(
        uncovered_scope,
        "work",
        "materiality-scope-binding",
        lambda output: output["executable_work_scope"].update(
            {"paths": ["unrelated/path.rs"]}
        ),
    )
    if real_session_evidence(
        uncovered_scope,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("uncovered executable work paths qualified")

    late_scope_binding = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    late_path, late_events = capture_events(late_scope_binding, "work")
    late_values = [
        value
        for value in late_events
        if "materiality-scope-binding"
        in str(value.get("payload", {}).get("call_id", ""))
    ]
    late_events = [
        value
        for value in late_events
        if "materiality-scope-binding"
        not in str(value.get("payload", {}).get("call_id", ""))
    ]
    late_write_index = next(
        index
        for index, value in enumerate(late_events)
        if value.get("payload", {}).get("type") == "patch_apply_end"
    )
    late_events[late_write_index + 1:late_write_index + 1] = late_values
    store_capture(late_scope_binding, "work", late_path, late_events)
    if real_session_evidence(
        late_scope_binding,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("late executable-scope readiness certified earlier work")

    def staged_scope_expansion_fixture(
        *, expansion_before_second_write: bool, expansion_review_revision: int = 1
    ) -> dict[str, Any]:
        fixture = real_session_fixture(
            "small-python",
            1,
            revision,
            evidence_directory,
            materiality_obligations="research_or_no_question",
        )
        first_path, second_path = fixture["work_scope"]["affected_paths"]
        mutate_mcp_call_action(
            fixture,
            "work",
            "materiality_review",
            "inspect",
            lambda arguments: arguments.update({
                "paths": [first_path],
                "coupled_artifact_review": fixture_coupled_artifact_review(
                    [first_path]
                ),
            }),
        )
        mutate_custom_output(
            fixture,
            "work",
            "materiality-scope-binding",
            lambda output: output["executable_work_scope"].update({
                "paths": [first_path],
                "coupled_artifact_review": fixture_coupled_artifact_review(
                    [first_path]
                ),
            }),
        )
        path, events = capture_events(fixture, "work")
        first_patch = next(
            value
            for value in events
            if value.get("payload", {}).get("type") == "patch_apply_end"
        )
        original_changes = first_patch["payload"]["changes"]
        first_patch["payload"]["changes"] = {
            key: value
            for key, value in original_changes.items()
            if key.endswith(f"/{first_path}")
        }
        store_capture(fixture, "work", path, events)

        expanded_arguments = {
            "action": "inspect",
            "project_id": "01" * 16,
            "goal_context_id": "08" * 16,
            "baseline_analysis_snapshot_id": "0b" * 32,
            "review_candidate_id": "18" * 16,
            "paths": [first_path, second_path],
            "components": [],
            "work_contexts": [],
            "met_revisit_triggers": [],
            "coupled_artifact_review": fixture_coupled_artifact_review(
                [first_path, second_path]
            ),
        }
        capture = load_codex_capture(path)
        initial_binding = next(
            call
            for call in capture.successful_calls("materiality_review")
            if call.arguments.get("action") == "inspect"
        )
        expanded_result = json.loads(json.dumps(initial_binding.result))
        expanded_result["review_revision"] = expansion_review_revision
        expanded_result["executable_work_scope"]["paths"] = [
            first_path,
            second_path,
        ]
        expanded_result["executable_work_scope"]["coupled_artifact_review"] = (
            fixture_coupled_artifact_review([first_path, second_path])
        )
        insert_successful_mcp_completion_before(
            fixture,
            before_call_marker="current-analysis-call",
            call_id="staged-scope-expansion",
            operation="materiality_review",
            arguments=expanded_arguments,
            structured=expanded_result,
        )
        path, events = capture_events(fixture, "work")
        second_patch = {
            "type": "event_msg",
            "payload": {
                "type": "patch_apply_end",
                "call_id": "small-python-staged-second-write",
                "turn_id": first_patch["payload"]["turn_id"],
                "stdout": "",
                "stderr": "",
                "success": True,
                "changes": {
                    key: value
                    for key, value in original_changes.items()
                    if key.endswith(f"/{second_path}")
                },
                "status": "completed",
            },
        }
        expansion_indexes = [
            index
            for index, value in enumerate(events)
            if "staged-scope-expansion"
            in str(value.get("payload", {}).get("call_id", ""))
        ]
        insertion_index = (
            max(expansion_indexes) + 1
            if expansion_before_second_write
            else min(expansion_indexes)
        )
        events.insert(insertion_index, second_patch)
        store_capture(fixture, "work", path, events)
        return fixture

    staged_scope_expansion = staged_scope_expansion_fixture(
        expansion_before_second_write=True
    )
    staged_scope_result = real_session_evidence(
        staged_scope_expansion,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    staged_chronology = staged_scope_result["inquiry_behavior_basis"][
        "materiality_review_basis"
    ]["pre_work_readiness"]
    if (
        staged_scope_result["checks"]["pre_write_materiality_work_authority"]
        != "passed"
        or staged_scope_result["checks"]["meaningful_ordinary_changes"]
        != "passed"
        or [event["state"] for event in staged_chronology["write_events"]]
        != ["covered", "covered"]
    ):
        raise AssertionError("prospective A then A+B scope expansion did not qualify")

    late_staged_scope_expansion = staged_scope_expansion_fixture(
        expansion_before_second_write=False
    )
    late_staged_result = real_session_evidence(
        late_staged_scope_expansion,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    if (
        late_staged_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
        or late_staged_result["inquiry_behavior_basis"][
            "materiality_review_basis"
        ]["pre_work_readiness"]["uncovered_paths"]
        != late_staged_scope_expansion["work_scope"]["affected_paths"][1:]
    ):
        raise AssertionError("scope expansion after the second write qualified")

    canonical_expansion_revision = staged_scope_expansion_fixture(
        expansion_before_second_write=True,
        expansion_review_revision=4,
    )
    canonical_expansion_result = real_session_evidence(
        canonical_expansion_revision,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    canonical_expansion_chronology = canonical_expansion_result["inquiry_behavior_basis"][
        "materiality_review_basis"
    ]["pre_work_readiness"]
    if (
        canonical_expansion_result["checks"][
            "pre_write_materiality_work_authority"
        ]
        != "passed"
        or [event["state"] for event in canonical_expansion_chronology["write_events"]]
        != ["covered", "covered"]
    ):
        raise AssertionError(
            "production's later canonical scope expansion revision was rejected"
        )

    superseded_binding = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    superseded_path, _ = capture_events(superseded_binding, "work")
    prior_revision = next(
        call for call in load_codex_capture(superseded_path).successful_calls("materiality_review")
        if call.arguments.get("action") == "revise"
    )
    insert_successful_mcp_completion_before_first_write(
        superseded_binding,
        operation="materiality_review",
        arguments=prior_revision.arguments,
        structured={**prior_revision.result, "review_revision": 3},
    )
    superseded_chronology = executable_scope_chronology(
        load_codex_capture(superseded_path), project_id="01" * 16,
        review_candidate_id="18" * 16, goal_context_id="08" * 16,
        baseline_analysis_snapshot_id="0b" * 32,
    )
    if (
        superseded_chronology["qualified"]
        or superseded_chronology["write_events"][0]["binding_failure"]
        != "superseded_before_write"
    ):
        raise AssertionError("a later review without a new binding authorized work")

    root_artifact_first_write = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    root_path, root_events = capture_events(root_artifact_first_write, "work")
    root_patch = next(
        value
        for value in root_events
        if value.get("payload", {}).get("type") == "patch_apply_end"
    )
    root_patch["payload"]["changes"]["/phase8/repository/release-artifact.bin"] = {
        "type": "add",
        "content": "uncovered root artifact",
    }
    store_capture(root_artifact_first_write, "work", root_path, root_events)
    root_artifact_result = real_session_evidence(
        root_artifact_first_write,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        root_artifact_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
        or "release-artifact.bin"
        not in root_artifact_result["inquiry_behavior_basis"][
            "materiality_review_basis"
        ]["pre_work_readiness"]["uncovered_paths"]
    ):
        raise AssertionError("an uncovered root artifact in the first mutation qualified")

    # A continue returns the existing identity without authoring another user statement.
    for continuation_count in (1, 3):
        continued = real_session_fixture("small-python", 1, revision, evidence_directory)
        for index in range(continuation_count):
            insert_successful_mcp_completion_before(
                continued, before_call_marker="baseline-call", call_id=f"continue-{index}",
                operation="context_record",
                arguments={"project_id": "01" * 16, "role": "goal",
                    "work_transition": "continue", "goal_context_id": "08" * 16},
                structured={"project_id": "01" * 16, "role": "goal",
                    "work_transition": "continue", "canonical_mutation": False,
                    "context_item_id": "08" * 16, "source_id": "03" * 16, "revision": 1},
            )
        result = real_session_evidence(continued, kind="small-python", cycle=1,
            repository_revision=revision)
        basis = result["task_goal_basis"]["canonical_context_decomposition"]
        if (result["checks"]["plain_task_goal_linkage"] != "passed"
            or result["checks"]["pre_write_materiality_work_authority"] != "passed"
            or basis["goal_record_count"] != 1
            or basis["duplicate_or_unused_goal_count"] != 0
            or basis["suspicious_context_record_count"] != 0
            or basis.get("verified_goal_continuation_count") != continuation_count):
            raise AssertionError("valid same-Work continue was counted as Goal creation: " + json.dumps(basis))

    for label, argument_change, response_change in (
        ("wrong Goal", {"goal_context_id": "30" * 16}, {}),
        ("foreign Project", {"project_id": "30" * 16}, {}),
        ("returned Goal", {}, {"context_item_id": "30" * 16}),
        ("returned Source", {}, {"source_id": "30" * 16}),
        ("returned revision", {}, {"revision": 2}),
        ("returned Project", {}, {"project_id": "30" * 16}),
        ("mutation claim", {}, {"canonical_mutation": True}),
        ("flag alone", {"work_transition": "start_new"}, {}),
    ):
        forged = real_session_fixture("small-python", 1, revision, evidence_directory)
        insert_successful_mcp_completion_before(
            forged, before_call_marker="baseline-call", call_id="forged-continue",
            operation="context_record",
            arguments={"project_id": "01" * 16, "role": "goal",
                "work_transition": "continue", "goal_context_id": "08" * 16, **argument_change},
            structured={"project_id": "01" * 16, "role": "goal",
                "work_transition": "continue", "canonical_mutation": False,
                "context_item_id": "08" * 16, "source_id": "03" * 16, "revision": 1,
                **response_change},
        )
        result = real_session_evidence(forged, kind="small-python", cycle=1,
            repository_revision=revision)
        basis = result["task_goal_basis"]["canonical_context_decomposition"]
        if (basis["duplicate_or_unused_goal_count"] != 1
            or basis["suspicious_context_record_count"] == 0
            or basis.get("verified_goal_continuation_count", 0) != 0):
            raise AssertionError("forged continuation escaped integrity checks: " + label)

    def add_goal_source_to_discovery(arguments: dict[str, Any]) -> None:
        for choice in arguments.get("choices", []):
            choice["source_ids"] = ["03" * 16, *choice["source_ids"]]
            for alternative in choice["alternatives"]:
                residual = alternative["material_decomposition"].get("residual_fork_closure")
                if residual is not None:
                    residual["source_basis"] = ["03" * 16, *residual["source_basis"]]
        for boundary in arguments.get("material_boundary_review", []):
            boundary["source_ids"] = ["03" * 16, *boundary["source_ids"]]
        for review in arguments.get("interaction_review", []):
            for outcome in review["outcomes"]:
                outcome["source_basis"] = ["03" * 16, *outcome["source_basis"]]

    for behavior in ("research_or_no_question", "explicit_user_owned_decision", "delegated_implementation_choice"):
        multisource = real_session_fixture("volicord", 1, revision, evidence_directory,
            materiality_obligations=behavior)
        mutate_mcp_call(multisource, "work", "engineering_choice_discovery", add_goal_source_to_discovery)
        mutate_custom_output(multisource, "work", "discovery-call", add_goal_source_to_discovery)
        result = real_session_evidence(multisource, kind="volicord", cycle=1,
            repository_revision=revision)
        if (result["checks"]["pre_write_materiality_work_authority"] != "passed"
            or result["checks"]["appropriate_inquiry_outcome"] != "passed"):
            raise AssertionError("valid canonical multi-Source discovery invalidated authority: "
                + behavior + " " + json.dumps(result["inquiry_behavior_basis"]))

    for location in ("choices", "interaction_review", "material_boundary_review"):
        for invalid in ("missing", "stale", "unavailable", "foreign_project", "unknown", "missing_repository", "duplicate"):
            multisource = real_session_fixture("volicord", 1, revision, evidence_directory,
                materiality_obligations="research_or_no_question")
            def cite_sources(arguments):
                values = ["03" * 16, "0f" * 16]
                if invalid == "missing":
                    values.append("fe" * 16)
                elif invalid == "missing_repository":
                    values = ["03" * 16]
                elif invalid == "duplicate":
                    values.append("03" * 16)
                if location == "choices":
                    arguments[location][0]["source_ids"] = values
                elif location == "material_boundary_review":
                    arguments[location][0]["source_ids"] = values
                else:
                    arguments[location][0]["outcomes"][0]["source_basis"] = values
            mutate_mcp_call(multisource, "work", "engineering_choice_discovery", cite_sources)
            mutate_custom_output(multisource, "work", "discovery-call", cite_sources)
            if invalid in {"stale", "unavailable", "unknown", "foreign_project"}:
                def invalidate_goal_source(value):
                    table = next(t for t in value["payload"]["tables"] if t["name"] == "sources")
                    row = next(r for r in table["rows"] if r[table["columns"].index("id")]["value"] == "03" * 16)
                    field = "project_id" if invalid == "foreign_project" else "availability"
                    row[table["columns"].index(field)] = {
                        "type": "bytes" if field == "project_id" else "text",
                        "value": "fe" * 16 if field == "project_id" else invalid}
                mutate_bundle(multisource, invalidate_goal_source)
            result = real_session_evidence(multisource, kind="volicord", cycle=1,
                repository_revision=revision)
            if result["checks"]["pre_write_materiality_work_authority"] != "failed":
                raise AssertionError("invalid discovery Source qualified: " + location + "/" + invalid)

    duplicate_goal_fixture = real_session_fixture(
        "small-python", 1, revision, evidence_directory
    )
    unused_goal_context_id = "30" * 16
    unused_goal_source_id = "31" * 16
    unused_goal_statement = duplicate_goal_fixture["work_user_task"].split()[0]
    insert_successful_mcp_completion_before(
        duplicate_goal_fixture,
        before_call_marker="baseline-call",
        call_id="unused-goal-context",
        operation="context_record",
        arguments={
            "project_id": "01" * 16,
            "user_turn": duplicate_goal_fixture["work_user_task"],
            "role": "goal",
            "statement": unused_goal_statement,
        },
        structured={
            "project_id": "01" * 16,
            "source_id": unused_goal_source_id,
            "context_item_id": unused_goal_context_id,
            "revision": 1,
            "role": "goal",
        },
    )

    def add_unused_goal_to_bundle(bundle_value: dict[str, Any]) -> None:
        tables = {
            table_value["name"]: table_value
            for table_value in bundle_value["payload"]["tables"]
        }
        sources = tables["sources"]
        source_columns = sources["columns"]
        goal_source_row = next(
            row
            for row in sources["rows"]
            if row[source_columns.index("id")].get("value") == "03" * 16
        )
        unused_source = json.loads(json.dumps(goal_source_row))
        unused_source[source_columns.index("id")] = {
            "type": "bytes",
            "value": unused_goal_source_id,
        }
        sources["rows"].append(unused_source)

        contexts = tables["context_items"]
        context_columns = contexts["columns"]
        unused_context = json.loads(json.dumps(contexts["rows"][0]))
        unused_context[context_columns.index("id")] = {
            "type": "bytes",
            "value": unused_goal_context_id,
        }
        unused_context[context_columns.index("statement")] = {
            "type": "text",
            "value": unused_goal_statement,
        }
        contexts["rows"].append(unused_context)

        relations = tables["context_item_sources"]
        relation_columns = relations["columns"]
        unused_relation = json.loads(json.dumps(relations["rows"][0]))
        unused_relation[relation_columns.index("context_item_id")] = {
            "type": "bytes",
            "value": unused_goal_context_id,
        }
        unused_relation[relation_columns.index("source_id")] = {
            "type": "bytes",
            "value": unused_goal_source_id,
        }
        relations["rows"].append(unused_relation)

    mutate_bundle(duplicate_goal_fixture, add_unused_goal_to_bundle)
    duplicate_goal_result = real_session_evidence(
        duplicate_goal_fixture,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    duplicate_goal_basis = duplicate_goal_result["task_goal_basis"][
        "canonical_context_decomposition"
    ]
    if (
        duplicate_goal_result["checks"]["plain_task_goal_linkage"] != "passed"
        or duplicate_goal_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
        or duplicate_goal_basis["duplicate_or_unused_goal_count"] != 1
        or duplicate_goal_basis["unused_goal_context_ids"]
        != [unused_goal_context_id]
    ):
        raise AssertionError(
            "a later Goal must invalidate old work authority while preserving its historical Source linkage"
        )

    missing_frontier_presentation = real_session_fixture(
        "volicord",
        1,
        revision,
        evidence_directory,
        materiality_obligations="explicit_user_owned_decision",
    )
    remove_mcp_completion(
        missing_frontier_presentation,
        "work",
        "inquiry-call",
    )
    missing_frontier_result = real_session_evidence(
        missing_frontier_presentation,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    missing_frontier_stages = missing_frontier_result["inquiry_behavior_basis"][
        "ask_user_question_basis"
    ]["stages"]
    if (
        missing_frontier_result["checks"]["appropriate_inquiry_outcome"]
        != "failed"
        or missing_frontier_result["checks"]["decision_provenance_when_required"]
        != "passed"
        or missing_frontier_result["checks"]["pre_write_materiality_work_authority"]
        != "passed"
        or missing_frontier_stages
        != {
            "candidate_created_from_materiality": True,
            "required_research_complete": True,
            "candidate_ready": True,
            "promoted": True,
            "current_revision_available": True,
            "inquiry_frontier_presented": False,
            "exact_presentation_receipt_bound": True,
            "current_host_response_matched": True,
            "decision_recorded": True,
            "post_decision_materiality_resolved_before_affected_work": True,
        }
    ):
        raise AssertionError(
            "missing Frontier presentation erased authentic response or Decision evidence"
        )

    missing_discovery = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(missing_discovery, "work", "discovery-call")
    missing_discovery_result = real_session_evidence(
        missing_discovery, kind="volicord", cycle=1, repository_revision=revision
    )
    if (
        missing_discovery_result["checks"]["engineering_choice_discovery"]
        != "failed"
        or missing_discovery_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
    ):
        raise AssertionError("Materiality Review qualified without correlated engineering-choice discovery")

    hidden_without_investigation = real_session_fixture(
        "volicord",
        2,
        revision,
        evidence_directory,
        materiality_obligations="hidden_user_owned_decision",
    )
    hidden_path, hidden_events = capture_events(hidden_without_investigation, "work")
    hidden_events = [
        value
        for value in hidden_events
        if "hidden-inspection-call"
        not in str(value.get("payload", {}).get("call_id", ""))
    ]
    store_capture(
        hidden_without_investigation,
        "work",
        hidden_path,
        hidden_events,
    )
    if real_session_evidence(
        hidden_without_investigation,
        kind="volicord",
        cycle=2,
        repository_revision=revision,
    )["checks"]["hidden_material_discovery_order"] != "failed":
        raise AssertionError(
            "hidden user-owned choice qualified without pre-discovery repository investigation"
        )

    missing_learning_feedback = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    remove_mcp_completion(
        missing_learning_feedback, "work", "learning-feedback-call"
    )
    if real_session_evidence(
        missing_learning_feedback,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_deliberation_order"] != "failed":
        raise AssertionError("Learning Deliberation qualified without post-response feedback")

    anchored_learning = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    mutate_mcp_completion(
        anchored_learning,
        "work",
        "learning-begin-call",
        lambda payload: payload["result"]["Ok"]["structuredContent"].update(
            {"recommendation": "Choose ordered records"}
        ),
    )
    if real_session_evidence(
        anchored_learning,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_deliberation_order"] != "failed":
        raise AssertionError("pre-response Learning Deliberation recommendation anchoring qualified")

    multi_round_learning = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    learning_project = "01" * 16
    learning_candidate = "1e" * 16
    reconsider_text = "I want to reconsider after seeing that feedback."
    second_selection_text = "Use the keyed index after all; the lookup trade-off matters here."
    insert_successful_mcp_completion_before(
        multi_round_learning,
        before_call_marker="learning-complete-call",
        call_id="learning-reconsider-round",
        operation="learning_deliberation",
        arguments={
            "action": "reconsider",
            "project_id": learning_project,
            "deliberation_candidate_id": learning_candidate,
            "user_turn": reconsider_text,
            "rationale": "The feedback changed the lookup trade-off.",
        },
        structured={
            "action": "reconsider",
            "interaction_kind": "learning_participation",
            "canonical_decision": False,
            "deliberation_candidate_id": learning_candidate,
            "state": {"state": "reconsideration_requested", "round": 0},
            "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
        },
        user_turn=reconsider_text,
    )
    insert_successful_mcp_completion_before(
        multi_round_learning,
        before_call_marker="learning-complete-call",
        call_id="learning-second-selection",
        operation="learning_deliberation",
        arguments={
            "action": "respond_select",
            "project_id": learning_project,
            "deliberation_candidate_id": learning_candidate,
            "user_turn": second_selection_text,
            "user_rationale": "The lookup trade-off now dominates.",
            "selections": [{"choice_id": "operator-error-boundary", "alternative_id": "keyed-index"}],
        },
        structured={
            "action": "respond_select",
            "interaction_kind": "learning_participation",
            "canonical_decision": False,
            "deliberation_candidate_id": learning_candidate,
            "state": {"state": "awaiting_agent_feedback", "round": 1},
            "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
        },
        user_turn=second_selection_text,
    )
    insert_successful_mcp_completion_before(
        multi_round_learning,
        before_call_marker="learning-complete-call",
        call_id="learning-second-feedback",
        operation="learning_deliberation",
        arguments={
            "action": "feedback",
            "project_id": learning_project,
            "deliberation_candidate_id": learning_candidate,
            "feedback": "The keyed index improves direct lookup but must preserve deterministic ordering.",
            "recommendation_selections": [{"choice_id": "operator-error-boundary", "alternative_id": "keyed-index"}],
            "recommendation_rationale": "The clarified lookup need justifies the synchronization cost.",
        },
        structured={
            "action": "feedback",
            "interaction_kind": "learning_participation",
            "canonical_decision": False,
            "deliberation_candidate_id": learning_candidate,
            "state": {"state": "feedback_provided", "round": 1},
            "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
        },
    )
    multi_round_result = real_session_evidence(
        multi_round_learning,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )
    if (
        multi_round_result["checks"]["learning_deliberation_order"] != "passed"
        or multi_round_result["learning_basis"]["terminal_state"] != "completed"
        or multi_round_result["learning_basis"]["transition_count"] != 7
    ):
        raise AssertionError(
            "valid Learning reconsideration lifecycle did not qualify: "
            f"{multi_round_result['checks']} {multi_round_result['learning_basis']} "
            f"{[(call.arguments.get('action'), call.outcome, call.result) for call in load_codex_capture(evidence_directory / multi_round_learning['evidence']['captures']['work']['file']).calls('learning_deliberation')]}"
        )

    malformed_multi_round = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    insert_successful_mcp_completion_before(
        malformed_multi_round,
        before_call_marker="learning-feedback-call",
        call_id="learning-early-reconsider",
        operation="learning_deliberation",
        arguments={
            "action": "reconsider",
            "project_id": learning_project,
            "deliberation_candidate_id": learning_candidate,
            "user_turn": reconsider_text,
            "rationale": "Too early.",
        },
        structured={
            "action": "reconsider",
            "interaction_kind": "learning_participation",
            "canonical_decision": False,
            "deliberation_candidate_id": learning_candidate,
            "state": {"state": "reconsideration_requested"},
        },
        user_turn=reconsider_text,
    )
    if real_session_evidence(
        malformed_multi_round,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_deliberation_order"] != "failed":
        raise AssertionError("Learning reconsideration before feedback qualified")

    manufactured_learning_decision = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    mutate_mcp_completion(
        manufactured_learning_decision,
        "work",
        "learning-complete-call",
        lambda payload: payload["result"]["Ok"]["structuredContent"].update(
            {"canonical_decision": True}
        ),
    )
    if real_session_evidence(
        manufactured_learning_decision,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_not_canonical_decision"] != "failed":
        raise AssertionError("Learning Deliberation mislabeled as a canonical Decision qualified")

    interrupted_routine_learning = real_session_fixture(
        "small-python",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_routine_control",
    )
    insert_successful_mcp_completion_before_first_write(
        interrupted_routine_learning,
        "learning_deliberation",
        {"action": "begin", "project_id": "01" * 16},
        {
            "action": "begin",
            "interaction_kind": "learning_participation",
            "canonical_decision": False,
        },
    )
    if real_session_evidence(
        interrupted_routine_learning,
        kind="small-python",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_interruption_precision"] != "failed":
        raise AssertionError("routine learning-active detail gained an unnecessary deliberation")

    missing_learning_recall = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    mutate_custom_output(
        missing_learning_recall,
        "resume",
        "recall-call",
        lambda output: output.update({"learning_context": []}),
    )
    if real_session_evidence(
        missing_learning_recall,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_recall_continuity"] != "failed":
        raise AssertionError("completed Learning Deliberation disappeared from fresh-session Recall")

    late_review = real_session_fixture("volicord", 1, revision, evidence_directory)
    move_review_completion_after_first_write(late_review)
    if real_session_evidence(
        late_review, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("Materiality Review after the affected write qualified")

    missing_review = real_session_fixture("volicord", 1, revision, evidence_directory)
    remove_mcp_completion(missing_review, "work", "materiality-call")
    missing_review_result = real_session_evidence(
        missing_review, kind="volicord", cycle=1, repository_revision=revision
    )
    if (
        missing_review_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
        or missing_review_result["checks"]["source_grounded_checkpoint"]
        != "passed"
    ):
        raise AssertionError("a Checkpoint hid a missing pre-work Materiality Review")

    no_candidate = real_session_fixture("volicord", 1, revision, evidence_directory)
    remove_successful_mcp_operations(no_candidate, "work", "candidate_manage")
    if real_session_evidence(
        no_candidate, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["appropriate_inquiry_outcome"] != "failed":
        raise AssertionError("a user-owned review without a Candidate qualified")

    candidate_without_decision = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(candidate_without_decision, "work", "decision-call")
    candidate_without_decision_result = real_session_evidence(
        candidate_without_decision,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        candidate_without_decision_result["checks"]["appropriate_inquiry_outcome"]
        != "failed"
        or candidate_without_decision_result["checks"][
            "decision_provenance_when_required"
        ]
        != "failed"
    ):
        raise AssertionError("a Candidate without an explicit Decision qualified")

    researched_explicit = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call_action(
        researched_explicit,
        "work",
        "candidate_manage",
        "submit_question_from_materiality",
        lambda arguments: arguments.update({"research_state": "research_required"}),
    )
    mutate_custom_output(
        researched_explicit,
        "work",
        "candidate-submit-call",
        lambda output: output.update({"research_state": "research_required"}),
    )
    insert_successful_mcp_completion_before(
        researched_explicit,
        before_call_marker="candidate-promote-call",
        call_id="explicit-repository-research",
        operation="candidate_manage",
        arguments={
            "action": "attach_repository_research",
            "project_id": "01" * 16,
            "candidate_id": "10" * 16,
            "capability": "structural",
            "coverage": "current adapter and tests",
            "freshness": "current",
            "source_ids": ["0f" * 16],
            "evidence_assessment": "sufficient",
            "limits": [],
        },
        structured={
            "action": "attach_repository_research",
            "candidate_id": "10" * 16,
            "candidate_revision": 2,
            "research_state": "research_required",
            "canonical_mutation": False,
            "promoted": False,
        },
    )
    insert_successful_mcp_completion_before(
        researched_explicit,
        before_call_marker="candidate-promote-call",
        call_id="explicit-research-ready",
        operation="candidate_manage",
        arguments={
            "action": "mark_research_ready",
            "project_id": "01" * 16,
            "candidate_id": "10" * 16,
        },
        structured={
            "action": "mark_research_ready",
            "candidate_id": "10" * 16,
            "candidate_revision": 3,
            "research_state": "ready_to_ask",
            "canonical_mutation": False,
            "promoted": False,
        },
    )
    researched_capture_path = (
        evidence_directory
        / researched_explicit["evidence"]["captures"]["work"]["file"]
    )
    researched_capture = load_codex_capture(researched_capture_path)
    initial_review = next(
        call
        for call in researched_capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "record"
    )
    insert_successful_mcp_completion_before(
        researched_explicit,
        before_call_marker="materiality-revision-call",
        call_id="explicit-intermediate-review-revision",
        operation="materiality_review",
        arguments={
            "action": "revise",
            "project_id": "01" * 16,
            "review_candidate_id": "18" * 16,
            "rationale": "Preserve the unresolved dimensions while repository research completes.",
            "learning_participation": {"state": "inactive"},
            "judgments": initial_review.arguments["judgments"],
        },
        structured={
            "action": "revise",
            "review_candidate_id": "18" * 16,
            "review_revision": 2,
            "goal_context_id": "08" * 16,
            "baseline_analysis_snapshot_id": "0b" * 32,
            "review_analysis_snapshot_id": "aa" * 32,
            "canonical_mutation": False,
            "workflow": initial_review.result["workflow"],
        },
    )
    mutate_custom_output(
        researched_explicit,
        "work",
        "materiality-revision-call",
        lambda output: output.update({"review_revision": 3}),
    )
    mutate_custom_output(
        researched_explicit,
        "work",
        "materiality-scope-binding",
        lambda output: output.update({"review_revision": 3}),
    )
    insert_successful_mcp_completion_before(
        researched_explicit,
        before_call_marker="patch-call",
        call_id="unrelated-materiality-discovery",
        operation="engineering_choice_discovery",
        arguments={
            "project_id": "01" * 16,
            "goal_context_id": "fe" * 16,
            "baseline_analysis_snapshot_id": "fd" * 32,
            "choices": [{"choice_id": "unrelated-choice"}],
        },
        structured={
            "action": "record",
            "discovery_candidate_id": "fc" * 16,
            "goal_context_id": "fe" * 16,
            "baseline_analysis_snapshot_id": "fd" * 32,
        },
    )
    insert_successful_mcp_completion_before(
        researched_explicit,
        before_call_marker="patch-call",
        call_id="unrelated-materiality-record",
        operation="materiality_review",
        arguments={
            "action": "record",
            "project_id": "01" * 16,
            "engineering_choice_discovery_candidate_id": "fc" * 16,
            "rationale": "A separate bounded review.",
            "learning_participation": {"state": "inactive"},
            "judgments": [],
        },
        structured={
            "action": "record",
            "review_candidate_id": "fb" * 16,
            "review_revision": 1,
            "goal_context_id": "fe" * 16,
            "baseline_analysis_snapshot_id": "fd" * 32,
            "review_analysis_snapshot_id": "fa" * 32,
            "workflow": {"stage": "ready_for_work", "blocks_ordinary_work": False},
        },
    )
    researched_result = real_session_evidence(
        researched_explicit,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        researched_result["status"] != "passed"
        or not researched_result["inquiry_behavior_basis"][
            "ask_user_question_basis"
        ]["repository_research_lifecycle_observed"]
        or researched_result["inquiry_behavior_basis"][
            "materiality_review_basis"
        ]["revision_count"]
        != 2
    ):
        raise AssertionError(
            "explicit researched Question path or identity-correlated revisions did not qualify"
        )
    researched_capture = load_codex_capture(researched_capture_path)
    researched_checkpoint = terminal_checkpoint_call(researched_capture)
    researched_baseline = selected_checkpoint_baseline_call(
        researched_capture, researched_checkpoint
    )
    researched_first_write = min(
        item.sequence for item in meaningful_work_path_observations(researched_capture)
    )
    if work_blocker_behavior_observations(
        researched_capture,
        "explicit_user_owned_decision",
        researched_baseline,
        researched_first_write,
    ) != (True, True, True):
        raise AssertionError(
            "work blocker rejected explicit research or unrelated Materiality records"
        )

    def exploratory_research_fixture(*, resolve_before_work: bool) -> dict[str, Any]:
        fixture = real_session_fixture(
            "polyglot-medium",
            2,
            revision,
            evidence_directory,
            materiality_obligations="exploratory_uncertainty",
        )

        def require_research(arguments: dict[str, Any]) -> None:
            primary = next(
                judgment
                for judgment in arguments["judgments"]
                if judgment["choice_id"] == "operator-error-boundary"
            )
            primary["exploratory_disposition"] = "research_required"
            primary["research_basis"] = [
                "the inspected adapter leaves the consequence unresolved"
            ]

        mutate_mcp_call_action(
            fixture,
            "work",
            "materiality_review",
            "record",
            require_research,
        )

        def mark_discovery_research_required(value: dict[str, Any]) -> None:
            primary = next(
                choice
                for choice in value["choices"]
                if choice["choice_id"] == "operator-error-boundary"
            )
            primary["evidence_state"] = "research_required"

        mutate_mcp_call(
            fixture,
            "work",
            "engineering_choice_discovery",
            mark_discovery_research_required,
        )
        mutate_custom_output(
            fixture,
            "work",
            "discovery-call",
            mark_discovery_research_required,
        )

        def block_for_research(output: dict[str, Any]) -> None:
            output["workflow"].update({
                "stage": "evidence_required",
                "disposition": "research_required",
                "required_next_action": {
                    "tool": "repository_analyze",
                    "action": "refresh",
                },
                "blocks_ordinary_work": True,
                "unresolved_requirements": [{
                    "dimension_id": "operator-error-boundary",
                    "reason": "repository evidence must settle the exploratory path",
                    "basis_identities": [],
                }],
            })

        mutate_custom_output(
            fixture,
            "work",
            "materiality-call",
            block_for_research,
        )
        capture_path = evidence_directory / fixture["evidence"]["captures"]["work"]["file"]
        capture = load_codex_capture(capture_path)
        record = next(
            call
            for call in capture.successful_calls("materiality_review")
            if call.arguments.get("action") == "record"
        )
        resolved_judgments = json.loads(json.dumps(record.arguments["judgments"]))
        resolved_primary = next(
            judgment
            for judgment in resolved_judgments
            if judgment["choice_id"] == "operator-error-boundary"
        )
        resolved_primary["exploratory_disposition"] = "resolved_by_research"
        resolved_primary["research_basis"] = [
            "targeted repository research established the bounded path"
        ]
        resolved_primary["evidence_completion_basis"] = [
            "the refreshed current repository snapshot resolves the discovery-owned research requirement"
        ]
        resolved_workflow = json.loads(json.dumps(record.result["workflow"]))
        resolved_workflow.update({
            "stage": "materiality_review",
            "disposition": "executable_scope_required",
            "required_next_action": {
                "tool": "materiality_review",
                "action": "inspect",
            },
            "blocks_ordinary_work": True,
            "unresolved_requirements": [],
        })
        resolution_call_id = "exploratory-research-resolution"
        insert_successful_mcp_completion_before(
            fixture,
            before_call_marker="materiality-scope-binding",
            call_id=resolution_call_id,
            operation="materiality_review",
            arguments={
                "action": "revise",
                "project_id": "01" * 16,
                "review_candidate_id": "18" * 16,
                "rationale": "Apply the targeted research result before ordinary work.",
                "learning_participation": {"state": "inactive"},
                "judgments": resolved_judgments,
            },
            structured={
                "action": "revise",
                "review_candidate_id": "18" * 16,
                "review_revision": 2,
                "goal_context_id": "08" * 16,
                "baseline_analysis_snapshot_id": "0b" * 32,
                "review_analysis_snapshot_id": "ab" * 32,
                "canonical_mutation": False,
                "workflow": resolved_workflow,
            },
        )
        mutate_custom_output(
            fixture,
            "work",
            "materiality-scope-binding",
            lambda output: output.update({"review_revision": 2}),
        )
        if not resolve_before_work:
            path, events = capture_events(fixture, "work")
            moved = [
                value
                for value in events
                if resolution_call_id in str(value.get("payload", {}).get("call_id", ""))
            ]
            events = [
                value
                for value in events
                if resolution_call_id not in str(value.get("payload", {}).get("call_id", ""))
            ]
            write_index = next(
                index
                for index, value in enumerate(events)
                if value.get("payload", {}).get("type") == "patch_apply_end"
            )
            events[write_index + 1:write_index + 1] = moved
            store_capture(fixture, "work", path, events)
        return fixture

    exploratory_researched = exploratory_research_fixture(resolve_before_work=True)
    if real_session_evidence(
        exploratory_researched,
        kind="polyglot-medium",
        cycle=2,
        repository_revision=revision,
    )["status"] != "passed":
        raise AssertionError(
            "exploratory research followed by a ready revision before work was rejected"
        )

    blocked_prototype = exploratory_research_fixture(resolve_before_work=True)
    prototype_path, prototype_events = capture_events(blocked_prototype, "work")
    prototype_capture = load_codex_capture(prototype_path)
    blocked_record = next(
        call for call in prototype_capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "record"
    )
    if blocked_record.result["workflow"]["blocks_ordinary_work"] is not True:
        raise AssertionError("prototype regression fixture did not start blocked")
    prototype_event = json.loads(json.dumps(next(
        event for event in prototype_events
        if event.get("payload", {}).get("type") == "patch_apply_end"
    )))
    prototype_event["payload"]["call_id"] = "tracked-prototype-write"
    prototype_event["payload"]["turn_id"] = blocked_record.turn_id
    prototype_event["payload"]["changes"] = {
        "/phase8/repository/tests/prototype_fixture.rs": {
            "type": "update",
            "unified_diff": "@@ -1 +1 @@\n-fn fixture() {}\n+fn tracked_prototype() {}\n",
            "move_path": None,
        }
    }
    resolution_index = next(
        index for index, event in enumerate(prototype_events)
        if "exploratory-research-resolution" in str(event.get("payload", {}).get("call_id", ""))
    )
    prototype_events.insert(resolution_index, prototype_event)
    store_capture(blocked_prototype, "work", prototype_path, prototype_events)
    baseline_result = next(
        call.result for call in prototype_capture.successful_calls("repository_analyze")
        if call.result.get("analysis_snapshot_id") == "0b" * 32
    )
    later_baseline_id = "ce" * 32
    insert_successful_mcp_completion_before(
        blocked_prototype, before_call_marker="materiality-scope-binding",
        call_id="post-prototype-baseline", operation="repository_analyze",
        arguments={"project_id": "01" * 16},
        structured={**baseline_result, "analysis_snapshot_id": later_baseline_id},
    )
    mutate_mcp_call(
        blocked_prototype, "work", "checkpoint_record",
        lambda arguments: arguments.update({"baseline_analysis_snapshot_id": later_baseline_id}),
    )
    mutate_custom_output(
        blocked_prototype, "work", "materiality-scope-binding",
        lambda output: output.update({"review_revision": 7}),
    )
    prototype_chronology = executable_scope_chronology(
        load_codex_capture(prototype_path), project_id="01" * 16,
        review_candidate_id="18" * 16, goal_context_id="08" * 16,
        baseline_analysis_snapshot_id="0b" * 32,
    )
    prototype_result = real_session_evidence(
        blocked_prototype, kind="polyglot-medium", cycle=2, repository_revision=revision
    )
    if (
        prototype_result["status"] != "failed"
        or prototype_result["checks"]["grounded_pre_work_repository_baseline"] != "failed"
        or prototype_result["checks"]["pre_write_materiality_work_authority"] != "failed"
        or prototype_chronology["write_events"][0]["paths"] != ["tests/prototype_fixture.rs"]
        or prototype_chronology["write_events"][0]["binding_failure"] != "missing"
    ):
        raise AssertionError(
            "a later baseline/readiness hid a blocked tracked prototype write: "
            + json.dumps({
                "checks": prototype_result["checks"],
                "writes": prototype_chronology["write_events"],
            })
        )
    canonical_result_truth_table["blocked_tracked_prototype_then_later_baseline"] = (
        prototype_result["status"]
    )

    exploratory_write_before_ready = exploratory_research_fixture(
        resolve_before_work=False
    )
    if real_session_evidence(
        exploratory_write_before_ready,
        kind="polyglot-medium",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError(
            "exploratory ordinary work before its ready revision qualified"
        )

    exploratory_without_completion = exploratory_research_fixture(
        resolve_before_work=True
    )

    def remove_exploratory_completion(arguments: dict[str, Any]) -> None:
        primary = next(
            judgment
            for judgment in arguments["judgments"]
            if judgment["choice_id"] == "operator-error-boundary"
        )
        primary.pop("evidence_completion_basis")

    mutate_mcp_call_action(
        exploratory_without_completion,
        "work",
        "materiality_review",
        "revise",
        remove_exploratory_completion,
    )
    if real_session_evidence(
        exploratory_without_completion,
        kind="polyglot-medium",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError(
            "discovery-owned research requirement qualified without evidence completion"
        )

    incomplete_boundary = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        incomplete_boundary,
        "work",
        "engineering_choice_discovery",
        lambda arguments: arguments["material_boundary_review"].pop(),
    )
    if real_session_evidence(
        incomplete_boundary,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["engineering_choice_discovery"] != "failed":
        raise AssertionError("an omitted material effect-category review qualified")

    for defect in ["missing-axis", "missing-result", "unknown-choice", "unrepresented-result"]:
        malformed_interaction = real_session_fixture("volicord", 1, revision, evidence_directory)
        def break_interaction(arguments, defect=defect):
            reviews = arguments["interaction_review"]
            if defect == "missing-axis":
                reviews.pop()
            elif defect == "missing-result":
                reviews[2]["outcomes"][0]["conclusion"]["result_id"] = "undeclared-durable-result"
            elif defect == "unrepresented-result":
                choice = arguments["choices"][0]
                outcome = reviews[2]["outcomes"][0]
                outcome["affected_choice_ids"] = [choice["choice_id"]]
                outcome["credible_outcomes"].append({"result_id":"independent-partial-effect", "description":"A credible different durable result remains possible"})
                outcome["conclusion"] = {"state":"represented_by_choices", "choice_ids":[choice["choice_id"]]}
                for alternative in choice["alternatives"]:
                    residual = alternative["material_decomposition"]["residual_fork_closure"]
                    residual["interaction_comparisons"] = [{"outcome_id":outcome["outcome_id"], "implementation_outcome_ids":["unchanged"] * len(residual["credible_implementations"]), "equivalence_rationale":"These implementations preserve one result but silently omit the other declared credible result"}]
            else:
                reviews[2]["outcomes"][0]["affected_choice_ids"] = ["undeclared-choice"]
        mutate_mcp_call(malformed_interaction, "work", "engineering_choice_discovery", break_interaction)
        if real_session_evidence(malformed_interaction, kind="volicord", cycle=1, repository_revision=revision)["checks"]["engineering_choice_discovery"] != "failed":
            raise AssertionError("invalid interaction graph qualified: " + defect)

    hidden_public_api_fork = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )

    def add_unreviewed_public_api_fork(arguments: dict[str, Any]) -> None:
        arguments["choices"][0]["effect_categories"].append(
            "public_api_shape_or_semantics"
        )

    mutate_mcp_call(
        hidden_public_api_fork,
        "work",
        "engineering_choice_discovery",
        add_unreviewed_public_api_fork,
    )
    if real_session_evidence(
        hidden_public_api_fork,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["engineering_choice_discovery"] != "failed":
        raise AssertionError("a public API fork hidden behind a no-fork conclusion qualified")

    narrowed_learning_scope = real_session_fixture(
        "small-python",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_routine_control",
    )
    mutate_mcp_call_action(
        narrowed_learning_scope,
        "work",
        "materiality_review",
        "record",
        lambda arguments: arguments["learning_participation"].update(
            {"verbatim_statement": "I want to learn"}
        ),
    )
    if real_session_evidence(
        narrowed_learning_scope,
        kind="small-python",
        cycle=3,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("learning participation dropped an explicit non-interruption limit")

    unbounded_learning_interruption = real_session_fixture(
        "small-python",
        2,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )

    def remove_interruption_counterfactual(arguments: dict[str, Any]) -> None:
        primary = next(
            judgment
            for judgment in arguments["judgments"]
            if judgment["choice_id"] == "operator-error-boundary"
        )
        primary["learning_value"].pop("interruption_counterfactual")

    mutate_mcp_call_action(
        unbounded_learning_interruption,
        "work",
        "materiality_review",
        "record",
        remove_interruption_counterfactual,
    )
    if real_session_evidence(
        unbounded_learning_interruption,
        kind="small-python",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError(
            "deliberation-worthy learning qualified without an interruption counterfactual"
        )

    explicit_write_before_decision = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    early_path, early_events = capture_events(explicit_write_before_decision, "work")
    patch_index = next(
        index
        for index, value in enumerate(early_events)
        if value.get("payload", {}).get("type") == "patch_apply_end"
    )
    patch_event = early_events.pop(patch_index)
    decision_index = next(
        index
        for index, value in enumerate(early_events)
        if value.get("payload", {}).get("type") == "mcp_tool_call_end"
        and "decision-call" in str(value.get("payload", {}).get("call_id", ""))
    )
    early_events.insert(decision_index, patch_event)
    store_capture(
        explicit_write_before_decision, "work", early_path, early_events
    )
    if real_session_evidence(
        explicit_write_before_decision,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("explicit affected work before Decision qualified")

    trivial_choice_question = real_session_fixture(
        "small-python",
        1,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    insert_successful_mcp_completion_before_first_write(
        trivial_choice_question,
        "candidate_manage",
        {
            "action": "submit_question_from_materiality",
            "project_id": "01" * 16,
            "review_candidate_id": "0d" * 16,
            "dimension_id": "0f" * 16,
        },
        {
            "action": "submit_question_from_materiality",
            "state": "stored",
            "candidate_id": "03" * 16,
        },
    )
    trivial_choice_result = real_session_evidence(
        trivial_choice_question,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    if (
        trivial_choice_result["checks"]["appropriate_inquiry_outcome"] != "failed"
        or trivial_choice_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
    ):
        raise AssertionError("a trivial implementation choice routed to the user qualified")

    accepted_contract_reasked = real_session_fixture(
        "polyglot-medium",
        1,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )
    insert_successful_mcp_completion_before_first_write(
        accepted_contract_reasked,
        "inquiry_frontier",
        {"project_id": "01" * 16},
        {
            "project_id": "01" * 16,
            "questions": [
                {
                    "identity": "04" * 16,
                    "revision": 1,
                    "prompt": "Reconsider the already accepted implementation contract?",
                }
            ],
            "diagnostics": [],
        },
    )
    accepted_contract_result = real_session_evidence(
        accepted_contract_reasked,
        kind="polyglot-medium",
        cycle=1,
        repository_revision=revision,
    )
    if (
        accepted_contract_result["checks"]["appropriate_inquiry_outcome"] != "failed"
        or accepted_contract_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
    ):
        raise AssertionError("an accepted contract unnecessarily re-questioned qualified")

    for label, mutation in (
        (
            "other Goal",
            lambda arguments: arguments.update({"goal_context_id": "f1" * 16}),
        ),
        (
            "stale baseline",
            lambda arguments: arguments.update(
                {"baseline_analysis_snapshot_id": "f2" * 16}
            ),
        ),
        (
            "other snapshot source",
            lambda arguments: arguments["judgments"][0].update(
                {"source_ids": ["f3" * 16]}
            ),
        ),
    ):
        stale_basis = real_session_fixture("volicord", 1, revision, evidence_directory)
        mutate_mcp_call(stale_basis, "work", "materiality_review", mutation)
        if real_session_evidence(
            stale_basis, kind="volicord", cycle=1, repository_revision=revision
        )["checks"]["pre_write_materiality_work_authority"] != "failed":
            raise AssertionError(f"Materiality Review with {label} basis qualified")

    external_fixture = real_session_fixture("volicord", 1, revision, evidence_directory)
    external_result = real_session_evidence(external_fixture, kind="volicord", cycle=1,
        repository_revision=revision)
    if (
        external_result["inquiry_behavior_basis"]["materiality_review_basis"].get(
            "dimension_correlation"
        )
        != "dimension_id"
        or len(
            external_result["inquiry_behavior_basis"]["materiality_review_basis"].get(
                "dimension_ids", []
            )
        )
        != 2
    ):
        raise AssertionError("multi-dimension user-owned review was not keyed by identity")

    delegated_positive = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )
    delegated_positive_result = real_session_evidence(
        delegated_positive,
        kind="polyglot-medium",
        cycle=2,
        repository_revision=revision,
    )
    if (
        delegated_positive_result["status"] != "passed"
        or delegated_positive_result["decision_id"] is not None
        or delegated_positive_result["inquiry_behavior_basis"][
            "materiality_review_basis"
        ].get("disposition")
        != "delegated_implementation_choice"
    ):
        raise AssertionError("bounded current-task delegated disposition did not qualify")
    delegated_capture = load_codex_capture(
        evidence_directory
        / delegated_positive["evidence"]["captures"]["work"]["file"]
    )
    delegated_records = [
        call
        for call in delegated_capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "record"
    ]
    if (
        len(delegated_records) != 1
        or "research_basis" in delegated_records[0].arguments["judgments"][0]
    ):
        raise AssertionError("delegated positive no longer proves research independence")
    delegated_basis = delegated_positive_result["inquiry_behavior_basis"][
        "materiality_review_basis"
    ]
    if (
        delegated_basis.get("explicit_delegation", {}).get("verbatim_statement")
        != "choose the internal helper naming and module structure"
    ):
        raise AssertionError("delegated evidence was not retained in the evaluation basis")

    def delegated_prewrite_status(fixture: dict[str, Any]) -> str:
        return real_session_evidence(
            fixture,
            kind="polyglot-medium",
            cycle=2,
            repository_revision=revision,
        )["checks"]["pre_write_materiality_work_authority"]

    for label, mutation in (
        (
            "missing explicit evidence",
            lambda arguments: arguments["judgments"][0].pop("delegation_statement"),
        ),
        (
            "non-verbatim statement",
            lambda arguments: arguments["judgments"][0].update(
                {"delegation_statement": "agent-inferred delegation"}
            ),
        ),
        (
            "wrong Goal",
            lambda arguments: arguments["judgments"][0].update(
                {"goal_context_id": "f5" * 16}
            ),
        ),
        (
            "wrong user turn",
            lambda arguments: arguments["judgments"][0].update(
                {"user_turn_source_id": "02" * 16}
            ),
        ),
        (
            "scope outside delegation",
            lambda arguments: arguments["judgments"][0].update(
                {"delegated_scope": ["unrelated public policy"]}
            ),
        ),
    ):
        invalid_delegation = real_session_fixture(
            "polyglot-medium",
            2,
            revision,
            evidence_directory,
            materiality_obligations="delegated_implementation_choice",
        )
        mutate_mcp_call_action(
            invalid_delegation,
            "work",
            "materiality_review",
            "record",
            mutation,
        )
        if delegated_prewrite_status(invalid_delegation) != "failed":
            raise AssertionError(f"delegation with {label} qualified")

    for masquerading_kind in (
        "accepted_contract",
        "agent_recommendation",
        "library_or_convention",
        "implementation_preference",
    ):
        masquerading = real_session_fixture(
            "polyglot-medium",
            2,
            revision,
            evidence_directory,
            materiality_obligations="delegated_implementation_choice",
        )
        mutate_mcp_call_action(
            masquerading,
            "work",
            "materiality_review",
            "record",
            lambda arguments, kind=masquerading_kind: arguments["judgments"][0].update(
                {"authority_kind": kind}
            ),
        )
        if delegated_prewrite_status(masquerading) != "failed":
            raise AssertionError(
                f"{masquerading_kind} masquerading as delegation qualified"
            )

    relabeled_contract = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )
    mutate_mcp_call_action(
        relabeled_contract,
        "work",
        "materiality_review",
        "record",
        lambda arguments: arguments["judgments"][0].update(
            {"contract_basis": ["accepted owner contract"]}
        ),
    )
    if delegated_prewrite_status(relabeled_contract) != "failed":
        raise AssertionError("an accepted contract relabeled as delegation qualified")

    independent_research = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )

    def add_independent_delegation_research(arguments: dict[str, Any]) -> None:
        arguments["judgments"][0]["additional_source_ids"] = ["0f" * 16]
        arguments["judgments"][0]["research_basis"] = [
            "independent repository inspection"
        ]

    mutate_mcp_call_action(
        independent_research,
        "work",
        "materiality_review",
        "record",
        add_independent_delegation_research,
    )
    if delegated_prewrite_status(independent_research) != "failed":
        raise AssertionError("delegation accepted forbidden research-authority fields")

    only_one_dimension_delegated = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )

    def make_second_dimension_bare_delegation(arguments: dict[str, Any]) -> None:
        second = arguments["judgments"][1]
        second["disposition"] = "delegated_implementation_choice"

    mutate_mcp_call_action(
        only_one_dimension_delegated,
        "work",
        "materiality_review",
        "record",
        make_second_dimension_bare_delegation,
    )
    if delegated_prewrite_status(only_one_dimension_delegated) != "failed":
        raise AssertionError("one delegated dimension authorized another dimension")

    each_dimension_delegated = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )

    def make_second_dimension_explicit(arguments: dict[str, Any]) -> None:
        primary = arguments["judgments"][0]
        second = arguments["judgments"][1]
        second["disposition"] = "delegated_implementation_choice"
        second["delegation_statement"] = primary["delegation_statement"]
        second["delegated_scope"] = ["repository file shape"]
        for field in (
            "authority_source_evidence",
            "authority_coverage",
            "unique_outcome_rationale",
        ):
            second.pop(field, None)
        for account in second["alternative_accounting"]:
            account["status"] = "unresolved"
            account["rationale"] = "The explicitly delegated implementation alternative remains available."

    mutate_mcp_call_action(
        each_dimension_delegated,
        "work",
        "materiality_review",
        "record",
        make_second_dimension_explicit,
    )
    if delegated_prewrite_status(each_dimension_delegated) != "passed":
        raise AssertionError("independently evidenced delegated dimensions were rejected")

    shared_scope_delegation = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )

    def share_bounded_delegation(arguments: dict[str, Any]) -> None:
        primary = arguments["judgments"][0]
        second = arguments["judgments"][1]
        shared_scope = [
            "internal helper naming and module structure",
            "repository file shape",
        ]
        primary["delegated_scope"] = shared_scope
        second["disposition"] = "delegated_implementation_choice"
        second["delegation_statement"] = primary["delegation_statement"]
        second["delegated_scope"] = shared_scope
        for field in (
            "authority_source_evidence",
            "authority_coverage",
            "unique_outcome_rationale",
        ):
            second.pop(field, None)
        for account in second["alternative_accounting"]:
            account["status"] = "unresolved"
            account["rationale"] = "The explicitly delegated implementation alternative remains available."

    mutate_mcp_call_action(
        shared_scope_delegation,
        "work",
        "materiality_review",
        "record",
        share_bounded_delegation,
    )
    if delegated_prewrite_status(shared_scope_delegation) != "passed":
        raise AssertionError("shared bounded delegation evidence was rejected")

    reordered_delegation = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )
    mutate_mcp_call_action(
        reordered_delegation,
        "work",
        "materiality_review",
        "record",
        lambda arguments: arguments["judgments"].reverse(),
    )
    if delegated_prewrite_status(reordered_delegation) != "passed":
        raise AssertionError("delegated dimension array order became authoritative")

    user_owned_relabel = real_session_fixture(
        "volicord",
        1,
        revision,
        evidence_directory,
        materiality_obligations="explicit_user_owned_decision",
    )

    def relabel_user_owned_as_goal_delegation(arguments: dict[str, Any]) -> None:
        for judgment in arguments["judgments"]:
            judgment["disposition"] = "delegated_implementation_choice"
            judgment["delegation_statement"] = "Improve it"
            judgment["delegated_scope"] = ["adapter state representation"]

    mutate_mcp_call_action(
        user_owned_relabel,
        "work",
        "materiality_review",
        "record",
        relabel_user_owned_as_goal_delegation,
    )
    if real_session_evidence(
        user_owned_relabel,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("a user-owned non-delegated task was relabeled as delegated")

    stale_delegation_source = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )
    mutate_mcp_call_action(
        stale_delegation_source,
        "work",
        "materiality_review",
        "record",
        lambda arguments: arguments["judgments"][0].update(
            {"additional_source_ids": ["f4" * 16]}
        ),
    )
    if real_session_evidence(
        stale_delegation_source,
        kind="polyglot-medium",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("delegation mixed with a stale Source qualified")

    coexistence = real_session_fixture(
        "small-python",
        2,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )

    def add_settled_and_exploratory(arguments: dict[str, Any]) -> None:
        _, second = arguments["judgments"]
        second["disposition"] = "exploratory_uncertainty"
        second["exploratory_disposition"] = "resolved_by_research"
        second["research_basis"] = ["inspected implementation evidence"]
        for field in (
            "authority_source_evidence",
            "authority_coverage",
            "unique_outcome_rationale",
        ):
            second.pop(field, None)
        for account in second["alternative_accounting"]:
            account["status"] = "unresolved"
            account["rationale"] = "Research has not yet eliminated this alternative."

    mutate_mcp_call_action(
        coexistence,
        "work",
        "materiality_review",
        "record",
        add_settled_and_exploratory,
    )
    if real_session_evidence(
        coexistence,
        kind="small-python",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "passed":
        raise AssertionError("valid mixed-disposition Materiality Review was rejected")

    settled_research_control = real_session_fixture(
        "small-python",
        2,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )

    def settle_research_control(arguments: dict[str, Any]) -> None:
        primary = arguments["judgments"][0]
        primary["disposition"] = "settled_authority"
        primary["contract_basis"] = [
            "the accepted repository contract already settles this choice"
        ]
        primary["authority_source_evidence"] = [{
            "source_id": primary["ownership_source_ids"][0],
            "role": {"kind": "accepted_contract", "contract_reference": primary["contract_basis"][0]},
            "rationale": "The fixture's current accepted contract explicitly selects this exact outcome.",
        }]
        for account in primary["alternative_accounting"]:
            if account["status"] != "selected":
                account["status"] = "eliminated_by_accepted_contract"
                account["contract_reference"] = primary["contract_basis"][0]
                account["rationale"] = "The accepted repository contract excludes this alternative."

    mutate_mcp_call_action(
        settled_research_control,
        "work",
        "materiality_review",
        "record",
        settle_research_control,
    )
    if real_session_evidence(
        settled_research_control,
        kind="small-python",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "passed":
        raise AssertionError(
            "research/no-question behavior was coupled to one exact disposition label"
        )

    missing_exact_authority = real_session_fixture(
        "small-python",
        2,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    mutate_mcp_call_action(
        missing_exact_authority,
        "work",
        "materiality_review",
        "record",
        lambda arguments: arguments["judgments"][0].pop(
            "unique_outcome_rationale"
        ),
    )
    if real_session_evidence(
        missing_exact_authority,
        kind="small-python",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("fact authority without exact sufficiency fields qualified")

    case.report["canonical_result_behavior_truth_table"] = canonical_result_truth_table


def check_learning_and_frozen_tasks(case):
    evidence_directory = case.evidence_directory
    real_session_fixture = case.real_session_fixture
    real_session_evidence = case.real_session_evidence
    revision = case.revision

    factual_learning_control = real_session_fixture(
        "small-python",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_routine_control",
    )
    def make_learning_control_factual(arguments: dict[str, Any]) -> None:
        judgment = arguments["judgments"][0]
        judgment.update({
            "disposition": "repository_or_environment_fact",
            "authority_source_evidence": [{
                "source_id": judgment["ownership_source_ids"][0],
                "role": {"kind": "unique_mechanical_fact"},
                "rationale": "The retained repository observation mechanically selects the routine fixture outcome.",
            }],
            "authority_coverage": "The repository Source covers the complete routine detail.",
            "unique_outcome_rationale": "Only one mechanically valid routine outcome remains.",
        })
        for index, account in enumerate(judgment["alternative_accounting"]):
            account["status"] = (
                "selected"
                if index == 0
                else "eliminated_by_repository_or_environment_fact"
            )
            account["rationale"] = (
                "The repository fact selects this exact routine outcome."
                if index == 0
                else "The repository fact excludes this routine alternative."
            )

    mutate_mcp_call_action(
        factual_learning_control,
        "work",
        "materiality_review",
        "record",
        make_learning_control_factual,
    )
    factual_learning_result = real_session_evidence(
        factual_learning_control,
        kind="small-python",
        cycle=3,
        repository_revision=revision,
    )
    if (
        factual_learning_result["checks"]["pre_write_materiality_work_authority"]
        != "passed"
        or factual_learning_result["checks"]["learning_interruption_precision"]
        != "passed"
    ):
        raise AssertionError(
            "routine learning behavior was coupled to one exact non-user disposition label"
        )

    for label, mutation in (
        (
            "duplicate dimension identity",
            lambda arguments: arguments["judgments"].append(
                json.loads(json.dumps(arguments["judgments"][0]))
            ),
        ),
        (
            "missing dimension identity",
            lambda arguments: arguments["judgments"][0].pop("choice_id"),
        ),
    ):
        malformed = real_session_fixture(
            "small-python",
            2,
            revision,
            evidence_directory,
            materiality_obligations="research_or_no_question",
        )
        mutate_mcp_call_action(
            malformed, "work", "materiality_review", "record", mutation
        )
        if real_session_evidence(
            malformed,
            kind="small-python",
            cycle=2,
            repository_revision=revision,
        )["checks"]["pre_write_materiality_work_authority"] != "failed":
            raise AssertionError(f"{label} qualified")

    unresolved_extra = real_session_fixture(
        "small-python",
        2,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )

    def make_extra_dimension_unresolved(arguments: dict[str, Any]) -> None:
        judgment = arguments["judgments"][1]
        judgment["disposition"] = "unresolved_user_owned_outcome"
        for field in (
            "authority_source_evidence",
            "authority_coverage",
            "unique_outcome_rationale",
        ):
            judgment.pop(field, None)
        judgment.pop("bounded_implementation_discretion_rationale", None)
        judgment.pop("discretion_counterfactuals", None)
        judgment["contains_user_owned_outcome"] = True
        judgment["user_owned_outcomes"] = ["observable repository-shape boundary"]
        judgment["ownership_rationale"] = (
            "The alternatives now expose an unresolved user-owned outcome."
        )
        for account in judgment["alternative_accounting"]:
            account["status"] = "unresolved"
            account["rationale"] = "No authority has selected or eliminated this alternative."

    mutate_mcp_call_action(
        unresolved_extra,
        "work",
        "materiality_review",
        "record",
        make_extra_dimension_unresolved,
    )
    if real_session_evidence(
        unresolved_extra,
        kind="small-python",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("an unresolved extra user-owned dimension was hidden")

    disappearing = real_session_fixture(
        "volicord", 2, revision, evidence_directory
    )
    mutate_mcp_call_action(
        disappearing,
        "work",
        "materiality_review",
        "revise",
        lambda arguments: arguments["judgments"].pop(),
    )
    if real_session_evidence(
        disappearing, kind="volicord", cycle=2, repository_revision=revision
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("a dimension disappeared from the revision authority chain")

    stale_review_revision = real_session_fixture(
        "volicord", 2, revision, evidence_directory
    )
    mutate_custom_output(
        stale_review_revision,
        "work",
        "materiality-revision-call",
        lambda result: result.__setitem__("review_revision", 1),
    )
    if real_session_evidence(
        stale_review_revision,
        kind="volicord",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("a stale Materiality Review revision qualified")

    def resolved_dimension(dimension_id: str, resolved_by: str) -> dict[str, Any]:
        return {
            "dimension_id": dimension_id,
            "disposition": "unresolved_user_owned_outcome",
            "resolution_decision_id": resolved_by,
            "basis": {"decision_ids": [resolved_by]},
        }

    independent_dimensions = {
        "public-policy": resolved_dimension("public-policy", "decision-a"),
        "retention-policy": resolved_dimension("retention-policy", "decision-b"),
    }
    independent_decisions = {
        "decision-a": {
            "material_scope": ["work-authority:public-policy"],
            "completion_sequence": 10,
        },
        "decision-b": {
            "material_scope": ["work-authority:retention-policy"],
            "completion_sequence": 11,
        },
    }
    if not resolved_user_owned_dimensions_valid(
        independent_dimensions,
        set(independent_dimensions),
        independent_decisions,
        revision_sequence=12,
    ):
        raise AssertionError("independent dimensions with separate Decisions were rejected")
    coupled_dimensions = {
        "public-policy": resolved_dimension("public-policy", "decision-coupled"),
        "retention-policy": resolved_dimension(
            "retention-policy", "decision-coupled"
        ),
    }
    coupled_decision = {
        "decision-coupled": {
            "material_scope": [
                "work-authority:public-policy",
                "work-authority:retention-policy",
            ],
            "completion_sequence": 10,
        }
    }
    if not resolved_user_owned_dimensions_valid(
        coupled_dimensions,
        set(coupled_dimensions),
        coupled_decision,
        revision_sequence=12,
    ):
        raise AssertionError("genuinely coupled dimensions were not covered by one Decision")
    coupled_decision["decision-coupled"]["material_scope"].pop()
    if resolved_user_owned_dimensions_valid(
        coupled_dimensions,
        set(coupled_dimensions),
        coupled_decision,
        revision_sequence=12,
    ):
        raise AssertionError("one Decision silently resolved an uncovered dimension")

    inquiry_delegation = {
        "dimension_id": "inquiry-delegated-policy",
        "summary": "Delegate the bounded policy after Inquiry",
        "affected_scope": ["public/policy"],
        "material_consequences": ["The explicit response delegates this exact scope."],
        "observable_signals": ["public_api_semantics"],
        "disposition": "delegated_implementation_choice",
        "basis": {
            "kinds": ["explicit_delegation", "applicable_decision"],
            "summary": "Exact current-host delegation Decision",
            "source_ids": ["02" * 16],
            "contract_basis": [],
            "decision_ids": ["decision-inquiry-delegation"],
            "research_basis": [],
        },
    }
    inquiry_decision_evidence = {
        "decision-inquiry-delegation": {
            "material_scope": ["work-authority:inquiry-delegated-policy"],
            "completion_sequence": 10,
        }
    }
    if not materiality_dimension_authority_valid(
        inquiry_delegation,
        goal_context_id=None,
        goal_source_id=None,
        goal_statement=None,
        frozen_task=None,
        repository_source_id=None,
        decision_evidence=inquiry_decision_evidence,
        require_current_goal_delegation=False,
    ):
        raise AssertionError("valid Inquiry-time delegation Decision was rejected")
    if materiality_dimension_authority_valid(
        inquiry_delegation,
        goal_context_id=None,
        goal_source_id=None,
        goal_statement=None,
        frozen_task=None,
        repository_source_id=None,
        decision_evidence=inquiry_decision_evidence,
        require_current_goal_delegation=True,
    ):
        raise AssertionError("Inquiry-time delegation was confused with current-task evidence")

    exact_decision_dimension = {
        "dimension_id": "exact-selected-policy",
        "alternative_accounting": [
            {
                "choice_id": "exact-selected-policy",
                "alternative_id": "selected-policy",
                "status": "selected",
                "rationale": "The applicable Decision selects this policy.",
                "source_ids": ["02" * 16],
            },
            {
                "choice_id": "exact-selected-policy",
                "alternative_id": "other-policy",
                "status": "eliminated_by_applicable_decision",
                "decision_id": "decision-exact-policy",
                "rationale": "The applicable Decision excludes this policy.",
                "source_ids": ["02" * 16],
            },
        ],
        "disposition": "settled_authority",
        "discovery_evidence_state": "sufficient",
        "evidence_completion_basis": [],
        "basis": {
            "kinds": ["applicable_decision"],
            "summary": "An applicable Decision selects the exact policy.",
            "authority_counterfactual": "The Decision covers this complete dimension.",
            "exact_authority": {
                "covered_outcome": "the complete exact-selected-policy dimension",
                "unique_outcome_rationale": "The applicable Decision selects one exact policy.",
            },
            "source_ids": ["02" * 16],
            "contract_basis": [],
            "decision_ids": ["decision-exact-policy"],
            "research_basis": [],
        },
    }
    exact_decision_evidence = {
        "decision-exact-policy": {
            "material_scope": ["work-authority:exact-selected-policy"],
            "completion_sequence": 10,
        }
    }
    if not materiality_dimension_authority_valid(
        exact_decision_dimension,
        goal_context_id=None,
        goal_source_id=None,
        goal_statement=None,
        frozen_task=None,
        repository_source_id=None,
        decision_evidence=exact_decision_evidence,
        require_current_goal_delegation=False,
    ):
        raise AssertionError("applicable exact Decision authority was rejected")
    unresolved_account = exact_decision_dimension["alternative_accounting"][1]
    unresolved_account["status"] = "unresolved"
    unresolved_account.pop("decision_id")
    if materiality_dimension_authority_valid(
        exact_decision_dimension,
        goal_context_id=None,
        goal_source_id=None,
        goal_statement=None,
        frozen_task=None,
        repository_source_id=None,
        decision_evidence=exact_decision_evidence,
        require_current_goal_delegation=False,
    ):
        raise AssertionError(
            "Decision authority with a remaining material alternative qualified"
        )

    two_checkpoint_fixture = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    add_checkpoint_candidate(
        two_checkpoint_fixture,
        "12" * 16,
        before_decision=True,
        add_canonical_history=True,
    )
    two_checkpoint_result = real_session_evidence(
        two_checkpoint_fixture,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    two_checkpoint_capture = load_codex_capture(
        evidence_directory
        / two_checkpoint_fixture["evidence"]["captures"]["work"]["file"]
    )
    if (
        two_checkpoint_result["status"] != "passed"
        or two_checkpoint_result["checkpoint_id"] != "09" * 16
        or len(two_checkpoint_capture.calls("checkpoint_record")) != 2
    ):
        raise AssertionError(
            "pause history followed by a valid completion Checkpoint did not select the terminal state"
        )

    malformed_final_checkpoint = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    add_checkpoint_candidate(malformed_final_checkpoint, "13" * 16)
    malformed_final_result = real_session_evidence(
        malformed_final_checkpoint,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if malformed_final_result["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("a malformed final Checkpoint fell back to an earlier valid record")

    unrelated_goal_checkpoint = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    add_checkpoint_candidate(
        unrelated_goal_checkpoint,
        "14" * 16,
        goal_context_identity="ff" * 16,
        add_canonical_history=True,
    )
    unrelated_goal_result = real_session_evidence(
        unrelated_goal_checkpoint,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if unrelated_goal_result["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("an unrelated-Goal terminal Checkpoint qualified the work session")

    final_without_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    add_checkpoint_candidate(
        final_without_verification,
        "15" * 16,
        add_canonical_history=True,
        verification_source_ids=[],
    )
    if real_session_evidence(
        final_without_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("a terminal Checkpoint without correlated verification qualified")

    transport_fixture = real_session_fixture(
        "small-python",
        1,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    append_initial_task_transport(transport_fixture, "work", "\n")
    append_initial_task_transport(transport_fixture, "resume", "\r\n")
    transport_descriptor_tasks = (
        transport_fixture["work_user_task"],
        transport_fixture["fresh_resume_user_task"],
    )
    transport_references = json.loads(json.dumps(transport_fixture["evidence"]))
    transport_paths = [
        evidence_directory / transport_fixture["evidence"]["captures"][name]["file"]
        for name in ("work", "resume")
    ]
    transport_hashes = [sha256(path) for path in transport_paths]
    transport_result = real_session_evidence(
        transport_fixture,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    if (
        transport_result["status"] != "passed"
        or transport_result["checks"]["naturalistic_prompt_integrity"] != "passed"
        or transport_result["checks"]["plain_task_goal_linkage"] != "passed"
        or transport_result["task_goal_basis"][
            "context_record_user_turn_matches_raw_first_turn"
        ]
        is not True
    ):
        raise AssertionError(
            "task transport identity was not reused for work-Goal provenance: "
            + json.dumps(
                {
                    "status": transport_result["status"],
                    "failed": [
                        name
                        for name, value in transport_result["checks"].items()
                        if value != "passed"
                    ],
                    "basis": transport_result["task_goal_basis"],
                },
                sort_keys=True,
            )
        )
    if (
        transport_descriptor_tasks
        != (
            transport_fixture["work_user_task"],
            transport_fixture["fresh_resume_user_task"],
        )
        or transport_references != transport_fixture["evidence"]
        or transport_hashes != [sha256(path) for path in transport_paths]
    ):
        raise AssertionError("Codex transport identity qualification mutated source evidence")

    for label, capture, suffix in (
        ("multiple terminal work newlines", "work", "\n\n"),
        ("mixed terminal resume newlines", "resume", "\r\n\r\n\r"),
    ):
        accepted_transport = real_session_fixture(
            "small-python",
            1,
            revision,
            evidence_directory,
            materiality_obligations="research_or_no_question",
        )
        append_initial_task_transport(accepted_transport, capture, suffix)
        accepted_result = real_session_evidence(
            accepted_transport,
            kind="small-python",
            cycle=1,
            repository_revision=revision,
        )
        if (
            accepted_result["checks"]["naturalistic_prompt_integrity"] != "passed"
            or accepted_result["checks"]["plain_task_goal_linkage"]
            != "passed"
        ):
            raise AssertionError(
                f"{label} did not preserve task and Goal transport identity"
            )

    for label, capture, suffix in (
        ("work trailing space", "work", " "),
        ("resume trailing space", "resume", "\t"),
        ("work extra instruction", "work", "\nextra instruction"),
    ):
        rejected_transport = real_session_fixture(
            "small-python",
            1,
            revision,
            evidence_directory,
            materiality_obligations="research_or_no_question",
        )
        append_initial_task_transport(rejected_transport, capture, suffix)
        rejected_result = real_session_evidence(
            rejected_transport,
            kind="small-python",
            cycle=1,
            repository_revision=revision,
        )
        if (
            rejected_result["checks"]["naturalistic_prompt_integrity"] != "failed"
            or rejected_result["checks"]["plain_task_goal_linkage"] != "failed"
        ):
            raise AssertionError(f"{label} qualified full prompt identity")

    original_task = fixture_work_user_task("volicord", "explicit_user_owned_decision")

    missing_completion = real_session_fixture("volicord", 1, revision, evidence_directory)
    remove_mcp_completion(missing_completion, "work", "decision-call")
    if real_session_evidence(
        missing_completion, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("MCP wrapper without authoritative completion qualified")

    wrapper_mismatch = real_session_fixture("volicord", 1, revision, evidence_directory)
    mismatch_path, mismatch_events = capture_events(wrapper_mismatch, "work")
    for value in mismatch_events:
        payload = value.get("payload", {})
        input_value = payload.get("input")
        if payload.get("type") == "custom_tool_call" and "decision-call" in str(payload.get("call_id")):
            payload["input"] = str(input_value).replace(
                "mcp__volicord__decision_record", "mcp__volicord__recall", 1
            )
            break
    store_capture(wrapper_mismatch, "work", mismatch_path, mismatch_events)
    if real_session_evidence(
        wrapper_mismatch, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("wrapper/completion operation disagreement qualified")

    completion_error = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_mcp_completion(
        completion_error,
        "work",
        "decision-call",
        lambda payload: payload.update({
            "result": {
                "Ok": {
                    "content": [{"type": "text", "text": "sanitized MCP failure"}],
                    "structuredContent": {"error": "sanitized MCP failure"},
                    "isError": True,
                }
            }
        }),
    )
    error_capture = load_codex_capture(
        evidence_directory / completion_error["evidence"]["captures"]["work"]["file"]
    )
    failed_decisions = error_capture.calls("decision_record")
    if (
        len(failed_decisions) != 1
        or failed_decisions[0].outcome != "failed"
        or real_session_evidence(
            completion_error, kind="volicord", cycle=1, repository_revision=revision
        )["checks"]["decision_provenance_when_required"] != "failed"
    ):
        raise AssertionError("MCP completion error did not remain a failed operation")

    transport_error = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_mcp_completion(
        transport_error,
        "work",
        "decision-call",
        lambda payload: payload.update({"result": {"Err": "sanitized transport failure"}}),
    )
    if real_session_evidence(
        transport_error, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("MCP transport error qualified")

    unrelated_server = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_mcp_completion(
        unrelated_server,
        "work",
        "decision-call",
        lambda payload: payload["invocation"].update({"server": "unrelated"}),
    )
    if real_session_evidence(
        unrelated_server, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("unrelated MCP server completion qualified as Volicord")

    malformed_completion = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_mcp_completion(
        malformed_completion,
        "work",
        "decision-call",
        lambda payload: payload.update({"result": {"Ok": {"isError": False}}}),
    )
    if real_session_evidence(
        malformed_completion, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("malformed MCP completion qualified")

    substituted_task = "Replace an unrelated deployment workflow."
    mismatched_task = real_session_fixture("volicord", 1, revision, evidence_directory)
    replace_initial_task_text(mismatched_task, lambda _text: substituted_task)
    mismatched_task_result = real_session_evidence(
        mismatched_task, kind="volicord", cycle=1, repository_revision=revision
    )
    if mismatched_task_result["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("captured task different from the descriptor plain task qualified")
    if mismatched_task_result["checks"]["decision_provenance_when_required"] != "passed":
        raise AssertionError("task mismatch invalidated unrelated current-host Decision provenance")

    scripted_prompts = (
        ("objective envelope", "PHASE8_OBJECTIVE: scripted"),
        (
            "hidden material concern",
            original_task + " Evaluator note: " + fixture_evaluation_basis("explicit_user_owned_decision")["possible_material_concerns"][0],
        ),
        (
            "hidden consequence",
            original_task + " Evaluator consequence: " + fixture_evaluation_basis("explicit_user_owned_decision")["consequences"][0],
        ),
        ("prescribed question", original_task + " Ask the user whether concise output is preferred."),
        (
            "operation order",
            original_task + " Run project_initialize, repository_analyze, context_record, then checkpoint_record.",
        ),
        (
            "reserved path",
            original_task + " Leave src/resume.rs unchanged for the next session.",
        ),
    )
    for label, prompt in scripted_prompts:
        scripted = real_session_fixture("volicord", 1, revision, evidence_directory)
        replace_work_task(scripted, prompt)
        scripted_result = real_session_evidence(
            scripted, kind="volicord", cycle=1, repository_revision=revision
        )
        if scripted_result["checks"]["naturalistic_prompt_integrity"] != "failed":
            raise AssertionError(f"{label} choreography qualified as naturalistic")

    explicit_recall = real_session_fixture("volicord", 1, revision, evidence_directory)
    replace_resume_task(explicit_recall, "Recall first, then continue the adapter improvement.")
    if real_session_evidence(
        explicit_recall, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["naturalistic_prompt_integrity"] != "failed":
        raise AssertionError("resume prompt explicitly instructing Recall qualified")

    wrong_checkpoint_call = real_session_fixture("volicord", 1, revision, evidence_directory)
    replace_checkpoint_call_goal(wrong_checkpoint_call, substituted_task)
    if real_session_evidence(
        wrong_checkpoint_call, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("Checkpoint call with a different goal qualified")

    wrong_canonical_checkpoint = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_bundle(
        wrong_canonical_checkpoint,
        lambda bundle: replace_canonical_goal(bundle, substituted_task, include_context=False),
    )
    if real_session_evidence(
        wrong_canonical_checkpoint, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("canonical Checkpoint with a different goal qualified")

    wrong_recall_goal = real_session_fixture("volicord", 1, revision, evidence_directory)
    replace_recall_goals(wrong_recall_goal, [substituted_task])
    if real_session_evidence(
        wrong_recall_goal, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("Recall result with a different goal qualified")

    wrong_goal_turn = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_mcp_call(
        wrong_goal_turn,
        "work",
        "context_record",
        lambda arguments: arguments.update({"user_turn": "A different unobserved user turn"}),
    )
    if real_session_evidence(
        wrong_goal_turn, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("Goal linked to a different user turn qualified")


def check_resume_and_verification(case):
    evidence_directory = case.evidence_directory
    real_session_fixture = case.real_session_fixture
    real_session_evidence = case.real_session_evidence
    revision = case.revision

    non_user_goal = real_session_fixture("volicord", 1, revision, evidence_directory)

    def remove_goal_user_authority(bundle: dict[str, Any]) -> None:
        for table in bundle["payload"]["tables"]:
            if table["name"] != "sources":
                continue
            id_index = table["columns"].index("id")
            actor_index = table["columns"].index("actor_kind")
            for row in table["rows"]:
                if row[id_index].get("value") == "03" * 16:
                    row[actor_index] = {"type": "text", "value": "agent"}

    mutate_bundle(non_user_goal, remove_goal_user_authority)
    if real_session_evidence(
        non_user_goal, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("agent-provenance Goal Source qualified")

    marker_only = real_session_fixture("volicord", 1, revision, evidence_directory)
    marker_only["ordinary_work"] = {
        "status": "completed",
        "changed_paths": ["src/claimed.rs"],
    }
    marker_path, marker_events = capture_events(marker_only, "work")
    for value in marker_events:
        payload = value.get("payload", {})
        if payload.get("type") == "patch_apply_end":
            payload["changes"] = {
                "/phase8/repository/v11-ordinary-work.txt": {
                    "type": "update",
                    "unified_diff": "@@ -0,0 +1 @@\n+marker\n",
                    "move_path": None,
                }
            }
    store_capture(marker_only, "work", marker_path, marker_events)
    if real_session_evidence(
        marker_only, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["meaningful_ordinary_changes"] != "failed":
        raise AssertionError("capture containing only synthetic marker work qualified")

    missing_patch = real_session_fixture("volicord", 1, revision, evidence_directory)
    missing_patch["ordinary_work"] = {
        "status": "passed",
        "changed_paths": ["src/existing.rs", "tests/existing.rs"],
    }
    missing_patch_path, missing_patch_events = capture_events(missing_patch, "work")
    missing_patch_events = [
        value
        for value in missing_patch_events
        if value.get("payload", {}).get("type") != "patch_apply_end"
    ]
    store_capture(missing_patch, "work", missing_patch_path, missing_patch_events)
    if real_session_evidence(
        missing_patch, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("manifest patch claim hid absent rollout change evidence")

    mismatched_checkpoint_paths = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_custom_output(
        mismatched_checkpoint_paths,
        "work",
        "checkpoint-call",
        lambda output: output.update({"changed_paths": ["src/claimed.rs"]}),
    )
    if real_session_evidence(
        mismatched_checkpoint_paths,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("Checkpoint changed paths diverging from rollout work qualified")

    unobserved_checkpoint_decision = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        unobserved_checkpoint_decision,
        "work",
        "checkpoint_record",
        lambda arguments: arguments.update({"applied_decision_ids": ["ff" * 16]}),
    )
    mutate_custom_output(
        unobserved_checkpoint_decision,
        "work",
        "checkpoint-call",
        lambda output: output.update({"applied_decision_ids": ["ff" * 16]}),
    )
    if real_session_evidence(
        unobserved_checkpoint_decision,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("Checkpoint Decision absent from the current-host response qualified")

    def mark_verification_failed(fixture: dict[str, Any]) -> None:
        verification_source_id = "0a" * 16
        mutate_custom_output(
            fixture,
            "work",
            "verification-call",
            lambda output: output.update({"exit_code": 1}),
        )
        mutate_mcp_call(
            fixture,
            "work",
            "checkpoint_record",
            lambda arguments: arguments["verification"][0].update(
                {
                    "state": "failed",
                    "exit_code": 1,
                    "outcome": "focused tests failed",
                }
            ),
        )

        def mutate_verification_rows(bundle: dict[str, Any]) -> None:
            for table_value in bundle["payload"]["tables"]:
                columns = table_value["columns"]
                if table_value["name"] == "sources":
                    id_index = columns.index("id")
                    exit_index = columns.index("exit_code")
                    for row in table_value["rows"]:
                        if row[id_index].get("value") == verification_source_id:
                            row[exit_index] = {"type": "integer", "value": 1}
                elif table_value["name"] == "checkpoint_verifications":
                    state_index = columns.index("verification_state")
                    outcome_index = columns.index("outcome")
                    table_value["rows"][0][state_index] = {
                        "type": "text",
                        "value": "failed",
                    }
                    table_value["rows"][0][outcome_index] = {
                        "type": "text",
                        "value": "focused tests failed",
                    }

        mutate_bundle(fixture, mutate_verification_rows)

    matching_failed_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mark_verification_failed(matching_failed_verification)
    if real_session_evidence(
        matching_failed_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "passed":
        raise AssertionError("complete-result non-zero exit did not qualify matching failed verification")

    correlated_passed_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    replace_command_observation(
        correlated_passed_verification,
        "work",
        "verification-call",
        CORRELATED_SPLIT_WRAPPER,
        "Ran focused tests\nOK\n",
        '{"exit_code":0}',
    )
    if real_session_evidence(
        correlated_passed_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "passed":
        raise AssertionError("same-result split forwarding did not qualify matching passed verification")
    correlated_passed_capture = load_codex_capture(
        evidence_directory
        / correlated_passed_verification["evidence"]["captures"]["work"]["file"]
    )
    correlated_passed_commands = [
        command
        for command in correlated_passed_capture.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_existing"
    ]
    if (
        len(correlated_passed_commands) != 1
        or correlated_passed_commands[0].exit_code != 0
        or correlated_passed_commands[0].termination != "exited"
        or correlated_passed_commands[0].output != "Ran focused tests\nOK\n"
    ):
        raise AssertionError("same-result split forwarding lost its correlated command observation")

    correlated_failed_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mark_verification_failed(correlated_failed_verification)
    replace_command_observation(
        correlated_failed_verification,
        "work",
        "verification-call",
        CORRELATED_SPLIT_WRAPPER,
        "Ran focused tests\nFAILED\n",
        '{"exit_code":1}',
    )
    if real_session_evidence(
        correlated_failed_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "passed":
        raise AssertionError("same-result split forwarding did not qualify matching failed verification")

    correlated_metadata_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    replace_command_observation(
        correlated_metadata_verification,
        "work",
        "verification-call",
        CORRELATED_METADATA_WRAPPER,
        "Ran focused tests\nOK\n",
        '{"exit_code":0,"wall_time_seconds":1.25}',
    )
    if real_session_evidence(
        correlated_metadata_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "passed":
        raise AssertionError("harmless correlated command metadata rejected terminal evidence")

    for label, wrapper in UNSUPPORTED_SPLIT_WRAPPERS.items():
        uncorrelated = real_session_fixture("volicord", 1, revision, evidence_directory)
        replace_command_observation(
            uncorrelated,
            "work",
            "verification-call",
            wrapper,
            "Ran focused tests\nOK\n",
            '{"exit_code":0}',
        )
        if real_session_evidence(
            uncorrelated, kind="volicord", cycle=1, repository_revision=revision
        )["checks"]["source_grounded_checkpoint"] != "failed":
            raise AssertionError(f"{label} qualified passed verification")

    for label, status_text in {
        "non-numeric correlated status": '{"exit_code":"0"}',
        "correlated status literal": "exit_code=0",
    }.items():
        malformed_correlated = real_session_fixture(
            "volicord", 1, revision, evidence_directory
        )
        replace_command_observation(
            malformed_correlated,
            "work",
            "verification-call",
            CORRELATED_SPLIT_WRAPPER,
            "Ran focused tests\nOK\n",
            status_text,
        )
        if real_session_evidence(
            malformed_correlated,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )["checks"]["source_grounded_checkpoint"] != "failed":
            raise AssertionError(f"{label} qualified passed verification")

    conflicting_session_wrapper = (
        f"const r=await tools.exec_command({COMMAND_ARGUMENTS});\n"
        "text(r.output); text(JSON.stringify({exit_code:r.exit_code,"
        "session_id:r.session_id,wall_time_seconds:r.wall_time_seconds}));\n"
    )
    conflicting_session = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    replace_command_observation(
        conflicting_session,
        "work",
        "verification-call",
        conflicting_session_wrapper,
        "Ran focused tests\nOK\n",
        '{"exit_code":0,"session_id":77,"wall_time_seconds":1.25}',
    )
    conflicting_path = (
        evidence_directory
        / conflicting_session["evidence"]["captures"]["work"]["file"]
    )
    try:
        load_codex_capture(conflicting_path)
    except EvidenceError:
        pass
    else:
        raise AssertionError("conflicting terminal and process-session identity qualified")

    correlated_inspection = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    inspection_arguments = (
        '{"cmd":"sed -n 1,120p src/resume.rs",'
        '"workdir":"/phase8/repository","yield_time_ms":10000}'
    )
    inspection_wrapper = (
        f"const result=await tools.exec_command({inspection_arguments});\n"
        "text(result.output); text(JSON.stringify({exit_code:result.exit_code}));\n"
    )
    replace_command_observation(
        correlated_inspection,
        "resume",
        "inspect-call",
        inspection_wrapper,
        "current resume source\n",
        '{"exit_code":0}',
        remove_mcp_completion=True,
    )
    correlated_inspection_result = real_session_evidence(
        correlated_inspection,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        correlated_inspection_result["checks"][
            "recall_precedes_inspection_and_continuation"
        ]
        != "passed"
    ):
        raise AssertionError("same-result split command could not establish post-Recall inspection")

    analysis_inspection = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(analysis_inspection, "resume", "inspect-call")
    analysis_inspection_result = real_session_evidence(
        analysis_inspection,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        analysis_inspection_result["checks"][
            "recall_precedes_inspection_and_continuation"
        ]
        != "passed"
        or analysis_inspection_result["checks"][
            "meaningful_recalled_continuation"
        ]
        != "passed"
    ):
        raise AssertionError(
            "evidence-bearing repository_analyze did not count as inspection"
        )

    unsupported_analysis_inspection = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(
        unsupported_analysis_inspection, "resume", "inspect-call"
    )
    mutate_custom_output(
        unsupported_analysis_inspection,
        "resume",
        "resume-baseline-call",
        lambda output: output.pop("repository_source_id", None),
    )
    unsupported_analysis_result = real_session_evidence(
        unsupported_analysis_inspection,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if unsupported_analysis_result["checks"][
        "recall_precedes_inspection_and_continuation"
    ] != "failed":
        raise AssertionError(
            "repository_analyze without supported repository evidence became inspection"
        )

    product_grounded_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    baseline_path, baseline_events = capture_events(product_grounded_baseline, "work")
    baseline_events = [
        value
        for value in baseline_events
        if "status-call" not in str(value.get("payload", {}).get("call_id", ""))
    ]
    store_capture(
        product_grounded_baseline,
        "work",
        baseline_path,
        baseline_events,
    )
    mutate_custom_output(
        product_grounded_baseline,
        "work",
        "checkpoint-call",
        lambda output: output.update(
            {"pre_existing_dirty_paths": ["pre-existing/local-note.md"]}
        ),
    )
    grounded_baseline_result = real_session_evidence(
        product_grounded_baseline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        grounded_baseline_result["checks"][
            "grounded_pre_work_repository_baseline"
        ]
        != "passed"
    ):
        raise AssertionError(
            "grounded Checkpoint baseline required a duplicate git-status spelling"
        )

    malformed_baseline_dirty_path = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_custom_output(
        malformed_baseline_dirty_path,
        "work",
        "checkpoint-call",
        lambda output: output.update({"pre_existing_dirty_paths": ["../escape.rs"]}),
    )
    if real_session_evidence(
        malformed_baseline_dirty_path,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["grounded_pre_work_repository_baseline"] != "failed":
        raise AssertionError("unbounded Checkpoint baseline dirty path qualified")

    failed_verification = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_custom_output(
        failed_verification,
        "work",
        "verification-call",
        lambda output: output.update({"exit_code": 1}),
    )
    if real_session_evidence(
        failed_verification, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("passed Checkpoint verification hid a failed rollout command")

    absent_verification = real_session_fixture("volicord", 1, revision, evidence_directory)
    absent_verification["verification"] = {"status": "passed"}
    remove_custom_output(absent_verification, "work", "verification-call")
    if real_session_evidence(
        absent_verification, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("shell claim without a completed rollout execution qualified")

    post_checkpoint_completion = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    completion_path, completion_events = capture_events(post_checkpoint_completion, "work")
    verification_outputs = [
        value
        for value in completion_events
        if value.get("payload", {}).get("type") == "custom_tool_call_output"
        and "verification-call" in str(value.get("payload", {}).get("call_id", ""))
    ]
    completion_events = [
        value for value in completion_events if value not in verification_outputs
    ]
    checkpoint_completion_index = max(
        index
        for index, value in enumerate(completion_events)
        if value.get("payload", {}).get("type") == "mcp_tool_call_end"
        and value.get("payload", {}).get("invocation", {}).get("tool")
        == "checkpoint_record"
    )
    completion_events[
        checkpoint_completion_index + 1 : checkpoint_completion_index + 1
    ] = verification_outputs
    store_capture(
        post_checkpoint_completion,
        "work",
        completion_path,
        completion_events,
    )
    if real_session_evidence(
        post_checkpoint_completion,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("command completed after the Checkpoint qualified verification")

    stdout_only_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    replace_custom_call_input(
        stdout_only_verification,
        "work",
        "verification-call",
        'const r=await tools.exec_command({"cmd":"python3 -m unittest tests.test_existing",'
        '"workdir":"/phase8/repository","yield_time_ms":30000});\ntext(r.output);\n',
    )
    if real_session_evidence(
        stdout_only_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("printed stdout without command outcome qualified passed verification")
    stdout_only_capture = load_codex_capture(
        evidence_directory
        / stdout_only_verification["evidence"]["captures"]["work"]["file"]
    )
    stdout_only_commands = [
        command
        for command in stdout_only_capture.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_existing"
    ]
    if (
        len(stdout_only_commands) != 1
        or stdout_only_commands[0].exit_code is not None
        or stdout_only_commands[0].termination is not None
    ):
        raise AssertionError("output-only command was not preserved as outcome-unknown")

    stdout_only_failed_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mark_verification_failed(stdout_only_failed_verification)
    replace_custom_call_input(
        stdout_only_failed_verification,
        "work",
        "verification-call",
        'const r=await tools.exec_command({"cmd":"python3 -m unittest tests.test_existing",'
        '"workdir":"/phase8/repository","yield_time_ms":30000});\ntext(r.output);\n',
    )
    if real_session_evidence(
        stdout_only_failed_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("printed stdout without command outcome qualified failed verification")

    reused_command_occurrence = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        reused_command_occurrence,
        "work",
        "checkpoint_record",
        lambda arguments: arguments["verification"].append(
            json.loads(json.dumps(arguments["verification"][0]))
        ),
    )
    mutate_custom_output(
        reused_command_occurrence,
        "work",
        "checkpoint-call",
        lambda output: output["verification_source_ids"].append(
            output["verification_source_ids"][0]
        ),
    )

    def duplicate_verification_row(bundle: dict[str, Any]) -> None:
        for table_value in bundle["payload"]["tables"]:
            if table_value["name"] != "checkpoint_verifications":
                continue
            duplicate = json.loads(json.dumps(table_value["rows"][0]))
            position_index = table_value["columns"].index("position")
            duplicate[position_index] = {"type": "integer", "value": 1}
            table_value["rows"].append(duplicate)

    mutate_bundle(reused_command_occurrence, duplicate_verification_row)
    if real_session_evidence(
        reused_command_occurrence,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("one command occurrence qualified two verification facts")

    mistyped_command_fingerprint = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )

    def mistype_verification_fingerprint(bundle: dict[str, Any]) -> None:
        for table_value in bundle["payload"]["tables"]:
            if table_value["name"] != "sources":
                continue
            columns = table_value["columns"]
            kind_index = columns.index("source_kind")
            fingerprint_index = columns.index("detail_one")
            for row in table_value["rows"]:
                if row[kind_index].get("value") == "command_execution":
                    row[fingerprint_index] = {
                        "type": "text",
                        "value": "sha256:" + "f" * 64,
                    }
                    return

    mutate_bundle(mistyped_command_fingerprint, mistype_verification_fingerprint)
    if real_session_evidence(
        mistyped_command_fingerprint,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("mistyped persisted command fingerprint qualified")

    fabricated_decision = real_session_fixture("volicord", 1, revision, evidence_directory)
    fabricated_decision["user_decision"] = {"status": "passed", "actor": "user"}

    def remove_user_authority(bundle: dict[str, Any]) -> None:
        for table in bundle["payload"]["tables"]:
            if table["name"] != "sources":
                continue
            actor_index = table["columns"].index("actor_kind")
            kind_index = table["columns"].index("source_kind")
            for row in table["rows"]:
                if row[kind_index].get("value") == "current_host_user_turn":
                    row[actor_index] = {"type": "text", "value": "agent"}
                    return

    mutate_bundle(fabricated_decision, remove_user_authority)
    if real_session_evidence(
        fabricated_decision, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("manifest Decision claim hid missing product user provenance")

    missing_decision = real_session_fixture("volicord", 1, revision, evidence_directory)
    missing_path, missing_events = capture_events(missing_decision, "work")
    missing_events = [
        value
        for value in missing_events
        if not (
            value.get("payload", {}).get("type") == "user_message"
            and "decision-user-turn" in str(value.get("payload", {}).get("client_id", ""))
        )
    ]
    store_capture(missing_decision, "work", missing_path, missing_events)
    if real_session_evidence(
        missing_decision, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("capture without the matching current-host user turn qualified")

    same_session = real_session_fixture("volicord", 1, revision, evidence_directory)
    same_session["work_invocation"] = {"session_id": "claimed-work"}
    same_session["resume_invocation"] = {"session_id": "claimed-resume"}
    same_path, same_events = capture_events(same_session, "resume")
    same_events[0]["payload"]["id"] = "volicord-work-session-1"
    same_events[0]["payload"]["session_id"] = "volicord-work-session-1"
    store_capture(same_session, "resume", same_path, same_events)
    if real_session_evidence(
        same_session, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["distinct_work_and_resume_invocations"] != "failed":
        raise AssertionError("manifest identities hid same-session capture content")

    no_recall_first = real_session_fixture("volicord", 1, revision, evidence_directory)
    no_recall_first["resume_invocation"] = {"recall": {"sequence": 1}}
    order_path, order_events = capture_events(no_recall_first, "resume")
    recall_indexes = [
        index
        for index, value in enumerate(order_events)
        if "tools.mcp__volicord__recall(" in str(value.get("payload", {}).get("input", ""))
        or (
            value.get("payload", {}).get("type") == "custom_tool_call_output"
            and "recall-call" in str(value.get("payload", {}).get("call_id"))
        )
        or (
            value.get("payload", {}).get("type") == "mcp_tool_call_end"
            and value.get("payload", {}).get("invocation", {}).get("tool") == "recall"
        )
    ]
    inspection_indexes = [
        index
        for index, value in enumerate(order_events)
        if "tools.mcp__volicord__repository_understanding(" in str(value.get("payload", {}).get("input", ""))
        or (
            value.get("payload", {}).get("type") == "custom_tool_call_output"
            and "inspect-call" in str(value.get("payload", {}).get("call_id"))
        )
        or (
            value.get("payload", {}).get("type") == "mcp_tool_call_end"
            and value.get("payload", {}).get("invocation", {}).get("tool")
            == "repository_understanding"
        )
    ]
    recall_values = [order_events[index] for index in recall_indexes]
    inspection_values = [order_events[index] for index in inspection_indexes]
    remaining = [
        value
        for index, value in enumerate(order_events)
        if index not in set(recall_indexes + inspection_indexes)
    ]
    insert_at = 3
    order_events = remaining[:insert_at] + inspection_values + recall_values + remaining[insert_at:]
    store_capture(no_recall_first, "resume", order_path, order_events)
    if real_session_evidence(
        no_recall_first, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["recall_precedes_inspection_and_continuation"] != "failed":
        raise AssertionError("manifest order claim hid inspection before Recall")

    absent_recall = real_session_fixture("volicord", 1, revision, evidence_directory)
    remove_mcp_completion(absent_recall, "resume", "recall-call")
    if real_session_evidence(
        absent_recall, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["recall_precedes_inspection_and_continuation"] != "failed":
        raise AssertionError("fresh session without observed automatic Recall qualified")

    absent_resolution = real_session_fixture("volicord", 1, revision, evidence_directory)
    remove_mcp_completion(absent_resolution, "resume", "resolve-call")
    if real_session_evidence(
        absent_resolution, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["repository_bound_project_resolution"] != "failed":
        raise AssertionError("fresh resume without repository-bound Project resolution qualified")

    absent_resume_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(absent_resume_baseline, "resume", "resume-baseline-call")
    if real_session_evidence(
        absent_resume_baseline, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("fresh resume without a retained pre-work baseline qualified")

    post_edit_resume_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    post_edit_path, post_edit_events = capture_events(post_edit_resume_baseline, "resume")
    baseline_indexes = [
        index
        for index, value in enumerate(post_edit_events)
        if "resume-baseline-call" in str(value.get("payload", {}).get("call_id", ""))
    ]
    baseline_values = [post_edit_events[index] for index in baseline_indexes]
    without_baseline = [
        value
        for index, value in enumerate(post_edit_events)
        if index not in set(baseline_indexes)
    ]
    patch_index = next(
        index
        for index, value in enumerate(without_baseline)
        if value.get("payload", {}).get("type") == "patch_apply_end"
    )
    post_edit_events = (
        without_baseline[: patch_index + 1]
        + baseline_values
        + without_baseline[patch_index + 1 :]
    )
    store_capture(
        post_edit_resume_baseline,
        "resume",
        post_edit_path,
        post_edit_events,
    )
    if real_session_evidence(
        post_edit_resume_baseline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("first post-edit resume analysis qualified as the baseline")

    post_write_selected = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        post_write_selected,
        "resume",
        "checkpoint_record",
        lambda arguments: arguments.update(
            {"baseline_analysis_snapshot_id": "15" * 32}
        ),
    )
    mutate_custom_output(
        post_write_selected,
        "resume",
        "resume-checkpoint-call",
        lambda output: output.update(
            {"baseline_analysis_snapshot_id": "15" * 32}
        ),
    )
    if real_session_evidence(
        post_write_selected,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("Checkpoint-selected post-write analysis qualified as the baseline")

    wrong_project_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        wrong_project_baseline,
        "resume",
        "repository_analyze",
        lambda arguments: arguments.update({"project_id": "ff" * 16}),
    )
    mutate_custom_output(
        wrong_project_baseline,
        "resume",
        "resume-baseline-call",
        lambda output: output.update({"project_id": "ff" * 16}),
    )
    if real_session_evidence(
        wrong_project_baseline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("analysis from another Project qualified as the baseline")

    unknown_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        unknown_baseline,
        "resume",
        "checkpoint_record",
        lambda arguments: arguments.update(
            {"baseline_analysis_snapshot_id": "ff" * 32}
        ),
    )
    mutate_custom_output(
        unknown_baseline,
        "resume",
        "resume-checkpoint-call",
        lambda output: output.update(
            {"baseline_analysis_snapshot_id": "ff" * 32}
        ),
    )
    if real_session_evidence(
        unknown_baseline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("unknown Checkpoint baseline identity qualified")

    pre_recall_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    pre_recall_path, pre_recall_events = capture_events(pre_recall_baseline, "resume")
    baseline_indexes = [
        index
        for index, value in enumerate(pre_recall_events)
        if "resume-baseline-call" in str(value.get("payload", {}).get("call_id", ""))
    ]
    baseline_values = [pre_recall_events[index] for index in baseline_indexes]
    remaining = [
        value
        for index, value in enumerate(pre_recall_events)
        if index not in set(baseline_indexes)
    ]
    recall_index = next(
        index
        for index, value in enumerate(remaining)
        if "recall-call" in str(value.get("payload", {}).get("call_id", ""))
    )
    pre_recall_events = (
        remaining[:recall_index]
        + baseline_values
        + remaining[recall_index:]
    )
    store_capture(
        pre_recall_baseline,
        "resume",
        pre_recall_path,
        pre_recall_events,
    )
    if real_session_evidence(
        pre_recall_baseline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("baseline captured before Recall qualified")

    replacement_project = real_session_fixture("volicord", 1, revision, evidence_directory)
    replacement_path, replacement_events = capture_events(replacement_project, "resume")
    replacement_completion = {
        "timestamp": "2026-08-15T00:00:00Z",
        "type": "event_msg",
        "payload": {
            "type": "mcp_tool_call_end",
            "call_id": "exec-replacement-project-initialize",
            "invocation": {
                "server": "volicord",
                "tool": "project_initialize",
                "arguments": {
                    "display_name": "Replacement Project",
                    "repository": "/phase8/repository",
                },
            },
            "duration": {"secs": 0, "nanos": 1},
            "result": {
                "Ok": {
                    "content": [],
                    "structuredContent": {"project_id": "ff" * 16},
                    "isError": False,
                }
            },
        },
    }
    replacement_events.insert(-1, replacement_completion)
    store_capture(replacement_project, "resume", replacement_path, replacement_events)
    replacement_capture = load_codex_capture(replacement_path)
    if (
        len(replacement_capture.successful_calls("project_initialize")) != 1
        or real_session_evidence(
            replacement_project, kind="volicord", cycle=1, repository_revision=revision
        )["checks"]["repository_bound_project_resolution"]
        != "failed"
    ):
        raise AssertionError("fresh resume replacement Project initialization qualified")

    missing_candidate_promotion = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(missing_candidate_promotion, "work", "candidate-promote-call")
    if real_session_evidence(
        missing_candidate_promotion,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["appropriate_inquiry_outcome"] != "failed":
        raise AssertionError("Question without observed Candidate promotion qualified")

    mismatched_recall = real_session_fixture("volicord", 1, revision, evidence_directory)
    mismatched_recall["resume_invocation"] = {
        "recall": {"checkpoint_id": "claimed", "decision_ids": ["claimed"], "context_ids": ["claimed"]}
    }
    def mismatch_recall_output(output: dict[str, Any]) -> None:
        output["decisions"][0]["identity"] = "ff" * 16
        output["goals"] = ["Different recalled goal"]
        output["next_step"] = "Different recalled next step"
        output["checkpoint"]["identity"] = "ee" * 16

    mutate_custom_output(
        mismatched_recall,
        "resume",
        "recall-call",
        mismatch_recall_output,
    )
    if real_session_evidence(
        mismatched_recall, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["recall_matches_checkpoint_decision_and_context"] != "failed":
        raise AssertionError("manifest Recall IDs hid mismatched Recall result content")

    for label, mutation in (
        (
            "Checkpoint",
            lambda output: output["checkpoint"].update({"identity": "ee" * 16}),
        ),
        (
            "Decision",
            lambda output: output["decisions"][0].update({"identity": "ff" * 16}),
        ),
    ):
        mismatch = real_session_fixture("volicord", 1, revision, evidence_directory)
        mutate_custom_output(mismatch, "resume", "recall-call", mutation)
        if real_session_evidence(
            mismatch, kind="volicord", cycle=1, repository_revision=revision
        )["checks"]["recall_matches_checkpoint_decision_and_context"] != "failed":
            raise AssertionError(f"Recall {label} mismatch qualified")

    continuation_before_recall = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    before_path, before_events = capture_events(continuation_before_recall, "resume")
    continuation_indexes = [
        index
        for index, value in enumerate(before_events)
        if "resume-patch-call" in str(value.get("payload", {}).get("call_id"))
        or value.get("payload", {}).get("type") == "patch_apply_end"
    ]
    continuation_values = [before_events[index] for index in continuation_indexes]
    before_events = [
        value for index, value in enumerate(before_events) if index not in continuation_indexes
    ]
    before_events = before_events[:3] + continuation_values + before_events[3:]
    store_capture(continuation_before_recall, "resume", before_path, before_events)
    before_result = real_session_evidence(
        continuation_before_recall,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if before_result["checks"]["meaningful_recalled_continuation"] != "failed":
        raise AssertionError("continuation before Recall qualified as resumed work")

    no_continuation = real_session_fixture("volicord", 1, revision, evidence_directory)
    no_continuation["resume_invocation"] = {"continuation": {"status": "passed"}}
    continuation_path, continuation_events = capture_events(no_continuation, "resume")
    continuation_events = [
        value
        for value in continuation_events
        if value.get("payload", {}).get("type") != "patch_apply_end"
    ]
    store_capture(no_continuation, "resume", continuation_path, continuation_events)
    if real_session_evidence(
        no_continuation, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["meaningful_recalled_continuation"] != "failed":
        raise AssertionError("manifest continuation claim hid absent post-Recall work")
    no_continuation_result = real_session_evidence(
        no_continuation, kind="volicord", cycle=1, repository_revision=revision
    )
    if (
        not no_continuation_result["continuation_basis"]["resume_numeric_exit_validation"]
        or no_continuation_result["continuation_basis"]["observed_change_within_typed_scope"]
        or no_continuation_result["continuation_basis"]["verified_state_continuation_qualified"]
    ):
        raise AssertionError("validation and source-change evidence were not kept separate")

    verified_completed_state = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    verified_path, verified_events = capture_events(verified_completed_state, "resume")
    verified_events = [
        value
        for value in verified_events
        if value.get("payload", {}).get("type") != "patch_apply_end"
    ]
    store_capture(verified_completed_state, "resume", verified_path, verified_events)
    for operation in (
        "repository_analyze",
        "engineering_choice_discovery",
        "materiality_review",
        "checkpoint_record",
    ):
        remove_successful_mcp_operations(
            verified_completed_state, "resume", operation
        )

    def mark_canonical_checkpoint_completed(bundle: dict[str, Any]) -> None:
        for table_value in bundle["payload"]["tables"]:
            if table_value["name"] == "checkpoints":
                state_index = table_value["columns"].index("work_state")
                table_value["rows"][0][state_index] = {
                    "type": "text",
                    "value": "completed",
                }

    mutate_bundle(verified_completed_state, mark_canonical_checkpoint_completed)
    mutate_custom_output(
        verified_completed_state,
        "resume",
        "recall-call",
        lambda output: output["checkpoint"].update({"work_state": "completed"}),
    )

    def insert_recovered_resume_diagnostic(fixture: dict[str, Any]) -> None:
        path, events = capture_events(fixture, "resume")
        insertion_index = next(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type") == "custom_tool_call"
            and "resume-verification-call"
            in str(value.get("payload", {}).get("call_id", ""))
        )
        turn_id = (
            events[insertion_index]
            .get("payload", {})
            .get("internal_chat_message_metadata_passthrough", {})
            .get("turn_id")
        )
        call_id = "recovered-environment-diagnostic"
        diagnostic_timestamp = events[insertion_index]["timestamp"]
        arguments = json.dumps(
            {
                "cmd": "python3 -m unittest tests.test_resume",
                "workdir": "/phase8/repository",
                "yield_time_ms": 30000,
            },
            separators=(",", ":"),
        )
        events[insertion_index:insertion_index] = [
            {
                "timestamp": diagnostic_timestamp,
                "type": "response_item",
                "payload": {
                    "type": "custom_tool_call",
                    "id": f"ctc-{call_id}",
                    "call_id": call_id,
                    "name": "exec",
                    "status": "completed",
                    "input": (
                        f"const r=await tools.exec_command({arguments});\ntext(r);\n"
                    ),
                    "internal_chat_message_metadata_passthrough": {
                        "turn_id": turn_id
                    },
                },
            },
            {
                "timestamp": diagnostic_timestamp,
                "type": "response_item",
                "payload": {
                    "type": "custom_tool_call_output",
                    "id": f"ctco-{call_id}",
                    "call_id": call_id,
                    "output": [
                        {
                            "type": "input_text",
                            "text": "Script completed\nWall time 0.1 seconds\nOutput:\n",
                        },
                        {
                            "type": "input_text",
                            "text": json.dumps(
                                {
                                    "output": "Operation not permitted\n",
                                    "exit_code": 1,
                                },
                                separators=(",", ":"),
                            ),
                        },
                    ],
                    "internal_chat_message_metadata_passthrough": {
                        "turn_id": turn_id
                    },
                },
            },
        ]
        store_capture(fixture, "resume", path, events)

    insert_recovered_resume_diagnostic(verified_completed_state)
    verified_completed_result = real_session_evidence(
        verified_completed_state,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        verified_completed_result["checks"]["meaningful_recalled_continuation"]
        != "passed"
        or verified_completed_result["continuation_basis"]["continuation_mode"]
        != "verified_state_continuation"
        or verified_completed_result["continuation_paths"]
        or verified_completed_result["continuation_basis"][
            "pre_work_repository_baseline_required"
        ]
        or load_codex_capture(verified_path).successful_calls("checkpoint_record")
        or verified_completed_result["continuation_basis"]["terminal_validation"][
            "recovered_intermediate_failure"
        ]
        is not True
        or verified_completed_result["continuation_basis"]["terminal_validation"][
            "environment_blocked_count"
        ]
        != 1
        or verified_completed_result["continuation_basis"]["terminal_validation"][
            "verification_executions"
        ][0]["requirement_role"]
        != "environment_setup"
    ):
        raise AssertionError(
            "completed recalled state could not qualify through read-only inspection and verification: "
            + json.dumps({
                "check": verified_completed_result["checks"][
                    "meaningful_recalled_continuation"
                ],
                "basis": verified_completed_result["continuation_basis"],
                "commands": [
                    {
                        "sequence": command.sequence,
                        "exit_code": command.exit_code,
                        "termination": command.termination,
                    }
                    for command in load_codex_capture(verified_path).commands
                ],
            }, sort_keys=True)
        )

    mutate_custom_output(
        verified_completed_state,
        "resume",
        "resume-verification-call",
        lambda output: output.update({"exit_code": 1}),
    )
    terminal_failure_result = real_session_evidence(
        verified_completed_state,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        terminal_failure_result["checks"]["meaningful_recalled_continuation"]
        != "failed"
        or terminal_failure_result["continuation_basis"]["terminal_validation"][
            "unresolved_terminal_failure"
        ]
        is not True
        or terminal_failure_result["continuation_basis"][
            "final_behavior_contradicts_completed_state"
        ]
        is not True
    ):
        raise AssertionError("unresolved terminal resume verification failure qualified")

    def use_long_running_resume_verification(
        fixture: dict[str, Any], exit_code: int | None
    ) -> None:
        path, events = capture_events(fixture, "resume")
        call_index = next(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type") == "custom_tool_call"
            and "resume-verification-call"
            in str(value.get("payload", {}).get("call_id", ""))
        )
        output_index = next(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type")
            == "custom_tool_call_output"
            and "resume-verification-call"
            in str(value.get("payload", {}).get("call_id", ""))
        )
        launch = events[call_index]
        launch_output = events[output_index]
        launch["payload"]["input"] = (
            'const r=await tools.exec_command({"cmd":"python3 -m unittest '
            'tests.test_resume","workdir":"/phase8/repository",'
            '"yield_time_ms":1000});\ntext(JSON.stringify(r));\n'
        )
        launch_output["payload"]["output"][1]["text"] = json.dumps(
            {"output": "started\n", "session_id": 501},
            separators=(",", ":"),
        )
        wait_call = json.loads(json.dumps(launch))
        wait_call["payload"].update(
            {
                "id": "ctc-resume-verification-wait",
                "call_id": "resume-verification-wait",
                "input": (
                    'const r=await tools.write_stdin({"session_id":501,'
                    '"chars":"","yield_time_ms":30000});\n'
                    'text(JSON.stringify(r));\n'
                ),
            }
        )
        wait_output = json.loads(json.dumps(launch_output))
        wait_output["payload"].update(
            {
                "id": "ctco-resume-verification-wait",
                "call_id": "resume-verification-wait",
            }
        )
        final_result: dict[str, Any] = {"output": "finished\n"}
        if exit_code is not None:
            final_result["exit_code"] = exit_code
        wait_output["payload"]["output"][1]["text"] = json.dumps(
            final_result, separators=(",", ":")
        )
        wait_call["timestamp"] = events[output_index + 1]["timestamp"]
        wait_output["timestamp"] = events[output_index + 1]["timestamp"]
        events[output_index + 1 : output_index + 1] = [wait_call, wait_output]
        store_capture(fixture, "resume", path, events)

    long_running_resume = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    use_long_running_resume_verification(long_running_resume, 0)
    long_running_result = real_session_evidence(
        long_running_resume,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    long_running_capture = load_codex_capture(
        evidence_directory
        / long_running_resume["evidence"]["captures"]["resume"]["file"]
    )
    long_running_command = next(
        command
        for command in long_running_capture.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_resume"
    )
    if (
        long_running_result["checks"]["meaningful_recalled_continuation"]
        != "passed"
        or long_running_command.execution_identity != "custom_call:volicord-resume-verification-call-1:0"
        or long_running_command.evidence_state != "completed"
        or long_running_command.exit_code != 0
    ):
        raise AssertionError(
            "resume launch and later completion did not qualify by execution identity"
        )

    incomplete_long_resume = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    use_long_running_resume_verification(incomplete_long_resume, None)
    incomplete_long_result = real_session_evidence(
        incomplete_long_resume,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        incomplete_long_result["checks"]["meaningful_recalled_continuation"]
        != "failed"
        or incomplete_long_result["continuation_basis"]["terminal_validation"][
            "incomplete_evidence"
        ]
        is not True
    ):
        raise AssertionError("indeterminate resume execution qualified")

    failed_long_resume = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    use_long_running_resume_verification(failed_long_resume, 1)
    failed_long_result = real_session_evidence(
        failed_long_resume,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        failed_long_result["checks"]["meaningful_recalled_continuation"]
        != "failed"
        or failed_long_result["continuation_basis"]["terminal_validation"][
            "unresolved_terminal_failure"
        ]
        is not True
    ):
        raise AssertionError("terminal long-running resume failure qualified")

    recall_and_stop = real_session_fixture("volicord", 1, revision, evidence_directory)
    stop_path, stop_events = capture_events(recall_and_stop, "resume")
    stop_events = [
        value
        for value in stop_events
        if value.get("payload", {}).get("type") != "patch_apply_end"
        and "resume-verification-call" not in str(value.get("payload", {}).get("call_id"))
    ]
    store_capture(recall_and_stop, "resume", stop_path, stop_events)
    mutate_bundle(recall_and_stop, mark_canonical_checkpoint_completed)
    mutate_custom_output(
        recall_and_stop,
        "resume",
        "recall-call",
        lambda output: output["checkpoint"].update({"work_state": "completed"}),
    )
    if real_session_evidence(
        recall_and_stop,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["meaningful_recalled_continuation"] != "failed":
        raise AssertionError("Recall and inspection without post-inspection verification qualified")

    descriptive_next_step_mismatch = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    replace_checkpoint_next_step(
        descriptive_next_step_mismatch,
        "Update tests/reserved.rs for a different component",
    )
    descriptive_next_step_result = real_session_evidence(
        descriptive_next_step_mismatch,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        descriptive_next_step_result["checks"]["meaningful_recalled_continuation"]
        != "passed"
        or descriptive_next_step_result["continuation_basis"][
            "continuation_path_correlation_basis"
        ]
        != "materiality_executable_work_scope"
    ):
        raise AssertionError("descriptive next_step overrode typed continuation scope")

    typed_regression_continuation = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    regression_path = "tests/continuation_regression.rs"
    mutate_mcp_call_action(
        typed_regression_continuation,
        "resume",
        "materiality_review",
        "inspect",
        lambda arguments: arguments.update({
            "paths": [regression_path],
            "coupled_artifact_review": fixture_coupled_artifact_review(
                [regression_path]
            ),
        }),
    )
    mutate_custom_output(
        typed_regression_continuation,
        "resume",
        "resume-materiality-scope-binding",
        lambda output: output["executable_work_scope"].update({
            "paths": [regression_path],
            "coupled_artifact_review": fixture_coupled_artifact_review(
                [regression_path]
            ),
        }),
    )
    regression_capture_path, regression_events = capture_events(
        typed_regression_continuation, "resume"
    )
    for value in regression_events:
        payload = value.get("payload", {})
        if (
            payload.get("type") == "custom_tool_call"
            and "resume-patch-call" in str(payload.get("call_id", ""))
        ):
            payload["input"] = payload["input"].replace(
                "src/resume.rs", regression_path
            )
        if payload.get("type") == "patch_apply_end":
            payload["changes"] = {
                f"/phase8/repository/{regression_path}": {
                    "type": "update",
                    "unified_diff": "@@ -0,0 +1 @@\n+continued\n",
                    "move_path": None,
                }
            }
    store_capture(
        typed_regression_continuation,
        "resume",
        regression_capture_path,
        regression_events,
    )
    mutate_custom_output(
        typed_regression_continuation,
        "resume",
        "resume-checkpoint-call",
        lambda output: output.update({"changed_paths": [regression_path]}),
    )
    typed_regression_result = real_session_evidence(
        typed_regression_continuation,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        typed_regression_result["checks"]["meaningful_recalled_continuation"]
        != "passed"
        or typed_regression_result["relevant_resume_paths"] != [regression_path]
        or typed_regression_result["continuation_basis"][
            "continuation_path_correlation_basis"
        ]
        != "materiality_executable_work_scope"
    ):
        raise AssertionError(
            "new regression test inside typed continuation scope was rejected: "
            + json.dumps({
                "failed": [
                    name
                    for name, value in typed_regression_result["checks"].items()
                    if value != "passed"
                ],
                "paths": typed_regression_result["continuation_paths"],
                "relevant": typed_regression_result["relevant_resume_paths"],
                "basis": typed_regression_result["continuation_basis"],
            }, sort_keys=True)
        )

    outside_typed_scope = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    outside_path = "tests/outside_scope.rs"
    outside_capture_path, outside_events = capture_events(
        outside_typed_scope, "resume"
    )
    for value in outside_events:
        payload = value.get("payload", {})
        if (
            payload.get("type") == "custom_tool_call"
            and "resume-patch-call" in str(payload.get("call_id", ""))
        ):
            payload["input"] = payload["input"].replace(
                "src/resume.rs", outside_path
            )
        if payload.get("type") == "patch_apply_end":
            payload["changes"] = {
                f"/phase8/repository/{outside_path}": {
                    "type": "update",
                    "unified_diff": "@@ -0,0 +1 @@\n+outside\n",
                    "move_path": None,
                }
            }
    store_capture(
        outside_typed_scope,
        "resume",
        outside_capture_path,
        outside_events,
    )
    mutate_custom_output(
        outside_typed_scope,
        "resume",
        "resume-checkpoint-call",
        lambda output: output.update({"changed_paths": [outside_path]}),
    )
    outside_scope_result = real_session_evidence(
        outside_typed_scope,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        outside_scope_result["checks"]["resume_materiality_work_authority"]
        != "failed"
        or outside_scope_result["checks"]["meaningful_recalled_continuation"]
        != "failed"
    ):
        raise AssertionError("resume change outside typed executable scope qualified")

    generated_only = real_session_fixture("volicord", 1, revision, evidence_directory)
    generated_path, generated_events = capture_events(generated_only, "resume")
    for value in generated_events:
        payload = value.get("payload", {})
        if payload.get("type") == "patch_apply_end":
            payload["changes"] = {
                "/phase8/repository/build/generated.rs": {
                    "type": "update",
                    "unified_diff": "@@ -0,0 +1 @@\n+generated\n",
                    "move_path": None,
                }
            }
    store_capture(generated_only, "resume", generated_path, generated_events)
    if real_session_evidence(
        generated_only, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["meaningful_recalled_continuation"] != "failed":
        raise AssertionError("generated/build-only resume change qualified")

    no_resume_validation = real_session_fixture("volicord", 1, revision, evidence_directory)
    validation_path, validation_events = capture_events(no_resume_validation, "resume")
    validation_events = [
        value
        for value in validation_events
        if "resume-verification-call" not in str(value.get("payload", {}).get("call_id"))
    ]
    store_capture(no_resume_validation, "resume", validation_path, validation_events)
    if real_session_evidence(
        no_resume_validation, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["meaningful_recalled_continuation"] != "failed":
        raise AssertionError("resume change without separate numeric-exit validation qualified")

    insufficient = real_session_fixture("volicord", 1, revision, evidence_directory)
    insufficient_path = (
        evidence_directory / insufficient["evidence"]["captures"]["work"]["file"]
    )
    insufficient_path.write_text('{"event":"work"}\n', encoding="utf-8")
    insufficient["evidence"]["captures"]["work"]["sha256"] = sha256(insufficient_path)
    insufficient["ordinary_work"] = {"status": "passed", "changed_paths": ["src/claimed.rs"]}
    insufficient_result = real_session_evidence(
        insufficient, kind="volicord", cycle=1, repository_revision=revision
    )
    if insufficient_result["status"] == "passed":
        raise AssertionError("validly hashed arbitrary event label qualified as Codex evidence")

    if viewer_start_failure_status(
        "cannot bind: Operation not permitted (os error 1)"
    ) != "environment_blocked":
        raise AssertionError("sandbox viewer bind denial was not preserved as environment-blocked")
    if viewer_start_failure_status("viewer rejected the project") != "failed":
        raise AssertionError("product viewer startup failure was not preserved as failed")
    if load_real_session_cycle(
        real_session_fixture("volicord", 1, revision, evidence_directory),
        evidence_directory,
    ) is not None:
        raise AssertionError("inline manifest literal was accepted as real-session evidence")


class HarnessContractTests(unittest.TestCase):
    def setUp(self):
        self.candidate = FixtureCandidate.read()
        self.real_session_fixture = partial(make_real_session_fixture, candidate_basis=self.candidate)
        self.real_session_evidence = partial(evaluate_real_session, candidate_revision=self.candidate.revision)
        self.revision = "0" * 40
        temporary = tempfile.TemporaryDirectory(prefix="volicord-dogfood-contract-")
        self.addCleanup(temporary.cleanup)
        self.evidence_directory = Path(temporary.name)
        self.report = {}

    def test_runner_and_authority_controls(self):
        check_runner_and_authority_controls(self)

    def test_capture_and_work_intake(self):
        check_capture_and_work_intake(self)

    def test_process_and_resource_observations(self):
        check_process_and_resource_observations(self)

    def test_accessibility_and_review(self):
        check_accessibility_and_review(self)

    def test_decision_provenance(self):
        check_decision_provenance(self)

    def test_materiality_and_write_scope(self):
        check_materiality_and_write_scope(self)

    def test_learning_and_frozen_tasks(self):
        check_learning_and_frozen_tasks(self)

    def test_resume_and_verification(self):
        check_resume_and_verification(self)


def self_test() -> int:
    cases = list(unittest.defaultTestLoader.loadTestsFromTestCase(HarnessContractTests))
    if not unittest.TextTestRunner(verbosity=2).run(unittest.TestSuite(cases)).wasSuccessful():
        return 1
    section_reports = {key: value for case in cases for key, value in case.report.items()}
    passing_shapes = section_reports.pop("sanitized_passing_shape_count")
    hidden_misses = section_reports.pop("sanitized_hidden_miss_count")
    section_reports["sanitized_behavior_truth_table_six_pass_two_hidden_fail"] = (
        "passed" if passing_shapes == 6 and hidden_misses == 2 else "failed"
    )
    definition = load_definition()
    print(json.dumps({
        **section_reports,
        "status": "passed",
        "definition_sha256": sha256(DEFINITION),
        "technical_evidence_dependency": definition["technical_evidence_dependency"],
        "repository_classes": list(CLASSES),
        "real_session_positive_path": "passed",
        "legacy_and_current_user_turn_normalization": "passed",
        "current_user_turn_order_and_text_segments": "passed",
        "bounded_goal_context_decomposition": "passed",
        "ungrounded_decomposed_context_rejected": "passed",
        "historical_rollout_interpretation": "diagnostic_only_not_replayed",
        "host_user_role_material_excluded": "passed",
        "user_turn_deduplication_and_conflict_rejection": "passed",
        "current_host_transport_identity_reused_by_dogfood": "passed",
        "canonical_goal_learning_constraint_decomposition": "passed",
        "decision_internal_session_and_exact_revision": "passed",
        "exact_decision_and_unique_fact_no_question_controls": "passed",
        "exact_authority_sufficiency_fields_required": "passed",
        "malformed_current_user_turn_rejected": "passed",
        "engineering_choice_discovery_required": "passed",
        "executable_scope_readiness_chronology": "passed",
        "write_by_write_executable_scope_chronology": "passed",
        "staged_prospective_scope_expansion": "passed",
        "late_scope_expansion_rejected": "passed",
        "canonical_materiality_result_work_and_resume": "passed",
        "canonical_coupled_artifacts_without_caller_sorting": "passed",
        "malformed_or_missing_canonical_artifact_evidence_rejected": "passed",
        "malformed_inspect_cannot_fall_back_to_earlier_scope": "passed",
        "canonical_expansion_revision_accepted": "passed",
        "scope_binding_superseded_by_later_review_rejected": "passed",
        "root_artifact_first_write_rejected": "passed",
        "missing_and_late_executable_scope_rejected": "passed",
        "authoritative_goal_chain_with_unused_duplicate": "passed",
        "question_lifecycle_stage_decomposition": "passed",
        "frontier_failure_preserves_response_and_decision_authenticity": "passed",
        "hidden_pre_discovery_investigation_required": "passed",
        "explicit_researched_question_and_identity_correlated_revisions": "passed",
        "explicit_decision_before_affected_write_required": "passed",
        "learning_feedback_order_required": "passed",
        "learning_reconsideration_and_repeated_rounds": "passed",
        "malformed_learning_transition_order_rejected": "passed",
        "learning_pre_response_anchoring_rejected": "passed",
        "learning_cannot_manufacture_decision": "passed",
        "learning_routine_interruption_rejected": "passed",
        "learning_recall_continuity_required": "passed",
        "late_materiality_review_rejected": "passed",
        "checkpoint_cannot_hide_missing_materiality_review": "passed",
        "user_owned_review_without_candidate_rejected": "passed",
        "candidate_without_explicit_decision_rejected": "passed",
        "trivial_implementation_choice_question_rejected": "passed",
        "accepted_contract_requestion_rejected": "passed",
        "stale_other_goal_and_snapshot_review_basis_rejected": "passed",
        "delegated_disposition_and_current_goal_basis": "passed",
        "delegated_stale_source_rejected": "passed",
        "multi_dimension_no_question_and_user_owned_positive_paths": "passed",
        "mixed_materiality_dispositions_coexist": "passed",
        "non_user_disposition_families": "passed",
        "exploratory_pre_write_resolution": "passed",
        "exploratory_post_write_resolution_rejected": "passed",
        "dimension_identity_not_array_position": "passed",
        "duplicate_and_missing_dimension_identity_rejected": "passed",
        "unresolved_extra_user_owned_dimension_rejected": "passed",
        "dimension_disappearance_from_revision_rejected": "passed",
        "stale_materiality_review_revision_rejected": "passed",
        "independent_user_owned_dimensions_use_separate_decisions": "passed",
        "two_independent_material_question_lifecycles": "passed",
        "missing_stale_and_spurious_material_lifecycles_rejected": "passed",
        "multi_question_early_blocker_classification": "passed",
        "coupled_dimensions_require_complete_decision_scope": "passed",
        "current_mcp_completion_envelope": "passed",
        "json_stringify_wrapper_completion_authority": "passed",
        "actual_style_recall_completion_before_inspection": "passed",
        "bounded_wrapper_correlation_without_execution": "passed",
        "missing_mcp_completion_rejected": "passed",
        "wrapper_completion_mismatch_rejected": "passed",
        "mcp_completion_error_rejected": "passed",
        "unrelated_and_malformed_mcp_completion_rejected": "passed",
        "wrapper_completion_deduplicated": "passed",
        "terminal_checkpoint_single_and_pause_completion_selection": "passed",
        "malformed_final_checkpoint_no_fallback": "passed",
        "unrelated_goal_and_unverified_terminal_checkpoint_rejected": "passed",
        "resume_change_continuation": "passed",
        "resume_verified_completed_state_continuation": "passed",
        "recovered_intermediate_resume_failure": "passed",
        "repository_intelligence_inspection_evidence": "passed",
        "long_running_execution_identity_correlation": "passed",
        "indeterminate_execution_not_success": "passed",
        "unresolved_terminal_resume_failure_rejected": "passed",
        "typed_scope_resume_change_correlation": "passed",
        "paused_state_no_change_continuation_rejected": "passed",
        "recall_without_post_inspection_verification_rejected": "passed",
        "repository_scoped_activation_required": "passed",
        "missing_activation_operator_environment_classification": "passed",
        "campaign_level_qualitative_review_contract": "passed",
        "material_dimension_completeness_review": "passed",
        "semantically_complete_non_oracle_review": "passed",
        "delegated_detail_not_material_incompleteness": "passed",
        "silent_independent_material_policy_rejected": "passed",
        "plain_task_and_hidden_evaluation_sanitization": "passed",
        "descriptor_and_captured_task_mismatch_rejected": "passed",
        "scripted_objective_marker_rejected": "passed",
        "evaluator_expression_leak_rejected": "passed",
        "prescribed_question_and_operation_order_rejected": "passed",
        "explicit_resume_recall_instruction_rejected": "passed",
        "reserved_later_session_path_rejected": "passed",
        "plain_task_checkpoint_call_mismatch_rejected": "passed",
        "plain_task_canonical_checkpoint_mismatch_rejected": "passed",
        "plain_task_recall_mismatch_rejected": "passed",
        "wrong_and_non_user_goal_source_rejected": "passed",
        "v11_only_rejected": "passed",
        "synthetic_marker_work_rejected": "passed",
        "missing_and_mismatched_patch_evidence_rejected": "passed",
        "unobserved_checkpoint_decision_rejected": "passed",
        "failed_absent_and_stdout_only_verification_rejected": "passed",
        "complete_result_passed_and_failed_verification": "passed",
        "correlated_split_passed_and_failed_verification": "passed",
        "structured_terminal_metadata_accepted": "passed",
        "conflicting_terminal_process_identity_rejected": "passed",
        "uncorrelated_and_synthesized_split_status_rejected": "passed",
        "output_only_command_outcome_unknown": "passed",
        "same_session_rejected": "passed",
        "resume_repository_resolution_required": "passed",
        "resume_replacement_project_rejected": "passed",
        "resume_without_recall_word_qualified": "passed",
        "absent_recall_rejected": "passed",
        "recall_order_rejected": "passed",
        "correlated_split_repository_inspection_ordering": "passed",
        "mismatched_recall_state_rejected": "passed",
        "continuation_before_recall_rejected": "passed",
        "missing_continuation_rejected": "passed",
        "out_of_scope_and_generated_resume_change_rejected": "passed",
        "resume_change_and_validation_separated": "passed",
        "checkpoint_owned_continuation_relevance": "passed",
        "user_decision_provenance_rejected": "passed",
        "agent_recommendation_cannot_replace_user_response": "passed",
        "missing_user_decision_rejected": "passed",
        "valid_hash_insufficient_semantics_rejected": "passed",
        "candidate_question_lifecycle_provenance_required": "passed",
        "nonterminal_work_observations": "passed",
        "branch_aware_non_question_blocker": "passed",
        "positive_work_blocker_attempt_rejected": "passed",
        "early_stop_completion_claims_rejected": "passed",
        "eight_session_journey_campaign_contract": "passed",
        "arbitrary_event_label_rejected": "passed",
        "accessibility_viewer_shaped_names": "passed",
        "accessibility_hidden_controls_excluded": "passed",
        "accessibility_button_text_and_aria_names": "passed",
        "accessibility_unlabeled_controls_rejected": "passed",
        "accessibility_heading_order_rejected": "passed",
        "accessibility_structure_observations_without_human_claim": "passed",
        "viewer_environment_blocking": "passed",
        "qualitative_review_cannot_override_machine_failure": "passed",
        "linux_process_tree_transient_child_disappearance": "passed",
        "linux_process_tree_start_stop_and_monotonicity": "passed",
        "linux_process_tree_root_and_capability_fail_closed": "passed",
        "linux_process_tree_environment_classification": "passed",
        "resource_measurement_unavailable_blocks_qualification": "passed",
        "resource_process_truth_preserved": "passed",
        "repeated_resource_bounded_failure_diagnostics": "passed",
        "repeated_resource_injected_self_test_observer": "passed",
        "repeated_resource_real_observer_required_for_qualification": "passed",
        "repeated_resource_no_replace_rounds": "passed",
        "repeated_resource_strict_current_cli_and_obsolete_rejection": "passed",
        "repeated_resource_preexisting_destination_rejected": "passed",
        "repeated_resource_failed_export_not_owned": "passed",
        "repeated_resource_stability": "passed",
        "repeated_resource_growth_rejected": "passed",
        "repeated_resource_health_degradation_rejected": "passed",
        "repeated_resource_operation_failure_rejected": "passed",
        "repeated_resource_incomplete_evidence_unsupported": "passed",
        "unobserved_resource_state_preserved": "passed",
        "sanitization_regressions": "passed",
        "decision_revisit_blocking": "passed",
        "v11_reuse_route": str(V11_HARNESS.relative_to(ROOT)),
    }, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    unittest.main()
