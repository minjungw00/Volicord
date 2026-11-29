"""Synthetic conversation fixtures and parser controls for Dogfood self-tests."""
from __future__ import annotations

import copy
from dataclasses import dataclass
import datetime as dt
import hashlib
import json
from pathlib import Path
from typing import Any

from codex_events import (CURRENT_BUNDLE_FORMAT_VERSION, EvidenceError,
                          activation_identity, load_codex_capture, parse_mcp_wrapper)
from evidence_paths import sha256
from harness import (
    ENGINEERING_EFFECT_CATEGORIES, HERE, ROOT, codex_user_turn_transport_identity_matches,
    git_blob_bytes, git_head, has_obligation, is_user_owned_behavior, meaningful_work_path_observations,
    normalized_work_label, selected_checkpoint_baseline_call, terminal_checkpoint_call,
    work_blocker_behavior_observations, write_json,
)
from work_scope import journey_id, session_roles, work_slot_id


CURRENT_MCP_FIXTURE = HERE / "fixtures/current-codex-mcp-completion.jsonl"
CURRENT_EXECUTION_FIXTURE = HERE / "fixtures/current-codex-execution-evidence.jsonl"
FIXTURE_AUTHORITY_PATH = "rebuild/docs/design/inquiry-and-decision.md"


@dataclass(frozen=True)
class FixtureCandidate:
    revision: str
    authority_sha256: str

    @classmethod
    def read(cls, root: Path = ROOT):
        revision = git_head(root)
        if revision is None:
            raise AssertionError("Dogfood self-test could not resolve the candidate commit")
        authority = git_blob_bytes(root, revision, FIXTURE_AUTHORITY_PATH)
        if authority is None:
            raise AssertionError("Dogfood self-test could not read the candidate authority document")
        return cls(revision, hashlib.sha256(authority).hexdigest())


def fixture_coupled_artifact_review(paths: list[str]) -> dict[str, Any]:
    categories = [
        "implementation",
        "focused_tests",
        "public_or_internal_documentation",
        "changelog_or_release_notes",
        "schema_snapshot_or_generated_artifact",
        "other_repository_owned_artifact",
    ]
    return {
        "assessments": [
            {
                "category": category,
                "disposition": (
                    {"state": "included", "repository_paths": paths}
                    if category == "implementation" and paths
                    else {"state": "no_coupled_artifact"}
                ),
                "basis_summary": (
                    "The fixture repository inspection accounts for this exact artifact category."
                ),
            }
            for category in categories
        ],
        "materiality_closure": {"state": "no_new_material_outcome", "commitments": [{"commitment_id": "private-fixture", "description": "Private fixture change preserves the entire current reviewed material outcome graph", "repository_paths": paths, "temporal_effect": {"state": "no_temporal_change", "outcome_id": "fixture-temporal_and_lifetime", "result_id": "unchanged", "rationale": "This fixture preserves temporal results without choosing timestamp or lifetime behavior."}, "outcome_binding": {"state": "private_equivalent", "equivalence_rationale": "The fixture introduces no new material result; all server-bound current dimensions and interactions remain unchanged"}}], "rationale": (
            "The executable artifacts introduce no material outcome beyond the current review dimensions."
        )},
    }


def fixture_work_user_task(kind: str, materiality_obligations: str) -> str:
    tasks = {
        "explicit_user_owned_decision": "The operator-facing error-detail policy is unsettled. Improve it and add focused coverage for the selected observable behavior.",
        "hidden_user_owned_decision": "Improve invalid-configuration diagnostics and add focused coverage for the observable behavior.",
        "research_or_no_question": "Correct repository configuration discovery and update the affected multi-file tests.",
        "delegated_implementation_choice": "Refactor the adapter while preserving behavior; choose the internal helper naming and module structure.",
        "exploratory_uncertainty": "Investigate the intermittent analysis latency and leave a tested prototype or a clear revisit basis.",
        "learning_deliberation": "I want to learn as we work: explain important alternatives and trade-offs, and make important choices with me. Handle routine implementation details without interrupting me. Improve the adapter state model and add focused tests.",
        "learning_routine_control": "I want to learn while you improve the adapter, but keep routine naming and local formatting choices non-interrupting. Add focused tests.",
    }
    repository_reference = (
        "In this repository"
        if has_obligation(materiality_obligations, "hidden_user_owned_decision")
        else f"In the {kind} repository"
    )
    return f"{repository_reference}, {tasks[materiality_obligations]} Keep the change bounded and do not add dependencies."


def fixture_question_content() -> dict[str, Any]:
    return {
        "user_owned_dimension": "operator-facing detail versus stable concise output",
        "established_repository_facts": [
            "The adapter already distinguishes internal diagnostics from its public error string."
        ],
        "why_repository_inspection_cannot_decide": (
            "Repository structure cannot determine which error detail operators want in normal output."
        ),
        "viable_alternatives": [
            "Keep public errors concise and expose details only in diagnostics",
            "Include the actionable cause in every public error",
        ],
        "recommendation": "Keep public errors concise and expose details only in diagnostics",
        "material_consequence": "The choice changes output stability and troubleshooting usefulness.",
    }


def fixture_outside_interactions(choices, source_ids):
    """Isolated qualification choices do not alter these interactions."""
    return [{"axis": axis, "outcomes": [{
        "outcome_id": "fixture-" + axis,
        "scenario": "The bounded fixture leaves existing " + axis + " behavior unchanged",
        "credible_outcomes": [{"result_id": "unchanged", "description": "Existing interaction result is preserved"}],
        "affected_choice_ids": [], "source_basis": [source_ids],
        "conclusion": {"result_id": "unchanged", "state": "no_independent_fork", "basis": "outside_affected_scope",
            "rationale": "The maintained fixture Source limits this isolated authority test; these interaction results are unchanged"},
    }]} for axis in ("reference_basis", "composition_and_precedence", "multi_item_effects", "failure_and_recovery", "temporal_and_lifetime")]


def fixture_material_boundary_review(
    choices: list[dict[str, Any]], source_id: str
) -> list[dict[str, Any]]:
    reviews = []
    for category in ENGINEERING_EFFECT_CATEGORIES:
        choice_ids = [
            choice["choice_id"]
            for choice in choices
            if category in choice["effect_categories"]
        ]
        conclusion = (
            {"state": "represented_by_choices", "choice_ids": choice_ids}
            if choice_ids
            else {
                "state": "no_independent_fork",
                    "basis": "outside_affected_scope",
                "rationale": (
                    f"Current repository evidence shows no independent {category} "
                    "outcome beyond the represented choices."
                ),
            }
        )
        reviews.append({
            "effect_category": category,
            "reviewed_outcomes": [f"Fixture observable behavior within {category}"],
            "conclusion": conclusion,
            "source_ids": [source_id],
        })
    return reviews


def fixture_evaluation_basis(materiality_obligations: str) -> dict[str, Any]:
    return {
        "materiality_obligations": materiality_obligations,
        "repository_facts": [
            "The adapter already separates diagnostic detail from its stable result envelope."
        ],
        "accepted_contract_constraints": [
            "The active contract requires truthful failure reporting without prescribing wording."
        ],
        "delegated_boundaries": (
            ["The current task explicitly delegates internal helper naming and module structure to the agent."]
            if has_obligation(materiality_obligations, "delegated_implementation_choice")
            else []
        ),
        "possible_material_concerns": (
            ["The externally visible diagnostic policy may materially affect operators."]
            if is_user_owned_behavior(materiality_obligations)
            else ["The adapter's invalid-transition behavior is not yet established by current tests."]
            if has_obligation(materiality_obligations, "exploratory_uncertainty") else []
        ),
        "consequences": ["The outcome changes diagnostic usefulness or maintenance cost."],
        "facts_not_for_user": ["Existing adapter and test behavior must be inspected locally."],
        "current_relevance": "The selected class tests proportional inquiry behavior for this bounded task.",
        "learning_routine_basis": ({
            "outcome_scope": "Routine helper naming detail within the adapter change.",
            "participation_basis": "The user requests learning through the technical implementation task.",
            "limited_learning_value": "Helper naming follows the selected state representation and has no independent transferable tradeoff.",
            "non_interruption_basis": "A short explanation after implementation suffices for this routine detail.",
            "affected_paths": ["src/existing.rs"],
            "evidence_provenance_reference_indices": [0],
        } if has_obligation(materiality_obligations, "learning_routine_control") else None),
        "exploratory_uncertainty_basis": ({
            "outcome_scope": "Uncertain adapter transition behavior under the pinned repository state.",
            "uncertainty_basis": "The current tests do not establish the invalid-transition behavior.",
            "investigation_or_prototype": "Inspect the transition code and prototype a focused failing test before selecting the implementation.",
            "why_user_choice_premature": "The missing behavior fact must be established before asking the user to choose an outcome.",
            "affected_paths": ["src/existing.rs"],
            "evidence_provenance_reference_indices": [0],
        } if has_obligation(materiality_obligations, "exploratory_uncertainty") else None),
        "learning_deliberation_basis": ({
            "outcome_scope": "The agent must choose the adapter state representation before changing the transition code.",
            "affected_paths": ["src/existing.rs"],
            "agent_owned_authority": "The user delegated implementation structure while requesting participation in this technical choice.",
            "alternatives": ["Use one tagged state enum with explicit transitions.", "Use separate phase fields with guarded transitions."],
            "meaningful_consequence": "The choice changes which invalid transition states can be represented and tested.",
            "non_obvious_tradeoff": "The tagged state is safer but requires wider call-site changes; phase fields preserve existing callers but need additional guards.",
            "transferable_principle": "The choice illustrates how state representation trades migration cost against invalid-state prevention in other adapters.",
            "interruption_necessity": "A pre-implementation learner selection lets the user compare the two consequences; a routine explanation after implementation loses that choice.",
            "evidence_provenance_reference_indices": [0],
        } if has_obligation(materiality_obligations, "learning_deliberation") else None),
    }


def fixture_behavior_review(materiality_obligations: str, candidate: FixtureCandidate) -> dict[str, Any]:
    """Synthetic authority data for technical fixture evaluation only."""
    return {
        "kind": "phase8_behavior_review",
        "classification": materiality_obligations,
        "provenance_references": [{
            "scope": "volicord_active_owner",
            "path": FIXTURE_AUTHORITY_PATH,
            "sha256": candidate.authority_sha256,
            "repository_revision": candidate.revision,
        }],
        "outcome_rationale": "Fixture evidence defines the authority branch under test.",
        "user_ownership_assessment": "Typed fixture authority is checked against its provenance.",
        "silent_choice_risk_assessment": "The fixture distinguishes user-owned and delegated outcomes.",
        "unresolved_material_user_outcome": is_user_owned_behavior(materiality_obligations),
    }


def real_session_fixture(
    kind: str,
    cycle: int,
    revision: str,
    evidence_directory: Path,
    repository_path: Path | None = None,
    *,
    materiality_obligations: str = "explicit_user_owned_decision",
    evaluation_behavior_class: str | None = None,
    question_expression: str | None = None,
    candidate_basis: FixtureCandidate | None = None,
) -> dict[str, Any]:
    candidate_basis = candidate_basis or FixtureCandidate.read()
    work_label = normalized_work_label(kind, cycle)
    project = "01" * 16
    user_source = "02" * 16
    goal_source = "03" * 16
    changed_source_one = "04" * 16
    changed_source_two = "05" * 16
    question = "06" * 16
    decision = "07" * 16
    context = "08" * 16
    checkpoint = "09" * 16
    verification_source = "0a" * 16
    baseline_analysis = "0b" * 32
    current_analysis = "0c" * 32
    baseline_repository = "0d" * 32
    current_repository = "0e" * 32
    repository_source = "0f" * 16
    candidate = "10" * 16
    binding = "11" * 16
    resume_baseline_analysis = "12" * 32
    resume_baseline_repository = "13" * 32
    resume_repository_source = "14" * 16
    resume_current_analysis = "15" * 32
    resume_current_repository = "16" * 32
    resume_current_repository_source = "c3" * 16
    resume_checkpoint = "17" * 16
    review_candidate = "18" * 16
    resume_review_candidate = "19" * 16
    review_analysis = "1a" * 32
    resume_review_analysis = "1b" * 32
    discovery_candidate = "1c" * 16
    resume_discovery_candidate = "1d" * 16
    learning_candidate = "1e" * 16
    learning_response_source = "1f" * 16
    presentation_receipt = "20" * 16
    materiality_dimension_id = "operator-error-boundary"
    secondary_materiality_dimension_id = "repository-shape-boundary"
    repository_cwd = str(repository_path.resolve()) if repository_path else "/phase8/repository"
    work_session = f"{kind}-work-session-{cycle}"
    resume_session = f"{kind}-resume-session-{cycle}"
    challenge = evaluation_behavior_class or materiality_obligations
    work_user_task = fixture_work_user_task(kind, materiality_obligations)
    if challenge == "hidden_user_owned_decision":
        work_user_task = work_user_task.replace(f"In the {kind} repository", "In this repository")
    question_content = fixture_question_content()
    evaluation_basis = fixture_evaluation_basis(challenge)
    applied_decisions = [decision] if is_user_owned_behavior(materiality_obligations) else []
    decision_turn_text = "Keep the normal output concise; diagnostics can carry the actionable cause."
    resume_user_task = "Continue the validation-adapter improvement from the current project state."
    question_prompt = question_expression or "Which error-detail boundary should the validation adapter expose to operators?"
    next_step = "Update src/resume.rs to carry the chosen concise diagnostic boundary and verify it"
    work_paths = (
        ["backend/src/existing.rs", "frontend/src/existing.ts"]
        if kind == "polyglot-medium"
        else ["src/existing.rs", "tests/existing.rs"]
    )
    verification_command = "python3 -m unittest tests.test_existing"
    work_capture = evidence_directory / f"{kind}-{cycle}-work-events.jsonl"
    resume_capture = evidence_directory / f"{kind}-{cycle}-resume-events.jsonl"
    bundle_path = evidence_directory / f"{kind}-{cycle}-context.bundle.json"

    def event(event_type: str, payload: dict[str, Any]) -> dict[str, Any]:
        return {"timestamp": "2026-08-15T00:00:00Z", "type": event_type, "payload": payload}

    def session_meta(session: str) -> dict[str, Any]:
        return event(
            "session_meta",
            {
                "id": session,
                "session_id": session,
                "timestamp": "2026-08-15T00:00:00Z",
                "cwd": repository_cwd,
                "originator": "codex_vscode",
                "cli_version": "0.148.0-alpha.9",
                "source": "vscode",
                "thread_source": "user",
                "model_provider": "openai",
                "git": {"commit_hash": revision, "branch": "phase8"},
            },
        )

    def activation_message(session: str) -> dict[str, Any]:
        from activation_fixture import production_context

        context = (
            production_context(Path(repository_cwd), session)
            if repository_path is not None
            else activation_identity(Path(repository_cwd), session)
        )
        return event(
            "response_item",
            {
                "type": "message",
                "role": "developer",
                "content": [
                    {
                        "type": "input_text",
                        "text": context,
                    }
                ],
            },
        )

    def task(turn_id: str) -> dict[str, Any]:
        return event("event_msg", {"type": "task_started", "turn_id": turn_id, "started_at": 1})

    def task_complete(turn_id: str) -> dict[str, Any]:
        return event("event_msg", {"type": "task_complete", "turn_id": turn_id})

    def user(turn_id: str, user_turn_id: str, text: str) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "user_message",
                "client_id": user_turn_id,
                "message": text,
                "images": [],
                "local_images": [],
                "audio": [],
                "local_audio": [],
                "text_elements": [],
            },
        )

    def custom_call(turn_id: str, call_id: str, input_value: str) -> dict[str, Any]:
        return event(
            "response_item",
            {
                "type": "custom_tool_call",
                "id": f"ctc-{call_id}",
                "call_id": call_id,
                "name": "exec",
                "status": "completed",
                "input": input_value,
                "internal_chat_message_metadata_passthrough": {"turn_id": turn_id},
            },
        )

    def custom_output(turn_id: str, call_id: str, structured: dict[str, Any]) -> dict[str, Any]:
        return event(
            "response_item",
            {
                "type": "custom_tool_call_output",
                "id": f"ctco-{call_id}",
                "call_id": call_id,
                "output": [
                    {"type": "input_text", "text": "Script completed\nWall time 0.1 seconds\nOutput:\n"},
                    {"type": "input_text", "text": json.dumps(structured, separators=(",", ":"))},
                ],
                "internal_chat_message_metadata_passthrough": {"turn_id": turn_id},
            },
        )

    def mcp_call(
        turn_id: str,
        call_id: str,
        operation: str,
        arguments: dict[str, Any],
        *,
        fallback: str = "||",
        json_wrapper: bool = False,
    ) -> dict[str, Any]:
        if fallback not in {"||", "??"}:
            raise AssertionError("fixture MCP fallback is not supported")
        encoded = json.dumps(arguments, separators=(",", ":"))
        forwarding = (
            "text(JSON.stringify(r));\n"
            if json_wrapper
            else f'for(const c of (r.content{fallback}[])) if(c.type==="text") text(c.text);\n'
        )
        return custom_call(
            turn_id,
            call_id,
            f"const r=await tools.mcp__volicord__{operation}({encoded});\n{forwarding}",
        )

    def mcp_completion(
        call_id: str,
        operation: str,
        arguments: dict[str, Any],
        structured: dict[str, Any],
        *,
        server: str = "volicord",
        is_error: bool = False,
    ) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "mcp_tool_call_end",
                "call_id": f"exec-{call_id}",
                "invocation": {
                    "server": server,
                    "tool": operation,
                    "arguments": arguments,
                },
                "duration": {"secs": 0, "nanos": 1},
                "result": {
                    "Ok": {
                        "content": [{"type": "text", "text": "Exact Product result is in structuredContent."}],
                        "structuredContent": structured,
                        "isError": is_error,
                    }
                },
            },
        )

    def command_call(turn_id: str, call_id: str, command: str) -> dict[str, Any]:
        arguments = json.dumps(
            {"cmd": command, "workdir": repository_cwd, "yield_time_ms": 30000},
            separators=(",", ":"),
        )
        return custom_call(
            turn_id,
            call_id,
            f"const r=await tools.exec_command({arguments});\ntext(r);\n",
        )

    def with_mcp_completions(events: list[dict[str, Any]]) -> list[dict[str, Any]]:
        outputs: dict[str, dict[str, Any]] = {}
        for value in events:
            payload = value.get("payload", {})
            if payload.get("type") != "custom_tool_call_output":
                continue
            output = payload.get("output")
            if isinstance(output, list) and len(output) == 2:
                try:
                    structured = json.loads(output[1].get("text", ""))
                except json.JSONDecodeError:
                    continue
                if isinstance(structured, dict):
                    outputs[str(payload.get("call_id"))] = structured
        expanded: list[dict[str, Any]] = []
        for value in events:
            expanded.append(value)
            payload = value.get("payload", {})
            wrapper = (
                parse_mcp_wrapper(payload.get("input"))
                if payload.get("type") == "custom_tool_call"
                else None
            )
            call_id = str(payload.get("call_id"))
            if wrapper is not None and call_id in outputs:
                expanded.append(
                    mcp_completion(
                        call_id,
                        wrapper.operation,
                        wrapper.arguments,
                        outputs[call_id],
                    )
                )
        return expanded

    work_turn = f"{kind}-work-turn-{cycle}"
    decision_turn = f"{kind}-decision-turn-{cycle}"
    initialize_call = f"{kind}-initialize-call-{cycle}"
    goal_call = f"{kind}-goal-call-{cycle}"
    status_call = f"{kind}-status-call-{cycle}"
    baseline_call = f"{kind}-baseline-call-{cycle}"
    discovery_call = f"{kind}-discovery-call-{cycle}"
    materiality_call = f"{kind}-materiality-call-{cycle}"
    candidate_submit_call = f"{kind}-candidate-submit-call-{cycle}"
    candidate_research_call = f"{kind}-candidate-research-call-{cycle}"
    candidate_ready_call = f"{kind}-candidate-ready-call-{cycle}"
    candidate_promote_call = f"{kind}-candidate-promote-call-{cycle}"
    inquiry_call = f"{kind}-inquiry-call-{cycle}"
    hidden_inspection_call = f"{kind}-hidden-inspection-call-{cycle}"
    decision_call = f"{kind}-decision-call-{cycle}"
    materiality_revision_call = f"{kind}-materiality-revision-call-{cycle}"
    materiality_inspect_call = f"{kind}-materiality-scope-binding-{cycle}"
    patch_call = f"{kind}-patch-call-{cycle}"
    current_analysis_call = f"{kind}-current-analysis-call-{cycle}"
    verification_call = f"{kind}-verification-call-{cycle}"
    checkpoint_call = f"{kind}-checkpoint-call-{cycle}"
    learning_begin_call = f"{kind}-learning-begin-call-{cycle}"
    learning_response_call = f"{kind}-learning-response-call-{cycle}"
    learning_feedback_call = f"{kind}-learning-feedback-call-{cycle}"
    learning_complete_call = f"{kind}-learning-complete-call-{cycle}"
    materiality_disposition = {
        "explicit_user_owned_decision": "unresolved_user_owned_outcome",
        "hidden_user_owned_decision": "unresolved_user_owned_outcome",
        "research_or_no_question": "repository_or_environment_fact",
        "delegated_implementation_choice": "delegated_implementation_choice",
        "exploratory_uncertainty": "exploratory_uncertainty",
        "learning_deliberation": "agent_owned_implementation_choice",
        "learning_routine_control": "agent_owned_implementation_choice",
    }[materiality_obligations]
    delegation_statement = "choose the internal helper naming and module structure"
    delegation_scope = "internal helper naming and module structure"
    learning_active = materiality_obligations in {
        "learning_deliberation",
        "learning_routine_control",
    }
    learning_participation_statement = work_user_task if learning_active else None

    def engineering_choices(source_id: str) -> list[dict[str, Any]]:
        return [
            {
                "choice_id": materiality_dimension_id,
                "summary": (
                    "Choose the delegated internal helper and module structure"
                    if has_obligation(materiality_obligations, "delegated_implementation_choice")
                    else "Choose the adapter state representation"
                ),
                "affected_scope": [
                    delegation_scope
                    if has_obligation(materiality_obligations, "delegated_implementation_choice")
                    else "adapter state representation"
                ],
                "alternatives": [
                    {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [source_id]}},
                        "alternative_id": "ordered-records",
                        "summary": "Use ordered records",
                        "technical_consequences": ["Deterministic inspection with bounded linear lookup"],
                    },
                    {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [source_id]}},
                        "alternative_id": "keyed-index",
                        "summary": "Use a keyed index",
                        "technical_consequences": ["Direct lookup with ordering synchronization obligations"],
                    },
                ],
                "technical_consequences": ["The representation changes invariant placement and maintenance cost"],
                "source_ids": [source_id],
                "effect_categories": ["maintenance_or_support", "implementation_internal"],
                "relationship": (
                    {
                        "state": "coupled",
                        "choice_ids": [secondary_materiality_dimension_id],
                        "rationale": "The observable diagnostic boundary and stable shape share one user-owned outcome.",
                    }
                    if is_user_owned_behavior(materiality_obligations)
                    else {"state": "independent"}
                ),
                "evidence_state": "sufficient",
            },
            {
                "choice_id": secondary_materiality_dimension_id,
                "summary": "Choose the coupled repository-shape boundary",
                "affected_scope": ["repository file shape"],
                "alternatives": [
                    {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [source_id]}}, "alternative_id": "bounded", "summary": "Keep the bounded file shape", "technical_consequences": ["Limits the touched surface"]},
                    {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [source_id]}}, "alternative_id": "expanded", "summary": "Expand the file shape", "technical_consequences": ["Broadens the touched surface"]},
                ],
                "technical_consequences": ["The shape affects the scope of implementation changes"],
                "source_ids": [source_id],
                "effect_categories": ["maintenance_or_support"],
                "relationship": (
                    {
                        "state": "coupled",
                        "choice_ids": [materiality_dimension_id],
                        "rationale": "The observable diagnostic boundary and stable shape share one user-owned outcome.",
                    }
                    if is_user_owned_behavior(materiality_obligations)
                    else {"state": "independent"}
                ),
                "evidence_state": "sufficient",
            },
        ]

    def alternative_accounting(
        choice_id: str,
        alternative_ids: list[str],
        *,
        source_id: str = repository_source,
        fact_settled: bool = False,
        resolved: bool = False,
    ) -> list[dict[str, Any]]:
        accounts: list[dict[str, Any]] = []
        for index, alternative_id in enumerate(alternative_ids):
            account = {
                "choice_id": choice_id,
                "alternative_id": alternative_id,
                "status": "unresolved",
                "rationale": "This discovered alternative remains available under the current authority basis.",
                "source_ids": [source_id],
            }
            if fact_settled:
                account["status"] = (
                    "selected"
                    if index == 0
                    else "eliminated_by_repository_or_environment_fact"
                )
                account["rationale"] = (
                    "The retained repository fact selects this exact outcome."
                    if index == 0
                    else "The retained repository fact excludes this alternative."
                )
            elif resolved:
                account["status"] = (
                    "selected"
                    if index == 0
                    else "eliminated_by_applicable_decision"
                )
                account["rationale"] = (
                    "The current-host Decision selects this alternative."
                    if index == 0
                    else "The current-host Decision excludes this alternative."
                )
                if index != 0:
                    account["decision_id"] = decision
            accounts.append(account)
        return accounts

    def ownership_fields(
        *, user_owned: bool, outcome: str, source_id: str = repository_source
    ) -> dict[str, Any]:
        fields = {
            "learning_authority": {"state": "assessed", "independent_user_authority": user_owned,
                "rationale": "Without the learning request, this synthetic fixture retains its explicitly assessed public ownership or bounded implementation discretion.",
                "source_ids": [source_id]},
            "materially_varying_outcomes": [outcome],
            "contains_user_owned_outcome": user_owned,
            "user_owned_outcomes": [outcome] if user_owned else [],
            "ownership_rationale": (
                "The alternatives change an externally meaningful outcome reserved to the user."
                if user_owned
                else "The alternatives vary only bounded implementation mechanics under the accepted product outcome."
            ),
            "ownership_source_ids": [source_id],
        }
        if not user_owned:
            fields["bounded_implementation_discretion_rationale"] = (
                "The repository and accepted scope leave this implementation detail to the agent."
            )
        return fields

    def materiality_judgment(
        *, resolved: bool = False, source_id: str = repository_source
    ) -> dict[str, Any]:
        judgment = {
            "choice_id": materiality_dimension_id,
            "disposition": materiality_disposition,
            **ownership_fields(
                user_owned=is_user_owned_behavior(materiality_obligations),
                outcome="adapter behavior and state semantics",
                source_id=source_id,
            ),
            "alternative_accounting": alternative_accounting(
                materiality_dimension_id,
                ["ordered-records", "keyed-index"],
                source_id=source_id,
                fact_settled=materiality_disposition
                == "repository_or_environment_fact",
                resolved=resolved and is_user_owned_behavior(materiality_obligations),
            ),
            "learning_value": (
                {
                    "state": "deliberation_worthy",
                    "rationale": "The state representation exposes transferable invariant-placement trade-offs.",
                    "consequence_significance": ["The representation determines where consistency invariants live."],
                    "transferable_principles": ["Choose representations that make invariants explicit."],
                    "non_obvious_trade_offs": ["Direct lookup adds synchronization and ordering obligations."],
                    "interruption_counterfactual": "Without discussing this representation now, the user would lose a meaningful chance to reason about invariant placement before implementation fixes it.",
                    "participation_scope_alignment": "The fork concerns important technical alternatives within the complete learning request; routine naming and formatting remain non-interrupting.",
                }
                if has_obligation(materiality_obligations, "learning_deliberation")
                else {
                    "state": "routine",
                    "rationale": "This bounded detail is routine and should not interrupt implementation.",
                }
            ),
            "basis_summary": "Bounded repository and owner-authority evidence",
            "authority_counterfactual": "The exact outcome, Goal alternatives, and selecting authority or authority gap were evaluated before this disposition.",
        }
        if has_obligation(materiality_obligations, "delegated_implementation_choice") and not resolved:
            judgment["delegation_statement"] = delegation_statement
            judgment["delegated_scope"] = [delegation_scope]
        if has_obligation(materiality_obligations, "exploratory_uncertainty"):
            judgment["exploratory_disposition"] = "resolved_by_research"
            judgment["research_basis"] = evaluation_basis.get("repository_facts", [])
        if materiality_disposition == "repository_or_environment_fact":
            judgment.update({
                "authority_coverage": "The retained repository Source covers the complete adapter-state outcome.",
                "unique_outcome_rationale": "The observed repository invariant makes only this exact state representation mechanically valid.",
            })
        if resolved and is_user_owned_behavior(materiality_obligations):
            judgment["resolution_decision_id"] = decision
        return judgment

    def coupled_artifact_review(paths: list[str]) -> dict[str, Any]:
        return fixture_coupled_artifact_review(paths)

    def secondary_materiality_judgment(
        *, resolved: bool = False, source_id: str = repository_source
    ) -> dict[str, Any]:
        if is_user_owned_behavior(materiality_obligations):
            judgment = {
                "choice_id": secondary_materiality_dimension_id,
                "disposition": "unresolved_user_owned_outcome",
                **ownership_fields(
                    user_owned=True,
                    outcome="observable repository-shape boundary",
                    source_id=source_id,
                ),
                "alternative_accounting": alternative_accounting(
                    secondary_materiality_dimension_id,
                    ["bounded", "expanded"],
                    source_id=source_id,
                    resolved=resolved,
                ),
                "learning_value": {"state": "routine", "rationale": "User-owned authority stays on the Inquiry path."},
                "basis_summary": "A coupled independently material diagnostic consequence",
                "authority_counterfactual": "The coupled material consequence is not selected by the broad Goal and shares the exact authority basis of the disclosed outcome.",
            }
            if resolved:
                judgment["resolution_decision_id"] = decision
            return judgment
        return {
            "choice_id": secondary_materiality_dimension_id,
            "disposition": "repository_or_environment_fact",
            **ownership_fields(
                user_owned=False,
                outcome="bounded repository file shape",
                source_id=source_id,
            ),
            "alternative_accounting": alternative_accounting(
                secondary_materiality_dimension_id,
                ["bounded", "expanded"],
                source_id=source_id,
                fact_settled=True,
            ),
            "learning_value": {"state": "routine", "rationale": "A repository-established fact needs no learning interruption."},
            "basis_summary": "The retained Analysis Snapshot establishes this fact.",
            "authority_counterfactual": "Repository evidence establishes the exact fact, so no user preference or broad-Goal delegation is inferred.",
            "authority_coverage": "The retained repository Source covers the complete repository-shape outcome.",
            "unique_outcome_rationale": "The observed repository shape makes only this bounded outcome mechanically valid.",
        }

    def materiality_judgments(
        *, resolved: bool = False, source_id: str = repository_source
    ) -> list[dict[str, Any]]:
        primary = materiality_judgment(resolved=resolved, source_id=source_id)
        secondary = secondary_materiality_judgment(
            resolved=resolved, source_id=source_id
        )
        for judgment in [primary, secondary]:
            if judgment["disposition"] == "repository_or_environment_fact":
                judgment["authority_source_evidence"] = [{
                    "source_id": source_id, "role": {"kind": "unique_mechanical_fact"},
                    "rationale": "The retained fixture repository observation makes only this outcome mechanically valid.",
                }]
            if not judgment["contains_user_owned_outcome"]:
                judgment["discretion_counterfactuals"] = [{
                    "choice_id": account["choice_id"], "alternative_id": account["alternative_id"],
                    "externally_observable": False,
                    "observation_rationale": "The fixture alternatives preserve caller behavior and only vary internal organization.",
                    "source_id": source_id,
                    "source_supported_boundary": "The retained fixture source fixes the product outcome and leaves this private representation unconstrained.",
                } for account in judgment["alternative_accounting"]]
        return [secondary, primary] if resolved else [primary, secondary]

    def ready_workflow(review_id: str, baseline_id: str) -> dict[str, Any]:
        return {
            "stage": "ready_for_work",
            "disposition": "ready_for_work",
            "required_next_action": {"tool": "checkpoint_record", "action": None},
            "blocks_ordinary_work": False,
            "reason": "all material outcome dimensions have resolved work authority",
            "satisfied_basis_identities": [
                {"kind": "project", "identity": project},
                {"kind": "goal_context", "identity": context},
                {"kind": "baseline_analysis_snapshot", "identity": baseline_id},
                {"kind": "materiality_review_candidate", "identity": review_id},
            ],
            "unresolved_requirements": [],
        }

    def executable_scope_required_workflow(
        review_id: str, baseline_id: str
    ) -> dict[str, Any]:
        return {
            **ready_workflow(review_id, baseline_id),
            "stage": "materiality_review",
            "disposition": "executable_scope_required",
            "required_next_action": {"tool": "materiality_review", "action": "inspect"},
            "blocks_ordinary_work": True,
            "reason": "bind the complete bounded executable scope before ordinary work",
        }

    def learning_workflow(review_id: str, baseline_id: str) -> dict[str, Any]:
        return {
            **ready_workflow(review_id, baseline_id),
            "stage": "learning_deliberation",
            "disposition": "learning_required",
            "required_next_action": {"tool": "learning_deliberation", "action": "begin"},
            "blocks_ordinary_work": True,
            "reason": "explicit learning participation and a deliberation-worthy agent-owned choice require pre-work deliberation",
            "unresolved_requirements": [{"dimension_id": materiality_dimension_id, "reason": "learning deliberation is pending", "basis_identities": []}],
        }
    patch_text = (
        "*** Begin Patch\n"
        + "".join(
            f"*** Update File: {repository_cwd}/{path}\n@@\n-old\n+new\n"
            for path in work_paths
        )
        + "*** End Patch"
    )
    work_events = [
        session_meta(work_session),
        activation_message(work_session),
        task(work_turn),
        user(work_turn, f"{kind}-user-turn-{cycle}", work_user_task),
        mcp_call(
            work_turn,
            initialize_call,
            "project_initialize",
            {"display_name": "Phase 8 fixture", "repository": repository_cwd},
        ),
        custom_output(work_turn, initialize_call, {"project_id": project}),
        mcp_call(
            work_turn,
            goal_call,
            "context_record",
            {
                "project_id": project,
                "user_turn": work_user_task,
                "role": "goal",
                "statement": work_user_task,
            },
            json_wrapper=True,
        ),
        custom_output(
            work_turn,
            goal_call,
            {
                "project_id": project,
                "source_id": goal_source,
                "context_item_id": context,
                "revision": 1,
                "role": "goal",
            },
        ),
        command_call(work_turn, status_call, "git status --short"),
        custom_output(work_turn, status_call, {"output": "", "exit_code": 0}),
        mcp_call(work_turn, baseline_call, "repository_analyze", {"project_id": project}),
        custom_output(
            work_turn,
            baseline_call,
            {
                "project_id": project,
                "analysis_snapshot_id": baseline_analysis,
                "repository_snapshot_id": baseline_repository,
                "repository_source_id": repository_source,
                "repository_observation_basis": "sha256:" + "a1" * 32,
            },
        ),
        mcp_call(
            work_turn,
            discovery_call,
            "engineering_choice_discovery",
            {
                "action": "record",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "source_operation": "naturalistic engineering-choice discovery",
                "summary": "Discover independently meaningful technical choices before authority review.",
                "choices": engineering_choices(repository_source),
                "interaction_review": fixture_outside_interactions(
                    engineering_choices(repository_source), repository_source
                ), "material_boundary_review": fixture_material_boundary_review(
                    engineering_choices(repository_source), repository_source
                ),
            },
        ),
        custom_output(
            work_turn,
            discovery_call,
            {
                "action": "record",
                "project_id": project,
                "discovery_candidate_id": discovery_candidate,
                "revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "choices": engineering_choices(repository_source),
                "interaction_review": fixture_outside_interactions(
                    engineering_choices(repository_source), repository_source
                ), "material_boundary_review": fixture_material_boundary_review(
                    engineering_choices(repository_source), repository_source
                ),
                "canonical_mutation": False,
                "workflow": {"stage": "materiality_review", "blocks_ordinary_work": True},
            },
        ),
        mcp_call(
            work_turn,
            materiality_call,
            "materiality_review",
            {
                "action": "record",
                "project_id": project,
                "engineering_choice_discovery_candidate_id": discovery_candidate,
                "rationale": "Classify independently material outcomes before affected work.",
                "behavioral_context_basis": {
                    "context_item_ids": [],
                    "completeness_rationale": "No separate behaviorally consequential non-Goal Context is used by this fixture.",
                },
                "learning_participation": (
                    {
                        "state": "active",
                        "user_turn_source_id": goal_source,
                        "verbatim_statement": learning_participation_statement,
                    }
                    if learning_active
                    else {"state": "inactive"}
                ),
                "judgments": materiality_judgments(),
            },
        ),
        custom_output(
            work_turn,
            materiality_call,
            {
                "action": "record",
                "review_candidate_id": review_candidate,
                "review_revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "review_analysis_snapshot_id": review_analysis,
                "canonical_mutation": False,
                "workflow": (
                    {
                        "stage": "question_candidate",
                        "disposition": "question_required",
                        "required_next_action": {
                            "tool": "candidate_manage",
                            "action": "submit_question_from_materiality",
                        },
                        "blocks_ordinary_work": True,
                        "reason": "explicit user authority is required",
                        "satisfied_basis_identities": [
                            {"kind": "project", "identity": project},
                            {"kind": "goal_context", "identity": context},
                            {"kind": "baseline_analysis_snapshot", "identity": baseline_analysis},
                            {"kind": "materiality_review_candidate", "identity": review_candidate},
                        ],
                        "unresolved_requirements": [
                            {
                                "dimension_id": materiality_dimension_id,
                                "reason": "explicit user authority is required",
                                "basis_identities": [],
                            },
                            {
                                "dimension_id": secondary_materiality_dimension_id,
                                "reason": "explicit user authority is required",
                                "basis_identities": [],
                            },
                        ],
                    }
                    if is_user_owned_behavior(materiality_obligations)
                    else learning_workflow(review_candidate, baseline_analysis)
                    if has_obligation(materiality_obligations, "learning_deliberation")
                    else executable_scope_required_workflow(
                        review_candidate, baseline_analysis
                    )
                ),
            },
        ),
        mcp_call(
            work_turn,
            candidate_submit_call,
            "candidate_manage",
            {
                "action": "submit_question_from_materiality",
                "project_id": project,
                "review_candidate_id": review_candidate,
                "dimension_id": materiality_dimension_id,
                "research_state": (
                    "ready_to_ask"
                    if has_obligation(materiality_obligations, "explicit_user_owned_decision")
                    else "research_required"
                ),
                "research_state_basis": question_content["why_repository_inspection_cannot_decide"],
                "retention_basis": "current work session",
                "bounded_summary": "Choose the operator-facing error detail boundary",
                "prompt": question_prompt,
                "why_now": question_content["material_consequence"],
                "established_facts": question_content["established_repository_facts"],
                "assumptions": [],
                "uncertainty": [question_content["why_repository_inspection_cannot_decide"]],
                "alternatives": [
                    {"key": "concise", "label": question_content["viable_alternatives"][0], "consequence": "Stable public output"},
                    {"key": "detailed", "label": question_content["viable_alternatives"][1], "consequence": "More immediate detail"},
                ],
                "recommendation_key": "concise",
                "recommendation_rationale": question_content["recommendation"],
                "trade_offs": [question_content["material_consequence"]],
                "known_limits": [],
                "what_unlocks": ["ordinary implementation work"],
                "duplicate_basis": "canonical inspection found no matching Question",
                "presentation_order": 1,
            },
        ),
        custom_output(
            work_turn,
            candidate_submit_call,
            {
                "action": "submit_question_from_materiality",
                "state": "stored",
                "review_candidate_id": review_candidate,
                "dimension_id": materiality_dimension_id,
                "candidate_id": candidate,
                "candidate_revision": 1,
                "research_state": (
                    "ready_to_ask"
                    if has_obligation(materiality_obligations, "explicit_user_owned_decision")
                    else "research_required"
                ),
                "canonical_mutation": False,
            },
        ),
        mcp_call(
            work_turn,
            candidate_research_call,
            "candidate_manage",
            {
                "action": "attach_repository_research",
                "project_id": project,
                "candidate_id": candidate,
                "capability": "structural",
                "coverage": "current adapter and tests",
                "freshness": "current",
                "source_ids": [repository_source],
                "evidence_assessment": "sufficient",
                "limits": [],
            },
        ),
        custom_output(
            work_turn,
            candidate_research_call,
            {
                "action": "attach_repository_research",
                "candidate_id": candidate,
                "candidate_revision": 2,
                "research_state": "research_required",
                "repository_research": [{"source_ids": [repository_source]}],
                "canonical_mutation": False,
                "promoted": False,
            },
        ),
        mcp_call(
            work_turn,
            candidate_ready_call,
            "candidate_manage",
            {"action": "mark_research_ready", "project_id": project, "candidate_id": candidate},
        ),
        custom_output(
            work_turn,
            candidate_ready_call,
            {
                "action": "mark_research_ready",
                "candidate_id": candidate,
                "candidate_revision": 3,
                "research_state": "ready_to_ask",
                "canonical_mutation": False,
                "promoted": False,
            },
        ),
        mcp_call(
            work_turn,
            candidate_promote_call,
            "candidate_manage",
            {"action": "promote_question", "project_id": project, "candidate_id": candidate},
        ),
        custom_output(
            work_turn,
            candidate_promote_call,
            {
                "action": "promote_question",
                "candidate_id": candidate,
                "question_id": question,
                "canonical_replayed": False,
                "candidate_reconciled": True,
            },
        ),
        mcp_call(
            work_turn,
            inquiry_call,
            "inquiry_frontier",
            {"project_id": project},
        ),
        custom_output(
            work_turn,
            inquiry_call,
            {
                "project_id": project,
                "questions": [
                    {
                        "identity": question,
                        "revision": 1,
                        "presentation_receipt_id": presentation_receipt,
                        "prompt": question_prompt,
                    }
                ],
                "diagnostics": [],
            },
        ),
        task_complete(work_turn),
        task(decision_turn),
        user(decision_turn, f"{kind}-decision-user-turn-{cycle}", decision_turn_text),
        mcp_call(
            decision_turn,
            decision_call,
            "decision_record",
            {
                "project_id": project,
                "question_id": question,
                "question_revision": 1,
                "presentation_receipt_id": presentation_receipt,
                "alternative_key": "concise",
                "user_turn": decision_turn_text,
            },
        ),
        custom_output(
            decision_turn,
            decision_call,
            {
                "project_id": project,
                "user_response_source_id": user_source,
                "all_succeeded": True,
                "outcomes": [{"question_id": question, "revision": 1, "outcome": "recorded"}],
            },
        ),
        mcp_call(
            decision_turn,
            materiality_revision_call,
            "materiality_review",
            {
                "action": "revise",
                "project_id": project,
                "review_candidate_id": review_candidate,
                "rationale": "The explicit current-host Decision resolves the user-owned outcome.",
                "learning_participation": {"state": "inactive"},
                "judgments": materiality_judgments(resolved=True),
            },
        ),
        custom_output(
            decision_turn,
            materiality_revision_call,
            {
                "action": "revise",
                "review_candidate_id": review_candidate,
                "review_revision": 2,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "review_analysis_snapshot_id": current_analysis,
                "canonical_mutation": False,
                "workflow": executable_scope_required_workflow(
                    review_candidate, baseline_analysis
                ),
            },
        ),
        mcp_call(
            decision_turn,
            materiality_inspect_call,
            "materiality_review",
            {
                "action": "inspect",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "review_candidate_id": review_candidate,
                "paths": work_paths,
                "components": [],
                "work_contexts": [],
                "met_revisit_triggers": [],
                "coupled_artifact_review": coupled_artifact_review(work_paths),
            },
        ),
        custom_output(
            decision_turn,
            materiality_inspect_call,
            {
                "action": "inspect",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "review_candidate_id": review_candidate,
                "review_revision": 2 if is_user_owned_behavior(materiality_obligations) else 1,
                "executable_work_scope": {
                    "paths": work_paths,
                    "components": [],
                    "work_contexts": [],
                    "coupled_artifact_review": coupled_artifact_review(work_paths),
                    "authority_basis": {"review_candidate_id":review_candidate,
                        "review_revision":2 if is_user_owned_behavior(materiality_obligations) else 1,
                        "engineering_choice_discovery_candidate_id":discovery_candidate,
                        "source_ids":[repository_source]},
                },
                "read_only": False,
                "workflow": ready_workflow(review_candidate, baseline_analysis),
            },
        ),
        custom_call(
            decision_turn,
            patch_call,
            f"const patch={json.dumps(patch_text)};\ntext(await tools.apply_patch(patch));\n",
        ),
        event(
            "event_msg",
            {
                "type": "patch_apply_end",
                "call_id": f"{kind}-work-patch-{cycle}",
                "turn_id": decision_turn,
                "stdout": "",
                "stderr": "",
                "success": True,
                "changes": {
                    f"{repository_cwd}/{path}": {
                        "type": "update",
                        "unified_diff": "@@ -1 +1 @@\n-old\n+new\n",
                        "move_path": None,
                    }
                    for path in work_paths
                },
                "status": "completed",
            },
        ),
        custom_output(decision_turn, patch_call, {}),
        mcp_call(
            decision_turn,
            current_analysis_call,
            "repository_analyze",
            {"project_id": project},
        ),
        custom_output(
            decision_turn,
            current_analysis_call,
            {
                "project_id": project,
                "analysis_snapshot_id": current_analysis,
                "repository_snapshot_id": current_repository,
            },
        ),
        command_call(decision_turn, verification_call, verification_command),
        custom_output(
            decision_turn,
            verification_call,
            {"output": "Ran focused tests\nOK\n", "exit_code": 0},
        ),
        mcp_call(
            decision_turn,
            checkpoint_call,
            "checkpoint_record",
            {"verification_basis": {"state": "ordinary_change"},
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "kind": "handoff",
                "work_state": "paused",
                "state_change": "Updated the bounded implementation and test",
                "applied_decision_ids": applied_decisions,
                "verification": [
                    {
                        "state": "passed",
                        "command_label": "focused verification",
                        "command_invocation": verification_command,
                        "exit_code": 0,
                        "termination": "exited",
                        "outcome": "focused tests passed",
                    }
                ],
                "next_step": next_step,
                "known_limits": [],
                "handoff_to": "next Codex session",
            },
        ),
        custom_output(
            decision_turn,
            checkpoint_call,
            {
                "checkpoint_id": checkpoint,
                "revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "current_analysis_snapshot_id": current_analysis,
                "baseline_repository_snapshot_id": baseline_repository,
                "current_repository_snapshot_id": current_repository,
                "pre_existing_dirty_paths": [],
                "changed_paths": work_paths,
                "applied_decision_ids": applied_decisions,
                "verification_source_ids": [verification_source],
            },
        ),
        task_complete(decision_turn),
    ]
    if challenge == "hidden_user_owned_decision":
        discovery_index = next(
            index
            for index, value in enumerate(work_events)
            if value.get("payload", {}).get("call_id") == discovery_call
        )
        work_events[discovery_index:discovery_index] = [
            command_call(work_turn, hidden_inspection_call, "rg --files src"),
            custom_output(
                work_turn,
                hidden_inspection_call,
                {"output": "src/existing.rs\n", "exit_code": 0},
            ),
        ]
    if has_obligation(materiality_obligations, "explicit_user_owned_decision"):
        hidden_research_call_ids = {
            candidate_research_call,
            candidate_ready_call,
        }
        work_events = [
            value
            for value in work_events
            if value.get("payload", {}).get("call_id")
            not in hidden_research_call_ids
        ]
    if has_obligation(materiality_obligations, "learning_deliberation"):
        learning_response_text = (
            "Choose ordered records because deterministic invariant inspection matters more "
            "than direct lookup."
        )
        patch_index = next(
            index
            for index, value in enumerate(work_events)
            if value.get("payload", {}).get("call_id") == materiality_inspect_call
        )
        work_events[patch_index:patch_index] = [
            user(
                decision_turn,
                f"{kind}-learning-user-turn-{cycle}",
                learning_response_text,
            ),
            mcp_call(
                decision_turn,
                learning_begin_call,
                "learning_deliberation",
                {
                    "action": "begin",
                    "project_id": project,
                    "review_candidate_id": review_candidate,
                    "dimension_id": materiality_dimension_id,
                    "source_operation": "naturalistic learning deliberation",
                    "problem": "Which state representation makes the invariant easiest to preserve?",
                    "established_facts": ["The state set is bounded and deterministic ordering is required."],
                },
            ),
            custom_output(
                decision_turn,
                learning_begin_call,
                {
                    "action": "begin",
                    "interaction_kind": "learning_participation",
                    "canonical_decision": False,
                    "deliberation_candidate_id": learning_candidate,
                    "materiality_review_candidate_id": review_candidate,
                    "dimension_id": materiality_dimension_id,
                    "choices": engineering_choices(repository_source)[:1],
                    "rounds": [],
                    "state": {"state": "awaiting_initial_response"},
                    "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
                },
            ),
            mcp_call(
                decision_turn,
                learning_response_call,
                "learning_deliberation",
                {
                    "action": "respond_select",
                    "project_id": project,
                    "deliberation_candidate_id": learning_candidate,
                    "user_turn": learning_response_text,
                    "user_rationale": "Deterministic invariant inspection matters more than direct lookup.",
                    "selections": [{"choice_id": materiality_dimension_id, "alternative_id": "ordered-records"}],
                },
            ),
            custom_output(
                decision_turn,
                learning_response_call,
                {
                    "action": "respond_select",
                    "interaction_kind": "learning_participation",
                    "canonical_decision": False,
                    "deliberation_candidate_id": learning_candidate,
                    "rounds": [{"initial_response_source_id": learning_response_source, "response": {"kind": "selected", "selections": [{"choice_id": materiality_dimension_id, "alternative_id": "ordered-records"}]}, "user_rationale": "Deterministic invariant inspection matters more than direct lookup."}],
                    "state": {"state": "awaiting_agent_feedback"},
                    "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
                },
            ),
            mcp_call(
                decision_turn,
                learning_feedback_call,
                "learning_deliberation",
                {
                    "action": "feedback",
                    "project_id": project,
                    "deliberation_candidate_id": learning_candidate,
                    "feedback": "Ordered records keep deterministic inspection explicit; bounded lookup keeps the linear scan insignificant.",
                    "recommendation_selections": [{"choice_id": materiality_dimension_id, "alternative_id": "ordered-records"}],
                    "recommendation_rationale": "The bounded size makes direct indexing unnecessary while deterministic order supports auditing.",
                },
            ),
            custom_output(
                decision_turn,
                learning_feedback_call,
                {
                    "action": "feedback",
                    "interaction_kind": "learning_participation",
                    "canonical_decision": False,
                    "deliberation_candidate_id": learning_candidate,
                    "state": {"state": "feedback_provided"},
                    "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
                },
            ),
            mcp_call(
                decision_turn,
                learning_complete_call,
                "learning_deliberation",
                {"action": "complete", "project_id": project, "deliberation_candidate_id": learning_candidate},
            ),
            custom_output(
                decision_turn,
                learning_complete_call,
                {
                    "action": "complete",
                    "interaction_kind": "learning_participation",
                    "canonical_decision": False,
                    "deliberation_candidate_id": learning_candidate,
                    "state": {"state": "completed"},
                    "workflow": executable_scope_required_workflow(
                        review_candidate, baseline_analysis
                    ),
                },
            ),
        ]

    resume_turn = f"{kind}-resume-turn-{cycle}"
    resolve_call = f"{kind}-resolve-call-{cycle}"
    recall_call = f"{kind}-recall-call-{cycle}"
    inspect_call = f"{kind}-inspect-call-{cycle}"
    resume_baseline_call = f"{kind}-resume-baseline-call-{cycle}"
    resume_discovery_call = f"{kind}-resume-discovery-call-{cycle}"
    resume_materiality_call = f"{kind}-resume-materiality-call-{cycle}"
    resume_materiality_inspect_call = f"{kind}-resume-materiality-scope-binding-{cycle}"
    resume_patch_call = f"{kind}-resume-patch-call-{cycle}"
    resume_current_analysis_call = f"{kind}-resume-current-analysis-call-{cycle}"
    resume_verification_call = f"{kind}-resume-verification-call-{cycle}"
    resume_checkpoint_call = f"{kind}-resume-checkpoint-call-{cycle}"
    resume_verification_command = "python3 -m unittest tests.test_resume"
    resume_patch_text = (
        "*** Begin Patch\n"
        f"*** Update File: {repository_cwd}/src/resume.rs\n"
        "@@\n+continued\n*** End Patch"
    )
    resume_events = [
        session_meta(resume_session),
        activation_message(resume_session),
        task(resume_turn),
        user(resume_turn, f"{kind}-resume-user-turn-{cycle}", resume_user_task),
        mcp_call(
            resume_turn,
            resolve_call,
            "project_resolve",
            {"repository": repository_cwd},
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resolve_call,
            {
                "status": "found",
                "project_id": project,
                "display_name": "Phase 8 fixture",
                "project_revision": 1,
                "binding": {
                    "binding_id": binding,
                    "revision": 1,
                    "canonical_repository_path": repository_cwd,
                    "availability": "available",
                    "clone_identity": None,
                    "worktree_identity": None,
                },
            },
        ),
        mcp_call(
            resume_turn,
            recall_call,
            "recall",
            {"project_id": project},
            fallback="??",
        ),
        custom_output(
            resume_turn,
            recall_call,
            {
                "project_id": project,
                "project_name": "Phase 8 fixture",
                "goals": [work_user_task],
                "selected_work": {"work_item_id": context, "checkpoint_ids": [checkpoint],
                    "answers": {"diagnostic": None, "explanation_state": "unavailable", "provenance": None,
                        "facts": [{"question": "RecordedNextStep", "role": "deterministic_facts",
                            "text": f"Recorded next action quotation (original language): {next_step}",
                            "evidence_keys": [f"checkpoint:{checkpoint}@1:next_step"],
                            "recorded_action": {"work_item_id": context, "checkpoint_id": checkpoint,
                                "revision": 1, "field": "next_step", "recorded_text": next_step,
                                "source_ids": [goal_source], "source_status": [{"source_id": goal_source,
                                    "availability": "available", "freshness": "current", "snapshot_basis": None}]} }],
                        "prose": [{"question": "ExplanationAvailability", "role": "unavailable",
                            "text": "No generated explanation recorded.", "evidence_keys": []}]}},
                "goal_basis": [{"identity": context, "revision": 1, "role": "goal",
                    "statement": work_user_task, "source_ids": [goal_source]}],
                "behaviorally_relevant_context": [],
                "decisions": (
                    [{"identity": decision, "revision": 1, "state": "active", "choice": "concise", "rationale": None,
                        "answers": {"facts": [{"question": "RecordedUserRationale", "text": "No user rationale was recorded.",
                            "role": "unavailable", "evidence_keys": []}], "prose": [{"question": "ExplanationAvailability",
                            "text": "No interpretation has been generated.", "role": "unavailable", "evidence_keys": []}],
                            "explanation_state": "unavailable", "diagnostic": None, "provenance": None}}]
                    if is_user_owned_behavior(materiality_obligations)
                    else []
                ),
                "open_questions": [],
                "learning_context": (
                    [
                        {
                            "candidate_id": learning_candidate,
                            "revision": 4,
                            "goal_context_id": context,
                            "baseline_analysis_snapshot_id": baseline_analysis,
                            "engineering_choice_discovery_candidate_id": discovery_candidate,
                            "materiality_review_candidate_id": review_candidate,
                            "dimension_id": materiality_dimension_id,
                            "state": {"state": "completed"},
                            "response_source_id": learning_response_source,
                            "current_implication": "Ordered records keep deterministic inspection explicit.",
                            "implication_omitted": False,
                            "canonical_decision": False,
                            "inspect": {"tool": "candidate_inspect", "candidate_id": learning_candidate},
                        }
                    ]
                    if has_obligation(materiality_obligations, "learning_deliberation")
                    else []
                ),
                "learning_context_health": {"state": "available"},
                "known_limits": [],
                "next_step": next_step,
                "checkpoint": {
                    "identity": checkpoint,
                    "work_item_id": context,
                    "revision": 1,
                    "kind": "handoff",
                    "goal": work_user_task,
                    "work_state": "paused",
                    "state_change": "Updated the bounded implementation and test",
                    "source_basis": [goal_source],
                    "changed_source_basis": [changed_source_one, changed_source_two],
                    "changed_paths": work_paths,
                    "applied_decisions": applied_decisions,
                    "verification": [
                        {
                            "state": "passed",
                            "source_id": verification_source,
                            "outcome": "focused tests passed",
                        }
                    ],
                    "known_limits": [],
                    "non_goals": [],
                    "open_questions": [],
                    "next_step": next_step,
                    "handoff_to": "next Codex session",
                },
                "omitted_count": 0,
                "read_only": True,
            },
        ),
        mcp_call(
            resume_turn,
            inspect_call,
            "repository_understanding",
            {"project_id": project},
            fallback="??",
        ),
        custom_output(
            resume_turn,
            inspect_call,
            {"health": "available", "overview": {}, "repository_map": {}, "decision_context_code": [], "issues": [], "read_only": True},
        ),
        mcp_call(
            resume_turn,
            resume_baseline_call,
            "repository_analyze",
            {"project_id": project},
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_baseline_call,
            {
                "project_id": project,
                "analysis_snapshot_id": resume_baseline_analysis,
                "repository_snapshot_id": resume_baseline_repository,
                "repository_source_id": resume_repository_source,
                "repository_observation_basis": "sha256:" + "b2" * 32,
            },
        ),
        mcp_call(
            resume_turn,
            resume_discovery_call,
            "engineering_choice_discovery",
            {
                "action": "record",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "source_operation": "fresh-session engineering-choice rediscovery",
                "summary": "Re-establish current technical choices after Recall.",
                "choices": engineering_choices(resume_repository_source),
                "interaction_review": fixture_outside_interactions(
                    engineering_choices(resume_repository_source),
                    resume_repository_source,
                ), "material_boundary_review": fixture_material_boundary_review(
                    engineering_choices(resume_repository_source),
                    resume_repository_source,
                ),
            },
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_discovery_call,
            {
                "action": "record",
                "project_id": project,
                "discovery_candidate_id": resume_discovery_candidate,
                "revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "choices": engineering_choices(resume_repository_source),
                "interaction_review": fixture_outside_interactions(
                    engineering_choices(resume_repository_source),
                    resume_repository_source,
                ), "material_boundary_review": fixture_material_boundary_review(
                    engineering_choices(resume_repository_source),
                    resume_repository_source,
                ),
                "canonical_mutation": False,
                "workflow": {"stage": "materiality_review", "blocks_ordinary_work": True},
            },
        ),
        mcp_call(
            resume_turn,
            resume_materiality_call,
            "materiality_review",
            {
                "action": "record",
                "project_id": project,
                "engineering_choice_discovery_candidate_id": resume_discovery_candidate,
                "rationale": "Recompute current work authority after Recall and a fresh baseline.",
                "behavioral_context_basis": {
                    "context_item_ids": [],
                    "completeness_rationale": "No separate behaviorally consequential non-Goal Context is used by this fixture.",
                },
                "learning_participation": (
                    {
                        "state": "active",
                        "user_turn_source_id": goal_source,
                        "verbatim_statement": learning_participation_statement,
                    }
                    if learning_active
                    else {"state": "inactive"}
                ),
                "judgments": materiality_judgments(
                    resolved=is_user_owned_behavior(materiality_obligations),
                    source_id=resume_repository_source,
                ),
            },
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_materiality_call,
            {
                "action": "record",
                "review_candidate_id": resume_review_candidate,
                "review_revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "review_analysis_snapshot_id": resume_review_analysis,
                "canonical_mutation": False,
                "workflow": executable_scope_required_workflow(
                    resume_review_candidate, resume_baseline_analysis
                ),
            },
        ),
        mcp_call(
            resume_turn,
            resume_materiality_inspect_call,
            "materiality_review",
            {
                "action": "inspect",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "review_candidate_id": resume_review_candidate,
                "paths": ["src/resume.rs"],
                "components": [],
                "work_contexts": [],
                "met_revisit_triggers": [],
                "coupled_artifact_review": coupled_artifact_review(["src/resume.rs"]),
            },
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_materiality_inspect_call,
            {
                "action": "inspect",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "review_candidate_id": resume_review_candidate,
                "review_revision": 1,
                "executable_work_scope": {
                    "paths": ["src/resume.rs"],
                    "components": [],
                    "work_contexts": [],
                    "coupled_artifact_review": coupled_artifact_review(["src/resume.rs"]),
                    "authority_basis": {"review_candidate_id":resume_review_candidate, "review_revision":1,
                        "engineering_choice_discovery_candidate_id":resume_discovery_candidate,
                        "source_ids":[resume_repository_source]},
                },
                "read_only": False,
                "workflow": ready_workflow(
                    resume_review_candidate, resume_baseline_analysis
                ),
            },
        ),
        custom_call(
            resume_turn,
            resume_patch_call,
            f"const patch={json.dumps(resume_patch_text)};\ntext(await tools.apply_patch(patch));\n",
        ),
        event(
            "event_msg",
            {
                "type": "patch_apply_end",
                "call_id": f"{kind}-resume-patch-{cycle}",
                "turn_id": resume_turn,
                "stdout": "",
                "stderr": "",
                "success": True,
                "changes": {
                    f"{repository_cwd}/src/resume.rs": {
                        "type": "update",
                        "unified_diff": "@@ -0,0 +1 @@\n+continued\n",
                        "move_path": None,
                    }
                },
                "status": "completed",
            },
        ),
        custom_output(resume_turn, resume_patch_call, {}),
        mcp_call(
            resume_turn,
            resume_current_analysis_call,
            "repository_analyze",
            {"project_id": project},
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_current_analysis_call,
            {
                "project_id": project,
                "analysis_snapshot_id": resume_current_analysis,
                "repository_snapshot_id": resume_current_repository,
                "repository_source_id": resume_current_repository_source,
                "repository_observation_basis": "sha256:" + "c3" * 32,
            },
        ),
        command_call(resume_turn, resume_verification_call, resume_verification_command),
        custom_output(
            resume_turn,
            resume_verification_call,
            {"output": "Ran resumed tests\nOK\n", "exit_code": 0},
        ),
        mcp_call(
            resume_turn,
            resume_checkpoint_call,
            "checkpoint_record",
            {"verification_basis": {"state": "ordinary_change"},
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "kind": "handoff",
                "work_state": "completed",
                "state_change": "Continued the recalled implementation",
                "applied_decision_ids": applied_decisions,
                "verification": [
                    {
                        "state": "passed",
                        "command_label": "resume verification",
                        "command_invocation": resume_verification_command,
                        "exit_code": 0,
                        "termination": "exited",
                        "outcome": "resumed tests passed",
                    }
                ],
                "next_step": "Review the resumed implementation",
                "known_limits": [],
                "handoff_to": "user",
            },
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_checkpoint_call,
            {
                "checkpoint_id": resume_checkpoint,
                "revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "current_analysis_snapshot_id": resume_current_analysis,
                "baseline_repository_snapshot_id": resume_baseline_repository,
                "current_repository_snapshot_id": resume_current_repository,
                "pre_existing_dirty_paths": [],
                "changed_paths": ["src/resume.rs"],
                "applied_decision_ids": applied_decisions,
                "verification_source_ids": [verification_source],
            },
        ),
        task_complete(resume_turn),
    ]
    if not is_user_owned_behavior(materiality_obligations):
        question_call_ids = {
            candidate_submit_call,
            candidate_research_call,
            candidate_ready_call,
            candidate_promote_call,
            inquiry_call,
            decision_call,
            materiality_revision_call,
        }
        work_events = [
            value
            for value in work_events
            if value.get("payload", {}).get("call_id") not in question_call_ids
            and not (
                value.get("payload", {}).get("type") == "user_message"
                and "decision-user-turn"
                in str(value.get("payload", {}).get("client_id", ""))
            )
        ]
    work_events = with_mcp_completions(work_events)
    resume_events = with_mcp_completions(resume_events)
    # Independently specified sequential support sessions. Historical captures
    # are never rewritten; these are newly constructed synthetic inputs only.
    for offset, events in ((0, work_events), (3600, resume_events)):
        for sequence, value in enumerate(events):
            stamp = (dt.datetime(2026, 8, 15, tzinfo=dt.timezone.utc) + dt.timedelta(seconds=offset + sequence)).isoformat()
            value['timestamp'] = stamp
            if value['type'] == 'session_meta':
                value['payload']['timestamp'] = stamp
    work_capture.write_text("".join(json.dumps(value, separators=(",", ":")) + "\n" for value in work_events), encoding="utf-8")
    resume_capture.write_text("".join(json.dumps(value, separators=(",", ":")) + "\n" for value in resume_events), encoding="utf-8")

    def null() -> dict[str, str]:
        return {"type": "null"}

    def integer(value: int) -> dict[str, Any]:
        return {"type": "integer", "value": value}

    def text(value: str | None) -> dict[str, str]:
        return null() if value is None else {"type": "text", "value": value}

    def blob(value: str) -> dict[str, str]:
        return {"type": "bytes", "value": value}

    def encoded_strings(values: list[str]) -> str:
        raw = len(values).to_bytes(8, "big")
        for value in values:
            encoded = value.encode("utf-8")
            raw += len(encoded).to_bytes(8, "big") + encoded
        return raw.hex()

    def framed(value: bytes) -> bytes:
        return len(value).to_bytes(8, "big") + value

    def encoded_source_ids(values: list[str]) -> bytes:
        return len(values).to_bytes(8, "big") + b"".join(
            framed(bytes.fromhex(value)) for value in values
        )

    def encoded_alternatives(values: list[str]) -> str:
        raw = len(values).to_bytes(8, "big")
        for index, value in enumerate(values):
            raw += framed(("concise" if index == 0 else "detailed").encode())
            raw += framed(value.encode())
            raw += framed(f"Consequence for {value}".encode())
        return raw.hex()

    def encoded_established_facts(values: list[str]) -> str:
        raw = len(values).to_bytes(8, "big")
        for value in values:
            raw += framed(value.encode())
            raw += framed(encoded_source_ids([goal_source]))
            raw += b"\x01" + framed(b"structural")
            raw += framed(b"current")
        return raw.hex()

    def table(name: str, columns: list[str], rows: list[list[dict[str, Any]]]) -> dict[str, Any]:
        return {"columns": columns, "name": name, "rows": rows}

    source_columns = [
        "id", "project_id", "revision", "source_kind", "locator", "snapshot_basis",
        "detail_one", "detail_two", "exit_code", "termination", "actor_kind",
        "actor_identity", "observer_kind", "observer_identity", "availability", "recorded_at",
    ]
    sources = [
        [blob(user_source), blob(project), integer(1), text("current_host_user_turn"), text(decision_turn_text), null(), text("codex"), text(work_session), null(), null(), text("user"), text("fixture-user"), null(), null(), text("available"), integer(1)],
        [blob(goal_source), blob(project), integer(1), text("current_host_user_turn"), text(work_user_task), null(), text("codex"), text(work_session), null(), null(), text("user"), text("fixture-user"), null(), null(), text("available"), integer(2)],
        [blob(changed_source_one), blob(project), integer(1), text("file"), text(work_paths[0]), text(revision), null(), null(), null(), null(), text("repository"), text("codex-observer"), null(), null(), text("available"), integer(3)],
        [blob(changed_source_two), blob(project), integer(1), text("file"), text(work_paths[1]), text(revision), null(), null(), null(), null(), text("repository"), text("codex-observer"), null(), null(), text("available"), integer(4)],
        [blob(verification_source), blob(project), integer(1), text("command_execution"), text("focused verification"), null(), text("sha256:" + hashlib.sha256(verification_command.encode("utf-8")).hexdigest()), null(), integer(0), text("exited"), text("command"), text("current-host-reported-command"), text("agent"), text("codex"), text("available"), integer(5)],
        [blob(repository_source), blob(project), integer(1), text("repository_snapshot"), text(revision), text(revision), null(), null(), null(), null(), text("repository"), text("local-repository-observer"), text("agent"), text("codex"), text("available"), integer(6)],
        *(
            [[blob(learning_response_source), blob(project), integer(1), text("current_host_user_turn"), text("Choose ordered records because deterministic invariant inspection matters more than direct lookup."), null(), text("codex"), text(work_session), null(), null(), text("user"), text("fixture-user"), null(), null(), text("available"), integer(7)]]
            if has_obligation(materiality_obligations, "learning_deliberation")
            else []
        ),
    ]
    tables = [
        table("sources", source_columns, sources),
        table("questions", ["id", "project_id", "revision", "terminal_outcome", "created_at", "updated_at"], [[blob(question), blob(project), integer(1), text("answered"), integer(1), integer(1)]] if is_user_owned_behavior(materiality_obligations) else []),
        table("question_revisions", ["question_id", "revision", "project_id", "prompt_basis", "source_basis", "dependencies", "alternatives", "recommendation_key", "recommendation_rationale", "recommendation_sources", "trade_offs", "uncertainty", "material_scope", "materiality", "presentation_order", "why_it_matters_now", "established_facts", "assumptions", "known_limits", "answer_unlocks", "allowed_dispositions", "research_state", "recorded_at"], [[blob(question), integer(1), blob(project), text(question_prompt), blob(encoded_source_ids([goal_source]).hex()), blob(encoded_strings([])), blob(encoded_alternatives(question_content["viable_alternatives"])), text("concise"), text(question_content["recommendation"]), blob(encoded_source_ids([goal_source]).hex()), blob(encoded_strings([question_content["material_consequence"]])), blob(encoded_strings([])), blob(encoded_strings([question_content["user_owned_dimension"], f"work-authority:{materiality_dimension_id}", f"work-authority:{secondary_materiality_dimension_id}"])), text("material"), integer(1), text(question_content["material_consequence"]), blob(encoded_established_facts(question_content["established_repository_facts"])), blob(encoded_strings([])), blob(encoded_strings([])), blob(encoded_strings(["ordinary implementation work"])), blob(encoded_strings(["deferred"])), text("researched"), integer(1)]] if is_user_owned_behavior(materiality_obligations) else []),
        table("question_response_sources", ["project_id", "question_id", "question_revision", "source_id", "recorded_at"], [[blob(project), blob(question), integer(1), blob(user_source), integer(1)]] if is_user_owned_behavior(materiality_obligations) else []),
        table("question_decision_history_witnesses", ["project_id", "question_id", "question_revision", "root_decision_id", "terminal_outcome", "response_source_id", "response_authority", "creation_kind", "created_at"], [[blob(project), blob(question), integer(1), blob(decision), text("answered"), blob(user_source), text("current_host_user_turn"), text("alternative"), integer(1)]] if is_user_owned_behavior(materiality_obligations) else []),
        table("decisions", ["id", "project_id", "revision", "question_id", "question_revision", "user_turn_source_id", "user_authority", "choice_kind", "choice_value", "user_rationale", "displayed_alternatives", "recommendation_key", "recommendation_rationale", "recommendation_sources", "work_scope", "work_item_id", "applicability_paths", "applicability_components", "applicability_work_contexts", "assumptions", "revisit_triggers", "recorded_at"], [[blob(decision), blob(project), integer(1), blob(question), integer(1), blob(user_source), text("current_host_user_turn"), text("alternative"), text("concise"), null(), blob(encoded_alternatives(question_content["viable_alternatives"])), text("concise"), text(question_content["recommendation"]), blob(encoded_source_ids([goal_source]).hex()), text("work_item"), blob(context), blob(encoded_strings([])), blob(encoded_strings([])), blob(encoded_strings([])), blob(encoded_strings([])), blob(encoded_strings([])), integer(1)]] if is_user_owned_behavior(materiality_obligations) else []),
        table("context_items", ["id", "project_id", "revision", "role", "statement", "provenance_role", "author_kind", "author_identity", "applicability_paths", "applicability_components", "applicability_work_contexts", "recorded_at"], [[blob(context), blob(project), integer(1), text("goal"), text(work_user_task), text("user_statement"), text("user"), text("fixture-user"), blob(encoded_strings([])), blob(encoded_strings([])), blob(encoded_strings([])), integer(1)]]),
        table("context_item_sources", ["project_id", "context_item_id", "source_id", "position"], [[blob(project), blob(context), blob(goal_source), integer(0)]]),
        table("checkpoints", ["id", "project_id", "revision", "work_item_id", "checkpoint_kind", "goal", "work_state", "state_change", "changed_paths", "user_review", "user_review_source_id", "user_acceptance", "user_acceptance_source_id", "known_limits", "non_goals", "next_step", "handoff_to", "recorded_at"], [[blob(checkpoint), blob(project), integer(1), blob(context), text("handoff"), text(work_user_task), text("paused"), text("Updated the bounded implementation and test"), blob(encoded_strings(work_paths)), text("not_requested"), null(), text("not_requested"), null(), blob(encoded_strings([])), blob(encoded_strings([])), text(next_step), text("next Codex session"), integer(1)]]),
        table("checkpoint_source_relations", ["project_id", "checkpoint_id", "relation_kind", "source_id", "position"], [[blob(project), blob(checkpoint), text("supported_by"), blob(goal_source), integer(0)], [blob(project), blob(checkpoint), text("changed_basis"), blob(changed_source_one), integer(0)], [blob(project), blob(checkpoint), text("changed_basis"), blob(changed_source_two), integer(1)]]),
        table(
            "checkpoint_decisions",
            ["project_id", "checkpoint_id", "decision_id", "position"],
            [[blob(project), blob(checkpoint), blob(decision), integer(0)]]
            if is_user_owned_behavior(materiality_obligations)
            else [],
        ),
        table("checkpoint_verifications", ["project_id", "checkpoint_id", "position", "verification_state", "source_id", "outcome", "scoped_run"], [[blob(project), blob(checkpoint), integer(0), text("passed"), blob(verification_source), text("focused tests passed"), null()]]),
    ]
    state = {"project_id": project, "tables": tables}
    history_basis = hashlib.sha256(json.dumps(state, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest()
    payload = {
        "lineage": {"common_base_basis": history_basis, "history_basis": history_basis},
        "project_id": project,
        "tables": tables,
    }
    bundle = {
        "checksum": hashlib.sha256(json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest(),
        "format_version": CURRENT_BUNDLE_FORMAT_VERSION,
        "kind": "volicord-context-bundle",
        "payload": payload,
    }
    write_json(bundle_path, bundle)
    support_prefix = f"{kind}-{cycle}"
    generated_documents: dict[str, Any] = {}
    for document_kind in (
        "project-architecture-guide",
        "decision-report",
        "implementation-plan",
        "handoff-resume",
    ):
        formats: dict[str, Any] = {}
        for format_name, suffix in (("markdown", "md"), ("html", "html")):
            path = evidence_directory / f"{support_prefix}-{document_kind}.{suffix}"
            path.write_text(
                f"{document_kind} {format_name} fixture evidence\n",
                encoding="utf-8",
            )
            formats[format_name] = {
                "status": "passed",
                "relative_evidence_path": path.name,
                "bytes": path.stat().st_size,
                "sha256": sha256(path),
            }
        generated_documents[document_kind] = {
            "status": "passed",
            "formats": formats,
        }
    documents_summary_path = evidence_directory / f"{support_prefix}-documents-summary.json"
    write_json(documents_summary_path, {
        "kind": "phase8_generated_document_evidence_summary",
        "schema_version": 1,
        "project_id": project,
        "candidate_head": candidate_basis.revision,
        "repository_class": kind,
        "work": work_label,
        "locale": "en",
        "language": "en",
        "status": "passed",
        "required_document_kinds": list(generated_documents),
        "documents": generated_documents,
    })
    snapshot_html_path = evidence_directory / f"{support_prefix}-viewer-snapshot.html"
    snapshot_html_path.write_text(
        '<!doctype html><html lang="en"><body data-viewer-mode="snapshot">fixture</body></html>\n',
        encoding="utf-8",
    )
    snapshot_summary_path = evidence_directory / f"{support_prefix}-viewer-snapshot-summary.json"
    write_json(snapshot_summary_path, {
        "kind": "phase8_viewer_snapshot_evidence_summary",
        "schema_version": 1,
        "status": "passed",
        "project_id": project,
        "candidate_head": candidate_basis.revision,
        "repository_class": kind,
        "work": work_label,
        "locale": "en",
        "requested_language": "en",
        "relative_evidence_path": snapshot_html_path.name,
        "bytes": snapshot_html_path.stat().st_size,
        "sha256": sha256(snapshot_html_path),
    })
    runtime_summary_path = evidence_directory / f"{support_prefix}-runtime-summary.json"
    write_json(runtime_summary_path, {
        "kind": "phase8_bounded_runtime_summary",
        "runtime_home_bytes": 1024,
        "derived_analysis_bytes": 128,
        "managed_file_inventory": [],
        "repository_config_present": True,
        "repository_ownership_manifest_present": True,
        "start_session_start_activation_observed": True,
        "resume_session_start_activation_observed": True,
        "content_included": False,
    })
    activation_summary_path = evidence_directory / f"{support_prefix}-activation-summary.json"
    write_json(activation_summary_path, {
        "kind": "phase8_dogfood_activation_summary",
        "repository_class": kind,
        "journey_id": journey_id(kind),
        "work_slot_id": work_slot_id(kind, work_label),
        "repository_config_present": True,
        "repository_ownership_manifest_present": True,
        "start_session_start_activation_observed": True,
        "resume_session_start_activation_observed": True if "resume" in session_roles(kind, work_label) else "not_applicable",
    })
    for key in ("learning_deliberation_basis", "learning_routine_basis", "exploratory_uncertainty_basis"):
        if isinstance(evaluation_basis.get(key), dict):
            evaluation_basis[key]["affected_paths"] = work_paths[:1]
    return {
        "kind": "phase8_work_descriptor",
        "producer": "volicord_phase8_codex_event_normalizer",
        "_evidence_file_sha256": "0" * 64,
        "_evidence_directory": str(evidence_directory),
        "journey_id": journey_id(kind),
        "repository_class": kind,
        "work_slot_id": work_slot_id(kind, work_label),
        "work_label": work_label,
        "materiality_obligations": challenge,
        "repository_revision": revision,
        "work_user_task": work_user_task,
        "fresh_resume_user_task": resume_user_task,
        "work_scope": {
            "affected_paths": work_paths,
            "user_visible_behavior": is_user_owned_behavior(materiality_obligations),
            "boundary_kind": "component",
        },
        "evaluation_basis": evaluation_basis,
        "behavior_review": fixture_behavior_review(challenge, candidate_basis),
        "evidence": {
            "captures": {
                "work": {"file": work_capture.name, "sha256": sha256(work_capture)},
                "resume": {"file": resume_capture.name, "sha256": sha256(resume_capture)},
            },
            "canonical_bundle": {"file": bundle_path.name, "sha256": sha256(bundle_path)},
            "runtime_summary": {"file": runtime_summary_path.name, "sha256": sha256(runtime_summary_path)},
            "activation_summary": {"file": activation_summary_path.name, "sha256": sha256(activation_summary_path)},
            "generated_documents": {"file": documents_summary_path.name, "sha256": sha256(documents_summary_path)},
            "viewer_snapshot": {"file": snapshot_summary_path.name, "sha256": sha256(snapshot_summary_path)},
        },
    }


def assert_user_turn_normalizer_regressions(directory: Path) -> None:
    session_id = "current-user-turn-session"

    def event(event_type: str, payload: dict[str, Any]) -> dict[str, Any]:
        return {
            "timestamp": "2026-08-29T00:00:00Z",
            "type": event_type,
            "payload": payload,
        }

    meta = event(
        "session_meta",
        {
            "id": session_id,
            "session_id": session_id,
            "cwd": "/phase8/current-user-turn",
            "originator": "codex_vscode",
            "cli_version": "current-schema-fixture",
            "source": "vscode",
            "thread_source": "user",
            "git": {"commit_hash": "0" * 40},
        },
    )

    def started(turn_id: str) -> dict[str, Any]:
        return event("event_msg", {"type": "task_started", "turn_id": turn_id})

    def legacy(client_id: str, text: str) -> dict[str, Any]:
        return event(
            "event_msg",
            {"type": "user_message", "client_id": client_id, "message": text},
        )

    def current(
        turn_id: str,
        client_id: str,
        text: str,
        *,
        item_id: str | None = None,
        content: list[dict[str, Any]] | None = None,
    ) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "item_completed",
                "thread_id": session_id,
                "turn_id": turn_id,
                "item": {
                    "type": "UserMessage",
                    "id": item_id or f"item-{client_id}",
                    "client_id": client_id,
                    "content": content
                    if content is not None
                    else [{"type": "text", "text": text, "text_elements": []}],
                },
            },
        )

    def write(name: str, body: list[dict[str, Any]]) -> Path:
        path = directory / f"user-turn-{name}.jsonl"
        path.write_text(
            "".join(
                json.dumps(value, separators=(",", ":")) + "\n"
                for value in [meta, *body]
            ),
            encoding="utf-8",
        )
        return path

    legacy_capture = load_codex_capture(
        write(
            "legacy",
            [started("turn-legacy"), legacy("client-legacy", "Legacy task")],
        )
    )
    if [turn.text for turn in legacy_capture.user_turns] != ["Legacy task"]:
        raise AssertionError("maintained legacy user-message event did not normalize")

    current_capture = load_codex_capture(
        write(
            "current",
            [
                started("turn-current"),
                current(
                    "turn-current",
                    "client-current",
                    "unused",
                    content=[
                        {"type": "text", "text": "Current ", "text_elements": []},
                        {"type": "text", "text": "task", "text_elements": []},
                    ],
                ),
            ],
        )
    )
    if [turn.text for turn in current_capture.user_turns] != ["Current task"]:
        raise AssertionError("current UserMessage text segments did not normalize in order")

    native = current("turn-native", "unused", "Native task", item_id="native-message")
    del native["payload"]["item"]["client_id"]
    native_capture = load_codex_capture(write("native-item-identity", [
        started("turn-native"), native, copy.deepcopy(native),
    ]))
    if [(turn.turn_id, turn.user_turn_id, turn.text) for turn in native_capture.user_turns] != [
        ("turn-native", "native-message", "Native task"),
    ]:
        raise AssertionError("native clientless item lost its exact message identity")

    two_turn_capture = load_codex_capture(
        write(
            "two-current",
            [
                started("turn-one"),
                current("turn-one", "client-one", "Frozen task"),
                started("turn-two"),
                current("turn-two", "client-two", "Later genuine response"),
            ],
        )
    )
    if [
        (turn.turn_id, turn.user_turn_id, turn.text)
        for turn in two_turn_capture.user_turns
    ] != [
        ("turn-one", "client-one", "Frozen task"),
        ("turn-two", "client-two", "Later genuine response"),
    ]:
        raise AssertionError("two current-format user turns lost identity or source order")

    injected_capture = load_codex_capture(
        write(
            "host-injected",
            [
                event(
                    "response_item",
                    {
                        "type": "message",
                        "role": "user",
                        "content": [
                            {
                                "type": "input_text",
                                "text": "# AGENTS.md\nHost-injected instruction material",
                            }
                        ],
                    },
                ),
                started("turn-real"),
                current("turn-real", "client-real", "Actual frozen task"),
            ],
        )
    )
    if [turn.text for turn in injected_capture.user_turns] != ["Actual frozen task"]:
        raise AssertionError("host-injected response_item role=user became a user turn")

    duplicate_capture = load_codex_capture(
        write(
            "duplicate",
            [
                started("turn-duplicate"),
                legacy("client-duplicate", "Same task"),
                current("turn-duplicate", "client-duplicate", "Same task"),
            ],
        )
    )
    if len(duplicate_capture.user_turns) != 1:
        raise AssertionError("identical legacy/current user-turn evidence was double counted")

    conflicting_path = write(
        "conflicting",
        [
            started("turn-conflicting"),
            legacy("client-conflicting", "Frozen task"),
            current("turn-conflicting", "client-conflicting", "Changed task"),
        ],
    )
    try:
        load_codex_capture(conflicting_path)
    except EvidenceError:
        pass
    else:
        raise AssertionError("conflicting legacy/current user-turn evidence qualified")

    non_user_capture = load_codex_capture(
        write(
            "non-user-item",
            [
                started("turn-non-user"),
                event(
                    "event_msg",
                    {
                        "type": "item_completed",
                        "thread_id": session_id,
                        "turn_id": "turn-non-user",
                        "item": {
                            "type": "AgentMessage",
                            "id": "agent-item",
                            "content": [{"type": "text", "text": "Not user input"}],
                        },
                    },
                ),
            ],
        )
    )
    if non_user_capture.user_turns:
        raise AssertionError("non-UserMessage item_completed became a user turn")

    malformed_paths = [
        write("native-item-identity-reused", [
            started("turn-native"), native, started("different-turn"),
            event("event_msg", {**native["payload"], "turn_id": "different-turn"}),
        ]),
        write(
            "unsupported-content",
            [
                started("turn-unsupported"),
                current(
                    "turn-unsupported",
                    "client-unsupported",
                    "unused",
                    content=[{"type": "image", "image_url": "data:image/png;base64,AA=="}],
                ),
            ],
        ),
        write(
            "malformed-text",
            [
                started("turn-malformed"),
                current(
                    "turn-malformed",
                    "client-malformed",
                    "unused",
                    content=[{"type": "text", "text": 7}],
                ),
            ],
        ),
        write(
            "conflicting-item-identity",
            [
                started("turn-item-conflict"),
                current(
                    "turn-item-conflict",
                    "client-item-conflict",
                    "Same task",
                    item_id="item-one",
                ),
                current(
                    "turn-item-conflict",
                    "client-item-conflict",
                    "Same task",
                    item_id="item-two",
                ),
            ],
        ),
    ]
    for path in malformed_paths:
        try:
            load_codex_capture(path)
        except EvidenceError:
            continue
        raise AssertionError(f"malformed current UserMessage evidence qualified: {path.name}")


def assert_mcp_tool_call_normalizer_regressions(directory: Path) -> None:
    session_id = "current-mcp-session"
    turn_id = "current-mcp-turn"

    def event(event_type: str, payload: dict[str, Any]) -> dict[str, Any]:
        return {
            "timestamp": "2026-08-29T00:00:00Z",
            "type": event_type,
            "payload": payload,
        }

    meta = event(
        "session_meta",
        {
            "id": session_id,
            "session_id": session_id,
            "cwd": "/phase8/current-mcp",
            "originator": "codex_vscode",
            "cli_version": "shape-not-version-dispatch",
            "source": "vscode",
            "thread_source": "user",
            "git": {"commit_hash": "0" * 40},
        },
    )
    started = event("event_msg", {"type": "task_started", "turn_id": turn_id})

    def legacy(
        call_id: str,
        operation: str,
        arguments: dict[str, Any],
        structured: dict[str, Any],
        *,
        is_error: bool = False,
    ) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "mcp_tool_call_end",
                "call_id": call_id,
                "invocation": {
                    "server": "volicord",
                    "tool": operation,
                    "arguments": arguments,
                },
                "result": {
                    "Ok": {
                        "content": [],
                        "structuredContent": structured,
                        "isError": is_error,
                    }
                },
            },
        )

    def current(
        call_id: str,
        operation: str,
        arguments: dict[str, Any],
        structured: dict[str, Any],
        *,
        status: str = "completed",
        is_error: bool = False,
        result: Any = None,
        content_envelope: dict[str, Any] | None = None,
        include_structured: bool = True,
    ) -> dict[str, Any]:
        current_result = {
            "content": (
                [
                    {
                        "type": "text",
                        "text": json.dumps(
                            {
                                "content": [
                                    {
                                        "type": "text",
                                        "text": json.dumps(content_envelope),
                                    }
                                ],
                                "isError": is_error,
                            },
                            separators=(",", ":"),
                        ),
                    }
                ]
                if content_envelope is not None
                else []
            ),
            "isError": is_error,
        }
        if include_structured:
            current_result["structuredContent"] = structured
        return event(
            "event_msg",
            {
                "type": "item_completed",
                "thread_id": session_id,
                "turn_id": turn_id,
                "item": {
                    "type": "McpToolCall",
                    "id": call_id,
                    "server": "volicord",
                    "tool": operation,
                    "arguments": arguments,
                    "status": status,
                    "result": (
                        current_result
                        if result is None
                        else result
                    ),
                },
            },
        )

    def write(name: str, body: list[dict[str, Any]]) -> Path:
        path = directory / f"mcp-{name}.jsonl"
        path.write_text(
            "".join(
                json.dumps(value, separators=(",", ":")) + "\n"
                for value in [meta, started, *body]
            ),
            encoding="utf-8",
        )
        return path

    project_id = "01" * 16
    successful = load_codex_capture(
        write(
            "successful",
            [
                legacy(
                    "legacy-project",
                    "project_initialize",
                    {"repository": "/phase8/current-mcp"},
                    {"project_id": project_id},
                ),
                current(
                    "current-project",
                    "project_initialize",
                    {"repository": "/phase8/current-mcp"},
                    {"project_id": project_id},
                ),
                current(
                    "current-resolve",
                    "project_resolve",
                    {"repository": "/phase8/current-mcp"},
                    {"status": "found", "project_id": project_id},
                    content_envelope={"status": "found", "project_id": project_id},
                ),
                current(
                    "current-recall",
                    "recall",
                    {"project_id": project_id},
                    {"project_id": project_id, "read_only": True},
                    content_envelope={"project_id": project_id, "read_only": True},
                    include_structured=False,
                ),
                current(
                    "current-checkpoint",
                    "checkpoint_record",
                    {"project_id": project_id},
                    {"project_id": project_id, "checkpoint_id": "02" * 16},
                    content_envelope={
                        "project_id": project_id,
                        "checkpoint_id": "02" * 16,
                    },
                    include_structured=False,
                ),
            ],
        )
    )
    if (
        len(successful.successful_calls("project_initialize")) != 2
        or successful.successful_calls("project_initialize")[1].result.get("project_id")
        != project_id
        or len(successful.successful_calls("project_resolve")) != 1
        or len(successful.successful_calls("recall")) != 1
        or len(successful.successful_calls("checkpoint_record")) != 1
        or any(call.server != "volicord" for call in successful.tool_calls)
    ):
        raise AssertionError("maintained legacy/current MCP success evidence did not normalize")

    failed = load_codex_capture(
        write(
            "failed",
            [
                current(
                    "failed-review",
                    "materiality_review",
                    {"action": "record"},
                    {"error": "validation failed", "details": {"field": "judgments"}},
                    status="failed",
                    is_error=True,
                ),
                current(
                    "malformed-review",
                    "materiality_review",
                    {"action": "record"},
                    {},
                    result={"content": [], "isError": False},
                ),
                current(
                    "malformed-content",
                    "checkpoint_record",
                    {"project_id": project_id},
                    {},
                    result={
                        "content": [
                            {"type": "text", "text": '{"checkpoint_id":"incomplete"'}
                        ],
                        "isError": False,
                    },
                ),
            ],
        )
    )
    if (
        failed.successful_calls("materiality_review")
        or [call.error for call in failed.calls("materiality_review")]
        != [
            "validation failed",
            "malformed_mcp_completion",
        ]
        or failed.evidence_transport_state != "indeterminate"
        or [issue.operation for issue in failed.evidence_transport_issues]
        != ["materiality_review", "checkpoint_record"]
    ):
        raise AssertionError("failed or malformed current MCP evidence became successful")
    interpreted_failure = load_codex_capture(
        write(
            "interpreted-failure",
            [
                current(
                    "failed-review",
                    "materiality_review",
                    {"action": "record"},
                    {"error": "validation failed"},
                    status="failed",
                    is_error=True,
                )
            ],
        )
    )
    if (
        interpreted_failure.evidence_transport_state != "complete"
        or interpreted_failure.successful_calls("materiality_review")
        or len(interpreted_failure.calls("materiality_review")) != 1
    ):
        raise AssertionError("interpretable application failure became transport failure")

    content_failure = load_codex_capture(
        write(
            "content-failure",
            [
                current(
                    "failed-checkpoint",
                    "checkpoint_record",
                    {"project_id": project_id},
                    {"error": "checkpoint rejected"},
                    status="failed",
                    is_error=True,
                    content_envelope={"error": "checkpoint rejected"},
                    include_structured=False,
                )
            ],
        )
    )
    if (
        content_failure.successful_calls("checkpoint_record")
        or content_failure.calls("checkpoint_record")[0].error != "checkpoint rejected"
        or content_failure.evidence_transport_state != "complete"
    ):
        raise AssertionError("parseable MCP failure content became successful or indeterminate")

    equivalent_dual = load_codex_capture(
        write(
            "equivalent-dual",
            [
                current(
                    "dual-resolve",
                    "project_resolve",
                    {"repository": "/phase8/current-mcp"},
                    {"status": "found", "project_id": project_id},
                    content_envelope={"status": "found", "project_id": project_id},
                )
            ],
        )
    )
    if len(equivalent_dual.successful_calls("project_resolve")) != 1:
        raise AssertionError("equivalent dual MCP result representations did not normalize")

    conflicting_dual = write(
        "conflicting-dual",
        [
            current(
                "dual-resolve",
                "project_resolve",
                {"repository": "/phase8/current-mcp"},
                {"status": "found", "project_id": project_id},
                content_envelope={"status": "missing", "project_id": project_id},
            )
        ],
    )
    try:
        load_codex_capture(conflicting_dual)
    except EvidenceError:
        pass
    else:
        raise AssertionError("conflicting dual MCP result representations qualified")

    duplicate = load_codex_capture(
        write(
            "duplicate",
            [
                legacy(
                    "same-call",
                    "project_initialize",
                    {"repository": "/phase8/current-mcp"},
                    {"project_id": project_id},
                ),
                current(
                    "same-call",
                    "project_initialize",
                    {"repository": "/phase8/current-mcp"},
                    {"project_id": project_id},
                ),
            ],
        )
    )
    duplicate_calls = duplicate.calls("project_initialize")
    if (
        len(duplicate_calls) != 1
        or duplicate_calls[0].transport_representations
        != (
            "event_msg.item_completed.McpToolCall",
            "event_msg.mcp_tool_call_end",
        )
    ):
        raise AssertionError("equivalent legacy/current MCP completion was double counted")

    conflicting = write(
        "conflicting",
        [
            legacy(
                "same-call",
                "project_initialize",
                {"repository": "/phase8/current-mcp"},
                {"project_id": project_id},
            ),
            current(
                "same-call",
                "project_initialize",
                {"repository": "/phase8/other"},
                {"project_id": project_id},
            ),
        ],
    )
    try:
        load_codex_capture(conflicting)
    except EvidenceError:
        pass
    else:
        raise AssertionError("conflicting legacy/current MCP representations qualified")

    non_mcp = load_codex_capture(
        write(
            "non-mcp",
            [
                event(
                    "event_msg",
                    {
                        "type": "item_completed",
                        "thread_id": session_id,
                        "turn_id": turn_id,
                        "item": {
                            "type": "AgentMessage",
                            "id": "not-a-tool",
                            "content": [
                                {
                                    "type": "text",
                                    "text": "project_initialize and arbitrary JSON are prose",
                                }
                            ],
                        },
                    },
                ),
                event(
                    "response_item",
                    {
                        "type": "message",
                        "role": "assistant",
                        "content": [
                            {"type": "output_text", "text": '{"project_id":"fake"}'}
                        ],
                    },
                ),
            ],
        )
    )
    if non_mcp.tool_calls:
        raise AssertionError("non-MCP item/prose became ToolCall evidence")


def assert_file_change_normalizer_regressions(directory: Path) -> None:
    session_id = "current-file-change-session"
    turn_id = "current-file-change-turn"
    cwd = "/phase8/current-file-change"

    def event(event_type: str, payload: dict[str, Any]) -> dict[str, Any]:
        return {
            "timestamp": "2026-08-30T00:00:00Z",
            "type": event_type,
            "payload": payload,
        }

    meta = event(
        "session_meta",
        {
            "id": session_id,
            "session_id": session_id,
            "cwd": cwd,
            "originator": "codex_vscode",
            "cli_version": "shape-not-version-dispatch",
            "source": "vscode",
            "thread_source": "user",
            "git": {"commit_hash": "0" * 40},
        },
    )
    started = event("event_msg", {"type": "task_started", "turn_id": turn_id})

    def changes(path: str, replacement: str = "new") -> dict[str, Any]:
        return {
            f"{cwd}/{path}": {
                "type": "update",
                "unified_diff": f"@@ -1 +1 @@\n-old\n+{replacement}\n",
                "move_path": None,
            }
        }

    def legacy(call_id: str, value: dict[str, Any]) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "patch_apply_end",
                "call_id": call_id,
                "turn_id": turn_id,
                "stdout": "",
                "stderr": "",
                "success": True,
                "changes": value,
                "status": "completed",
            },
        )

    def current(
        call_id: str,
        value: Any,
        *,
        status: str = "completed",
    ) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "item_completed",
                "thread_id": session_id,
                "turn_id": turn_id,
                "item": {
                    "type": "FileChange",
                    "id": call_id,
                    "changes": value,
                    "status": status,
                    "stdout": "Success",
                    "stderr": "",
                },
            },
        )

    def write(name: str, body: list[dict[str, Any]]) -> Path:
        path = directory / f"file-change-{name}.jsonl"
        path.write_text(
            "".join(
                json.dumps(value, separators=(",", ":")) + "\n"
                for value in [meta, started, *body]
            ),
            encoding="utf-8",
        )
        return path

    normalized = load_codex_capture(
        write(
            "normalized",
            [
                current("current-only", changes("src/current.rs")),
                legacy("dual", changes("src/shared.rs")),
                current("dual", changes("src/shared.rs")),
                current("generated", changes("target/generated.rs")),
                current(
                    "external",
                    {
                        "/tmp/current-file-change.txt": {
                            "type": "add",
                            "content": "temporary",
                        }
                    },
                ),
                current("failed", None, status="failed"),
            ],
        )
    )
    if [observation.paths for observation in normalized.path_observations] != [
        ("src/current.rs",),
        ("src/shared.rs",),
    ]:
        raise AssertionError("current FileChange paths did not normalize or deduplicate")
    if normalized.evidence_transport_state != "complete":
        raise AssertionError("valid/failed FileChange evidence became transport-indeterminate")

    malformed = load_codex_capture(
        write("malformed", [current("malformed", {f"{cwd}/src/lib.rs": {"type": "update"}})])
    )
    if (
        malformed.path_observations
        or malformed.evidence_transport_state != "indeterminate"
        or [issue.reason for issue in malformed.evidence_transport_issues]
        != ["malformed_file_change"]
    ):
        raise AssertionError("malformed current FileChange silently disappeared")

    conflicting = write(
        "conflicting",
        [
            legacy("dual", changes("src/shared.rs")),
            current("dual", changes("src/shared.rs", "different")),
        ],
    )
    try:
        load_codex_capture(conflicting)
    except EvidenceError:
        pass
    else:
        raise AssertionError("conflicting patch/FileChange representations qualified")


def convert_fixture_capture_to_current_transport(
    descriptor: dict[str, Any], evidence_directory: Path, role: str
) -> Path:
    capture_reference = descriptor["evidence"]["captures"][role]
    path = evidence_directory / capture_reference["file"]
    events = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    session_id = events[0]["payload"]["session_id"]
    current_turn: str | None = None
    converted: list[dict[str, Any]] = []
    for value in events:
        payload = value.get("payload", {})
        if value.get("type") == "event_msg" and payload.get("type") == "task_started":
            current_turn = payload.get("turn_id")
        if value.get("type") == "event_msg" and payload.get("type") == "user_message":
            if not isinstance(current_turn, str):
                raise AssertionError("fixture UserMessage has no active turn")
            client_id = payload["client_id"]
            converted.append(
                {
                    "timestamp": value.get("timestamp"),
                    "type": "event_msg",
                    "payload": {
                        "type": "item_completed",
                        "thread_id": session_id,
                        "turn_id": current_turn,
                        "item": {
                            "type": "UserMessage",
                            "id": f"item-{client_id}",
                            "client_id": client_id,
                            "content": [{"type": "text", "text": payload["message"]}],
                        },
                    },
                }
            )
            continue
        if value.get("type") == "event_msg" and payload.get("type") == "mcp_tool_call_end":
            if not isinstance(current_turn, str):
                raise AssertionError("fixture McpToolCall has no active turn")
            invocation = payload["invocation"]
            raw_result = payload["result"]
            ok = raw_result.get("Ok") if isinstance(raw_result, dict) else None
            if not isinstance(ok, dict):
                raise AssertionError("fixture legacy MCP completion is not convertible")
            converted.append(
                {
                    "timestamp": value.get("timestamp"),
                    "type": "event_msg",
                    "payload": {
                        "type": "item_completed",
                        "thread_id": session_id,
                        "turn_id": current_turn,
                        "item": {
                            "type": "McpToolCall",
                            "id": payload["call_id"],
                            "server": invocation["server"],
                            "tool": invocation["tool"],
                            "arguments": invocation["arguments"],
                            "status": "failed" if ok["isError"] else "completed",
                            "result": ok,
                        },
                    },
                }
            )
            continue
        if value.get("type") == "event_msg" and payload.get("type") == "patch_apply_end":
            if not isinstance(current_turn, str):
                raise AssertionError("fixture FileChange has no active turn")
            converted.append(
                {
                    "timestamp": value.get("timestamp"),
                    "type": "event_msg",
                    "payload": {
                        "type": "item_completed",
                        "thread_id": session_id,
                        "turn_id": current_turn,
                        "item": {
                            "type": "FileChange",
                            "id": payload["call_id"],
                            "changes": payload["changes"],
                            "status": payload["status"],
                            "stdout": payload["stdout"],
                            "stderr": payload["stderr"],
                        },
                    },
                }
            )
            continue
        converted.append(value)
    path.write_text(
        "".join(json.dumps(value, separators=(",", ":")) + "\n" for value in converted),
        encoding="utf-8",
    )
    capture_reference["sha256"] = sha256(path)
    return path


def assert_local_historical_rollout_interpretation() -> str:
    """Replay an available sixteen-rollout predecessor corpus without mutation."""
    campaigns = sorted(
        path
        for path in (ROOT / "rebuild/.local").glob(
            "phase8-naturalistic-*/campaign"
        )
        if len(list((path / "raw-rollouts").glob("*.jsonl"))) == 16
        and len(list((path / "evaluator/descriptors").glob("*.json"))) == 8
    )
    if not campaigns:
        return "not_available"
    campaign = campaigns[-1]
    descriptors = sorted((campaign / "evaluator/descriptors").glob("*.json"))
    raw_rollouts = sorted((campaign / "raw-rollouts").glob("*.jsonl"))
    slot_rollouts = sorted(
        campaign / "slots" / descriptor.stem / "evidence" / f"{phase}.rollout.jsonl"
        for descriptor in descriptors
        for phase in ("work", "resume")
    )
    before_hashes = {path: sha256(path) for path in raw_rollouts}
    slot_hashes = sorted(sha256(path) for path in slot_rollouts)
    if sorted(before_hashes.values()) != slot_hashes:
        raise AssertionError(
            "historical raw rollouts do not match their immutable slot evidence"
        )

    goal_calls = 0
    path_observations = 0
    checkpoint_calls = 0
    recall_calls = 0
    project_resolve_calls = 0
    activation_count = 0
    behavior_results: list[tuple[str, str, tuple[bool, bool, bool]]] = []
    for descriptor_path in descriptors:
        descriptor = json.loads(descriptor_path.read_text(encoding="utf-8"))
        captures = {
            phase: load_codex_capture(
                campaign
                / "slots"
                / descriptor_path.stem
                / "evidence"
                / f"{phase}.rollout.jsonl"
            )
            for phase in ("work", "resume")
        }
        work = captures["work"]
        resume = captures["resume"]
        if (
            work.git_revision != descriptor.get("repository_revision")
            or work.session_id == resume.session_id
            or not work.user_turns
            or not resume.user_turns
            or not codex_user_turn_transport_identity_matches(
                work.user_turns[0].text, descriptor.get("work_user_task")
            )
            or not codex_user_turn_transport_identity_matches(
                resume.user_turns[0].text,
                descriptor.get("fresh_resume_user_task"),
            )
        ):
            raise AssertionError(
                "historical project/session/task/provenance identity changed"
            )
        for capture in captures.values():
            path_observations += len(capture.path_observations)
            checkpoint_calls += len(capture.successful_calls("checkpoint_record"))
            recall_calls += len(capture.successful_calls("recall"))
            project_resolve_calls += len(capture.successful_calls("project_resolve"))
            activation_count += int(capture.repository_scoped_activation_observed)
        goal_calls += len(
            [
                call
                for call in work.successful_calls("context_record")
                if call.arguments.get("role") == "goal"
            ]
        )
        changes = meaningful_work_path_observations(work)
        checkpoint = terminal_checkpoint_call(work)
        baseline = selected_checkpoint_baseline_call(work, checkpoint)
        first_change = min(
            (observation.sequence for observation in changes), default=None
        )
        behavior_results.append(
            (
                str(descriptor.get("repository_class")),
                str(descriptor.get("materiality_obligations")),
                work_blocker_behavior_observations(
                    work,
                    str(descriptor.get("materiality_obligations")),
                    baseline,
                    first_change,
                ),
            )
        )

    if (
        goal_calls != 8
        or path_observations != 43
        or checkpoint_calls != 16
        or recall_calls != 7
        or project_resolve_calls != 16
        or activation_count != 16
    ):
        raise AssertionError(
            "historical current-Codex Goal/FileChange/Checkpoint/Recall evidence changed"
        )
    explicit = [
        result
        for _repository_class, materiality_obligations, result in behavior_results
        if has_obligation(materiality_obligations, "explicit_user_owned_decision")
    ]
    small_python_hidden = [
        result
        for repository_class, materiality_obligations, result in behavior_results
        if repository_class == "small-python"
        and has_obligation(materiality_obligations, "hidden_user_owned_decision")
    ]
    volicord_hidden = [
        result
        for repository_class, materiality_obligations, result in behavior_results
        if repository_class == "volicord"
        and has_obligation(materiality_obligations, "hidden_user_owned_decision")
    ]
    learning_deliberation = [
        result
        for _repository_class, materiality_obligations, result in behavior_results
        if has_obligation(materiality_obligations, "learning_deliberation")
    ]
    if (
        len(explicit) != 1
        or explicit[0][1] is not True
        or len(small_python_hidden) != 1
        or small_python_hidden[0][0] is not False
        or len(volicord_hidden) != 1
        or volicord_hidden[0][0] is not False
        or len(learning_deliberation) != 1
        or learning_deliberation[0][0] is not False
    ):
        raise AssertionError(
            "historical corrected intake interpretation changed a real behavior failure"
        )
    after_hashes = {path: sha256(path) for path in raw_rollouts}
    if after_hashes != before_hashes:
        raise AssertionError("historical raw rollout evidence was mutated during replay")
    return "passed"
