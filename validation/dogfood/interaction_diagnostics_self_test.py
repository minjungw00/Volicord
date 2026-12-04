"""Raw-derived interaction facts; synthetic fixtures never qualify replacement."""
from harness_test_fixtures import real_session_fixture
import copy
from dataclasses import replace
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import harness as h
import interaction_diagnostics as diagnostics
import machine_findings as machine


class InteractionDiagnosticTests(unittest.TestCase):
    def observed(self, path, behavior, intent, label="A"):
        descriptor = real_session_fixture("volicord", label, "ab" * 20, path,
            materiality_obligations=behavior)
        descriptor["workload_intent"] = intent
        descriptor["learning_collaboration_statement"] = descriptor["work_user_task"] if intent == "learning_collaborative" else None
        work = h.load_codex_capture(path / f"volicord-{label}-work-events.jsonl")
        resume = h.load_codex_capture(path / f"volicord-{label}-resume-events.jsonl")
        bundle = h.load_canonical_bundle(path / f"volicord-{label}-context.bundle.json")
        return descriptor, work, resume, bundle

    @staticmethod
    def append_response(capture, call, answer):
        previous_turn = capture.user_turns[-1]
        sequence = max(previous_turn.sequence, *(c.completion_sequence for c in capture.tool_calls)) + 1
        turn = replace(previous_turn, sequence=sequence, text=answer,
            user_turn_id="resumed-response")
        response = replace(call, sequence=sequence + 1, completion_sequence=sequence + 2,
            turn_id=turn.turn_id, call_id="resumed-" + call.call_id,
            arguments={**call.arguments, "user_turn": answer})
        return replace(capture, user_turns=(*capture.user_turns, turn),
            tool_calls=(*capture.tool_calls, response))

    def test_learning_intent_reports_actual_participation_and_resume(self):
        with tempfile.TemporaryDirectory() as directory:
            args = self.observed(Path(directory), "learning_deliberation", "learning_collaborative")
            result = diagnostics.work_summary(*args)
            self.assertGreater(result["counts"]["user_turn_count"], 2)
            self.assertGreater(result["counts"]["learning_deliberation_call_count"], 0)
            self.assertGreater(result["counts"]["current_host_response_count"], 0)
            self.assertEqual(result["counts"]["fresh_resume_count"], 1)
            self.assertGreater(result["counts"]["recall_call_count"], 0)
            self.assertEqual(result["counts"]["canonical_decision_count"], 0)
            self.assertTrue(result["frozen_learning_request_present"])
            self.assertTrue(any(p["state"] == "active" and p["verbatim_statement_in_first_task"]
                for s in result["sessions"] for p in s["learning_participation_observations"]))

    def test_question_activity_is_factual_even_in_routine_work(self):
        with tempfile.TemporaryDirectory() as directory:
            result = diagnostics.work_summary(*self.observed(Path(directory), "explicit_user_owned_decision", "routine_bounded"))
            self.assertEqual(result["counts"]["question_candidate_count"], 1)
            self.assertEqual(result["counts"]["promoted_question_count"], 1)
            self.assertEqual(result["counts"]["canonical_decision_count"], 1)
            self.assertGreater(result["counts"]["current_host_response_count"], 0)
            self.assertNotIn("status", result)

    def test_naturalistic_decision_provenance_uses_observed_response(self):
        with tempfile.TemporaryDirectory() as directory:
            descriptor, _, _, bundle = self.observed(
                Path(directory), "explicit_user_owned_decision", "decision_rich", "B")
            for key in ("materiality_obligations", "evaluation_basis", "behavior_review"):
                descriptor.pop(key, None)
            descriptor.update(contract="naturalistic-observation-1", evidence_purpose="naturalistic",
                fresh_resume_user_task=None)
            descriptor["evidence"]["captures"].pop("resume", None)
            options = {"kind": "volicord", "cycle": "B", "repository_revision": "ab" * 20}
            admitted = h.real_session_evidence(descriptor, **options)
            self.assertEqual(admitted["checks"]["decision_provenance_when_required"], "passed")
            self.assertEqual(admitted["machine_facts"]["recorded_decision_integrity"]["status"], "confirmed_pass")

            decision, = bundle.rows("decisions")
            invalid = replace(bundle, tables={**bundle.tables,
                "decisions": ({**decision, "user_turn_source_id": "ef" * 16},)})
            with patch.object(h, "parse_canonical_bundle", return_value=invalid):
                rejected = h.real_session_evidence(descriptor, **options)
            self.assertEqual(rejected["checks"]["decision_provenance_when_required"], "failed")
            self.assertEqual(rejected["machine_facts"]["recorded_decision_integrity"]["status"],
                "confirmed_violation")

    def test_recorded_decision_integrity_covers_fresh_resume_without_crediting_start_authority(self):
        with tempfile.TemporaryDirectory() as directory:
            descriptor, work, resume, bundle = self.observed(
                Path(directory), "explicit_user_owned_decision", "learning_collaborative")
            for key in ("materiality_obligations", "evaluation_basis", "behavior_review", "work_scope"):
                descriptor.pop(key)
            descriptor.update(contract="naturalistic-observation-1", evidence_purpose="naturalistic")
            options = {"kind": "volicord", "cycle": "A", "repository_revision": "ab" * 20}
            call, = work.successful_calls("decision_record")
            decision, = bundle.rows("decisions")
            work_without_decision = replace(work, tool_calls=tuple(c for c in work.tool_calls if c != call))
            valid_resume = self.append_response(resume, call, call.arguments["user_turn"])
            unbound_resume = self.append_response(resume, call,
                "[delegated_test_operator]\r\n" + call.arguments["user_turn"])
            incomplete_resume = replace(resume, evidence_transport_issues=(h.EvidenceTransportIssue(
                resume.user_turns[-1].sequence + 1, resume.user_turns[-1].turn_id, "incomplete-decision",
                "volicord", "decision_record", "malformed_mcp_completion"),))
            self.assertTrue(h.decision_facts(valid_resume, bundle)[0])

            for name, initial, resumed, status, count in (
                ("start only", work, resume, "confirmed_pass", 1),
                ("resume only", work_without_decision, valid_resume, "confirmed_pass", 1),
                ("unbound resume", work, unbound_resume, "confirmed_violation", 2),
                ("duplicate across sessions", work, valid_resume, "confirmed_violation", 2),
                ("malformed resume completion", work, incomplete_resume, "indeterminate", 1),
                ("no decisions", work_without_decision, resume, "not_applicable", 0),
                ("missing required capture", work, None, "not_observed", 1),
            ):
                with self.subTest(name=name):
                    captures = {"volicord-A-work-events.jsonl": initial,
                        "volicord-A-resume-events.jsonl": resumed}
                    with patch.object(h, "parse_capture_member", side_effect=lambda member: captures[member.path.name]):
                        observed = h.real_session_evidence(descriptor, **options)
                    finding, = [f for f in machine.from_observation(observed)
                        if f["check"] == "recorded_decision_integrity"]
                    self.assertEqual(finding["status"], status)
                    self.assertEqual(finding["basis"]["successful_decision_calls"], count)
                    if name == "unbound resume":
                        self.assertEqual(finding["disposition"], "hard_blocking")
                        initial_binding, resumed_binding = finding["basis"]["decision_binding_diagnostics"]
                        self.assertEqual(initial_binding["session_role"], "start")
                        self.assertIsNone(initial_binding["failure_kind"])
                        self.assertEqual(resumed_binding["session_role"], "resume")
                        self.assertEqual(resumed_binding["failure_kind"], "response_origin_binding_invalid")
                        self.assertTrue(resumed_binding["selected_answer_transport_valid"])
                    if name == "resume only":
                        self.assertEqual(finding["basis"]["valid_response_decision_ids"], [decision["id"]])
                        self.assertEqual(observed["decision_ids"], [])
                    if name == "duplicate across sessions":
                        self.assertEqual(finding["basis"]["duplicate_decision_ids_across_sessions"], [decision["id"]])
                    if name == "malformed resume completion":
                        issue, = finding["basis"]["decision_transport_issues"]
                        self.assertEqual((issue["session_role"], issue["call_id"]), ("resume", "incomplete-decision"))

    def test_learning_response_count_requires_bound_origin_in_fresh_resume(self):
        with tempfile.TemporaryDirectory() as directory:
            descriptor, work, resume, bundle = self.observed(
                Path(directory), "learning_deliberation", "learning_collaborative")
            call, = [c for c in work.successful_calls("learning_deliberation")
                if c.arguments.get("action") == "respond_select"]
            source_id = call.result["rounds"][0]["initial_response_source_id"]
            work = replace(work, tool_calls=tuple(c for c in work.tool_calls if c != call))
            answer = "[delegated_test_operator]\r\n" + call.arguments["user_turn"]
            origin = {"response_origin": "delegated_test_operator"}
            for declared, received, marked, count in (
                (True, True, True, 1),
                (False, True, True, 0),
                (True, False, True, 0),
                (True, True, False, 0),
                (False, False, False, 0),
            ):
                with self.subTest(declared=declared, received=received, marked=marked):
                    sources = tuple({**source, "locator": answer,
                        "actor_identity": "current-host-delegated-test-operator" if marked else source["actor_identity"]}
                        if source["id"] == source_id else source for source in bundle.rows("sources"))
                    captured_bundle = replace(bundle, tables={**bundle.tables, "sources": sources})
                    response = replace(call, arguments={**call.arguments, **(origin if declared else {})},
                        result={**call.result, **(origin if received else {})})
                    resumed = self.append_response(resume, response, answer)
                    summary = diagnostics.work_summary(descriptor, work, resumed, captured_bundle)
                    self.assertEqual(summary["counts"]["current_host_response_count"], count)

    def test_malformed_evidence_preserves_other_bound_inputs(self):
        for role, expected_sessions in (("start", ["resume"]), ("resume", ["start"]),
                                        ("canonical_bundle", ["start", "resume"])):
            with self.subTest(role=role), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                descriptor, _, _, bundle = self.observed(root, "explicit_user_owned_decision",
                    "learning_collaborative")
                descriptor.update(contract="naturalistic-observation-1", evidence_purpose="naturalistic")
                evidence = descriptor["evidence"]
                reference = (evidence["canonical_bundle"] if role == "canonical_bundle"
                             else evidence["captures"]["work" if role == "start" else "resume"])
                member = root / reference["file"]
                member.write_bytes(b'{"incomplete"\n')
                reference["sha256"] = h.sha256(member)

                observed = h.real_session_evidence(descriptor, kind="volicord", cycle="A",
                    repository_revision="ab" * 20)
                summary = observed["interaction_diagnostics"]
                self.assertEqual([session["role"] for session in summary["sessions"]], expected_sessions)
                self.assertEqual(summary["canonical_bundle_sha256"],
                    None if role == "canonical_bundle" else bundle.source_sha256)
                self.assertEqual(observed["work_evidence_basis"]["invalid_inputs"], [role])
                self.assertNotEqual(observed["status"], "passed")
                self.assertEqual(observed["machine_facts"]["recorded_decision_integrity"]["basis"]
                    ["successful_decision_calls"], 0 if role == "start" else 1)

    def test_cached_normalization_still_checks_the_bytes_at_each_reference(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            descriptor, work, _, _ = self.observed(root, "explicit_user_owned_decision",
                "learning_collaborative")
            reference = descriptor["evidence"]["captures"]["work"]
            path = root / reference["file"]
            reader = h.CaptureReader()
            with patch.object(h, "parse_capture_member", wraps=h.parse_capture_member) as parse:
                self.assertEqual(reader.read(reference, root).source_sha256, work.source_sha256)
                self.assertIsNotNone(reader.read(reference, root))
                path.write_bytes(b"different bytes")
                self.assertIsNone(reader.read(reference, root))
                self.assertEqual(parse.call_count, 1)

    def test_invalid_canonical_tables_preserve_both_observed_sessions(self):
        for field, invalid in (("columns", []), ("portable_kind", {})):
            with self.subTest(field=field), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                descriptor, work, resume, _ = self.observed(root, "explicit_user_owned_decision",
                    "learning_collaborative")
                descriptor.update(contract="naturalistic-observation-1", evidence_purpose="naturalistic")
                reference = descriptor["evidence"]["canonical_bundle"]
                member = root / reference["file"]
                envelope = json.loads(member.read_bytes())
                payload = envelope["payload"]
                if field == "columns":
                    payload["tables"][0]["columns"][0] = invalid
                else:
                    table = next(table for table in payload["tables"] if table["rows"])
                    table["rows"][0][0]["type"] = invalid
                state = {key: payload[key] for key in ("project_id", "tables")}
                payload["lineage"]["history_basis"] = h.digest(h.canonical_json(state))
                envelope["checksum"] = h.digest(h.canonical_json(payload))
                member.write_text(json.dumps(envelope), encoding="utf-8")
                reference["sha256"] = h.sha256(member)

                result = h.real_session_evidence(descriptor, kind="volicord", cycle="A",
                    repository_revision="ab" * 20)
                self.assertEqual(result["work_evidence_basis"]["invalid_inputs"], ["canonical_bundle"])
                self.assertEqual([session["capture_sha256"] for session in result["interaction_diagnostics"]["sessions"]],
                    [work.source_sha256, resume.source_sha256])
                self.assertIsNone(result["interaction_diagnostics"]["canonical_bundle_sha256"])
                self.assertNotEqual(result["status"], "passed")

    def test_resume_json_decoder_nesting_limit_preserves_verified_siblings(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            descriptor, work, _, bundle = self.observed(root, "explicit_user_owned_decision",
                "learning_collaborative")
            descriptor.update(contract="naturalistic-observation-1", evidence_purpose="naturalistic")
            reference = descriptor["evidence"]["captures"]["resume"]
            path = root / reference["file"]
            event = '{"type":"fixture","payload":{"nested":"decoder-limit-control"}}'
            path.write_text(event + "\n", encoding="utf-8")
            reference["sha256"] = h.sha256(path)
            loads = json.loads

            def decode(value, *args, **kwargs):
                if isinstance(value, str) and value.strip() == event:
                    raise RecursionError("fixture JSON decoder nesting limit")
                return loads(value, *args, **kwargs)

            with patch.object(json, "loads", side_effect=decode):
                result = h.real_session_evidence(descriptor, kind="volicord", cycle="A",
                    repository_revision="ab" * 20)
            self.assertEqual(result["work_evidence_basis"]["invalid_inputs"], ["resume"])
            diagnostics = result["interaction_diagnostics"]
            start, = diagnostics["sessions"]
            self.assertEqual(start["capture_sha256"], work.source_sha256)
            self.assertEqual(diagnostics["canonical_bundle_sha256"], bundle.source_sha256)
            self.assertNotEqual(result["status"], "passed")

    def test_decision_attempt_outcome_distinguishes_rejection_and_uncertain_recording(self):
        with tempfile.TemporaryDirectory() as directory:
            descriptor, work, resume, bundle = self.observed(
                Path(directory), "explicit_user_owned_decision", "learning_collaborative")
            for key in ("materiality_obligations", "evaluation_basis", "behavior_review", "work_scope"):
                descriptor.pop(key)
            descriptor.update(contract="naturalistic-observation-1", evidence_purpose="naturalistic")
            call, = work.successful_calls("decision_record")
            empty_work = replace(work, tool_calls=tuple(c for c in work.tool_calls if c != call))
            recorded_resume = self.append_response(resume, call, call.arguments["user_turn"])
            recorded_resume_call, = recorded_resume.successful_calls("decision_record")
            failed_source = "ef" * 16
            result = {**call.result, "all_succeeded": False, "user_response_source_id": failed_source,
                "outcomes": [{"question_id": call.arguments["question_id"],
                    "revision": call.arguments["question_revision"], "outcome": "Rejected"}]}
            results = (
                ("Product rejected", result, "confirmed_pass", "not_recorded"),
                ("result missing", {k: v for k, v in result.items() if k != "all_succeeded"},
                    "indeterminate", "indeterminate"),
                ("non-boolean result", {**result, "all_succeeded": "false"},
                    "indeterminate", "indeterminate"),
                ("result belongs to another Question", {**result, "outcomes": [
                    {**result["outcomes"][0], "question_id": "cd" * 16}]}, "indeterminate", "indeterminate"),
                ("canonical conflict", {**result, "user_response_source_id": call.result["user_response_source_id"]},
                    "indeterminate", "indeterminate"),
            )
            for role, clean, accepted in (("start", work, call), ("resume", recorded_resume, recorded_resume_call)):
                for name, response, status, outcome in results:
                    with self.subTest(role=role, name=name):
                        before_retry = replace(accepted, completion_sequence=accepted.sequence, call_id="first-attempt",
                            arguments={**accepted.arguments, "alternative_key": "not-displayed"}, result=response)
                        retry = replace(accepted, sequence=accepted.sequence + 1,
                            completion_sequence=accepted.completion_sequence + 1)
                        other_calls = [c for c in clean.tool_calls if c != accepted]
                        retried = replace(clean, tool_calls=tuple(sorted((*other_calls, before_retry, retry),
                            key=lambda c: c.sequence)))
                        initial, resumed = (retried, resume) if role == "start" else (empty_work, retried)
                        captures = {"volicord-A-work-events.jsonl": initial, "volicord-A-resume-events.jsonl": resumed}
                        with patch.object(h, "parse_capture_member", side_effect=lambda member: captures[member.path.name]):
                            observed = h.real_session_evidence(descriptor, kind="volicord", cycle="A",
                                repository_revision="ab" * 20)
                        finding, = [f for f in machine.from_observation(observed)
                            if f["check"] == "recorded_decision_integrity"]
                        self.assertEqual(finding["status"], status)
                        self.assertEqual(finding["disposition"], "advisory" if status == "confirmed_pass" else "hard_blocking")
                        self.assertEqual(finding["basis"]["successful_decision_calls"], 1)
                        attempt = next(r for r in finding["basis"]["decision_attempts"] if r["call_id"] == "first-attempt")
                        self.assertEqual((attempt["session_role"], attempt["recording_outcome"]), (role, outcome))
                        summary = next(s for s in observed["interaction_diagnostics"]["sessions"] if s["role"] == role)
                        self.assertEqual(len(summary["decision_attempts"]), 2)
                        self.assertEqual(summary["successful_operation_counts"]["decision_record"], 1)

    def test_zero_questions_and_zero_learning_never_derive_a_hard_failure(self):
        with tempfile.TemporaryDirectory() as directory:
            for label, intent in (("B", "decision_rich"), ("C", "routine_bounded")):
                path = Path(directory) / label
                path.mkdir()
                args = self.observed(path, "research_or_no_question", intent, label)
                result = diagnostics.work_summary(*args)
                self.assertEqual(result["counts"]["promoted_question_count"], 0)
                self.assertEqual(result["counts"]["learning_deliberation_call_count"], 0)
                before = copy.deepcopy(result)
                # Diagnostics are outside the finite finding inventory, with no count rules.
                findings = machine.from_observation({"checks": {}, "interaction_diagnostics": result})
                self.assertEqual(findings, [])
                self.assertEqual(result, before)
                descriptor = args[0]
                fields = {"kind", "producer", "journey_id", "repository_class", "work_slot_id",
                    "work_label", "repository_revision", "work_user_task", "fresh_resume_user_task",
                    "evidence", "workload_intent", "learning_collaboration_statement", "_evidence_directory"}
                natural = {key: value for key, value in descriptor.items() if key in fields}
                natural["contract"] = "naturalistic-observation-1"
                # Synthetic unit transport for the current closed descriptor;
                # this test never supplies measured campaign evidence.
                natural["evidence_purpose"] = "naturalistic"
                natural["fresh_resume_user_task"] = None
                natural["evidence"] = copy.deepcopy(natural["evidence"])
                natural["evidence"]["captures"].pop("resume", None)
                options = {"kind": "volicord", "cycle": label, "repository_revision": "ab" * 20}
                observation = h.real_session_evidence(natural, **options)
                self.assertEqual(observation["checks"]["naturalistic_prompt_integrity"], "passed")
                with_projection = h.real_session_evidence(natural, **options,
                    journey_projection_context={"journey": {}})
                self.assertEqual(with_projection["checks"]["naturalistic_prompt_integrity"], "passed")
                self.assertEqual(observation["checks"]["engineering_choice_discovery"], "passed")
                discovery = observation["work_evidence_basis"]["recorded_discovery"]
                self.assertLess(discovery["completion_sequence"], discovery["boundary_sequence"])
                with patch.object(h, "selected_checkpoint_baseline_call", return_value=None):
                    no_analysis = h.real_session_evidence(natural, **options)
                self.assertEqual(no_analysis["checks"]["engineering_choice_discovery"], "passed")
                self.assertEqual(no_analysis["checks"]["grounded_pre_work_repository_baseline"], "failed")
                self.assertEqual(no_analysis["work_evidence_basis"]["recorded_discovery"]
                    ["baseline_identity_basis"], "checkpoint")
                changed = h.real_session_evidence({**natural, "work_user_task": "Unrelated task."}, **options)
                self.assertEqual(changed["checks"]["naturalistic_prompt_integrity"], "failed")
                self.assertFalse(any(f["disposition"] == "hard_blocking" for f in machine.from_observation(observation)))

                summary = diagnostics.campaign_summary({label: result})
                self.assertEqual(summary["semantic_verdict"], "not_derived_from_counts")

    def test_missing_capture_is_unknown_and_aggregation_preserves_gap(self):
        result = diagnostics.work_summary({"workload_intent": "decision_rich"}, None, None, None)
        self.assertTrue(all(value is None for value in result["counts"].values()))
        self.assertTrue(all(value is None for value in diagnostics.campaign_summary({"B": result})["counts"].values()))


if __name__ == "__main__":
    unittest.main()
