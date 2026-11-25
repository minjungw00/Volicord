"""Reconcile Checkpoint verification claims with observed command executions."""

from __future__ import annotations

import hashlib
import re
from typing import Any

from codex_events import (
    CanonicalBundle,
    CodexCapture,
    CommandObservation,
    ToolCall,
    canonical_json,
    literal_shell_argv,
    nonempty,
    strict_json,
)


def expected_canonical_verification_outcome(
    call: ToolCall, position: int, claim: dict[str, Any]
) -> str | None:
    """Reproduce the Product's typed compatibility-note augmentation exactly."""

    outcome = claim.get("outcome")
    if not isinstance(outcome, str):
        return None
    basis = call.arguments.get("verification_basis")
    if basis is None or basis == {"state": "ordinary_change"}:
        return outcome
    if not isinstance(basis, dict) or basis.get("state") != "behavior_preserving":
        return None
    rationale = basis.get("preservation_rationale")
    surfaces = basis.get("surfaces")
    if not isinstance(rationale, str) or not isinstance(surfaces, list):
        return None
    notes: list[str] = []
    for surface in surfaces:
        if not isinstance(surface, dict):
            return None
        indices = surface.get("verification_indices")
        paths = surface.get("inspected_paths")
        if not isinstance(indices, list) or not isinstance(paths, list):
            return None
        if position not in indices:
            continue
        values = (
            surface.get("surface_id"),
            surface.get("preserved_contract"),
            surface.get("coverage_rationale"),
        )
        if not all(isinstance(value, str) for value in values) or not all(
            isinstance(path, str) for path in paths
        ):
            return None
        notes.append(
            "Compatibility surface {}: {}; inspected paths: {}; coverage: {}; "
            "preservation basis: {}".format(
                values[0], values[1], ", ".join(paths), values[2], rationale
            )
        )
    return outcome if not notes else f"{outcome}\n" + "\n".join(notes)


def _scoped_invocation_fingerprint(invocation: str) -> str | None:
    """Hash only the static program and argv admitted for a scoped receipt."""
    if invocation.lstrip().startswith(("[", "{")):
        try:
            argv = strict_json(invocation)
        except (ValueError, RecursionError):
            return None
        if isinstance(argv, dict) and set(argv) == {"program", "args"} and isinstance(argv["args"], list):
            argv = [argv["program"], *argv["args"]]
        if not isinstance(argv, list) or not 1 <= len(argv) <= 129 or not all(
            isinstance(argument, str) and "\0" not in argument for argument in argv
        ):
            return None
        program, *arguments = argv
    else:
        argv = literal_shell_argv(invocation)
        if argv is None:
            return None
        program, *arguments = argv
    if not program:
        return None
    return "sha256:" + hashlib.sha256(canonical_json([program, arguments])).hexdigest()


def scoped_checkpoint_execution(
    work: CodexCapture,
    bundle: CanonicalBundle,
    call: ToolCall,
    checkpoint_id: str,
    invocation: str,
    exit_code: int | None,
    termination: str,
    command_label: str,
    used_source_ids: set[str],
    *,
    native_after: int | None = None,
    required_source: str | None = None,
) -> dict[str, Any] | None:
    """Connect a durable scoped execution to a terminal command with static argv."""
    if type(exit_code) is not int and exit_code is not None:
        return None
    fingerprint = _scoped_invocation_fingerprint(invocation)
    if fingerprint is None:
        return None
    terminal = bundle.one("checkpoints", id=checkpoint_id, project_id=bundle.project_id)
    work_id = terminal.get("work_item_id") if terminal else None
    if not nonempty(work_id):
        return None

    matches: dict[str, dict[str, Any]] = {}
    matching_labels: set[str] = set()
    assertion_states = {"passed": "passed", "failed": "failed", "not_observed": "partial"}
    receipts = []
    if native_after is None:
        receipts.extend((receipt, receipt.checkpoint_id, receipt.checkpoint_revision, None)
                        for receipt in work.scoped_check_receipts)
    historical_turn = next((turn for turn in work.turn_lifecycle.turns
                            if turn.end_sequence is not None
                            and turn.start_sequence < call.sequence < turn.end_sequence), None)
    for receipt in work.native_scoped_source_receipts:
        if receipt.sequence <= work.turn_lifecycle.last_interruption and (
                required_source is None or historical_turn is None
                or receipt.sequence <= historical_turn.start_sequence):
            continue  # Never let a historical receipt qualify a later turn.
        if (receipt.invocation_fingerprint != fingerprint or (native_after is not None and receipt.sequence <= native_after)
                or receipt.sequence >= call.sequence or receipt.project_id != bundle.project_id
                or receipt.work_item_id != work_id or receipt.source_id in used_source_ids):
            continue
        attached = [entry for entry in bundle.rows("checkpoint_verifications")
                    if entry.get("project_id") == bundle.project_id and entry.get("position") == 0
                    and entry.get("source_id") == receipt.source_id and isinstance(entry.get("scoped_run"), str)]
        if len(attached) != 1:
            continue
        attached_id = attached[0].get("checkpoint_id")
        anchor = bundle.one("checkpoints", project_id=bundle.project_id, id=attached_id,
                            work_item_id=work_id, checkpoint_kind="pause")
        if anchor is not None:
            receipts.append((receipt, attached_id, anchor.get("revision"), receipt.observed_at_micros))
    for receipt, scoped_id, scoped_revision, observed_at in receipts:
        if (
            receipt.sequence >= call.sequence
            or receipt.project_id != bundle.project_id
            or receipt.work_item_id != work_id
            or scoped_id == checkpoint_id
            or receipt.source_id in used_source_ids
            or (required_source is not None and receipt.source_id != required_source)
        ):
            continue
        checkpoint = bundle.one(
            "checkpoints", project_id=bundle.project_id, id=scoped_id,
            work_item_id=work_id, revision=scoped_revision, checkpoint_kind="pause",
        )
        fact = bundle.one(
            "checkpoint_verifications", project_id=bundle.project_id,
            checkpoint_id=scoped_id, source_id=receipt.source_id, position=0,
        )
        source = bundle.one(
            "sources", project_id=bundle.project_id, id=receipt.source_id,
            source_kind="command_execution", detail_one=fingerprint,
            exit_code=exit_code, termination=termination, actor_kind="command", observer_kind="agent",
        )
        if checkpoint is None or source is None or fact is None:
            continue
        if observed_at is not None and source.get("locator") != receipt.command_label:
            continue
        encoded_run = fact.get("scoped_run")
        if not isinstance(encoded_run, str) or len(encoded_run) > 65_536:
            continue
        try:
            run = strict_json(encoded_run)
        except (ValueError, RecursionError):
            continue
        if (
            not isinstance(run, dict)
            or run.get("work_item_id") != work_id
            or run.get("invocation_fingerprint") != fingerprint
        ):
            continue
        started, ended = run.get("started_at_unix_micros"), run.get("ended_at_unix_micros")
        recorded = source.get("recorded_at")
        earliest, latest = receipt.capture_window_micros
        if (
            not all(type(value) is int for value in (started, ended, recorded))
            or not earliest <= started <= ended <= recorded <= latest
            or (observed_at is not None and ended != observed_at)
        ):
            continue
        # The Product seals the execution before attaching operator assertions.
        # Preserve the portable writer's field order when recomputing that seal.
        assertion = run.get("assertion_state")
        if (
            not isinstance(assertion, str)
            or assertion not in assertion_states
            or fact.get("verification_state") != assertion_states[assertion]
        ):
            continue
        sealed_run = {**run, "assertion_state": "not_observed",
            "assertion_evidence": None, "retest": None}
        seal = "sha256:" + hashlib.sha256(
            canonical_json(["volicord-scoped-command-capture", sealed_run])
        ).hexdigest()
        if source.get("detail_two") != seal:
            continue
        evidence = {
            "sequence": receipt.sequence,
            "receipt_call_id": receipt.call_id,
            "checkpoint_id": scoped_id,
            "checkpoint_revision": scoped_revision,
            "source_id": receipt.source_id,
            "invocation_fingerprint": fingerprint,
            "capture_fingerprint": seal,
            "assertion_state": assertion,
        }
        if observed_at is not None:
            evidence["native_observed_at_unix_micros"] = observed_at
        matches.setdefault(receipt.source_id, evidence)
        if source.get("locator") == command_label:
            matching_labels.add(receipt.source_id)
    if len(matches) == 1:
        return next(iter(matches.values()))
    if len(matching_labels) == 1:
        return matches[next(iter(matching_labels))]
    return None


def checkpoint_verification_evidence(
    work: CodexCapture,
    bundle: CanonicalBundle,
    call: ToolCall,
    checkpoint_id: str,
) -> dict[str, Any]:
    """Reconcile canonical facts to raw commands only by exact durable identity."""

    declared = call.arguments.get("verification")
    returned_ids = call.result.get("verification_source_ids")
    conflicts: list[dict[str, Any]] = []
    facts: list[dict[str, Any]] = []
    if not isinstance(declared, list) or not declared or not isinstance(returned_ids, list):
        return {"valid": False, "state": "missing", "facts": [],
            "conflicts": [{"kind": "canonical_verification_shape_missing"}]}
    rows = sorted(
        (
            row
            for row in bundle.rows("checkpoint_verifications")
            if row.get("project_id") == bundle.project_id
            and row.get("checkpoint_id") == checkpoint_id
        ),
        key=lambda row: row.get("position") if isinstance(row.get("position"), int) else -1,
    )
    if len(rows) != len(declared):
        conflicts.append({"kind": "canonical_verification_count_conflict",
            "declared_count": len(declared), "canonical_count": len(rows)})
    executed_ids: list[str] = []
    used_command_occurrences: set[tuple[int, int]] = set()
    used_scoped_source_ids: set[str] = set()
    used_native_commands: set[str] = set()
    for position, claim in enumerate(declared):
        row = rows[position] if position < len(rows) else {}
        if not isinstance(claim, dict) or row.get("position") != position:
            conflicts.append({"kind": "canonical_verification_position_conflict",
                "position": position})
            continue
        state = claim.get("state")
        if row.get("verification_state") != state:
            conflicts.append({"kind": "canonical_verification_value_conflict",
                "position": position, "declared_state": state,
                "canonical_state": row.get("verification_state")})
            continue
        if state == "not_run":
            if (
                set(claim) != {"state"}
                or row.get("source_id") is not None
                or row.get("outcome") is not None
            ):
                conflicts.append({"kind": "not_run_source_conflict", "position": position})
            facts.append({"position": position, "state": state, "source_id": None,
                "reconciliation": "canonical_not_run"})
            continue
        if state not in {"partial", "passed", "failed"}:
            conflicts.append({"kind": "unsupported_verification_state", "position": position})
            continue
        if set(claim) - {
            "state",
            "command_label",
            "command_invocation",
            "captured_source_id",
            "exit_code",
            "termination",
            "outcome",
        }:
            conflicts.append({"kind": "unexpected_verification_field", "position": position})
            continue
        label = claim.get("command_label")
        invocation = claim.get("command_invocation")
        exit_code = claim.get("exit_code")
        termination = claim.get("termination")
        outcome = claim.get("outcome")
        if (
            not nonempty(label)
            or not nonempty(invocation)
            or not nonempty(outcome)
        ):
            conflicts.append({"kind": "incomplete_verification_claim", "position": position})
            continue
        expected_outcome = expected_canonical_verification_outcome(
            call, position, claim
        )
        if expected_outcome is None:
            conflicts.append({
                "kind": "canonical_verification_basis_unrecognized",
                "position": position,
            })
            continue
        if row.get("outcome") != expected_outcome:
            conflicts.append({
                "kind": "canonical_verification_value_conflict",
                "position": position,
                "declared_state": state,
                "canonical_state": row.get("verification_state"),
                "declared_outcome_sha256": hashlib.sha256(
                    outcome.encode("utf-8")
                ).hexdigest(),
                "expected_canonical_outcome_sha256": hashlib.sha256(
                    expected_outcome.encode("utf-8")
                ).hexdigest(),
                "canonical_outcome_sha256": (
                    hashlib.sha256(row["outcome"].encode("utf-8")).hexdigest()
                    if isinstance(row.get("outcome"), str)
                    else None
                ),
            })
            continue
        invocation_fingerprint = "sha256:" + hashlib.sha256(
            invocation.encode("utf-8")
        ).hexdigest()
        structured_argv = (_scoped_invocation_fingerprint(invocation)
                           if invocation.lstrip().startswith(("[", "{")) else None)
        raw_commands = [
            command
            for command in work.commands
            if command.completion_sequence < call.sequence
            and command.sequence > work.turn_lifecycle.last_interruption
            and (command.sequence, command.group_index) not in used_command_occurrences
            and command_invocation_fingerprint(command) == invocation_fingerprint
        ]
        commands = [
            command
            for command in raw_commands
            if command.exit_code == exit_code
            and command.termination == termination
        ]
        raw_conflict = max(
            (command.completion_sequence for command in raw_commands if command.exit_code is not None),
            default=-1,
        )
        native_reports = [
            observation
            for observation in work.native_command_completions
            if work.turn_lifecycle.last_interruption < observation.sequence < call.sequence
            and observation.call_id not in used_native_commands
            and (observation.invocation_fingerprint == invocation_fingerprint
                 or (structured_argv is not None and observation.direct_argv_fingerprint == structured_argv))
        ]
        native_conflict = max(
            (report.sequence for report in native_reports if termination != "exited" or report.exit_code != exit_code),
            default=-1,
        )
        required_source = claim.get("captured_source_id")
        if required_source is not None:
            if not isinstance(required_source, str) or re.fullmatch(r"[0-9a-f]{32}", required_source) is None:
                conflicts.append({"kind": "invalid_captured_source_identity", "position": position})
                continue
            raw_conflict = max(
                (command.completion_sequence for command in raw_commands
                 if command.termination != termination or command.exit_code != exit_code),
                default=-1,
            )
            commands = []
        latest_conflict = max(raw_conflict, native_conflict)
        native = () if required_source is not None or commands or termination != "exited" else tuple(
            report for report in native_reports
            if report.sequence > latest_conflict and report.exit_code == exit_code
        )
        scoped = (
            scoped_checkpoint_execution(
                work, bundle, call, checkpoint_id, invocation, exit_code,
                termination, label, used_scoped_source_ids,
                native_after=latest_conflict if latest_conflict >= 0
                or (raw_commands and required_source is None) else None,
                required_source=required_source,
            )
            if not commands and not native else None
        )
        if state == "passed" and not (termination == "exited" and exit_code == 0):
            conflicts.append({"kind": "passed_state_outcome_conflict", "position": position})
            continue
        if state == "failed" and termination == "exited" and exit_code == 0:
            conflicts.append({"kind": "failed_state_outcome_conflict", "position": position})
            continue
        source_id = row.get("source_id")
        source = bundle.one("sources", id=source_id, project_id=bundle.project_id)
        if (
            not nonempty(source_id)
            or source is None
            or source.get("source_kind") != "command_execution"
            or source.get("locator") != label
            or source.get("detail_one") != invocation_fingerprint
            or source.get("detail_two") is not None
            or source.get("exit_code") != exit_code
            or source.get("termination") != termination
            or source.get("actor_kind") != "command"
            or source.get("observer_kind") != "agent"
        ):
            conflicts.append({"kind": "canonical_source_identity_conflict", "position": position,
                "source_id": source_id, "invocation_fingerprint": invocation_fingerprint})
            continue
        if not commands and not native and scoped is None:
            coverage_limits = [dict(vars(item), raw_capture_sha256=work.source_sha256)
                for item in work.execution_wrappers if item.sequence < call.sequence and item.state != 'normalized']
            raw_outcomes = [
                {"sequence": command.sequence, "group_index": command.group_index,
                 "exit_code": command.exit_code, "termination": command.termination}
                for command in raw_commands
            ]
            raw_outcomes.extend(
                {"sequence": report.sequence, "execution_identity": report.call_id,
                 "exit_code": report.exit_code, "termination": "exited"}
                for report in native_reports
            )
            kind = "raw_execution_unresolvable" if coverage_limits else "raw_execution_missing"
            if raw_outcomes:
                kind = "raw_canonical_outcome_conflict"
            conflicts.append({
                "kind": kind,
                'execution_coverage_limits': coverage_limits,
                "position": position,
                "invocation_fingerprint": invocation_fingerprint,
                "canonical_outcome": {"exit_code": exit_code, "termination": termination},
                "canonical_verification_source": source_id,
                "raw_outcomes": raw_outcomes,
                **({"required_captured_source": required_source} if required_source is not None else {}),
            })
            continue
        if commands:
            command = min(commands, key=lambda value: (value.sequence, value.group_index))
            used_command_occurrences.add((command.sequence, command.group_index))
            used_native_commands.update(observation.call_id for observation in native_reports
                                        if command.sequence <= observation.sequence <= command.completion_sequence
                                        and observation.exit_code == exit_code)
            execution = {"sequence": command.sequence, "group_index": command.group_index,
                "execution_identity": command.execution_identity}
            reconciliation = "exact_fingerprint_and_numeric_outcome"
        elif native:
            command = min(native, key=lambda value: value.sequence)
            used_native_commands.add(command.call_id)
            execution = {"sequence": command.sequence, "execution_identity": command.call_id}
            reconciliation = "exact_native_command_and_numeric_outcome"
        else:
            used_scoped_source_ids.add(scoped["source_id"])
            execution = scoped
            reconciliation = ("exact_native_scoped_source_and_numeric_outcome"
                              if "native_observed_at_unix_micros" in scoped else "exact_scoped_receipt_and_numeric_outcome")
        executed_ids.append(str(source_id))
        facts.append({
            "position": position,
            "state": state,
            "source_id": str(source_id),
            "invocation_fingerprint": invocation_fingerprint,
            "raw_execution": execution,
            "outcome": {"exit_code": exit_code, "termination": termination},
            "reconciliation": reconciliation,
        })
    if returned_ids != executed_ids:
        conflicts.append({"kind": "returned_source_identity_conflict",
            "returned_source_ids": returned_ids, "reconciled_source_ids": executed_ids})
    return {"valid": not conflicts, "state": "reconciled" if not conflicts else "conflict",
        "facts": facts, "conflicts": conflicts}


def execution_attribution_gap(reconciliation: dict[str, Any]) -> list[int]:
    """Identify missing executions only when there is no independent conflict."""
    positions = []
    canonical_sources = {fact["position"]: fact["source_id"] for fact in reconciliation.get("facts", ())}
    returned = None
    for conflict in reconciliation.get("conflicts", ()):
        if conflict["kind"] == "returned_source_identity_conflict":
            returned = conflict["returned_source_ids"]
        elif conflict["kind"] == "raw_execution_unresolvable":
            positions.append(conflict["position"])
            canonical_sources[conflict["position"]] = conflict["canonical_verification_source"]
        else:
            return []
    if not isinstance(returned, list) or len(returned) != len(canonical_sources):
        return []
    return positions if all(source is not None and canonical_sources.get(index) == source
                            for index, source in enumerate(returned)) else []


def command_invocation_fingerprint(command: CommandObservation) -> str | None:
    parsed = command.parsed_command
    invocation = parsed.get("cmd") if isinstance(parsed, dict) else None
    if not isinstance(invocation, str) or not invocation:
        return None
    encoded = invocation.encode("utf-8")
    if len(encoded) > 16_384:
        return None
    return "sha256:" + hashlib.sha256(encoded).hexdigest()
