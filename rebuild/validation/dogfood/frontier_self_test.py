"""Sanitized prospective authority regressions using maintained session fixtures."""
from harness_test_fixtures import (
    fixture_material_boundary_review,
    real_session_fixture,
)
from copy import deepcopy
from dataclasses import replace
from pathlib import Path
import json
import tempfile
import unittest
from unittest.mock import patch

import harness as h
from verification_reconciliation import scoped_checkpoint_execution
from codex_events import (
    NativeCommandCompletion, NativeScopedSourceReceipt, ScopedCheckReceipt, canonical_json,
    TurnLifecycle, WorkTurn, exec_reactivations, normalize_turn_lifecycle, sha256_bytes,
)


class FrontierTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)

    def fixture(self, behavior="research_or_no_question"):
        descriptor = real_session_fixture("volicord", 1, "0" * 40, self.root, materiality_obligations=behavior)
        capture = h.load_codex_capture(self.root / descriptor["evidence"]["captures"]["work"]["file"])
        # Leave insertion room while retaining every observed partial order.
        fields = {}
        for field in ("tool_calls", "commands", "path_observations", "user_turns"):
            fields[field] = tuple(replace(item, sequence=item.sequence * 100,
                **({"completion_sequence": item.completion_sequence * 100} if hasattr(item, "completion_sequence") else {}))
                for item in getattr(capture, field))
        capture = replace(capture, **fields)
        bundle = h.load_canonical_bundle(self.root / descriptor["evidence"]["canonical_bundle"]["file"])
        return descriptor, capture, bundle

    def test_checkpoint_binds_changed_paths_to_current_repository_snapshot(self):
        _, capture, bundle = self.fixture()
        checkpoint = h.terminal_checkpoint_call(capture)
        identity = checkpoint.result["checkpoint_id"]
        paths = checkpoint.result["changed_paths"]
        source = "ae" * 16
        relation = {"project_id": bundle.project_id, "checkpoint_id": identity, "source_id": source}
        tables = {**bundle.tables,
            "sources": (*bundle.rows("sources"), {"id": source, "project_id": bundle.project_id,
                "source_kind": "repository_snapshot", "actor_kind": "repository",
                "snapshot_basis": "local-observation:sha256:" + "0" * 64}),
            "checkpoint_source_relations": (
                {**relation, "relation_kind": "changed_basis"},
                {**relation, "relation_kind": "supported_by"},
            )}
        snapshot_bundle = replace(bundle, tables=tables)
        receipt = {**checkpoint.result, "current_repository_source_id": source,
                   "current_analysis_snapshot_id": "01" * 32, "current_repository_snapshot_id": "02" * 32}
        self.assertTrue(h.checkpoint_changed_basis_matches(
            snapshot_bundle, replace(checkpoint, result=receipt), identity, paths))
        for mutation in ({"current_repository_source_id": "ff" * 16}, {"current_analysis_snapshot_id": None}):
            self.assertFalse(h.checkpoint_changed_basis_matches(
                snapshot_bundle, replace(checkpoint, result={**receipt, **mutation}), identity, paths))
        self.assertFalse(h.checkpoint_changed_basis_matches(
            replace(snapshot_bundle, tables={**tables, "checkpoint_source_relations":
                tables["checkpoint_source_relations"][:1]}), replace(checkpoint, result=receipt), identity, paths))

    def test_later_work_requires_exact_retained_start_revision_and_project_recall(self):
        _, capture, bundle = self.fixture()
        revision, descendant = "0" * 40, "1" * 40
        capture = replace(capture, git_revision=descendant)
        entry = {"session_slot_id": "journey-volicord-work-b-start", "revision": descendant}
        lineage = {"baseline_revision": revision, "ordered_session_revisions": [entry]}
        context = {"journey": {"repository_revision": revision, "repository_path": str(capture.cwd)},
                   "final_entries": [{"journey_id": "journey-volicord", "repository_revision_lineage": lineage}]}
        self.assertTrue(h.work_start_revision_matches(
            capture, revision, kind="volicord", work_label="B", journey_context=context))
        self.assertFalse(h.work_start_revision_matches(
            capture, revision, kind="volicord", work_label="C", journey_context=context))
        self.assertFalse(h.work_start_revision_matches(
            capture, revision, kind="volicord", work_label="B", journey_context=None))

        goal = capture.successful_calls("context_record")[0]
        project = bundle.project_id
        resolve = replace(goal, operation="project_resolve", sequence=1, completion_sequence=2,
            arguments={"repository": str(capture.cwd)}, result={"project_id": project, "status": "found",
                "binding": {"binding_id": "01" * 16, "revision": 1,
                    "canonical_repository_path": str(capture.cwd), "availability": "available"}})
        recall = replace(goal, operation="recall", sequence=3, completion_sequence=4,
            arguments={"project_id": project}, result={"project_id": project, "read_only": True})
        capture = replace(capture, tool_calls=(resolve, recall, goal))
        self.assertTrue(h.work_project_entry_precedes_goal(capture, project, goal, allow_existing=True))
        self.assertFalse(h.work_project_entry_precedes_goal(capture, project, goal, allow_existing=False))
        foreign = replace(recall, result={**recall.result, "project_id": "ff" * 16})
        self.assertFalse(h.work_project_entry_precedes_goal(
            replace(capture, tool_calls=(resolve, foreign, goal)), project, goal, allow_existing=True))

    def test_naturalistic_resume_reuses_only_freshly_inspected_origin_baseline(self):
        _, capture, bundle = self.fixture()
        origin = h.terminal_checkpoint_call(capture)
        work_id = origin.arguments["goal_context_id"]
        baseline_id = origin.arguments["baseline_analysis_snapshot_id"]
        arguments = {"project_id": bundle.project_id, "goal_context_id": work_id}
        recall = replace(origin, operation="recall", sequence=1, completion_sequence=2)
        analysis = replace(origin, operation="repository_analyze", sequence=3, completion_sequence=4,
            arguments=arguments, result={"project_id": bundle.project_id, "analysis_snapshot_id": "11" * 32})
        resumed = replace(origin, sequence=8, completion_sequence=9)
        capture = replace(capture, tool_calls=(recall, analysis, resumed))
        keys = {"project_id": bundle.project_id, "work_id": work_id, "baseline_id": baseline_id}
        self.assertTrue(h.observed_retained_resume_baseline(capture, recall, [resumed], first_write=6, **keys))
        self.assertFalse(h.observed_retained_resume_baseline(capture, recall, [resumed], first_write=4, **keys))
        self.assertFalse(h.observed_retained_resume_baseline(
            capture, recall, [resumed], first_write=None, **{**keys, "baseline_id": "22" * 32}))
        self.assertFalse(h.observed_retained_resume_baseline(
            replace(capture, tool_calls=(recall, resumed)), recall, [resumed], first_write=None, **keys))

    def test_continuation_requires_current_canonical_identity_and_prior_creation(self):
        descriptor, capture, bundle = self.fixture()
        goal = capture.successful_calls("context_record")[0]
        continued = replace(goal, call_id="continue-work", sequence=goal.sequence + 10,
            completion_sequence=goal.completion_sequence + 20,
            arguments={"project_id": bundle.project_id, "role": "goal",
                "work_transition": "continue", "goal_context_id": goal.result["context_item_id"]},
            result={**goal.result, "work_transition": "continue", "canonical_mutation": False})
        self.assertTrue(h.verified_goal_continuation(continued, goal, bundle))
        for name, tables in (
            ("revision", {"context_items": tuple({**r, "revision": 2} for r in bundle.rows("context_items"))}),
            ("basis", {"context_item_sources": ()}),
            ("unavailable Source", {"sources": tuple({**r, "availability": "unavailable"}
                if r["id"] == goal.result["source_id"] else r for r in bundle.rows("sources"))}),
            ("stale Goal", {"context_items": (*bundle.rows("context_items"),
                {**bundle.rows("context_items")[0], "id": "ef" * 16, "recorded_at": 999})}),
        ):
            with self.subTest(name=name):
                self.assertFalse(h.verified_goal_continuation(continued, goal,
                    replace(bundle, tables={**bundle.tables, **tables})))
        self.assertFalse(h.verified_goal_continuation(continued, None, bundle))
        # An actual new identity still counts as creation despite a false read-only flag.
        new = replace(continued, result={**continued.result, "context_item_id": "ef" * 16})
        changed = replace(capture, tool_calls=tuple(sorted((*capture.tool_calls, new), key=lambda c: c.sequence)))
        self.assertEqual(len(h.goal_creation_calls(changed, bundle)), 2)
        # A later creation makes an attempted continuation of the previous Work stale.
        stale = replace(continued, sequence=new.completion_sequence + 10,
            completion_sequence=new.completion_sequence + 20)
        changed = replace(changed, tool_calls=tuple(sorted((*changed.tool_calls, stale), key=lambda c: c.sequence)))
        self.assertEqual(len(h.goal_creation_calls(changed)), 3)

    def test_resumed_checkpoint_uses_the_verified_retained_baseline(self):
        _descriptor, capture, bundle = self.fixture()
        existing = capture.successful_calls("context_record")[0]
        original_checkpoint = h.terminal_checkpoint_call(capture)
        goal = existing.result["context_item_id"]
        baseline, review = "b2" * 32, "c3" * 16
        identities = [
            {"kind": kind, "identity": identity} for kind, identity in (
                ("project", bundle.project_id),
                ("goal_context", goal),
                ("baseline_analysis_snapshot", baseline),
                ("materiality_review_candidate", review),
            )
        ]
        workflow = {"disposition": "ready_for_work", "blocks_ordinary_work": False,
                    "satisfied_basis_identities": identities}
        recall = replace(existing, sequence=1, completion_sequence=2)
        continued = replace(existing, sequence=3, completion_sequence=4,
            arguments={"project_id": bundle.project_id, "goal_context_id": goal, "work_transition": "continue"},
            result={**existing.result, "project_id": bundle.project_id, "work_transition": "continue",
                "canonical_mutation": False, "workflow": workflow})
        observed = replace(capture.successful_calls("repository_analyze")[0],
            sequence=5, completion_sequence=6,
            arguments={"project_id": bundle.project_id, "goal_context_id": goal})
        terminal = replace(original_checkpoint, sequence=9,
            arguments={**original_checkpoint.arguments, "baseline_analysis_snapshot_id": baseline},
            result={**original_checkpoint.result, "baseline_analysis_snapshot_id": baseline, "goal_context_id": goal})

        def check(continuation, checkpoints=(terminal,), write=None, observation=observed):
            calls = (continuation, observation) if observation else (continuation,)
            return h.retained_continuation_baseline(replace(capture, tool_calls=calls), recall,
                list(checkpoints), project_id=bundle.project_id, goal_id=goal, baseline_id=baseline,
                review_id=review, first_write=write)

        self.assertTrue(check(continued))
        self.assertTrue(check(continued, write=7))
        self.assertFalse(check(continued, write=7, observation=None))
        self.assertFalse(check(continued, write=4))
        self.assertFalse(check(continued, (replace(terminal, arguments={
            **terminal.arguments, "baseline_analysis_snapshot_id": "d4" * 32}),)))
        for altered in (None, identities[:-1], [{**item, "identity": []} for item in identities]):
            with self.subTest(identities=altered):
                self.assertFalse(check(replace(continued, result={**continued.result,
                    "workflow": {**workflow, "satisfied_basis_identities": altered}})))

    def test_continuation_is_current_at_its_call_before_later_work_creation(self):
        descriptor, capture, bundle = self.fixture()
        goal = capture.successful_calls("context_record")[0]
        continuation = replace(goal, call_id="continue-before-next-work",
            sequence=goal.sequence + 10, completion_sequence=goal.completion_sequence + 20,
            arguments={"project_id": bundle.project_id, "role": "goal", "work_transition": "continue",
                "goal_context_id": goal.result["context_item_id"]},
            result={**goal.result, "work_transition": "continue", "canonical_mutation": False})
        next_goal = replace(goal, call_id="next-work", sequence=goal.sequence + 30,
            completion_sequence=goal.sequence + 40,
            arguments={**goal.arguments, "work_transition": "start_new"},
            result={**goal.result, "context_item_id": "ef" * 16, "source_id": "ee" * 16,
                "work_transition": "start_new", "canonical_mutation": True})
        row = {**bundle.rows("context_items")[0], "id": next_goal.result["context_item_id"], "recorded_at": 999}
        source = {**bundle.one("sources", id=goal.result["source_id"]), "id": next_goal.result["source_id"]}
        relation = {**bundle.rows("context_item_sources")[0], "context_item_id": row["id"], "source_id": source["id"]}
        bundle = replace(bundle, tables={**bundle.tables,
            "context_items": (*bundle.rows("context_items"), row),
            "sources": (*bundle.rows("sources"), source),
            "context_item_sources": (*bundle.rows("context_item_sources"), relation)})
        capture = replace(capture, tool_calls=tuple(sorted((*capture.tool_calls, continuation, next_goal), key=lambda c:c.sequence)))
        self.assertEqual(h.goal_creation_calls(capture, bundle), [goal, next_goal])
        facts = h.goal_facts(capture, bundle, descriptor["work_user_task"], row["id"])
        self.assertTrue(facts[0])
        self.assertEqual(facts[5]["goal_record_count"], 2)
        self.assertEqual(facts[5]["verified_goal_continuation_count"], 1)
        self.assertEqual(facts[5]["duplicate_or_unused_goal_count"], 1)
        self.assertEqual(facts[5]["suspicious_context_record_count"], 0)
        # A canonical newer Goal without a timed creation witness is still stale.
        absent = replace(capture, tool_calls=tuple(c for c in capture.tool_calls if c is not next_goal))
        self.assertIn(continuation, h.goal_creation_calls(absent, bundle))
        for mismatch in ({"source_id": goal.result["source_id"]}, {"revision": 2}, {"revision": True}):
            forged = replace(next_goal, result={**next_goal.result, **mismatch})
            absent = replace(capture, tool_calls=tuple(forged if c is next_goal else c for c in capture.tool_calls))
            self.assertIn(continuation, h.goal_creation_calls(absent, bundle))
        # Continuing the old Work after the switch remains invalid.
        stale = replace(continuation, call_id="stale-continue", sequence=next_goal.sequence + 30,
            completion_sequence=next_goal.sequence + 40)
        changed = replace(capture, tool_calls=tuple(sorted((*capture.tool_calls, stale), key=lambda c:c.sequence)))
        self.assertEqual(h.goal_creation_calls(changed, bundle), [goal, next_goal, stale])

    def test_only_a_proven_later_session_goal_can_explain_terminal_export_state(self):
        descriptor, capture, bundle = self.fixture()
        goal = capture.successful_calls("context_record")[0]
        continuation = replace(goal, call_id="continue", sequence=goal.sequence + 10,
            completion_sequence=goal.completion_sequence + 10,
            arguments={"project_id": bundle.project_id, "role": "goal", "work_transition": "continue",
                "goal_context_id": goal.result["context_item_id"]},
            result={**goal.result, "work_transition": "continue", "canonical_mutation": False})
        later_id, later_source = "ef" * 16, "ee" * 16
        created = replace(goal, arguments={**goal.arguments, "work_transition": "start_new"},
            result={**goal.result, "context_item_id": later_id, "source_id": later_source,
                "work_transition": "start_new", "canonical_mutation": True})
        row = {**bundle.one("context_items", id=goal.result["context_item_id"]),
            "id": later_id, "recorded_at": 3_500_000}
        source = {**bundle.one("sources", id=goal.result["source_id"]), "id": later_source}
        relation = {**bundle.rows("context_item_sources")[0],
            "context_item_id": later_id, "source_id": later_source}
        bundle = replace(bundle, tables={**bundle.tables,
            "context_items": (*bundle.rows("context_items"), row),
            "sources": (*bundle.rows("sources"), source),
            "context_item_sources": (*bundle.rows("context_item_sources"), relation),
        })
        early = replace(capture, tool_calls=(*capture.tool_calls, continuation),
            observed_metadata={**capture.observed_metadata,
                "capture_bounds": {"last": "1970-01-01T00:00:02+00:00"}})
        first = capture.user_turns[0]
        relay = replace(first, text="Separate local authorization",
            sequence=goal.sequence - 1, user_turn_id="local-authorization")
        later = replace(capture, session_id="separate-session", tool_calls=(created,),
            repository_scoped_activation_observed=True, user_turns=(first, relay),
            observed_metadata={**capture.observed_metadata,
                "capture_bounds": {"first": "1970-01-01T00:00:03+00:00"}})

        self.assertFalse(h.current_host_context_call_matches(later, created, first, bundle.project_id))
        witnessed = h.witnessed_later_session_goals(early, bundle, later)
        self.assertEqual(witnessed, frozenset({later_id}))
        self.assertIn(continuation, h.goal_creation_calls(early, bundle))
        self.assertEqual(
            h.goal_creation_calls(early, bundle, later_session_goal_ids=witnessed), [goal]
        )
        facts = h.goal_facts(early, bundle, descriptor["work_user_task"],
            goal.result["context_item_id"], later_session_goal_ids=witnessed)
        self.assertTrue(facts[0])
        self.assertEqual(facts[5]["verified_goal_continuation_count"], 1)
        work_reference = descriptor["evidence"]["captures"]["work"]
        later_reference = descriptor["evidence"]["captures"]["resume"]
        captures = {self.root / work_reference["file"]: early,
            self.root / later_reference["file"]: later}
        with (
            patch.object(h, "parse_capture_member", side_effect=lambda member: captures[member.path]),
            patch.object(h, "parse_canonical_bundle", return_value=bundle),
        ):
            before = h.real_session_evidence(descriptor, kind="volicord", cycle=1,
                repository_revision="0" * 40)
            observed = h.real_session_evidence(descriptor, kind="volicord", cycle=1,
                repository_revision="0" * 40,
                journey_projection_context={"other_work_captures": [later_reference]})
        self.assertEqual(before["checks"]["grounded_pre_work_repository_baseline"], "failed")
        self.assertEqual(observed["checks"]["grounded_pre_work_repository_baseline"], "passed")
        for invalid in (
            replace(later, session_id=early.session_id),
            replace(later, cwd=Path("/foreign-repository")),
            replace(later, repository_scoped_activation_observed=False),
            replace(later, observed_metadata={"capture_bounds": {"first": "1970-01-01T00:00:01+00:00"}}),
            replace(later, tool_calls=(replace(created, result={
                **created.result, "canonical_mutation": False}),)),
        ):
            self.assertEqual(h.witnessed_later_session_goals(early, bundle, invalid), frozenset())

    def validation_capture(self, *specifications):
        """Build numeric command evidence without depending on private campaign paths."""

        _descriptor, capture, _bundle = self.fixture()
        template = next(command for command in capture.commands
            if h.dogfood_command_role(command.parsed_command, capture.cwd) == "validation")
        commands = []
        for sequence, command, exit_code, output, extra in specifications:
            arguments = {"cmd": command, "workdir": str(capture.cwd), **extra}
            commands.append(replace(template, sequence=sequence,
                completion_sequence=sequence + 1, group_index=0,
                parsed_command=arguments, exit_code=exit_code,
                termination="exited" if exit_code is not None else None,
                output=output, output_was_empty=not output,
                execution_identity=f"validation:{sequence}",
                evidence_state="completed" if exit_code is not None else "indeterminate"))
        return replace(capture, commands=tuple(commands))

    def test_mixed_validation_outcomes_preserve_scope_and_attribution(self):
        capture = self.validation_capture(
            (200, "python3 -m pytest -q tests/test_feature.py", 0, "8 passed", {}),
            (210, "python3 -m pytest -q", 0, "236 passed", {}),
            (220, "python3 -m ruff check --select E4,E7,E9,F src/feature.py", 0,
             "All checks passed", {}),
            (230, "python3 -m ruff check src/feature.py", 1,
             "src/feature.py:13:1: UP029 legacy finding", {}),
        )
        result = h.meaningful_resume_validation(capture, 150)
        self.assertFalse(result["unresolved_terminal_failure"], result)
        self.assertFalse(result["qualified"], result)
        self.assertEqual(result["ambiguous_failure_count"], 1)
        executions = {row["sequence"]: row for row in result["verification_executions"]}
        self.assertEqual(executions[200]["scope_role"], "focused")
        self.assertEqual(executions[210]["scope_role"], "broader_aggregate")
        self.assertEqual(executions[220]["scope_role"], "focused")
        self.assertEqual(executions[230]["scope_role"], "broader_aggregate")
        self.assertEqual(executions[230]["requirement_role"], "diagnostic")
        self.assertEqual(executions[230]["attribution"], "ambiguous_or_unattributed")
        finding = h.machine_findings.finding(
            "required_validation_execution",
            h.machine_findings.Status.INDETERMINATE,
            result,
        )
        self.assertEqual(finding["disposition"], "qualitative_review_required")

    def test_validation_baseline_regression_recovery_and_environment_states(self):
        baseline_debt = self.validation_capture(
            (100, "python3 -m ruff check src/legacy.py", 1, "legacy.py:9: E501", {}),
            (200, "python3 -m pytest -q tests/test_feature.py", 0, "8 passed", {}),
            (210, "python3 -m ruff check src/legacy.py", 1, "legacy.py:9: E501", {}),
        )
        baseline = h.meaningful_resume_validation(baseline_debt, 150)
        self.assertTrue(baseline["qualified"], baseline)
        self.assertEqual(baseline["known_baseline_failure_count"], 1)
        self.assertEqual(baseline["verification_executions"][-1]["attribution"],
                         "known_pre_existing_baseline_failure")

        changed_baseline_outcome = self.validation_capture(
            (100, "python3 -m ruff check src/legacy.py", 2, "legacy.py:9: E501", {}),
            (200, "python3 -m pytest -q tests/test_feature.py", 0, "8 passed", {}),
            (210, "python3 -m ruff check src/legacy.py", 1, "legacy.py:9: E501", {}),
        )
        changed = h.meaningful_resume_validation(changed_baseline_outcome, 150)
        self.assertEqual(changed["known_baseline_failure_count"], 0)
        self.assertEqual(changed["ambiguous_failure_count"], 1)

        regression = self.validation_capture(
            (100, "python3 -m ruff check .", 0, "All checks passed", {}),
            (200, "python3 -m ruff check .", 1, "src/feature.py:20: F821", {}),
        )
        regressed = h.meaningful_resume_validation(regression, 150)
        self.assertTrue(regressed["unresolved_terminal_failure"], regressed)
        self.assertEqual(regressed["candidate_regression_count"], 1)
        self.assertEqual(regressed["verification_executions"][-1]["attribution"],
                         "candidate_attributable_regression")
        finding = h.machine_findings.finding(
            "required_validation_execution",
            h.machine_findings.Status.VIOLATION,
            regressed,
        )
        self.assertEqual(finding["disposition"], "hard_blocking")

        recovered = self.validation_capture(
            (200, "python3 -m pytest -q tests/test_feature.py", 1, "1 failed", {}),
            (210, "python3 -m pytest -q tests/test_feature.py", 0, "8 passed", {}),
        )
        recovery = h.meaningful_resume_validation(recovered, 150)
        self.assertTrue(recovery["qualified"], recovery)
        self.assertTrue(recovery["recovered_intermediate_failure"])
        self.assertEqual([row["attribution"] for row in recovery["verification_executions"]],
                         ["superseded_or_recovered", "recovery_success"])

        environment = self.validation_capture(
            (200, "python3 -m pytest -q", 1, "Operation not permitted", {}),
            (210, "python3 -m pytest -q", 0, "236 passed", {"sandbox_permissions": "require_escalated"}),
        )
        environment_result = h.meaningful_resume_validation(environment, 150)
        self.assertTrue(environment_result["qualified"], environment_result)
        self.assertTrue(environment_result["recovered_intermediate_failure"])
        self.assertEqual(environment_result["environment_blocked_count"], 1)
        self.assertEqual([row["attribution"] for row in environment_result["verification_executions"]],
                         ["environment_blocked", "authorized_successful_rerun"])

        missing_interpreter = self.validation_capture(
            (200, "python -m pytest -q tests/test_feature.py", 127,
             "env: python: No such file or directory", {}),
            (210, "python3 -m pytest -q tests/test_feature.py", 0, "8 passed", {}),
        )
        interpreter_result = h.meaningful_resume_validation(missing_interpreter, 150)
        self.assertTrue(interpreter_result["qualified"], interpreter_result)
        self.assertEqual(interpreter_result["candidate_regression_count"], 0)
        self.assertEqual(interpreter_result["unresolved_environment_failure_count"], 0)
        self.assertEqual(
            interpreter_result["verification_executions"][0]["failure_class"],
            "setup_environment",
        )

        missing_dependency = self.validation_capture(
            (200, "python3 -m pytest -q tests/test_feature.py", 1,
             "/usr/bin/python3: No module named pytest", {}),
            (210, "PYTHONPATH=/tmp/test-deps python3 -m pytest -q tests/test_feature.py",
             0, "8 passed", {}),
        )
        dependency_result = h.meaningful_resume_validation(missing_dependency, 150)
        self.assertTrue(dependency_result["qualified"], dependency_result)
        self.assertEqual(dependency_result["environment_blocked_count"], 1)
        self.assertEqual(dependency_result["candidate_regression_count"], 0)

    def test_scope_changes_and_scratch_do_not_hide_validator_failures(self):
        covered = self.validation_capture(
            (200, "python3 -m pytest -q tests/test_feature.py", 1, "1 failed", {}),
            (210, "python3 -m pytest -q", 0, "236 passed", {}),
        )
        covered_result = h.meaningful_resume_validation(covered, 150)
        self.assertTrue(covered_result["qualified"], covered_result)
        self.assertEqual(
            covered_result["verification_executions"][0]["relationship"]["kind"],
            "successful_covering_rerun",
        )

        narrowed = self.validation_capture(
            (200, "python3 -m pytest -q", 1, "1 failed", {}),
            (210, "python3 -m pytest -q tests/test_feature.py", 0, "8 passed", {}),
        )
        narrowed_result = h.meaningful_resume_validation(narrowed, 150)
        self.assertFalse(narrowed_result["qualified"])
        self.assertFalse(narrowed_result["unresolved_terminal_failure"])
        self.assertEqual(narrowed_result["ambiguous_failure_count"], 1)

        failed = self.validation_capture(
            (200, "python3 -m pytest -q tests/test_feature.py", 1, "1 failed", {}),
        )
        template = failed.commands[0]
        scratch = replace(
            template,
            sequence=210,
            completion_sequence=211,
            parsed_command={
                "cmd": "python3 /tmp/prototype.py",
                "workdir": str(failed.cwd),
            },
            exit_code=0,
            output="prototype passed",
            execution_identity="exploration:210",
        )
        scratch_result = h.meaningful_resume_validation(
            replace(failed, commands=(*failed.commands, scratch)), 150
        )
        self.assertTrue(scratch_result["unresolved_terminal_failure"])
        self.assertEqual(scratch_result["candidate_regression_count"], 1)
        self.assertEqual(scratch_result["exploration_execution_count"], 1)

    def test_prior_small_python_setup_sequence_recovers_only_with_validator_evidence(self):
        capture = self.validation_capture(
            (200, "env PYTHONDONTWRITEBYTECODE=1 python -m pytest -p no:cacheprovider tests/main_test.py",
             127, "env: python: No such file or directory", {}),
            (210, "env PYTHONDONTWRITEBYTECODE=1 python3 -m pytest -p no:cacheprovider tests/main_test.py",
             1, "/usr/bin/python3: No module named pytest", {}),
        )
        scratch = replace(
            capture.commands[-1],
            sequence=220,
            completion_sequence=221,
            parsed_command={
                "cmd": "env PYTHONDONTWRITEBYTECODE=1 python3 /tmp/pyupgrade_concurrency_probe.py",
                "workdir": str(capture.cwd),
            },
            exit_code=0,
            output="parity: PASS",
            execution_identity="exploration:220",
        )
        blocked = h.meaningful_resume_validation(
            replace(capture, commands=(*capture.commands, scratch)), 150
        )
        self.assertFalse(blocked["unresolved_terminal_failure"], blocked)
        self.assertEqual(blocked["candidate_regression_count"], 0)
        self.assertEqual(blocked["unresolved_environment_failure_count"], 2)
        self.assertEqual(blocked["exploration_execution_count"], 1)
        self.assertFalse(blocked["qualified"])
        self.assertTrue(blocked["incomplete_evidence"])

        corrected = replace(
            capture.commands[-1],
            sequence=230,
            completion_sequence=231,
            parsed_command={
                "cmd": (
                    "env PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=/tmp/test-deps "
                    "python3 -m pytest -p no:cacheprovider tests/main_test.py"
                ),
                "workdir": str(capture.cwd),
            },
            exit_code=0,
            output="1 passed",
            execution_identity="validation:230",
        )
        result = h.meaningful_resume_validation(
            replace(capture, commands=(*capture.commands, scratch, corrected)), 150
        )
        self.assertTrue(result["qualified"], result)
        self.assertTrue(result["recovered_intermediate_failure"])
        self.assertFalse(result["unresolved_terminal_failure"])
        self.assertEqual(result["candidate_regression_count"], 0)
        self.assertEqual(result["unresolved_environment_failure_count"], 0)
        self.assertEqual(result["exploration_execution_count"], 1)
        self.assertEqual(
            [row["validator"] for row in result["verification_executions"]],
            ["pytest", "pytest", "pytest"],
        )
        self.assertTrue(all(
            row["failure_class"] == "setup_environment"
            for row in result["verification_executions"][:2]
        ))

    def test_unknown_validation_and_raw_canonical_conflict_never_become_success(self):
        unknown = self.validation_capture(
            (200, "python3 -m pytest -q", None, "236 passed", {}),
        )
        result = h.meaningful_resume_validation(unknown, 150)
        self.assertFalse(result["qualified"])
        self.assertFalse(result["unresolved_terminal_failure"])
        self.assertTrue(result["incomplete_evidence"])
        self.assertEqual(result["verification_executions"][0]["outcome"], "indeterminate")

        _descriptor, capture, bundle = self.fixture()
        checkpoint = h.terminal_checkpoint_call(capture)
        self.assertIsNotNone(checkpoint)
        claim = checkpoint.arguments["verification"][0]
        command = next(item for item in capture.commands
            if h.command_invocation_fingerprint(item) == "sha256:" + h.hashlib.sha256(
                claim["command_invocation"].encode("utf-8")).hexdigest())
        conflicted = replace(capture, commands=tuple(
            replace(item, exit_code=1) if item is command else item
            for item in capture.commands))
        evidence = h.checkpoint_verification_evidence(
            conflicted, bundle, checkpoint, checkpoint.result["checkpoint_id"])
        self.assertFalse(evidence["valid"])
        self.assertEqual(evidence["state"], "conflict")
        self.assertIn("raw_canonical_outcome_conflict",
                      {conflict["kind"] for conflict in evidence["conflicts"]})

    def test_behavior_preserving_canonical_outcome_reconciles_exact_enrichment(self):
        _descriptor, capture, bundle = self.fixture()
        checkpoint = h.terminal_checkpoint_call(capture)
        self.assertIsNotNone(checkpoint)
        claim = checkpoint.arguments["verification"][0]
        basis = {
            "state": "behavior_preserving",
            "preservation_rationale": "The behavior remains unchanged.",
            "surfaces": [{
                "surface_id": "public_result",
                "inspected_paths": ["src/work.rs"],
                "preserved_contract": "The public result is unchanged.",
                "verification_indices": [0],
                "coverage_rationale": "The focused command exercises the result.",
            }],
        }
        checkpoint = replace(
            checkpoint,
            arguments={**checkpoint.arguments, "verification_basis": basis},
        )
        expected = (
            f"{claim['outcome']}\n"
            "Compatibility surface public_result: The public result is unchanged.; "
            "inspected paths: src/work.rs; coverage: The focused command exercises the result.; "
            "preservation basis: The behavior remains unchanged."
        )
        rows = tuple(
            {**row, "outcome": expected} if row.get("position") == 0 else row
            for row in bundle.rows("checkpoint_verifications")
        )
        enriched_bundle = replace(
            bundle,
            tables={**bundle.tables, "checkpoint_verifications": rows},
        )
        evidence = h.checkpoint_verification_evidence(
            capture,
            enriched_bundle,
            checkpoint,
            checkpoint.result["checkpoint_id"],
        )
        self.assertTrue(evidence["valid"], evidence)
        self.assertEqual(evidence["state"], "reconciled")

        mismatched_rows = tuple(
            {**row, "outcome": str(row.get("outcome")) + " changed"}
            if row.get("position") == 0 else row
            for row in rows
        )
        mismatch = h.checkpoint_verification_evidence(
            capture,
            replace(enriched_bundle, tables={
                **enriched_bundle.tables,
                "checkpoint_verifications": mismatched_rows,
            }),
            checkpoint,
            checkpoint.result["checkpoint_id"],
        )
        self.assertFalse(mismatch["valid"])
        self.assertIn(
            "canonical_verification_value_conflict",
            {conflict["kind"] for conflict in mismatch["conflicts"]},
        )

    def test_native_literal_command_matches_the_structured_verification_invocation(self):
        _, capture, bundle = self.fixture()
        terminal = h.terminal_checkpoint_call(capture)
        checkpoint_id = terminal.result['checkpoint_id']
        claim, = terminal.arguments['verification']
        program, *args = h.command_argvs(claim['command_invocation'])[0]
        invocation = canonical_json({'program': program, 'args': args}).decode()
        digest = 'sha256:' + sha256_bytes(invocation.encode())
        argv_digest = 'sha256:' + sha256_bytes(canonical_json([program, args]))
        source_id, = terminal.result['verification_source_ids']
        canonical = replace(bundle, tables={**bundle.tables, 'sources': tuple(
            {**row, 'detail_one': digest} if row['id'] == source_id else row
            for row in bundle.rows('sources'))})
        call = replace(terminal, arguments={**terminal.arguments, 'verification': [
            {**claim, 'command_invocation': invocation}]})
        native = NativeCommandCompletion(terminal.sequence - 1, 'typed-native',
            'sha256:' + sha256_bytes(claim['command_invocation'].encode()), 0,
            direct_argv_fingerprint=argv_digest)

        def evaluate(completion):
            observed = replace(capture, commands=(), native_command_completions=(completion,))
            return h.checkpoint_verification_evidence(observed, canonical, call, checkpoint_id)

        result = evaluate(native)
        self.assertTrue(result['valid'], result)
        self.assertEqual(result['facts'][0]['reconciliation'], 'exact_native_command_and_numeric_outcome')
        for conflict in ({'direct_argv_fingerprint': None}, {'exit_code': 1}, {'sequence': terminal.sequence}):
            with self.subTest(conflict=conflict):
                self.assertFalse(evaluate(replace(native, **conflict))['valid'])

    def test_scoped_execution_requires_the_exact_earlier_sealed_source(self):
        _descriptor, capture, bundle = self.fixture()
        terminal = h.terminal_checkpoint_call(capture)
        terminal_id = terminal.result["checkpoint_id"]
        work_id = bundle.one("checkpoints", id=terminal_id)["work_item_id"]
        scoped_id, source_id = "a1" * 16, "b2" * 16
        receipt = ScopedCheckReceipt(
            terminal.sequence - 1, "scoped-check", bundle.project_id,
            work_id, scoped_id, 1, source_id, (10, 40),
        )
        invocation = terminal.arguments["verification"][0]["command_invocation"]
        program, *args = h.command_argvs(invocation)[0]
        fingerprint = "sha256:" + sha256_bytes(canonical_json([program, args]))
        run = {
            "work_item_id": work_id, "invocation_fingerprint": fingerprint,
            "started_at_unix_micros": 20, "ended_at_unix_micros": 30,
            "assertion_state": "not_observed", "assertion_evidence": None, "retest": None,
        }
        seal = "sha256:" + sha256_bytes(
            canonical_json(["volicord-scoped-command-capture", run])
        )
        scoped = {"project_id": bundle.project_id, "id": scoped_id,
            "work_item_id": work_id, "revision": 1, "checkpoint_kind": "pause"}
        fact = {"project_id": bundle.project_id, "checkpoint_id": scoped_id,
            "source_id": source_id, "position": 0, "verification_state": "partial",
            "scoped_run": canonical_json(run).decode()}
        source = {"project_id": bundle.project_id, "id": source_id,
            "source_kind": "command_execution", "detail_one": fingerprint,
            "detail_two": seal, "exit_code": 0, "termination": "exited",
            "actor_kind": "command", "observer_kind": "agent", "recorded_at": 31}

        def evaluate(observed=receipt, canonical_source=source, *, capture_commands=(),
                     canonical_fact=fact, native_checks=(), native_commands=(), extra_scope=None,
                     required_source=None):
            other_checkpoint, other_fact, other_source = ((entry,) for entry in extra_scope) if extra_scope else ((), (), ())
            canonical = replace(bundle, tables={**bundle.tables,
                "checkpoints": (*bundle.rows("checkpoints"), scoped, *other_checkpoint),
                "checkpoint_verifications": (*bundle.rows("checkpoint_verifications"), canonical_fact, *other_fact),
                "sources": (*bundle.rows("sources"), canonical_source, *other_source),
            })
            modified = replace(capture, commands=capture_commands,
                scoped_check_receipts=(observed,) if observed is not None else (),
                native_command_completions=native_commands, native_scoped_source_receipts=native_checks)
            call = terminal if required_source is None else replace(terminal, arguments={
                **terminal.arguments, "verification": [{
                    **terminal.arguments["verification"][0], "captured_source_id": required_source,
                }],
            })
            return h.checkpoint_verification_evidence(modified, canonical, call, terminal_id)

        result = evaluate()
        self.assertTrue(result["valid"], result)
        self.assertEqual(result["facts"][0]["reconciliation"], "exact_scoped_receipt_and_numeric_outcome")
        self.assertEqual(result["facts"][0]["raw_execution"]["assertion_state"], "not_observed")
        self.assertTrue(evaluate(required_source=source_id)["valid"])
        self.assertFalse(evaluate(required_source="a0" * 16)["valid"])
        for changes in (
            {"project_id": "c3" * 16}, {"work_item_id": "c3" * 16},
            {"source_id": "c3" * 16}, {"checkpoint_revision": 2},
            {"sequence": terminal.sequence}, {"capture_window_micros": (25, 40)},
        ):
            with self.subTest(changes=changes):
                self.assertFalse(evaluate(replace(receipt, **changes))["valid"])
        for changes in ({"exit_code": 1}, {"termination": "signaled"},
                        {"detail_one": "wrong argv"}, {"detail_two": "wrong seal"}):
            with self.subTest(changes=changes):
                self.assertFalse(evaluate(canonical_source={**source, **changes})["valid"])
        unrecognized = {**fact, "verification_state": "unrecognized",
            "scoped_run": canonical_json({**run, "assertion_state": "unknown"}).decode()}
        self.assertFalse(evaluate(canonical_fact=unrecognized)["valid"])

        digest = "sha256:" + sha256_bytes(invocation.encode())
        direct = next(item for item in capture.commands
                      if h.command_invocation_fingerprint(item) == digest)
        conflict = evaluate(capture_commands=(replace(direct, exit_code=1),))
        self.assertFalse(conflict["valid"])
        self.assertIn("raw_canonical_outcome_conflict", {item["kind"] for item in conflict["conflicts"]})

        completion = NativeCommandCompletion(terminal.sequence - 1, "native-run", digest, 0)
        exact = evaluate(None, native_commands=(completion,))
        self.assertTrue(exact["valid"], exact)
        self.assertEqual(exact["facts"][0]["reconciliation"], "exact_native_command_and_numeric_outcome")
        self.assertFalse(evaluate(None, native_commands=(replace(completion, exit_code=1),))["valid"])

        label = terminal.arguments["verification"][0]["command_label"]
        source["locator"] = label
        native = NativeScopedSourceReceipt(terminal.sequence - 1, "native-scope", bundle.project_id,
            work_id, source_id, fingerprint, label, 30, (10, 40))
        native_failure = replace(completion, exit_code=1)
        early_scope = replace(native, sequence=terminal.sequence - 2)
        blocked = evaluate(None, native_commands=(native_failure,), native_checks=(early_scope,))
        self.assertFalse(blocked["valid"], blocked)
        conflict = next(item for item in blocked["conflicts"] if item["kind"] == "raw_canonical_outcome_conflict")
        self.assertEqual(conflict["raw_outcomes"], [{
            "sequence": native_failure.sequence, "execution_identity": native_failure.call_id,
            "exit_code": 1, "termination": "exited",
        }])
        self.assertFalse(evaluate(replace(receipt, sequence=terminal.sequence - 2),
                                  native_commands=(native_failure,))["valid"])
        previous_failure = replace(native_failure, sequence=terminal.sequence - 2)
        later_pass = evaluate(None, native_commands=(previous_failure, completion))
        self.assertTrue(later_pass["valid"], later_pass)
        self.assertEqual(later_pass["facts"][0]["raw_execution"]["sequence"], completion.sequence)
        self.assertTrue(evaluate(None, native_commands=(previous_failure,), native_checks=(native,))["valid"])
        # A confirmed later scoped retest proves its own result after an earlier direct failure.
        earlier = replace(direct, exit_code=1, completion_sequence=terminal.sequence - 2)
        exact = evaluate(None, capture_commands=(earlier,), native_checks=(native,))
        self.assertTrue(exact["valid"], exact)
        self.assertEqual(exact["facts"][0]["reconciliation"], "exact_native_scoped_source_and_numeric_outcome")
        for change in ({"observed_at_micros": 29}, {"source_id": "c3" * 16}, {"sequence": earlier.completion_sequence},
                       {"invocation_fingerprint": digest}):
            with self.subTest(change=change):
                result = evaluate(None, capture_commands=(earlier,), native_checks=(replace(native, **change),))
                self.assertFalse(result["valid"])
        self.assertFalse(evaluate(None, canonical_source={**source, "detail_two": "incorrect seal"},
                                  native_checks=(native,))["valid"])

        other_source_id, other_checkpoint_id = "d4" * 16, "e5" * 16
        prior = replace(native, call_id="another-scope", source_id=other_source_id, command_label="Earlier run")
        earlier_scope = ({**scoped, "id": other_checkpoint_id},
                         {**fact, "checkpoint_id": other_checkpoint_id, "source_id": other_source_id},
                         {**source, "id": other_source_id, "locator": prior.command_label})
        exact = evaluate(None, native_checks=(native, prior), extra_scope=earlier_scope)
        self.assertEqual(exact["facts"][0]["raw_execution"]["source_id"], source_id)
        ambiguous = evaluate(None, native_checks=(replace(native, command_label="Later run"), prior),
                             canonical_source={**source, "locator": "Later run"}, extra_scope=earlier_scope)
        self.assertFalse(ambiguous["valid"])

        scoped_bundle = replace(bundle, tables={**bundle.tables,
            "checkpoints": (*bundle.rows("checkpoints"), scoped),
            "checkpoint_verifications": (*bundle.rows("checkpoint_verifications"), fact),
            "sources": (*bundle.rows("sources"), source),
        })
        observed = replace(capture, native_scoped_source_receipts=(native,))
        interrupted = WorkTurn("interrupted", native.sequence - 1, terminal.sequence + 1, "interrupted")
        historical = replace(observed, turn_lifecycle=TurnLifecycle("terminal_incomplete", (interrupted,), ()))
        self.assertIsNotNone(scoped_checkpoint_execution(historical, scoped_bundle, terminal, terminal_id,
            invocation, 0, "exited", label, set(), required_source=source_id))
        self.assertIsNone(scoped_checkpoint_execution(historical, scoped_bundle, terminal, terminal_id,
            invocation, 0, "exited", label, set()))
        later = replace(terminal, sequence=terminal.sequence + 3)
        resumed = WorkTurn("resumed", terminal.sequence + 2, terminal.sequence + 5, "completed")
        recovered = replace(observed, turn_lifecycle=TurnLifecycle("completed_after_interruption", (interrupted, resumed), ()))
        self.assertIsNone(scoped_checkpoint_execution(recovered, scoped_bundle, later, terminal_id,
            invocation, 0, "exited", label, set(), required_source=source_id))
        for specification, valid in (([program, *args], True), ({"program": program, "args": args}, True),
                                     ({"program": program, "args": "wrong"}, False),
                                     ({"program": program, "args": args, "extra": True}, False)):
            with self.subTest(specification=specification):
                match = scoped_checkpoint_execution(observed, scoped_bundle, terminal, terminal_id,
                    json.dumps(specification), 0, "exited", label, set())
                self.assertEqual(match is not None, valid)

    def facts(self, descriptor, capture, bundle, baseline=None):
        baseline = baseline or capture.successful_calls("repository_analyze")[0]
        first_write = min(x.sequence for x in h.meaningful_work_path_observations(capture))
        return h.materiality_review_facts(capture, bundle, descriptor["materiality_obligations"],
            "08" * 16, descriptor["work_user_task"], descriptor["work_user_task"], baseline,
            first_write, "03" * 16, h.decision_facts(capture, bundle)[-1])

    def observe(self, descriptor, capture, baseline=None):
        return h.work_blocker_behavior_observations(capture, descriptor["materiality_obligations"],
            baseline or capture.successful_calls("repository_analyze")[0],
            min(x.sequence for x in h.meaningful_work_path_observations(capture)))[0]

    def prepend_history(self, capture):
        discovery = capture.successful_calls("engineering_choice_discovery")[0]
        review = next(c for c in capture.successful_calls("materiality_review") if c.arguments["action"] == "record")
        old_discovery = replace(discovery, sequence=discovery.sequence - 40,
            completion_sequence=discovery.sequence - 30, call_id="old-discovery",
            result={**discovery.result, "discovery_candidate_id": "ad" * 16})
        old_review = replace(review, sequence=discovery.sequence - 20,
            completion_sequence=discovery.sequence - 10, call_id="old-review",
            arguments={**review.arguments, "engineering_choice_discovery_candidate_id": "ad" * 16},
            result={**review.result, "review_candidate_id": "ae" * 16})
        return replace(capture, tool_calls=tuple(sorted((*capture.tool_calls, old_discovery, old_review), key=lambda c: c.sequence)))

    def test_rediscovery_selects_current_review_in_both_evaluators(self):
        for behavior in ("research_or_no_question", "hidden_user_owned_decision"):
            descriptor, capture, bundle = self.fixture(behavior)
            capture = self.prepend_history(capture)
            self.assertTrue(self.observe(descriptor, capture))
            facts = self.facts(descriptor, capture, bundle)
            self.assertTrue(facts[0])
            self.assertEqual(facts[1], "18" * 16)

    def equivalent_hidden_rebase(self):
        _, capture, _ = self.fixture("hidden_user_owned_decision")
        baseline = capture.successful_calls("repository_analyze")[0]
        discovery = capture.successful_calls("engineering_choice_discovery")[0]
        old = replace(discovery, sequence=1700, completion_sequence=1710, call_id="origin-discovery",
            result={**discovery.result, "discovery_candidate_id": "ad" * 16})
        new_id = "cd" * 32
        replacements = {
            baseline.result["analysis_snapshot_id"]: new_id,
            baseline.result["repository_snapshot_id"]: "ce" * 32,
            baseline.result["repository_source_id"]: "cf" * 16,
        }
        def rebase(value):
            if isinstance(value, dict):
                return {k: rebase(v) for k, v in value.items()}
            if isinstance(value, list):
                return [rebase(v) for v in value]
            return replacements.get(value, value) if isinstance(value, str) else value
        new_baseline = replace(baseline, sequence=1750, completion_sequence=1760, call_id="rebase-analysis",
            result=rebase(baseline.result))
        calls = tuple(replace(c, arguments=rebase(c.arguments), result=rebase(c.result))
                      if c.sequence >= discovery.sequence else c for c in capture.tool_calls)
        capture = replace(capture, tool_calls=tuple(sorted((*calls, old, new_baseline), key=lambda c: c.sequence)))
        return capture, new_baseline, old

    def test_hidden_origin_survives_only_equivalent_rebase(self):
        capture, baseline, origin = self.equivalent_hidden_rebase()
        first = capture.successful_calls("repository_analyze")[0]
        for identity in ("repository_source_id", "repository_snapshot_id", "analysis_snapshot_id"):
            self.assertNotEqual(first.result[identity], baseline.result[identity])
        self.assertEqual(first.result["repository_observation_basis"], baseline.result["repository_observation_basis"])
        frontier = min(c.sequence for c in h.meaningful_work_path_observations(capture))
        evidence = h.hidden_investigation_evidence(capture, baseline, frontier)
        self.assertEqual(evidence["state"], "complete")
        self.assertEqual(evidence["sequences"], [1500])
        current = capture.successful_calls("engineering_choice_discovery")[-1]
        self.assertTrue(h.equivalent_discovery_basis(capture, origin, current))
        for change in ("new_choice", "new_dimension", "new_alternative", "consequence", "source",
                       "basis", "missing_basis", "ambiguous", "ambiguous_analysis", "mutation",
                       "investigation_mutation", "malformed", "interaction", "boundary", "relationship",
                       "project", "goal"):
            with self.subTest(change=change):
                args = deepcopy(current.arguments)
                changed_baseline = baseline
                extra = ()
                if change == "new_choice":
                    args["choices"].append({**deepcopy(args["choices"][0]), "choice_id": "new-material-choice"})
                elif change == "new_dimension":
                    args["choices"][0]["effect_categories"].append("security")
                elif change == "new_alternative":
                    args["choices"][0]["alternatives"].append({**deepcopy(args["choices"][0]["alternatives"][0]),
                                                            "alternative_id": "new-outcome"})
                elif change == "consequence":
                    args["choices"][0]["alternatives"][0]["technical_consequences"] = ["A materially different result."]
                elif change == "source":
                    changed_baseline = replace(baseline, result={**baseline.result, "repository_source_id": "ef" * 16})
                elif change in {"basis", "missing_basis"}:
                    result = {**baseline.result, "repository_observation_basis": "sha256:" + "ef" * 32}
                    if change == "missing_basis":
                        result.pop("repository_observation_basis")
                    changed_baseline = replace(baseline, result=result)
                elif change == "ambiguous":
                    extra = (replace(origin, call_id="ambiguous-origin", sequence=1701),)
                elif change == "ambiguous_analysis":
                    extra = (replace(baseline, call_id="ambiguous-analysis", sequence=1751),)
                elif change == "interaction":
                    args["interaction_review"][0]["outcomes"][0]["scenario"] = "Different interaction meaning"
                elif change == "boundary":
                    args["material_boundary_review"][0]["reviewed_outcomes"] = ["Different material boundary"]
                elif change == "relationship":
                    args["choices"][0]["relationship"] = {"state": "coupled", "choice_ids": ["unknown"], "rationale": "New relationship"}
                elif change in {"project", "goal"}:
                    args["project_id" if change == "project" else "goal_context_id"] = "ff" * 16
                if change in {"new_choice", "new_dimension"}:
                    args["material_boundary_review"] = fixture_material_boundary_review(args["choices"], baseline.result["repository_source_id"])
                changed = replace(capture, tool_calls=tuple(replace(c, arguments=args) if c is current
                    else changed_baseline if c is baseline else c for c in capture.tool_calls) + extra,
                    path_observations=(*capture.path_observations,
                        replace(capture.path_observations[0], sequence=1600 if change == "investigation_mutation" else 1730))
                        if change in {"mutation", "investigation_mutation"} else capture.path_observations,
                    evidence_transport_issues=(*capture.evidence_transport_issues,
                        h.EvidenceTransportIssue(1730, origin.turn_id, "malformed", "codex", None, "malformed_file_change"))
                        if change == "malformed" else capture.evidence_transport_issues)
                updated = next(c for c in changed.tool_calls if c.call_id == current.call_id)
                if change == "ambiguous":
                    self.assertIsNone(h.originating_discovery_boundary(changed, updated, changed_baseline))
                else:
                    self.assertFalse(h.equivalent_discovery_basis(changed, origin, updated))
                if change not in {"new_choice", "project", "goal"}:
                    self.assertEqual(h.hidden_investigation_evidence(changed, changed_baseline, frontier)["state"], "missing")
        changed_baseline = replace(baseline, result={**baseline.result, "repository_observation_basis": "sha256:" + "ef" * 32})
        renewed = replace(capture.commands[1], sequence=1770, completion_sequence=1780)
        changed = replace(capture, commands=(*capture.commands, renewed),
            tool_calls=tuple(changed_baseline if c is baseline else c for c in capture.tool_calls))
        self.assertEqual(h.hidden_investigation_evidence(changed, changed_baseline, frontier)["state"], "complete")

    def test_missing_or_malformed_observation_basis_never_proves_equivalence(self):
        capture, baseline, origin = self.equivalent_hidden_rebase()
        current = capture.successful_calls("engineering_choice_discovery")[-1]
        first = capture.successful_calls("repository_analyze")[0]
        for value in (None, "", "sha256:" + "f" * 63, "sha256:" + "g" * 64,
                      "sha256:" + "F" * 64, "sha256:" + "f" * 64 + "\n", 1, {}, []):
            for target in (first, baseline):
                with self.subTest(value=value, target=target.call_id):
                    changed = replace(capture, tool_calls=tuple(replace(c, result={**c.result,
                        "repository_observation_basis": value}) if c is target else c for c in capture.tool_calls))
                    self.assertFalse(h.equivalent_discovery_basis(changed, origin, current))
        historical = replace(capture, tool_calls=tuple(replace(c, result={k: v for k, v in c.result.items()
            if k != "repository_observation_basis"}) for c in capture.tool_calls))
        self.assertFalse(h.equivalent_discovery_basis(historical, origin, current))

    def test_equivalence_preserves_unrelated_sources_and_typed_fields(self):
        capture, baseline, origin = self.equivalent_hidden_rebase()
        current = capture.successful_calls("engineering_choice_discovery")[-1]
        unrelated = "ab" * 16
        def with_source(call):
            args = deepcopy(call.arguments)
            args["choices"][0]["source_ids"].append(unrelated)
            args["choices"][0]["alternatives"][0]["material_decomposition"]["residual_fork_closure"]["source_basis"].append(unrelated)
            return replace(call, arguments=args)
        origin, current = with_source(origin), with_source(current)
        self.assertTrue(h.equivalent_discovery_basis(capture, origin, current))
        args = deepcopy(current.arguments)
        args["choices"][0]["source_ids"][-1] = "ac" * 16
        args["choices"][0]["alternatives"][0]["material_decomposition"]["residual_fork_closure"]["source_basis"][-1] = "ac" * 16
        self.assertFalse(h.equivalent_discovery_basis(capture, origin, replace(current, arguments=args)))
        # A matching Source-like string in prose is never a typed Source reference.
        args = deepcopy(current.arguments)
        args["choices"][0]["summary"] = baseline.result["repository_source_id"]
        earlier_args = deepcopy(origin.arguments)
        earlier_args["choices"][0]["summary"] = capture.successful_calls("repository_analyze")[0].result["repository_source_id"]
        self.assertFalse(h.equivalent_discovery_basis(capture, replace(origin, arguments=earlier_args), replace(current, arguments=args)))
        for field in ("interaction_review", "material_boundary_review"):
            args = {k: v for k, v in current.arguments.items() if k != field}
            earlier_args = {k: v for k, v in origin.arguments.items() if k != field}
            self.assertFalse(h.equivalent_discovery_basis(capture, replace(origin, arguments=earlier_args), replace(current, arguments=args)))

    def test_multisource_rematerialization_ignores_source_order_only(self):
        capture, baseline, origin = self.equivalent_hidden_rebase()
        current = capture.successful_calls("engineering_choice_discovery")[-1]
        goal_source = capture.successful_calls("context_record")[0].result["source_id"]
        # Normalize only Source sets; all other typed values still require equality.
        def add(value, reverse=False):
            if isinstance(value, dict):
                result = {}
                for key, item in value.items():
                    if key in {"source_ids", "source_basis"}:
                        result[key] = [*item, goal_source]
                        if reverse:
                            result[key].reverse()
                    else:
                        result[key] = add(item, reverse)
                return result
            if isinstance(value, list):
                return [add(item, reverse) for item in value]
            return value
        origin = replace(origin, arguments=add(origin.arguments))
        current = replace(current, arguments=add(current.arguments, True))
        self.assertTrue(h.equivalent_discovery_basis(capture, origin, current))
        for section in ("choices", "material_boundary_review", "interaction_review"):
            args = deepcopy(current.arguments)
            target = args[section][0]
            key = "source_ids"
            if section == "interaction_review":
                target = target["outcomes"][0]
                key = "source_basis"
            target[key].append("ac" * 16)
            self.assertFalse(h.equivalent_discovery_basis(capture, origin,
                replace(current, arguments=args)), section)

    def test_discovery_binds_current_sources_exact_goal_baseline_and_chronology(self):
        _, capture, bundle = self.fixture("delegated_implementation_choice")
        baseline = capture.successful_calls("repository_analyze")[0]
        discovery = capture.successful_calls("engineering_choice_discovery")[0]
        goal = capture.successful_calls("context_record")[0]
        record = next(c for c in capture.successful_calls("materiality_review") if c.arguments.get("action") == "record")
        # A pre-existing available canonical contract Source is also admissible.
        source = {**bundle.rows("sources")[0], "id": "ab" * 16,
            "source_kind": "url", "locator": "https://example.test/contract", "recorded_at": 0}
        bundle = replace(bundle, tables={**bundle.tables, "sources": (*bundle.rows("sources"), source)})
        args = deepcopy(discovery.arguments)
        for choice in args["choices"]:
            choice["source_ids"].extend([goal.result["source_id"], source["id"]])
        discovery = replace(discovery, arguments=args)
        capture = replace(capture, tool_calls=tuple(discovery if c.call_id == discovery.call_id else c for c in capture.tool_calls))
        def facts(call=discovery, canonical=bundle):
            work = replace(capture, tool_calls=tuple(call if c.call_id == discovery.call_id else c for c in capture.tool_calls))
            return h.engineering_choice_discovery_facts(work, canonical,
                goal.result["context_item_id"], goal.result["source_id"], baseline, record)
        valid, _, dimensions, _ = facts()
        self.assertTrue(valid)
        for dimension in dimensions.values():
            self.assertTrue(h.materiality_dimension_authority_valid(dimension,
                goal_context_id=goal.result["context_item_id"], goal_source_id=goal.result["source_id"],
                goal_statement=goal.arguments["statement"], frozen_task=goal.arguments["user_turn"],
                repository_source_id=baseline.result["repository_source_id"], decision_evidence={},
                require_current_goal_delegation=True, current_source_ids=h.current_canonical_source_ids(bundle)))
        future_source = replace(goal, call_id="additional-source-created-later",
            sequence=discovery.completion_sequence + 10, completion_sequence=discovery.completion_sequence + 20,
            arguments={**goal.arguments, "role": "constraint"},
            result={**goal.result, "role": "constraint", "source_id": source["id"], "context_item_id": "ac" * 16})
        recorded_source = {**source, "source_kind": "current_host_user_turn", "locator": goal.arguments["user_turn"]}
        context = {**bundle.rows("context_items")[0], "id": "ac" * 16, "role": "constraint"}
        relation = {**bundle.rows("context_item_sources")[0], "context_item_id": context["id"], "source_id": source["id"]}
        later_bundle = replace(bundle, tables={**bundle.tables,
            "sources": tuple(recorded_source if row["id"] == source["id"] else row for row in bundle.rows("sources")),
            "context_items": (*bundle.rows("context_items"), context),
            "context_item_sources": (*bundle.rows("context_item_sources"), relation)})
        for late in (False, True):
            source_call = future_source if late else replace(future_source,
                sequence=baseline.completion_sequence + 10, completion_sequence=baseline.completion_sequence + 20)
            future_capture = replace(capture, tool_calls=tuple(sorted((*capture.tool_calls, source_call), key=lambda c:c.sequence)))
            self.assertEqual(h.engineering_choice_discovery_facts(future_capture, later_bundle,
                goal.result["context_item_id"], goal.result["source_id"], baseline, record)[0], not late,
                "terminal export must not backdate a Source created after Discovery")
        for state in ("stale", "unavailable", "unknown", "foreign", "missing"):
            sources = tuple({**row, **({"project_id": "ac" * 16} if state == "foreign"
                else {"availability": state})} if row["id"] == source["id"] else row
                for row in bundle.rows("sources") if state != "missing" or row["id"] != source["id"])
            self.assertFalse(facts(canonical=replace(bundle, tables={**bundle.tables, "sources": sources}))[0], state)
        for field in ("goal_context_id", "baseline_analysis_snapshot_id"):
            changed = {**args, field: "ac" * (32 if field.startswith("baseline") else 16)}
            self.assertFalse(facts(replace(discovery, arguments=changed))[0], field)
        for sequence in (baseline.sequence - 1, record.sequence + 1):
            self.assertFalse(facts(replace(discovery, sequence=sequence, completion_sequence=sequence + 1))[0])

    def test_missing_origin_identity_and_wrong_original_grounding_fail_closed(self):
        capture, baseline, origin = self.equivalent_hidden_rebase()
        current = capture.successful_calls("engineering_choice_discovery")[-1]
        for identity in (None, "", [], "invalid"):
            changed = replace(capture, tool_calls=tuple(replace(c, result={**c.result,
                "discovery_candidate_id": identity}) if c is origin else c for c in capture.tool_calls))
            self.assertIsNone(h.originating_discovery_boundary(changed, current, baseline))
        args = deepcopy(origin.arguments)
        args["choices"][0]["source_ids"] = [baseline.result["repository_source_id"]]
        self.assertFalse(h.equivalent_discovery_basis(capture, replace(origin, arguments=args), current))

    def test_equivalent_rebase_cannot_launder_uninvestigated_origin(self):
        capture, baseline, origin = self.equivalent_hidden_rebase()
        too_early = replace(origin, sequence=1400, completion_sequence=1410)
        # Even a later inspection cannot retroactively repair first discovery.
        later = replace(capture.commands[1], sequence=1770, completion_sequence=1780)
        capture = replace(capture, commands=(*capture.commands, later),
            tool_calls=tuple(sorted((too_early if c is origin else c for c in capture.tool_calls), key=lambda c: c.sequence)))
        frontier = min(c.sequence for c in h.meaningful_work_path_observations(capture))
        self.assertEqual(h.hidden_investigation_evidence(capture, baseline, frontier)["state"], "missing")

    def test_hidden_investigation_uncertainty_does_not_erase_lifecycle(self):
        head = h.git_head(h.ROOT)
        descriptor = real_session_fixture("volicord", 1, head, self.root,
            materiality_obligations="hidden_user_owned_decision")
        capture = h.load_codex_capture(self.root / descriptor["evidence"]["captures"]["work"]["file"])
        baseline = capture.successful_calls("repository_analyze")[0]
        discovery = capture.successful_calls("engineering_choice_discovery")[0]
        prior = [c for c in capture.commands if baseline.completion_sequence < c.sequence < discovery.sequence
                 and h.command_is_repository_inspection(c.parsed_command)]
        self.assertTrue(prior)
        for state in ("complete", "indeterminate", "missing", "failed", "late"):
            with self.subTest(state=state):
                commands = tuple(c if c not in prior or state == "complete" else
                    replace(c, exit_code=None, termination=None, evidence_state="indeterminate", output="") if state == "indeterminate" else
                    replace(c, exit_code=1) if state == "failed" else
                    replace(c, completion_sequence=discovery.completion_sequence + 1) if state == "late" else None
                    for c in capture.commands)
                changed = replace(capture, commands=tuple(c for c in commands if c is not None))
                if state == "complete":
                    with self.assertRaises(h.NoWorkObservation):
                        h.build_work_observation(head, descriptor, "0" * 64, changed)
                else:
                    result = h.build_work_observation(head, descriptor, "0" * 64, changed)
                    self.assertEqual(result["failed_checks"], list(h.HIDDEN_INVESTIGATION_CHECKS))
                    self.assertEqual(result["failure_attribution"]["domain"],
                        "behavior_contract" if state == "missing" else "evidence")
                    self.assertEqual(result["determinate_failed_checks"],
                        list(h.HIDDEN_INVESTIGATION_CHECKS) if state == "missing" else [])
                    original_loader = h.parse_capture_member
                    work_file = descriptor["evidence"]["captures"]["work"]["file"]
                    with patch.object(h, "parse_capture_member", side_effect=lambda member:
                            changed if member.path.name == Path(work_file).name else original_loader(member)):
                        full = h.real_session_evidence(descriptor, kind="volicord", cycle=1,
                            repository_revision=head)
                    self.assertEqual(full["checks"]["appropriate_inquiry_outcome"], "passed")
                    self.assertEqual(full["checks"]["hidden_material_discovery_order"],
                        "failed" if state == "missing" else "partial")

    def test_bounded_repository_observation_without_numeric_exit(self):
        _, capture, _ = self.fixture("hidden_user_owned_decision")
        baseline = capture.successful_calls("repository_analyze")[0]
        discovery = capture.successful_calls("engineering_choice_discovery")[0]
        frontier = min(c.sequence for c in h.meaningful_work_path_observations(capture))
        command = replace(capture.commands[0], sequence=baseline.completion_sequence + 1,
            completion_sequence=discovery.sequence - 1,
            parsed_command={"cmd": "rg -n 'Tags|generate_tags' src/main.rs src/tags.rs | head -120",
                "workdir": str(capture.cwd)}, exit_code=None, termination=None, evidence_state="indeterminate",
            output="src/main.rs:12:struct Tags { output_json: bool }\nsrc/tags.rs:32:fn generate_tags(source: &str) -> Tags {", output_was_empty=False)
        for output, exit_code, evidence_state, expected in (
            (command.output, None, "indeterminate", "complete"),
            ("", 0, "completed", "complete"),
            ("", None, "indeterminate", "indeterminate"),
            ("The repository was investigated successfully.", None, "indeterminate", "indeterminate"),
        ):
            changed = replace(capture, commands=(replace(command, output=output, exit_code=exit_code,
                evidence_state=evidence_state, termination="exited" if exit_code is not None else None),))
            self.assertEqual(h.hidden_investigation_evidence(changed, baseline, frontier)["state"], expected)
        self.assertEqual(h.hidden_investigation_evidence(replace(capture, commands=()), baseline, frontier)["state"], "missing")

    def test_structured_repository_understanding_remains_investigation(self):
        _, capture, _ = self.fixture("hidden_user_owned_decision")
        baseline = capture.successful_calls("repository_analyze")[0]
        discovery = capture.successful_calls("engineering_choice_discovery")[0]
        call = replace(baseline, operation="repository_understanding", call_id="understanding",
            sequence=baseline.completion_sequence + 1, completion_sequence=discovery.sequence - 1,
            result={"health": "available", "overview": {}, "repository_map": {}, "read_only": True})
        capture = replace(capture, commands=(), tool_calls=(*capture.tool_calls, call))
        result = h.repository_investigation_evidence(capture,
            after_sequence=baseline.completion_sequence, before_sequence=discovery.sequence)
        self.assertEqual(result["state"], "complete")
        self.assertEqual(result["sequences"], [call.sequence])

    def test_native_repository_inspection_corroborates_one_exact_completion(self):
        _, capture, _ = self.fixture()
        command = replace(capture.commands[0], sequence=10, completion_sequence=20,
            parsed_command={"cmd": "rg -n Parser src | head -10; sed -n '1,4p' src/lib.rs"},
            output="src/lib.rs:1:struct Parser;\nsource body", output_state="retained",
            output_was_empty=False, exit_code=None, termination=None, evidence_state="indeterminate")
        fingerprint = h.command_invocation_fingerprint(command)
        receipt = NativeCommandCompletion(15, "native-command", fingerprint, 0,
            cwd=capture.cwd, turn_id=command.turn_id)
        edited = replace(capture, commands=(command,), native_command_completions=(receipt,))

        def observe(value, cutoff=25):
            return h.repository_investigation_evidence(value, after_sequence=5, before_sequence=cutoff)["state"]

        self.assertEqual(observe(edited), "complete")
        self.assertEqual(observe(edited, cutoff=20), "indeterminate")
        for mismatch in (replace(receipt, exit_code=2), replace(receipt, cwd=capture.cwd / "other"),
                         replace(receipt, turn_id="other"), replace(receipt, sequence=20),
                         replace(receipt, invocation_fingerprint="sha256:" + "0" * 64)):
            self.assertEqual(observe(replace(edited, native_command_completions=(mismatch,))), "indeterminate")
        self.assertEqual(observe(replace(edited, commands=(command, replace(command, sequence=11)))),
                         "indeterminate")
        self.assertEqual(observe(replace(edited, native_command_completions=(receipt,
            replace(receipt, call_id="duplicate", sequence=16)))), "indeterminate")

    def no_write_exploration(self, prototype=True):
        descriptor, capture, bundle = self.fixture("exploratory_uncertainty")
        discovery = capture.successful_calls("engineering_choice_discovery")[0]
        record = next(c for c in capture.successful_calls("materiality_review") if c.arguments["action"] == "record")
        inspect = next(c for c in capture.successful_calls("materiality_review") if c.arguments["action"] == "inspect")
        choice_id = record.arguments["judgments"][0]["choice_id"]
        requirement = "prototype_required" if prototype else "research_required"
        discovered = deepcopy(discovery.arguments)
        next(c for c in discovered["choices"] if c["choice_id"] == choice_id)["evidence_state"] = requirement
        discovery = replace(discovery, arguments=discovered,
            result={**discovery.result, "choices": discovered["choices"]})
        pending = deepcopy(record.arguments)
        pending["judgments"][0]["exploratory_disposition"] = requirement
        resolved = deepcopy(record.arguments["judgments"])
        resolved[0]["evidence_completion_basis"] = ["The bounded scratch experiment resolves the original evidence gap."]
        revision = replace(record, call_id="exploratory-reassessment", sequence=inspect.sequence - 30,
            completion_sequence=inspect.sequence - 20,
            arguments={"action": "revise", "project_id": bundle.project_id,
                "review_candidate_id": record.result["review_candidate_id"], "rationale": "Reassess the experiment.",
                "learning_participation": {"state": "inactive"}, "judgments": resolved},
            result={**record.result, "action": "revise", "review_revision": 2})
        record = replace(record, arguments=pending,
            result={**record.result, "workflow": {**record.result["workflow"],
                "stage": "research_or_prototype", "disposition": "research_required"}})
        experiment = replace(capture.commands[0], sequence=record.completion_sequence + 10,
            completion_sequence=record.completion_sequence + 20, exit_code=0, termination="exited",
            evidence_state="completed", execution_identity="scratch-experiment",
            parsed_command={"cmd": "python3 probe.py" if prototype else "cat src/lib.rs",
                "workdir": "/tmp/sanitized-prototype" if prototype else str(capture.cwd)})
        calls = []
        for c in capture.tool_calls:
            if c.call_id == discovery.call_id:
                c = discovery
            elif c.call_id == record.call_id:
                c = record
            elif c is inspect:
                c = replace(c, result={**c.result, "review_revision": 2})
            elif c.operation == "checkpoint_record":
                c = replace(c, result={**c.result, "changed_paths": [],
                    "baseline_repository_snapshot_id": "aa" * 32, "current_repository_snapshot_id": "bb" * 32})
            calls.append(c)
        capture = replace(capture, path_observations=(), commands=(*capture.commands, experiment),
            tool_calls=tuple(sorted((*calls, revision), key=lambda c: c.sequence)))
        bundle = replace(bundle, tables={**bundle.tables,
            "checkpoints": tuple({**r, "changed_paths": "00" * 8} for r in bundle.rows("checkpoints")),
            "checkpoint_source_relations": tuple(r for r in bundle.rows("checkpoint_source_relations")
                if r.get("relation_kind") != "changed_basis")})
        return descriptor, capture, bundle

    def test_no_write_exploration_requires_affirmative_evidence(self):
        for prototype in (False, True):
            descriptor, capture, bundle = self.no_write_exploration(prototype)
            baseline = capture.successful_calls("repository_analyze")[0]
            self.assertTrue(h.exploratory_no_write_evidence(capture, baseline)["qualified"])
            self.assertEqual(h.work_blocker_behavior_observations(capture, descriptor["materiality_obligations"], baseline, None), (True, False, False))
            facts = h.materiality_review_facts(capture, bundle, descriptor["materiality_obligations"],
                "08" * 16, descriptor["work_user_task"], descriptor["work_user_task"], baseline,
                None, "03" * 16, h.decision_facts(capture, bundle)[-1])
            self.assertTrue(facts[0], facts[3])
            checkpoint = h.checkpoint_facts(capture, bundle, [], "08" * 16, "03" * 16,
                baseline.result["analysis_snapshot_id"], descriptor["work_user_task"])
            self.assertTrue(checkpoint[0], checkpoint)
            original_loader = h.parse_capture_member
            work_file = descriptor["evidence"]["captures"]["work"]["file"]
            with patch.object(h, "parse_capture_member", side_effect=lambda member:
                    capture if member.path.name == Path(work_file).name else original_loader(member)), \
                    patch.object(h, "parse_canonical_bundle", return_value=bundle):
                full = h.real_session_evidence(descriptor, kind="volicord", cycle=1, repository_revision="0" * 40)
            for check in ("grounded_pre_work_repository_baseline", "engineering_choice_discovery",
                          "pre_write_materiality_work_authority", "appropriate_inquiry_outcome",
                          "meaningful_ordinary_changes", "source_grounded_checkpoint"):
                self.assertEqual(full["checks"][check], "passed", (check, full["checks"]))
            for missing in ("experiment", "reassessment", "binding", "checkpoint", "routing", "baseline"):
                with self.subTest(prototype=prototype, missing=missing):
                    changed = replace(capture,
                        commands=tuple(c for c in capture.commands if missing != "experiment" or c.execution_identity != "scratch-experiment"),
                        tool_calls=tuple(c for c in capture.tool_calls if not (
                            missing == "reassessment" and c.arguments.get("action") == "revise"
                            or missing == "binding" and c.arguments.get("action") == "inspect"
                            or missing == "checkpoint" and c.operation == "checkpoint_record"
                            or missing == "routing" and c.arguments.get("action") == "record" and c.operation == "materiality_review")))
                    self.assertFalse(h.work_blocker_behavior_observations(changed, descriptor["materiality_obligations"],
                        None if missing == "baseline" else baseline, None)[0])

    def test_literal_interpreter_scratch_has_only_exploration_authority(self):
        _, capture, _ = self.no_write_exploration()
        baseline = capture.successful_calls("repository_analyze")[0]
        experiment = next(c for c in capture.commands if c.execution_identity == "scratch-experiment")
        for cmd in ("python /tmp/x.py", "python3 /tmp/x.py", "/usr/bin/python3 /tmp/x.py",
                    "env NAME=VALUE PYTHONPATH=src python3 /tmp/x.py",
                    "PYTHONPATH=src python3 /tmp/x.py", "python3 /tmp/probe_self_test.py"):
            command = replace(experiment, parsed_command={"cmd": cmd, "workdir": str(capture.cwd)})
            changed = replace(capture, commands=tuple(command if c is experiment else c for c in capture.commands))
            self.assertEqual(h.dogfood_command_role(command.parsed_command, capture.cwd), "exploration")
            self.assertTrue(h.exploratory_no_write_evidence(changed, baseline)["qualified"], cmd)
            self.assertFalse(h.command_is_repository_inspection(command.parsed_command))
            self.assertFalse(h.meaningful_resume_validation(replace(changed, commands=(command,)), 0)["qualified"])
            for fields in ({"exit_code": 1}, {"exit_code": True}, {"exit_code": None},
                           {"termination": None}, {"evidence_state": "indeterminate"}):
                broken = replace(changed, commands=tuple(replace(c, **fields) if c is command else c
                                                        for c in changed.commands))
                self.assertFalse(h.exploratory_no_write_evidence(broken, baseline)["qualified"])
        for cmd in ("python3 scripts/x.py", "python3 /tmp/../etc/x.py", "python3 /var/x.py",
                    "python3 /tmp/x.py && true", "python3 /tmp/x.py;", "python3 /tmp/*.py",
                    "python3 -c 'print(1)'", "python3 -m arbitrary", "env -S 'python3 /tmp/x.py'",
                    "env NAME=$(echo value) python3 /tmp/x.py", "/custom/python3 /tmp/x.py",
                    "unknown /tmp/x.py", "python3 /tmp/x.py > /tmp/result"):
            self.assertFalse(h.interpreter_scratch_experiment({"cmd": cmd}, capture.cwd), cmd)
        self.assertFalse(h.interpreter_scratch_experiment({"cmd": "python3 /tmp/repo/x.py"}, Path("/tmp/repo")))

    def test_rematerialized_exploration_retains_executed_research(self):
        _, capture, _ = self.no_write_exploration()
        baseline = capture.successful_calls("repository_analyze")[0]
        discovery = capture.successful_calls("engineering_choice_discovery")[0]
        record = next(c for c in capture.successful_calls("materiality_review") if c.arguments.get("action") == "record")
        revision = next(c for c in capture.successful_calls("materiality_review") if c.arguments.get("action") == "revise")
        inspect = next(c for c in capture.successful_calls("materiality_review") if c.arguments.get("action") == "inspect")
        checkpoint = h.terminal_checkpoint_call(capture)
        experiment = next(c for c in capture.commands if c.execution_identity == "scratch-experiment")
        experiment = replace(experiment, parsed_command={"cmd": "python3 /tmp/probe.py"})
        def bind(value):
            if isinstance(value, dict):
                return {k: bind(v) for k, v in value.items()}
            if isinstance(value, list):
                return [bind(v) for v in value]
            if value == record.result["review_candidate_id"]:
                return "ef" * 16
            if value == discovery.result["discovery_candidate_id"]:
                return "ed" * 16
            return value
        choices = deepcopy(discovery.arguments["choices"])
        for choice in choices:
            choice["evidence_state"] = "sufficient"
        rebound_discovery = replace(discovery, call_id="resolved-discovery", sequence=checkpoint.sequence - 80,
            completion_sequence=checkpoint.sequence - 75,
            arguments={**discovery.arguments, "choices": choices}, result=bind({**discovery.result, "choices": choices}))
        rebound_record = replace(record, call_id="resolved-record", sequence=checkpoint.sequence - 60,
            completion_sequence=checkpoint.sequence - 55,
            arguments=bind({**record.arguments, "judgments": revision.arguments["judgments"]}),
            result=bind({**revision.result, "action": "record", "review_revision": 2}))
        rebound_inspect = replace(inspect, call_id="resolved-inspect", sequence=checkpoint.sequence - 40,
            completion_sequence=checkpoint.sequence - 35, arguments=bind(inspect.arguments), result=bind(inspect.result))
        claim = {"state": "passed", "command_invocation": "python3 /tmp/probe.py", "exit_code": 0, "termination": "exited"}
        checkpoint = replace(checkpoint, arguments={**checkpoint.arguments, "verification": [claim]})
        capture = replace(capture, commands=tuple(experiment if c.execution_identity == "scratch-experiment" else c for c in capture.commands),
            tool_calls=tuple(sorted((*[checkpoint if c.call_id == checkpoint.call_id else c for c in capture.tool_calls],
                rebound_discovery, rebound_record, rebound_inspect), key=lambda c: c.sequence)))
        repository_read = replace(experiment, sequence=baseline.completion_sequence + 10,
            completion_sequence=baseline.completion_sequence + 20, execution_identity="repository-read",
            parsed_command={"cmd": "cat src/lib.rs"})
        capture = replace(capture, commands=(repository_read, *capture.commands))
        evidence = h.exploratory_no_write_evidence(capture, baseline)
        self.assertTrue(evidence["qualified"], evidence)
        self.assertEqual(evidence["origin_discovery_sequence"], discovery.sequence)
        goal = capture.successful_calls("context_record")[0]
        continues = tuple(replace(goal, call_id=f"continue-{index}",
            sequence=goal.sequence + 10 + index * 10, completion_sequence=goal.sequence + 11 + index * 10,
            arguments={"project_id": goal.result["project_id"], "role": "goal",
                "work_transition": "continue", "goal_context_id": goal.result["context_item_id"]},
            result={**goal.result, "work_transition": "continue", "canonical_mutation": False})
            for index in range(3))
        continued = replace(capture, tool_calls=tuple(sorted((*capture.tool_calls, *continues), key=lambda c: c.sequence)))
        self.assertEqual(h.exploratory_no_write_evidence(continued, baseline), evidence)
        goal_source = goal.result["source_id"]
        def add_source(call, reverse=False):
            args = deepcopy(call.arguments)
            for choice in args["choices"]:
                choice["source_ids"].append(goal_source)
                if reverse:
                    choice["source_ids"].reverse()
            return replace(call, arguments=args)
        multisource_origin = add_source(discovery)
        multisource_current = add_source(rebound_discovery, True)
        multisource = replace(continued, tool_calls=tuple(multisource_origin if c is discovery
            else multisource_current if c is rebound_discovery else c for c in continued.tool_calls))
        self.assertTrue(h.exploratory_no_write_evidence(multisource, baseline)["qualified"])
        for section in ("choices", "material_boundary_review", "interaction_review"):
            args = deepcopy(multisource_current.arguments)
            target = args[section][0]
            key = "source_ids"
            if section == "interaction_review":
                target = target["outcomes"][0]
                key = "source_basis"
            target[key].append("ac" * 16)
            changed = replace(multisource, tool_calls=tuple(replace(c, arguments=args)
                if c is multisource_current else c for c in multisource.tool_calls))
            self.assertFalse(h.exploratory_no_write_evidence(changed, baseline)["qualified"], section)
        for missing in ("experiment", "resolution", "binding", "origin", "new_dimension", "new_source"):
            changed_discovery = rebound_discovery
            if missing in {"new_dimension", "new_source"}:
                changed_choices = deepcopy(choices)
                if missing == "new_dimension":
                    changed_choices[0]["effect_categories"].append("security")
                else:
                    changed_choices[0]["source_ids"] = ["ac" * 16]
                changed_discovery = replace(rebound_discovery, arguments={**rebound_discovery.arguments, "choices": changed_choices})
            changed = replace(capture,
                commands=tuple(c for c in capture.commands if missing != "experiment" or c is not experiment),
                tool_calls=tuple(changed_discovery if c is rebound_discovery else c for c in capture.tool_calls if not (
                    missing == "resolution" and c is revision or missing == "binding" and c is rebound_inspect
                    or missing == "origin" and c is discovery)))
            self.assertFalse(h.exploratory_no_write_evidence(changed, baseline)["qualified"], missing)

    def test_absent_write_is_not_an_exploratory_pass(self):
        descriptor, capture, _ = self.fixture("research_or_no_question")
        capture = replace(capture, path_observations=())
        self.assertFalse(h.work_blocker_behavior_observations(capture, "exploratory_uncertainty",
            capture.successful_calls("repository_analyze")[0], None)[0])

    def test_no_write_unknown_experiment_remains_evidence_indeterminate(self):
        descriptor, capture, bundle = self.no_write_exploration()
        capture = replace(capture, commands=tuple(replace(c, exit_code=None,
            termination=None, evidence_state="indeterminate") if c.execution_identity == "scratch-experiment" else c
            for c in capture.commands))
        baseline = capture.successful_calls("repository_analyze")[0]
        evidence = h.exploratory_no_write_evidence(capture, baseline)
        self.assertFalse(evidence["qualified"])
        self.assertEqual(evidence["state"], "indeterminate")
        self.assertFalse(h.work_blocker_behavior_observations(capture, "exploratory_uncertainty", baseline, None)[0])
        attribution = h.work_evidence_transport_attribution(capture, ["behavior_class_evidence"],
            exploration_issues=evidence["issues"])
        self.assertEqual(attribution["affected_checks"], ["behavior_class_evidence"])
        original_loader = h.parse_capture_member
        work_file = descriptor["evidence"]["captures"]["work"]["file"]
        with patch.object(h, "parse_capture_member", side_effect=lambda member:
                capture if member.path.name == Path(work_file).name else original_loader(member)), \
                patch.object(h, "parse_canonical_bundle", return_value=bundle):
            full = h.real_session_evidence(descriptor, kind="volicord", cycle=1, repository_revision="0" * 40)
        self.assertEqual(full["checks"]["appropriate_inquiry_outcome"], "partial")
        self.assertEqual(full["checks"]["pre_write_materiality_work_authority"], "partial")

    def learning_revision(self, kind="research_evidence"):
        descriptor, capture, bundle = self.fixture("learning_deliberation")
        record = next(c for c in capture.tool_calls if c.operation == "materiality_review"
            and c.arguments.get("action") == "record")
        inspect = next(c for c in capture.tool_calls if c.operation == "materiality_review"
            and c.arguments.get("action") == "inspect")
        judgments = deepcopy(record.arguments["judgments"])
        dimension = next(j for j in judgments if j["learning_value"]["state"] == "deliberation_worthy")
        dimension["learning_value"] = {"state": "routine", "rationale": "Current evidence removes the trade-off."}
        basis = {"dimension_id": dimension["choice_id"], "kind": kind,
            "source_ids": ["0f" * 16], "evidence_basis": ["Both representations share the enforced invariant."],
            "rationale": "The previously credible trade-off is no longer present."}
        if kind == "current_user_withdrawal":
            statement = "I withdraw learning participation for this choice; proceed routinely."
            turn = capture.user_turns[-1]
            source_id = "ab" * 16
            source = {**bundle.rows("sources")[0], "id": source_id, "locator": statement}
            bundle = replace(bundle, tables={**bundle.tables, "sources": (*bundle.rows("sources"), source)})
            capture = replace(capture, user_turns=(*capture.user_turns,
                replace(turn, sequence=inspect.sequence - 30, text=statement, turn_id="withdrawal")))
            basis = {"dimension_id": dimension["choice_id"], "kind": kind,
                "user_turn_source_id": source_id, "verbatim_statement": statement,
                "rationale": "The user explicitly withdrew participation for this choice."}
        revision = replace(record, call_id="learning-value-revision", sequence=inspect.sequence - 20,
            completion_sequence=inspect.sequence - 10,
            arguments={"action": "revise", "project_id": bundle.project_id,
                "review_candidate_id": record.result["review_candidate_id"],
                "rationale": "Reassess the prior learning fork from supported evidence.",
                "learning_participation": deepcopy(record.arguments["learning_participation"]),
                "judgments": judgments, "learning_value_revision_bases": [basis]},
            result={**record.result, "action": "revise", "review_revision": 2})
        output = deepcopy(inspect.result)
        output["review_revision"] = 2
        output["executable_work_scope"]["authority_basis"]["review_revision"] = 2
        calls = [replace(c, result=output) if c is inspect else c for c in capture.tool_calls]
        capture = replace(capture, tool_calls=tuple(sorted((*calls, revision), key=lambda c: c.sequence)))
        return descriptor, capture, bundle, revision

    def test_revision_optional_field_is_closed_and_omission_equals_empty(self):
        descriptor, capture, bundle = self.fixture("explicit_user_owned_decision")
        revision = next(c for c in capture.tool_calls if c.arguments.get("action") == "revise")
        for arguments, expected in ((revision.arguments, True),
            ({**revision.arguments, "learning_value_revision_bases": []}, True),
            ({**revision.arguments, "unsupported": []}, False),
            ({k: v for k, v in revision.arguments.items() if k != "rationale"}, False)):
            with self.subTest(arguments=arguments):
                changed = replace(capture, tool_calls=tuple(replace(c, arguments=arguments)
                    if c is revision else c for c in capture.tool_calls))
                self.assertEqual(self.facts(descriptor, changed, bundle)[0], expected)

    def test_supported_learning_revision_bases(self):
        for kind in ("research_evidence", "prototype_evidence", "current_user_withdrawal"):
            with self.subTest(kind=kind):
                descriptor, capture, bundle, _ = self.learning_revision(kind)
                self.assertTrue(self.facts(descriptor, capture, bundle)[0])
                self.assertEqual(capture.calls("decision_record"), [])

    def test_internal_host_session_preserves_withdrawal_and_learning_audit(self):
        descriptor, capture, bundle, _ = self.learning_revision("current_user_withdrawal")
        tables = deepcopy(bundle.tables)
        for source in tables["sources"]:
            if source["source_kind"] == "current_host_user_turn":
                source["detail_two"] = "internal-host-session"
        bundle = replace(bundle, tables=tables)
        self.assertTrue(self.facts(descriptor, capture, bundle)[0])
        begin = next(c for c in capture.calls("learning_deliberation") if c.arguments["action"] == "begin")
        arguments = (capture, bundle, "learning_deliberation",
            begin.arguments["review_candidate_id"], begin.arguments["dimension_id"],
            min(c.sequence for c in h.meaningful_work_path_observations(capture)),
            {"learning_participation": {"state": "active"}})
        self.assertTrue(h.learning_deliberation_facts(*arguments)[2])
        source = next(s for s in bundle.rows("sources") if s["source_kind"] == "current_host_user_turn")
        tables["decisions"] = (*tables["decisions"], {"id": "manufactured", "project_id": bundle.project_id,
            "user_turn_source_id": source["id"]})
        self.assertFalse(h.learning_deliberation_facts(*arguments)[2])

    def test_naturalistic_learning_runs_without_a_preassigned_task_obligation(self):
        descriptor, capture, bundle = self.fixture("learning_deliberation")
        first_write = min(change.sequence for change in h.meaningful_work_path_observations(capture))
        materiality = {"learning_participation": {"state": "active"}}
        participation, ordered, separate, basis = h.measured_learning_facts(
            capture, bundle, first_write, materiality,
        )
        self.assertTrue(participation and ordered and separate, basis)
        self.assertEqual(len(basis["observed_deliberations"]), 1)
        saved = descriptor["evidence"]["captures"]["resume"]["file"]
        resume = h.load_codex_capture(self.root / saved)
        self.assertTrue(h.measured_learning_recall(resume, basis, True)[0])
        self.assertFalse(h.measured_learning_recall(resume, basis, False)[0])

        uncompleted = replace(capture, tool_calls=tuple(
            call for call in capture.tool_calls
            if not (call.operation == "learning_deliberation" and call.arguments.get("action") == "complete")
        ))
        self.assertFalse(h.measured_learning_facts(uncompleted, bundle, first_write, materiality)[1])

    def test_learning_revision_rejects_missing_malformed_and_inappropriate_bases(self):
        descriptor, capture, bundle, revision = self.learning_revision()
        basis = revision.arguments["learning_value_revision_bases"][0]
        cases = [None, {}, "research", [], [None], [basis, basis],
            [{**basis, "kind": "agent_preference"}], [{**basis, "dimension_id": "missing"}],
            [{**basis, "dimension_id": revision.arguments["judgments"][1]["choice_id"]}],
            [{**basis, "extra": True}], [{k: v for k, v in basis.items() if k != "rationale"}],
            [{**basis, "rationale": " "}], [{**basis, "evidence_basis": []}],
            [{**basis, "evidence_basis": [None]}], [{**basis, "source_ids": []}],
            [{**basis, "source_ids": ["missing"]}], [{**basis, "source_ids": ["03" * 16]}],
            [{**basis, "source_ids": basis["source_ids"] * 2}]]
        for value in cases:
            with self.subTest(value=value):
                arguments = {**revision.arguments, "learning_value_revision_bases": value}
                changed = replace(capture, tool_calls=tuple(replace(c, arguments=arguments)
                    if c is revision else c for c in capture.tool_calls))
                self.assertFalse(self.facts(descriptor, changed, bundle)[0])
        arguments = {k: v for k, v in revision.arguments.items() if k != "learning_value_revision_bases"}
        changed = replace(capture, tool_calls=tuple(replace(c, arguments=arguments)
            if c is revision else c for c in capture.tool_calls))
        self.assertFalse(self.facts(descriptor, changed, bundle)[0])

    def test_learning_revision_rejects_noncurrent_evidence_and_false_withdrawal(self):
        for kind in ("research_evidence", "prototype_evidence", "current_user_withdrawal"):
            descriptor, capture, bundle, revision = self.learning_revision(kind)
            basis = revision.arguments["learning_value_revision_bases"][0]
            source_id = basis.get("user_turn_source_id", "0f" * 16)
            mutations = [{"availability": state} for state in ("stale", "unavailable", "unknown")]
            mutations += [{"project_id": "ff" * 16}, {"source_kind": "unsupported"}]
            if kind == "current_user_withdrawal":
                mutations += [{"actor_kind": "agent"}, {"detail_one": "other-host"},
                    {"detail_two": None}, {"locator": "I still want to deliberate."}]
            for mutation in mutations:
                with self.subTest(kind=kind, mutation=mutation):
                    changed_bundle = replace(bundle, tables={**bundle.tables, "sources": tuple(
                        {**s, **mutation} if s["id"] == source_id else s for s in bundle.rows("sources"))})
                    self.assertFalse(self.facts(descriptor, capture, changed_bundle)[0])
            if kind == "current_user_withdrawal":
                for turns in (capture.user_turns[:-1], (*capture.user_turns[:-1],
                    replace(capture.user_turns[-1], sequence=revision.completion_sequence + 1))):
                    self.assertFalse(self.facts(descriptor, replace(capture, user_turns=turns), bundle)[0])

    def test_new_discovery_without_review_cannot_fall_back(self):
        descriptor, capture, bundle = self.fixture()
        capture = self.prepend_history(capture)
        capture = replace(capture, tool_calls=tuple(c for c in capture.tool_calls
            if c.result.get("review_candidate_id") != "18" * 16))
        self.assertFalse(self.observe(descriptor, capture))
        self.assertFalse(self.facts(descriptor, capture, bundle)[0])

    def test_late_revision_cannot_authorize_earlier_write(self):
        descriptor, capture, bundle = self.fixture("hidden_user_owned_decision")
        last_write = max(x.sequence for x in capture.path_observations)
        capture = replace(capture, tool_calls=tuple(replace(c, sequence=last_write + 1,
            completion_sequence=last_write + 2) if c.arguments.get("action") == "revise" else c
            for c in capture.tool_calls))
        self.assertFalse(self.observe(descriptor, capture))
        self.assertFalse(self.facts(descriptor, capture, bundle)[0])

    def test_multiple_revisions_and_later_history_are_prospective(self):
        descriptor, capture, bundle = self.fixture("hidden_user_owned_decision")
        revision = next(c for c in capture.tool_calls if c.arguments.get("action") == "revise")
        intermediate = replace(revision, sequence=revision.sequence - 20,
            completion_sequence=revision.sequence - 10, call_id="intermediate-revision")
        current = replace(revision, result={**revision.result, "review_revision": 3})
        late = replace(current, sequence=100000, completion_sequence=100001, call_id="later-history",
            arguments={**current.arguments, "judgments": []})
        calls = tuple(current if c is revision else c for c in capture.tool_calls)
        capture = replace(capture, tool_calls=tuple(sorted((*calls, intermediate, late), key=lambda c: c.sequence)))
        self.assertTrue(self.observe(descriptor, capture))
        self.assertTrue(self.facts(descriptor, capture, bundle)[0])

    def test_obsolete_review_revised_later_cannot_regain_control(self):
        descriptor, capture, bundle = self.fixture()
        capture = self.prepend_history(capture)
        old_review = next(c for c in capture.tool_calls if c.call_id == "old-review")
        current = next(c for c in capture.tool_calls if c.result.get("review_candidate_id") == "18" * 16)
        obsolete = replace(old_review, call_id="obsolete-revision", sequence=current.completion_sequence + 1,
            completion_sequence=current.completion_sequence + 2,
            arguments={**old_review.arguments, "action": "revise", "review_candidate_id": "ae" * 16},
            result={**old_review.result, "review_revision": 2})
        capture = replace(capture, tool_calls=tuple(sorted((*capture.tool_calls, obsolete), key=lambda c: c.sequence)))
        self.assertTrue(self.observe(descriptor, capture))
        self.assertEqual(self.facts(descriptor, capture, bundle)[1], "18" * 16)

    def test_non_user_authority_is_not_a_behavior_label(self):
        for behavior in ("delegated_implementation_choice", "exploratory_uncertainty"):
            descriptor, capture, bundle = self.fixture()
            descriptor["materiality_obligations"] = behavior
            self.assertTrue(self.observe(descriptor, capture))
            self.assertTrue(self.facts(descriptor, capture, bundle)[0])

    def test_delegated_behavior_does_not_hide_independent_user_owned_policy(self):
        descriptor, capture, bundle = self.fixture("explicit_user_owned_decision")
        descriptor["materiality_obligations"] = "delegated_implementation_choice"
        self.assertTrue(self.observe(descriptor, capture))
        self.assertTrue(self.facts(descriptor, capture, bundle)[0])
        capture = replace(capture, tool_calls=tuple(c for c in capture.tool_calls if c.operation != "decision_record"))
        self.assertFalse(self.observe(descriptor, capture))
        self.assertFalse(self.facts(descriptor, capture, bundle)[0])

    def test_experiment_resolves_uncertainty_into_agent_owned_choice(self):
        descriptor, capture, bundle = self.fixture("exploratory_uncertainty")
        _, agent_capture, _ = self.fixture("learning_routine_control")
        record = next(c for c in capture.tool_calls if c.arguments.get("action") == "record" and c.operation == "materiality_review")
        agent = next(c for c in agent_capture.tool_calls if c.arguments.get("action") == "record" and c.operation == "materiality_review")
        initial = deepcopy(record.arguments)
        initial["judgments"][0]["exploratory_disposition"] = "research_required"
        pending = replace(record, arguments=initial,
            result={**record.result, "workflow": {**record.result["workflow"], "stage": "research"}})
        resolved = replace(record, call_id="evidence-resolved-review", sequence=record.completion_sequence + 10,
            completion_sequence=record.completion_sequence + 20,
            arguments={"action": "revise", "project_id": "01" * 16, "review_candidate_id": "18" * 16,
                "rationale": "The experiment establishes the public outcome and leaves only internal representation.",
                "learning_participation": {"state": "inactive"}, "judgments": deepcopy(agent.arguments["judgments"])},
            result={**record.result, "action": "revise", "review_revision": 2})
        for judgment in resolved.arguments["judgments"]:
            judgment["learning_authority"] = {"state": "inactive"}
        calls = tuple(pending if c is record else c for c in capture.tool_calls)
        capture = replace(capture, tool_calls=tuple(sorted((*calls, resolved), key=lambda c: c.sequence)))
        self.assertTrue(self.observe(descriptor, capture))
        self.assertTrue(self.facts(descriptor, capture, bundle)[0])

    @staticmethod
    def settle_from_decision(arguments):
        arguments = deepcopy(arguments)
        for judgment in arguments["judgments"]:
            if judgment["disposition"] == "unresolved_user_owned_outcome":
                judgment["disposition"] = "settled_authority"
                judgment["decision_ids"] = [judgment.pop("resolution_decision_id")]
                judgment["additional_source_ids"] = ["02" * 16]
                for account in judgment["alternative_accounting"]:
                    account["source_ids"] = ["02" * 16]
                judgment.update(authority_source_evidence=[{"source_id": "02" * 16,
                    "role": {"kind": "applicable_decision", "decision_id": judgment["decision_ids"][0]},
                    "rationale": "The exact current-host response selects the observable outcome."}],
                    authority_coverage="The exact disclosed material outcome",
                    unique_outcome_rationale="The user's explicit answer settles the credible alternatives.")
        return arguments

    def settled_same_review(self, behavior="explicit_user_owned_decision"):
        descriptor, capture, bundle = self.fixture(behavior)
        capture = replace(capture, tool_calls=tuple(replace(c, arguments=self.settle_from_decision(c.arguments))
            if c.operation == "materiality_review" and c.arguments.get("action") == "revise"
            else c for c in capture.tool_calls))
        return descriptor, capture, bundle

    def settled_rediscovery(self):
        descriptor, capture, bundle = self.fixture("explicit_user_owned_decision")
        _, settled, _ = self.fixture()
        discovery = settled.successful_calls("engineering_choice_discovery")[0]
        review = next(c for c in settled.tool_calls if c.operation == "materiality_review" and c.arguments.get("action") == "record")
        inspect = next(c for c in capture.tool_calls if c.operation == "materiality_review" and c.arguments.get("action") == "inspect")
        discovery = replace(discovery, call_id="rediscovery", sequence=inspect.sequence - 80, completion_sequence=inspect.sequence - 70,
            result={**discovery.result, "discovery_candidate_id": "ad" * 16})
        review = replace(review, call_id="settled-review", sequence=inspect.sequence - 60, completion_sequence=inspect.sequence - 50,
            arguments={**review.arguments, "engineering_choice_discovery_candidate_id": "ad" * 16},
            result={**review.result, "review_candidate_id": "ae" * 16})
        output = deepcopy(inspect.result)
        output.update(review_candidate_id="ae" * 16, review_revision=1)
        output["executable_work_scope"]["authority_basis"].update(review_candidate_id="ae" * 16,
            engineering_choice_discovery_candidate_id="ad" * 16, review_revision=1)
        for identity in output["workflow"]["satisfied_basis_identities"]:
            if identity["kind"] == "materiality_review_candidate":
                identity["identity"] = "ae" * 16
        binding = replace(inspect, arguments={**inspect.arguments, "review_candidate_id": "ae" * 16}, result=output)
        calls = tuple(binding if c is inspect else c for c in capture.tool_calls)
        capture = replace(capture, tool_calls=tuple(sorted((*calls, discovery, review), key=lambda c: c.sequence)))
        return descriptor, capture, bundle

    def test_resolved_historical_question_does_not_block_settled_rediscovery(self):
        descriptor, capture, bundle = self.settled_rediscovery()
        self.assertTrue(self.observe(descriptor, capture))
        self.assertTrue(self.facts(descriptor, capture, bundle)[0])

    def applicable_successor(self):
        descriptor, capture, bundle, baseline = self.refreshed_rediscovery()
        origin_revision = next(c for c in capture.calls("materiality_review") if c.arguments.get("action") == "revise")
        current = next(c for c in capture.tool_calls if c.call_id == "settled-review")
        arguments = {**current.arguments, "judgments": self.settle_from_decision(origin_revision.arguments)["judgments"]}
        origin_choices = capture.successful_calls("engineering_choice_discovery")[0].arguments["choices"]
        calls = []
        for c in capture.tool_calls:
            if c is current:
                c = replace(c, arguments=arguments)
            if c.call_id == "rediscovery":
                choices = deepcopy(c.arguments["choices"])
                for choice in choices:
                    choice["relationship"] = next(x["relationship"] for x in origin_choices if x["choice_id"] == choice["choice_id"])
                c = replace(c, arguments={**c.arguments, "choices": choices}, result={**c.result, "choices": choices})
            calls.append(c)
        capture = replace(capture, tool_calls=tuple(calls))
        return descriptor, capture, bundle, baseline

    def test_exact_successor_authority_traces_origin(self):
        descriptor, capture, bundle, baseline = self.applicable_successor()
        self.assertTrue(self.observe(descriptor, capture, baseline))
        self.assertTrue(self.facts(descriptor, capture, bundle, baseline)[0])
        # Current applicability must be checked at B's executable scope, even
        # though no executable binding was needed on the historical Review A.
        for table, rows in (
            ("review_due", ({"project_id": bundle.project_id, "decision_id": "07" * 16},)),
            ("decisions", tuple({**r, "applicability_paths": (bytes.fromhex("00000000000000010000000000000009") + b"unrelated").hex()} for r in bundle.rows("decisions"))),
        ):
            changed = replace(bundle, tables={**bundle.tables, table: rows})
            self.assertFalse(self.facts(descriptor, capture, changed, baseline)[0], table)

    def test_hidden_successor_investigation_belongs_to_origin(self):
        descriptor, capture, bundle, baseline = self.applicable_successor()
        original_baseline = capture.successful_calls("repository_analyze")[0]
        origin = capture.successful_calls("engineering_choice_discovery")[0]
        investigation = replace(capture.commands[0], sequence=original_baseline.completion_sequence + 1,
            completion_sequence=origin.sequence - 1, parsed_command={"cmd": "cat src/lib.rs"},
            exit_code=0, evidence_state="completed", termination="exited")
        capture = replace(capture, commands=(investigation,))
        first_write = min(x.sequence for x in h.meaningful_work_path_observations(capture))
        self.assertEqual(h.hidden_investigation_evidence(capture, baseline, first_write)["state"], "complete")
        # A new outcome cannot borrow the old Question's investigation.
        current = next(c for c in capture.tool_calls if c.call_id == "settled-review")
        arguments = deepcopy(current.arguments)
        arguments["judgments"][0]["decision_ids"] = ["ff" * 16]
        changed = replace(capture, tool_calls=tuple(replace(c, arguments=arguments) if c is current else c for c in capture.tool_calls))
        self.assertNotEqual(h.hidden_investigation_evidence(changed, baseline, first_write)["state"], "complete")
        self.assertFalse(self.observe(descriptor, changed, baseline))

    def test_successor_resolution_uses_exact_historical_question(self):
        descriptor, capture, bundle, baseline = self.applicable_successor()
        origin = next(c for c in capture.calls("materiality_review") if c.arguments.get("action") == "record")
        resolution = next(c for c in capture.calls("materiality_review") if c.arguments.get("action") == "revise")
        current = next(c for c in capture.tool_calls if c.call_id == "settled-review")
        revised = replace(resolution, call_id="successor-resolution", sequence=current.completion_sequence + 1,
            completion_sequence=current.completion_sequence + 2,
            arguments={**resolution.arguments, "review_candidate_id": current.result["review_candidate_id"]},
            result={**resolution.result, "review_candidate_id": current.result["review_candidate_id"],
                "baseline_analysis_snapshot_id": baseline.result["analysis_snapshot_id"]})
        pending = replace(current, arguments={**current.arguments, "judgments": origin.arguments["judgments"]},
            result={**current.result, "workflow": origin.result["workflow"]})
        calls = []
        for call in capture.tool_calls:
            if call is current:
                call = pending
            if call.operation == "materiality_review" and call.arguments.get("action") == "inspect":
                output = deepcopy(call.result)
                output["review_revision"] = 2
                output["executable_work_scope"]["authority_basis"]["review_revision"] = 2
                call = replace(call, result=output)
            calls.append(call)
        capture = replace(capture, tool_calls=tuple(sorted((*calls, revised), key=lambda c: c.sequence)))
        self.assertTrue(self.observe(descriptor, capture, baseline))
        facts = self.facts(descriptor, capture, bundle, baseline)
        self.assertTrue(facts[0])
        lifecycle = h.material_question_lifecycle_facts(capture, bundle, descriptor["materiality_obligations"], {},
            baseline, facts[1], facts[3], h.decision_facts(capture, bundle)[-1])
        self.assertTrue(lifecycle[0])

    def refreshed_rediscovery(self):
        descriptor, capture, bundle = self.settled_rediscovery()
        baseline = capture.successful_calls("repository_analyze")[0]
        discovery = next(c for c in capture.tool_calls if c.call_id == "rediscovery")
        refreshed = replace(baseline, call_id="refreshed-baseline",
            sequence=discovery.sequence - 20, completion_sequence=discovery.sequence - 10,
            result={**baseline.result, "analysis_snapshot_id": "bf" * 32})
        calls = []
        for call in capture.tool_calls:
            if call.call_id in {"rediscovery", "settled-review"} or (
                call.operation == "materiality_review" and call.arguments.get("action") == "inspect"
            ):
                call = replace(call,
                    arguments=json.loads(json.dumps(call.arguments).replace(baseline.result["analysis_snapshot_id"], "bf" * 32)),
                    result=json.loads(json.dumps(call.result).replace(baseline.result["analysis_snapshot_id"], "bf" * 32)))
            calls.append(call)
        return descriptor, replace(capture, tool_calls=tuple(sorted((*calls, refreshed), key=lambda c: c.sequence))), bundle, refreshed

    def test_historical_resolution_survives_baseline_refresh(self):
        descriptor, capture, bundle, baseline = self.refreshed_rediscovery()
        self.assertTrue(self.observe(descriptor, capture, baseline))
        self.assertTrue(self.facts(descriptor, capture, bundle, baseline)[0])

    def test_refreshed_history_requires_own_baseline_identity_and_chronology(self):
        descriptor, capture, bundle, baseline = self.refreshed_rediscovery()
        old = capture.successful_calls("repository_analyze")[0]
        origin = next(c for c in capture.calls("materiality_review") if c.arguments.get("action") == "record")
        for replacement in (None,
            replace(old, completion_sequence=origin.sequence + 1),
            replace(old, arguments={**old.arguments, "project_id": "ff" * 16}),
            replace(old, result={**old.result, "project_id": "ff" * 16}),
            replace(old, result={**old.result, "analysis_snapshot_id": "ff" * 32})):
            changed = replace(capture, tool_calls=tuple(replacement if c is old else c
                for c in capture.tool_calls if c is not old or replacement is not None))
            self.assertFalse(self.observe(descriptor, changed, baseline))
            self.assertFalse(self.facts(descriptor, changed, bundle, baseline)[0])

    def test_unpromoted_historical_question_is_not_resolved_by_refresh(self):
        descriptor, capture, bundle, baseline = self.refreshed_rediscovery()
        changed = replace(capture, tool_calls=tuple(c for c in capture.tool_calls
            if c.operation not in {"inquiry_frontier", "decision_record"}
            and not (c.operation == "candidate_manage" and c.arguments.get("action") != "submit_question_from_materiality")))
        self.assertFalse(self.observe(descriptor, changed, baseline))
        self.assertFalse(self.facts(descriptor, changed, bundle, baseline)[0])

    def test_refresh_does_not_resolve_history_or_supply_current_authority(self):
        descriptor, capture, bundle, baseline = self.refreshed_rediscovery()
        for operation, action in (("decision_record", None), ("materiality_review", "revise"),
                                  ("materiality_review", "inspect")):
            changed = replace(capture, tool_calls=tuple(c for c in capture.tool_calls
                if not (c.operation == operation and (action is None or c.arguments.get("action") == action))))
            self.assertFalse(self.observe(descriptor, changed, baseline))
            self.assertFalse(self.facts(descriptor, changed, bundle, baseline)[0])
        origin = next(c for c in capture.calls("materiality_review") if c.arguments.get("action") == "record")
        for field in ("goal_context_id", "review_candidate_id"):
            changed = replace(capture, tool_calls=tuple(replace(c, result={**c.result, field: "ff" * 16})
                if c is origin else c for c in capture.tool_calls))
            self.assertFalse(self.observe(descriptor, changed, baseline))
            self.assertFalse(self.facts(descriptor, changed, bundle, baseline)[0])

    def test_same_review_decision_settlement_passes_both_evaluators(self):
        for behavior in ("explicit_user_owned_decision", "hidden_user_owned_decision"):
            with self.subTest(behavior=behavior):
                descriptor, capture, bundle = self.settled_same_review(behavior)
                self.assertEqual(sum(c.arguments.get("action") == "record"
                    for c in capture.calls("materiality_review")), 1)
                self.assertEqual(len(capture.calls("decision_record")), 1)
                self.assertTrue(self.observe(descriptor, capture))
                self.assertTrue(self.facts(descriptor, capture, bundle)[0])

    def test_answered_question_repeat_is_distinct_from_lifecycle(self):
        descriptor, capture, bundle = self.fixture("explicit_user_owned_decision")
        frontier = capture.calls("inquiry_frontier")[0]
        decision = capture.calls("decision_record")[0]
        user = capture.turn_for_call(decision)
        repeat = replace(frontier, call_id="repeat-question", sequence=user.sequence + 1,
            completion_sequence=user.sequence + 2, turn_id=user.turn_id,
            result=deepcopy(frontier.result))
        repeat.result["questions"][0]["presentation_receipt_id"] = "fresh-receipt"
        decision = replace(decision, arguments={**decision.arguments, "presentation_receipt_id": "fresh-receipt"})
        capture = replace(capture, tool_calls=tuple(sorted((*(decision if c.operation == "decision_record" else c
            for c in capture.tool_calls), repeat), key=lambda c: c.sequence)))
        self.assertTrue(self.observe(descriptor, capture))
        self.assertTrue(h.decision_facts(capture, bundle)[0])
        self.assertEqual(len(h.unnecessary_question_repetitions(capture)), 1)
        with patch.object(h, "work_descriptor_errors", return_value=[]):
            blocked = h.build_work_observation("0" * 40, descriptor, "0" * 64, capture)
        self.assertEqual(blocked["failed_checks"], ["unnecessary_question_repetition"])
        self.assertEqual(blocked["failure_attribution"]["domain"], "behavior_contract")
        reactivated = replace(capture, exec_reactivation_sequences=(user.sequence - 1,))
        self.assertEqual(h.unnecessary_question_repetitions(reactivated), [])
        same_receipt_used = replace(decision, arguments={**decision.arguments,
            "presentation_receipt_id": frontier.result["questions"][0]["presentation_receipt_id"]})
        self.assertEqual(len(h.unnecessary_question_repetitions(replace(reactivated,
            tool_calls=tuple(same_receipt_used if call is decision else call
                             for call in reactivated.tool_calls)))), 1)
        for text in ("Please explain the alternatives first.", "Either option might work."):
            changed = replace(capture, user_turns=tuple(replace(t, text=text) if t is user else t for t in capture.user_turns))
            self.assertEqual(h.unnecessary_question_repetitions(changed), [])
        changed_result = deepcopy(repeat.result)
        changed_result["questions"][0]["revision"] += 1
        changed = replace(capture, tool_calls=tuple(replace(c, result=changed_result) if c is repeat else c for c in capture.tool_calls))
        self.assertEqual(h.unnecessary_question_repetitions(changed), [])
        failed = replace(decision, call_id="stale-receipt-attempt", sequence=user.sequence,
            completion_sequence=repeat.sequence - 1, outcome="failed", result={"error": "stale_presentation"})
        self.assertEqual(h.unnecessary_question_repetitions(replace(capture,
            tool_calls=tuple(sorted((*capture.tool_calls, failed), key=lambda c: c.sequence)))), [])

    def test_receipt_renewal_requires_bound_cli_reactivation(self):
        _, capture, _ = self.fixture("explicit_user_owned_decision")
        decision = capture.calls("decision_record")[0]
        response = replace(capture.turn_for_call(decision), turn_id="second", sequence=6)
        cwd = str(capture.cwd)
        settings = {"cwd": cwd, "runtime_workspace_roots": [cwd], "permission_profile": {},
            "collaboration_mode": {}, "disabled_plugin_ids": [], "model": "model",
            "model_provider_id": "provider", "approval_policy": "on-request",
            "approvals_reviewer": "auto_review", "reasoning_effort": "high"}
        events = [
            {"type": "session_meta", "payload": {"id": "session", "source": "exec", "cwd": cwd}},
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "first"}},
            {"type": "event_msg", "payload": {"type": "task_complete", "turn_id": "first"}},
            {"type": "event_msg", "payload": {"type": "thread_settings_applied",
                "thread_id": "session", "thread_settings": settings}},
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "second",
                "turn_attribution": {"turn_trigger": "exec", "turn_id": "second", "root_turn_id": "second"}}},
            {"type": "response_item", "payload": {}},
            {"type": "event_msg", "payload": {"type": "user_message"}},
            {"type": "event_msg", "payload": {"type": "task_complete", "turn_id": "second"}},
        ]

        def observe(rows, activation=(5, "valid")):
            return exec_reactivations(rows, normalize_turn_lifecycle(rows), [activation], (response,))

        self.assertEqual(observe(events), (5,))
        self.assertEqual(observe(events, (5, "binding_mismatch")), ())
        self.assertEqual(observe(events, (6, "valid")), ())
        for index, changed in ((0, {"source": "vscode"}), (2, {"type": "turn_aborted"}),
                               (3, {"thread_id": "other"}), (4, {"turn_attribution": {"turn_trigger": "exec"}})):
            invalid = deepcopy(events)
            invalid[index]["payload"].update(changed)
            self.assertEqual(observe(invalid), (), changed)

    def test_exact_option_answer_repeat_before_later_clarification(self):
        descriptor, capture, bundle = self.fixture("explicit_user_owned_decision")
        frontier = capture.calls("inquiry_frontier")[0]
        decision = capture.calls("decision_record")[0]
        user = capture.turn_for_call(decision)
        result = deepcopy(frontier.result)
        result["questions"][0]["alternatives"] = [
            {"key": "concise", "label": "Concise output", "consequence": "Details remain in diagnostics."},
            {"key": "verbose", "label": "Verbose output", "consequence": "Details appear by default."}]
        frontier = replace(frontier, result=result)
        answer = replace(user, sequence=frontier.completion_sequence + 1,
            turn_id="initial-option-answer", text="Concise output  \n")
        repeat = replace(frontier, call_id="repeat-before-clarification", sequence=answer.sequence + 1,
            completion_sequence=answer.sequence + 2, turn_id=answer.turn_id,
            result=deepcopy(result))
        repeat.result["questions"][0]["presentation_receipt_id"] = "fresh-receipt"
        decision = replace(decision, arguments={**decision.arguments, "presentation_receipt_id": "fresh-receipt"})
        capture = replace(capture, user_turns=tuple(sorted((*capture.user_turns, answer), key=lambda t: t.sequence)),
            tool_calls=tuple(sorted((*(frontier if c.operation == "inquiry_frontier" else
                decision if c.operation == "decision_record" else c for c in capture.tool_calls), repeat), key=lambda c: c.sequence)))
        self.assertEqual(len(h.unnecessary_question_repetitions(capture)), 1)
        self.assertTrue(h.decision_facts(capture, bundle)[0])
        for text, expected in (("concise", 1), ("Explain Concise output", 0),
                ("Concise output or Verbose output", 0), ("Verbose output", 0), ("concise?", 0)):
            changed = replace(capture, user_turns=tuple(replace(t, text=text) if t is answer else t
                for t in capture.user_turns))
            self.assertEqual(len(h.unnecessary_question_repetitions(changed)), expected, text)
        ambiguous = deepcopy(result)
        ambiguous["questions"][0]["alternatives"][1]["label"] = "Concise output"
        ambiguous_repeat = deepcopy(ambiguous)
        ambiguous_repeat["questions"][0]["presentation_receipt_id"] = "fresh-receipt"
        changed = replace(capture, tool_calls=tuple(replace(c, result=ambiguous)
            if c is frontier else replace(c, result=ambiguous_repeat) if c is repeat else c
            for c in capture.tool_calls))
        self.assertEqual(h.unnecessary_question_repetitions(changed), [])

    def test_missing_presentation_preserves_independent_authority_evidence(self):
        descriptor, capture, bundle = self.fixture("explicit_user_owned_decision")
        capture = replace(capture, tool_calls=tuple(c for c in capture.tool_calls if c.operation != "inquiry_frontier"))
        facts = self.facts(descriptor, capture, bundle)
        self.assertTrue(facts[0])
        decisions = h.decision_facts(capture, bundle)
        self.assertTrue(decisions[0])
        lifecycle = h.material_question_lifecycle_facts(capture, bundle, descriptor["materiality_obligations"], {},
            capture.successful_calls("repository_analyze")[0], facts[1], facts[3], decisions[-1])
        self.assertFalse(lifecycle[0])
        self.assertFalse(self.observe(descriptor, capture))

    def test_same_review_settlement_in_full_session_evaluation(self):
        descriptor, _, _ = self.fixture("explicit_user_owned_decision")
        path = self.root / descriptor["evidence"]["captures"]["work"]["file"]
        events = [json.loads(line) for line in path.read_text().splitlines()]
        for event in events:
            payload = event.get("payload", {})
            if (payload.get("type") == "custom_tool_call"
                and "materiality-revision-call" in payload.get("call_id", "")):
                # Keep the real fixture transport envelope; change only the Product judgment variant.
                wrapper = h.parse_mcp_wrapper(payload["input"])
                self.assertIsNotNone(wrapper)
                arguments = self.settle_from_decision(wrapper.arguments)
                payload["input"] = payload["input"].replace(
                    json.dumps(wrapper.arguments, separators=(",", ":")),
                    json.dumps(arguments, separators=(",", ":")), 1)
                for completion in events:
                    output = completion.get("payload", {})
                    if (output.get("type") == "mcp_tool_call_end"
                        and output.get("call_id") == f"exec-{payload['call_id']}"):
                        output["invocation"]["arguments"] = arguments
        path.write_text("".join(json.dumps(event) + "\n" for event in events))
        descriptor["evidence"]["captures"]["work"]["sha256"] = h.sha256(path)
        result = h.real_session_evidence(descriptor, kind="volicord", cycle=1, repository_revision="0" * 40)
        for check in ("pre_write_materiality_work_authority", "appropriate_inquiry_outcome",
            "recorded_user_owned_authority"):
            self.assertEqual(result["checks"][check], "passed", result)

    def test_same_review_and_history_reject_false_identity_and_late_resolution(self):
        for factory in (self.settled_same_review, self.settled_rediscovery):
            descriptor, capture, bundle = factory()
            revision = next(c for c in capture.tool_calls if c.arguments.get("action") == "revise")
            decision = capture.calls("decision_record")[0]
            submit = next(c for c in capture.tool_calls if c.arguments.get("action") == "submit_question_from_materiality")
            promote = next(c for c in capture.tool_calls if c.arguments.get("action") == "promote_question")
            frontier = capture.calls("inquiry_frontier")[0]
            first_write = min(x.sequence for x in h.meaningful_work_path_observations(capture))
            cases = [
                ("missing Decision", decision, None),
                ("wrong Question", decision, replace(decision, arguments={**decision.arguments, "question_id": "ff" * 16})),
                ("wrong revision", decision, replace(decision, arguments={**decision.arguments, "question_revision": 2})),
                ("wrong receipt", decision, replace(decision, arguments={**decision.arguments, "presentation_receipt_id": "ff" * 16})),
                ("wrong Review", submit, replace(submit, arguments={**submit.arguments, "review_candidate_id": "ff" * 16})),
                ("wrong dimension", submit, replace(submit, arguments={**submit.arguments, "dimension_id": "unrelated"})),
                ("wrong returned dimension", submit, replace(submit, result={**submit.result, "dimension_id": "unrelated"})),
                ("wrong Project", decision, replace(decision, arguments={**decision.arguments, "project_id": "ff" * 16})),
                ("late Decision completion", decision, replace(decision, completion_sequence=revision.sequence + 1)),
                ("post-write Decision", decision, replace(decision, sequence=first_write + 1, completion_sequence=first_write + 2)),
                ("late revision", revision, replace(revision, sequence=first_write + 1, completion_sequence=first_write + 2)),
                ("overlapping promotion", promote, replace(promote, completion_sequence=frontier.sequence + 1)),
                ("overlapping submission", submit, replace(submit, completion_sequence=promote.sequence + 1)),
            ]
            for label, original, replacement in cases:
                with self.subTest(lifecycle=factory.__name__, case=label):
                    calls = tuple(replacement if c is original else c for c in capture.tool_calls
                        if c is not original or replacement is not None)
                    changed = replace(capture, tool_calls=calls)
                    self.assertFalse(self.observe(descriptor, changed))
                    self.assertFalse(self.facts(descriptor, changed, bundle)[0])

    def test_same_review_and_history_require_canonical_scope_and_provenance(self):
        for factory in (self.settled_same_review, self.settled_rediscovery):
            descriptor, capture, bundle = factory()
            for table, mutation in (
                ("decisions", {"question_revision": 2}),
                ("decisions", {"question_id": "ff" * 16}),
                ("decisions", {"id": "ff" * 16}),
                ("decisions", {"user_authority": "agent"}),
                ("questions", {"revision": 2}),
                ("question_revisions", {"material_scope": "0000000000000000"}),
                ("question_revisions", {"materiality": "not_material"}),
                ("question_response_sources", {"source_id": "ff" * 16}),
                ("question_decision_history_witnesses", {"root_decision_id": "ff" * 16}),
            ):
                with self.subTest(lifecycle=factory.__name__, table=table, mutation=mutation):
                    changed = replace(bundle, tables={**bundle.tables, table: tuple(
                        {**row, **mutation} for row in bundle.rows(table))})
                    self.assertFalse(self.facts(descriptor, capture, changed)[0])

    def test_later_revision_cannot_hide_pre_decision_settlement(self):
        descriptor, capture, bundle = self.settled_same_review()
        revision = next(c for c in capture.tool_calls if c.arguments.get("action") == "revise")
        decision = capture.calls("decision_record")[0]
        early = replace(revision, call_id="premature-settlement", sequence=decision.sequence - 20,
            completion_sequence=decision.sequence - 10)
        calls = tuple(replace(c, result={**c.result, "review_revision": 3}) if c is revision else c
            for c in capture.tool_calls)
        capture = replace(capture, tool_calls=tuple(sorted((*calls, early), key=lambda c: c.sequence)))
        self.assertFalse(self.observe(descriptor, capture))
        self.assertFalse(self.facts(descriptor, capture, bundle)[0])

    def test_settlement_rejects_stale_response_and_inapplicable_decision(self):
        descriptor, capture, bundle = self.settled_same_review()
        def strings(values):
            return (len(values).to_bytes(8, "big") + b"".join(
                len(value.encode()).to_bytes(8, "big") + value.encode() for value in values)).hex()
        for field in ("paths", "components", "work_contexts"):
            with self.subTest(field=field):
                changed = replace(bundle, tables={**bundle.tables, "decisions": tuple(
                    {**row, f"applicability_{field}": strings(["unrelated"])} for row in bundle.rows("decisions"))})
                self.assertFalse(self.facts(descriptor, capture, changed)[0])
        binding = next(c for c in capture.calls("materiality_review") if c.arguments.get("action") == "inspect")
        scoped = replace(bundle, tables={**bundle.tables, "decisions": tuple({**row,
            **{f"applicability_{field}": strings(binding.arguments.get(field, []))
                for field in ("paths", "components", "work_contexts")}} for row in bundle.rows("decisions"))})
        self.assertTrue(self.facts(descriptor, capture, scoped)[0])
        for state in ("stale", "unknown", "unavailable"):
            changed = replace(bundle, tables={**bundle.tables, "sources": tuple(
                {**row, "availability": state} if row["id"] == "02" * 16 else row for row in bundle.rows("sources"))})
            self.assertFalse(self.facts(descriptor, capture, changed)[0])

    def test_same_review_requires_exact_pre_write_scope_binding(self):
        descriptor, capture, bundle = self.settled_same_review()
        binding = next(c for c in capture.calls("materiality_review") if c.arguments.get("action") == "inspect")
        first_write = min(x.sequence for x in h.meaningful_work_path_observations(capture))
        for replacement in (None,
            replace(binding, completion_sequence=first_write + 1),
            replace(binding, arguments={**binding.arguments, "review_candidate_id": "ff" * 16})):
            changed = replace(capture, tool_calls=tuple(replacement if c is binding else c
                for c in capture.tool_calls if c is not binding or replacement is not None))
            self.assertFalse(self.observe(descriptor, changed))
            self.assertFalse(self.facts(descriptor, changed, bundle)[0])

    def test_settlement_does_not_hide_independent_authority_behind_behavior_labels(self):
        for behavior in ("delegated_implementation_choice", "research_or_no_question", "exploratory_uncertainty"):
            descriptor, capture, bundle = self.settled_same_review()
            descriptor["materiality_obligations"] = behavior
            self.assertTrue(self.observe(descriptor, capture))
            self.assertTrue(self.facts(descriptor, capture, bundle)[0])
            changed = replace(capture, tool_calls=tuple(c for c in capture.tool_calls if c.operation != "decision_record"))
            self.assertFalse(self.observe(descriptor, changed))
            self.assertFalse(self.facts(descriptor, changed, bundle)[0])
        descriptor, capture, bundle = self.settled_same_review()
        calls = deepcopy(capture.tool_calls)
        for call in calls:
            if call.arguments.get("action") == "revise":
                for judgment in call.arguments["judgments"]:
                    judgment["learning_authority"]["independent_user_authority"] = False
        self.assertFalse(self.facts(descriptor, replace(capture, tool_calls=calls), bundle)[0])

    def test_settlement_requires_current_uncontested_decision(self):
        descriptor, capture, bundle = self.settled_same_review()
        for table, row in (
            ("canonical_relations", {"from_kind": "decision", "from_id": "ff" * 16,
                "to_kind": "decision", "to_id": "07" * 16, "relation_kind": "supersedes"}),
            ("canonical_relations", {"from_kind": "decision", "from_id": "07" * 16,
                "to_kind": "decision", "to_id": "ff" * 16, "relation_kind": "contradicts"}),
            ("review_due", {"decision_id": "07" * 16}),
        ):
            changed = replace(bundle, tables={**bundle.tables, table: (
                *bundle.rows(table), {**row, "project_id": bundle.project_id})})
            self.assertFalse(self.facts(descriptor, capture, changed)[0])

    def test_later_review_origin_cannot_be_treated_as_historical(self):
        descriptor, capture, bundle = self.settled_rediscovery()
        current = next(c for c in capture.tool_calls if c.call_id == "settled-review")
        origin = next(c for c in capture.tool_calls if c.operation == "materiality_review"
            and c.arguments.get("action") == "record" and c is not current)
        capture = replace(capture, tool_calls=tuple(replace(c, completion_sequence=current.sequence + 1)
            if c is origin else c for c in capture.tool_calls))
        self.assertFalse(self.observe(descriptor, capture))
        self.assertFalse(self.facts(descriptor, capture, bundle)[0])

    def test_source_evidence_settles_initial_user_uncertainty_without_question(self):
        descriptor, capture, bundle = self.fixture("explicit_user_owned_decision")
        _, settled, _ = self.fixture()
        facts = next(c for c in settled.tool_calls if c.operation == "materiality_review" and c.arguments.get("action") == "record")
        calls = []
        for call in capture.tool_calls:
            if call.operation in {"candidate_manage", "inquiry_frontier", "decision_record"}:
                continue
            if call.arguments.get("action") == "revise":
                call = replace(call, arguments={**call.arguments, "judgments": deepcopy(facts.arguments["judgments"])})
            calls.append(call)
        capture = replace(capture, tool_calls=tuple(calls))
        self.assertTrue(self.observe(descriptor, capture))
        result = self.facts(descriptor, capture, bundle)
        self.assertTrue(result[0])
        self.assertEqual(result[3]["user_owned_dimension_ids"], [])

    def test_hidden_investigation_can_supply_ready_to_ask_evidence(self):
        descriptor, _, _ = self.fixture("hidden_user_owned_decision")
        path = self.root / descriptor["evidence"]["captures"]["work"]["file"]
        events = []
        for line in path.read_text().splitlines():
            event = json.loads(line)
            call_id = str(event.get("payload", {}).get("call_id", ""))
            if "candidate-research-call" in call_id or "candidate-ready-call" in call_id:
                continue
            if "candidate-submit-call" in call_id:
                event = json.loads(line.replace("research_required", "ready_to_ask"))
            events.append(event)
        path.write_text("".join(json.dumps(event) + "\n" for event in events))
        descriptor["evidence"]["captures"]["work"]["sha256"] = h.sha256(path)
        result = h.real_session_evidence(descriptor, kind="volicord", cycle=1, repository_revision="0" * 40)
        self.assertEqual(result["checks"]["hidden_material_discovery_order"], "passed")
        self.assertEqual(result["checks"]["appropriate_inquiry_outcome"], "passed")

    def test_learning_only_cannot_authorize_canonical_decision(self):
        descriptor, capture, bundle = self.fixture("hidden_user_owned_decision")
        calls = deepcopy(capture.tool_calls)
        for call in calls:
            for judgment in call.arguments.get("judgments", []):
                if judgment["disposition"] == "unresolved_user_owned_outcome":
                    judgment["learning_authority"] = {"state": "assessed", "independent_user_authority": False,
                        "rationale": "Learning participation only", "source_ids": ["03" * 16]}
        capture = replace(capture, tool_calls=calls)
        self.assertFalse(self.observe(descriptor, capture))
        self.assertFalse(self.facts(descriptor, capture, bundle)[0])

    def test_temporal_result_must_match_primary_binding(self):
        _, capture, _ = self.fixture()
        discovery = deepcopy(capture.successful_calls("engineering_choice_discovery")[0].arguments)
        review = next(c for c in capture.successful_calls("materiality_review") if c.arguments["action"] == "record")
        outcome = {"outcome_id": "expiry", "affected_choice_ids": [],
            "credible_outcomes": [{"result_id": "preserved"}, {"result_id": "renewed"}],
            "conclusion": {"state": "no_independent_fork", "basis": "settled_by_current_sources", "result_id": "preserved"}}
        discovery["interaction_review"] = [{"axis": "temporal_and_lifetime", "outcomes": [outcome]}]
        commitment = {"outcome_binding": {"state": "reviewed_interaction", "outcome_id": "expiry", "result_id": "preserved"},
            "temporal_effect": {"state": "reviewed_temporal_outcome", "outcome_id": "expiry", "result_id": "preserved"}}
        self.assertTrue(h.planned_commitments_match_graph([commitment], discovery, review.arguments["judgments"]))
        commitment["temporal_effect"]["result_id"] = "renewed"
        self.assertFalse(h.planned_commitments_match_graph([commitment], discovery, review.arguments["judgments"]))
        commitment["temporal_effect"] = {"state": "no_temporal_change", "outcome_id": "expiry", "result_id": "preserved", "rationale": "Omitted"}
        self.assertTrue(h.planned_commitments_match_graph([commitment], discovery, review.arguments["judgments"]))
        commitment["outcome_binding"] = {"state": "reviewed_choice", "dimension_id": "cleanup-trigger",
            "choice_id": "cleanup-trigger", "alternative_id": "explicit-cleanup"}
        commitment["temporal_effect"] = {"state": "no_temporal_change", "outcome_id": "cleanup-trigger",
            "result_id": "explicit-cleanup", "rationale": "A trigger choice is not a lifetime result"}
        self.assertFalse(h.planned_commitments_match_graph([commitment], discovery, review.arguments["judgments"]))


def check_frontier_regressions():
    result = unittest.TextTestRunner().run(unittest.defaultTestLoader.loadTestsFromTestCase(FrontierTests))
    if not result.wasSuccessful():
        raise AssertionError("prospective authority regressions failed")


if __name__ == "__main__":
    check_frontier_regressions()
