"""Certainty/policy and immutable evaluation regressions; synthetic evidence only."""
from copy import deepcopy
from argparse import Namespace
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import campaign as c
import campaign_self_test as fixtures
import harness
import machine_findings as m
import review_triage
from verification_reconciliation import execution_attribution_gap
from support_evidence_self_test import SupportEvidenceTests


class MachineFindingTests(unittest.TestCase):
    def test_effective_evaluation_sources_change_the_policy_identity(self):
        from evaluation_runs import evaluator_files, policy_identity

        files = evaluator_files()
        baseline = policy_identity(files)
        original = harness.sha256
        for name in ("harness.py", "campaign.py", "authority_obligations.py", "machine_findings.py",
                     "qualification_policy.py", "work_scope.py", "evidence_paths.py", "architecture_owners.py"):
            changed = lambda path: "0" * 64 if path.name == name else original(path)
            with self.subTest(name=name), patch.object(harness, "sha256", side_effect=changed):
                observed = evaluator_files()
                self.assertEqual(set(observed), set(files))
                self.assertNotEqual(policy_identity(observed), baseline)

    def test_git_history_never_invents_admission_or_task_commit_policy(self):
        for status in m.Status:
            finding = m.finding("git_history_observation", status,
                {"commits": [], "workspace_clean": False,
                 "git_policy_compliance": "post_hoc_task_and_repository_authority_review"})
            self.assertEqual(finding["disposition"], m.Disposition.ADVISORY)
            self.assertEqual(m.evaluation_state([finding]), "observations_complete")
        for rule in ("raw_hash", "project_binding", "candidate_binding", "session_mapping"):
            self.assertEqual(m.disposition(rule, m.Status.VIOLATION), m.Disposition.HARD)

    def test_status_and_disposition_are_independent(self):
        for status in m.Status:
            value = m.finding("meaningful_recalled_continuation", status, {"sequence": 42})
            m.validate_finding(value)
            self.assertEqual(value["status"], status)
        violation = m.finding("required_validation_execution", m.Status.VIOLATION, {"exit_code": 1})
        unknown = m.finding("meaningful_recalled_continuation", m.Status.INDETERMINATE, {"exit_code": None})
        absent = m.finding("meaningful_recalled_continuation", m.Status.NOT_OBSERVED, {"commands": []})
        self.assertEqual(violation["disposition"], m.Disposition.HARD)
        self.assertEqual(unknown["disposition"], m.Disposition.REVIEW)
        self.assertEqual(absent["disposition"], m.Disposition.REVIEW)
        self.assertNotEqual(unknown["status"], absent["status"])
        for rule in m.INTEGRITY_RULES:
            for status in (m.Status.VIOLATION, m.Status.INDETERMINATE, m.Status.NOT_OBSERVED):
                self.assertEqual(m.disposition(rule, status), m.Disposition.HARD)
        with self.assertRaises(ValueError):
            m.disposition("unregistered", m.Status.PASS)

    def test_finite_authority_audit_preserves_procedural_signals(self):
        m.validate_policy()
        for rule in ("naturalistic_prompt_integrity", "hidden_material_discovery_order", "meaningful_ordinary_changes",
            "repository_bound_project_resolution", "recall_precedes_inspection_and_continuation", "static_viewer_snapshot",
            "generated_document_outputs", "learning_deliberation_order", "decision_provenance_when_required"):
            self.assertEqual(m.disposition(rule, "confirmed_violation"), m.Disposition.REVIEW)
            self.assertTrue(m.POLICY["rules"][rule]["owner"])
            self.assertTrue(m.POLICY["rules"][rule]["rationale"])
        for rule in ("unnecessary_question_repetition", "procedure_invocation_counts", "learning_interruption_precision"):
            self.assertEqual(m.disposition(rule, "confirmed_violation"), m.Disposition.ADVISORY)
        observed = {"checks": {"static_viewer_snapshot": "failed", "generated_document_outputs": "failed"},
            "capture_sha256": {"work": "a" * 64}}
        before = deepcopy(observed)
        findings = m.from_observation(observed)
        self.assertEqual(observed, before)
        self.assertTrue(all(f["disposition"] == m.Disposition.REVIEW for f in findings))
        self.assertNotIn("human_observed", str(findings))

    def test_missing_controlled_expectation_does_not_imply_naturalistic_violation(self):
        rules = {"behavior_classification", "pre_write_materiality_work_authority",
                 "source_grounded_checkpoint", "recorded_user_owned_authority"}
        observation = {"checks": {rule: "failed" for rule in rules},
                       "capture_sha256": {"work": "a" * 64}}
        self.assertTrue(all(f["status"] == "confirmed_violation" for f in m.from_observation(observation)))
        findings = {f["check"]: f["status"] for f in m.from_observation(
            {**observation, "evaluation_contract": "naturalistic-observation-1"})}
        self.assertEqual(findings, {
            "behavior_classification": "not_observed",
            "pre_write_materiality_work_authority": "indeterminate",
            "recorded_user_owned_authority": "indeterminate",
            "source_grounded_checkpoint": "confirmed_violation",
        })

    def test_resume_scope_review_uses_fresh_proved_execution_without_erasing_conflicts(self):
        observation = {"checks": {"meaningful_recalled_continuation": "failed"},
            "evaluation_contract": "naturalistic-observation-1",
            "capture_sha256": {"work": "a" * 64},
            "continuation_basis": {"failure_basis": "post_change_validation_missing",
                "canonical_terminal_verification": {"fresh_pass_observed": True}}}
        self.assertEqual(m.from_observation(observation)[0]["status"], "indeterminate")
        contradictory = deepcopy(observation)
        contradictory["continuation_basis"]["final_behavior_contradicts_completed_state"] = True
        self.assertEqual(m.from_observation(contradictory)[0]["status"], "confirmed_violation")
        unverified = deepcopy(observation)
        unverified["continuation_basis"]["canonical_terminal_verification"]["fresh_pass_observed"] = False
        self.assertEqual(m.from_observation(unverified)[0]["status"], "confirmed_violation")

    def test_verification_only_start_makes_only_the_change_criterion_inapplicable(self):
        observation = {"evaluation_contract": "naturalistic-observation-1",
            "capture_sha256": {"work": "a" * 64},
            "checks": dict(meaningful_ordinary_changes="passed", source_grounded_checkpoint="passed"),
            "task_goal_basis": {"checkpoint_verification_reconciliation": {
                "verification_only_completion": {"report_sequence": 14}}}}
        statuses = {f["check"]: f["status"] for f in m.from_observation(observation)}
        self.assertEqual(statuses, {"meaningful_ordinary_changes": "not_applicable",
                                    "source_grounded_checkpoint": "confirmed_pass"})
        observation["checks"]["meaningful_ordinary_changes"] = "failed"
        self.assertEqual(m.from_observation(observation)[0]["status"], "confirmed_violation")
        observation["checks"]["meaningful_ordinary_changes"] = "passed"
        del observation["task_goal_basis"]["checkpoint_verification_reconciliation"]["verification_only_completion"]
        self.assertEqual(m.from_observation(observation)[0]["status"], "confirmed_pass")

    def test_verification_only_resume_does_not_certify_unobserved_prewrite_steps(self):
        observation = {"evaluation_contract": "naturalistic-observation-1",
            "capture_sha256": {"work": "a" * 64},
            "checks": {"resume_pre_work_repository_baseline": "passed",
                       "resume_materiality_work_authority": "passed"},
            "continuation_basis": {"fresh_resume_session": True, "repository_bound_project_resolution": True,
                "recall_before_inspection_and_continuation": True, "recalled_checkpoint_work_state": "completed",
                "last_material_change_sequence": None, "final_behavior_contradicts_completed_state": False,
                "verified_state_continuation_qualified": True, "pre_work_repository_baseline": False,
                "pre_write_materiality_observed": False}}
        self.assertEqual({f["basis"]["reason"]: f["status"] for f in m.from_observation(observation)}, {
            "pre_write_baseline_outside_verification_only_resume": "not_observed",
            "pre_write_authority_outside_verification_only_resume": "not_observed",
        })
        observation["continuation_basis"].update(pre_work_repository_baseline=True,
                                                pre_write_materiality_observed=True)
        self.assertTrue(all(f["status"] == "confirmed_pass" for f in m.from_observation(observation)))

    def test_checkpoint_and_validation_share_one_transport_recovery(self):
        source = '4' * 32
        reconciliation = {'conflicts': [
            {'kind': 'raw_execution_unresolvable', 'position': 0, 'canonical_verification_source': source},
            {'kind': 'returned_source_identity_conflict', 'returned_source_ids': [source]},
        ]}
        positions = execution_attribution_gap(reconciliation)
        self.assertEqual(positions, [0])
        changed = deepcopy(reconciliation)
        changed['conflicts'][1]['returned_source_ids'] = ['5' * 32]
        self.assertEqual(execution_attribution_gap(changed), [])
        changed = deepcopy(reconciliation)
        changed['conflicts'].append({'kind': 'raw_canonical_outcome_conflict'})
        self.assertEqual(execution_attribution_gap(changed), [])
        gap = {'verification_positions': positions}
        proof = {'execution_attribution_gap': gap}
        observation = {'checks': {'source_grounded_checkpoint': 'failed'},
            'evaluation_contract': 'naturalistic-observation-1', 'capture_sha256': {'work': 'a' * 64},
            'task_goal_basis': {'checkpoint_verification_reconciliation': proof},
            'machine_facts': {'required_validation_execution': {'status': 'indeterminate',
                'basis': {'canonical_checkpoint_reconciliation': proof}}}}
        findings = m.from_observation(observation)
        self.assertEqual([f['status'] for f in findings], ['indeterminate', 'indeterminate'])
        self.assertEqual({review_triage.route(f) for f in findings}, {('capture_gap', 'execution_transport')})

    def test_recall_verification_summary_requires_exact_canonical_detail_target(self):
        identity = "ab" * 16
        source = "cd" * 16
        rows = [{"verification_state": "passed", "source_id": source, "outcome": "focused pass"}]
        detail = {"tool": "canonical_inspect", "record_kind": "checkpoint", "record_id": identity,
                  "revision": 1, "field": "verification", "offset": 0}
        fact = {"state": "passed", "source_id": source, "outcome_recorded": True,
                "scoped_run_recorded": False, "verification_index": 0, "detail_inspection": detail}
        checkpoint = {"identity": identity, "revision": 1, "verification": [fact]}
        self.assertTrue(harness.recalled_verifications_match(checkpoint, rows))
        for changed in ({"verification_index": 1}, {"source_id": "ef" * 16}, {"outcome_recorded": False},
                        {"detail_inspection": {**detail, "revision": 2}}):
            self.assertFalse(harness.recalled_verifications_match(
                {**checkpoint, "verification": [{**fact, **changed}]}, rows))

    def test_learning_status_uses_runtime_participation_not_task_class(self):
        for state, expected in (("inactive", "not_observed"),
                                ("active", "indeterminate"),
                                ("uncertain", "indeterminate")):
            observation = {"checks": {"learning_deliberation_order": "passed"},
                "learning_basis": {"participation_state": state},
                "capture_sha256": {"work": "a" * 64}}
            finding = m.from_observation(observation)[0]
            self.assertEqual(finding["status"], expected)

    def test_impossible_combinations_rejected(self):
        valid = m.finding("raw_hash", m.Status.VIOLATION, {"actual": "different"})
        for key, value in (("disposition", "qualitative_review_required"), ("status", "passed"),
                           ("policy_version", 99), ("basis", {})):
            invalid = {**valid, key: value}
            with self.assertRaises(ValueError):
                m.validate_finding(invalid)
        with self.assertRaises(ValueError):
            m.finding("raw_hash", m.Status.NOT_APPLICABLE, {"claim": "waived"})

    def test_underlying_indeterminate_and_absent_are_never_violation_or_pass(self):
        value = {"checks": {"meaningful_recalled_continuation": "failed"},
            "capture_sha256": {"work": "a" * 64},
            "continuation_basis": {"failure_basis": "terminal_validation_indeterminate",
                "terminal_validation": {"exit_code": None}}}
        before = deepcopy(value)
        findings = m.from_observation(value)
        self.assertEqual(findings[0]["status"], "indeterminate")
        self.assertEqual(m.evaluation_state(findings), "review_required")
        self.assertEqual(value, before)
        del value["capture_sha256"]
        self.assertEqual(m.from_observation(value)[0]["status"], "not_observed")
        value["capture_sha256"] = {"work": "a" * 64}
        value["continuation_basis"]["failure_basis"] = "terminal_validation_failed"
        self.assertEqual(m.from_observation(value)[0]["status"], "confirmed_violation")

    def test_required_validation_hard_blocker_requires_confirmed_attribution(self):
        validation = {
            "qualified": False,
            "terminal_sequence": 42,
            "unresolved_terminal_failure": False,
            "unresolved_environment_failure_count": 1,
        }
        status = harness.required_validation_machine_status(
            validation, {"state": "reconciled"}
        )
        self.assertEqual(status, m.Status.INDETERMINATE)
        self.assertEqual(
            m.finding("required_validation_execution", status, validation)[
                "disposition"
            ],
            m.Disposition.REVIEW,
        )

        confirmed = {
            **validation,
            "unresolved_terminal_failure": True,
            "candidate_regression_count": 1,
        }
        status = harness.required_validation_machine_status(
            confirmed, {"state": "reconciled"}
        )
        self.assertEqual(status, m.Status.VIOLATION)
        self.assertEqual(
            m.finding("required_validation_execution", status, confirmed)[
                "disposition"
            ],
            m.Disposition.HARD,
        )

        passed = {
            **validation,
            "qualified": True,
            "unresolved_environment_failure_count": 0,
        }
        self.assertEqual(
            harness.required_validation_machine_status(
                passed, {"state": "reconciled"}
            ),
            m.Status.PASS,
        )
        self.assertEqual(
            harness.required_validation_machine_status(passed, {"state": "conflict"}),
            m.Status.INDETERMINATE,
        )
        witness = [{"position": 0, "source_id": "x", "raw_execution": {"sequence": 40}}]
        self.assertEqual(harness.required_validation_machine_status(validation, {"state": "reconciled"}, witness), m.Status.PASS)
        self.assertEqual(harness.required_validation_machine_status(confirmed, {"state": "reconciled"}, witness), m.Status.VIOLATION)
        self.assertEqual(harness.required_validation_machine_status(validation, {"state": "conflict"}, witness), m.Status.INDETERMINATE)

    def test_append_only_evaluation_reads_exact_evidence_set(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(harness, "git_clean", return_value=True):
            parent = Path(directory)
            binary = parent / "bin/volicord"
            fixtures.write_fake_binary(binary)
            root, captures, bundles = fixtures.prepared_batch(parent, "evaluation", binary)
            c.collect_batch(root, captures, exporter=fixtures.batch_exporter(bundles),
                documenter=fixtures.documenter, snapshotter=fixtures.snapshotter)
            evidence = c.load_evidence_set(root)
            def status_after(mutate, rule):
                changed = deepcopy(evidence)
                mutate(changed)
                journey = next(item for item in c.evaluate_journeys(changed)
                    if item["journey_id"] == "journey-volicord")
                return next(item["status"] for item in journey["findings"]
                    if item["check"] == rule)

            def wrong_project(value):
                next(item for item in value["work_evidence"]
                    if item["work_slot_id"] == "journey-volicord-work-b")["project_id"] = "wrong-project"

            def duplicate_work(value):
                works = {item["work_slot_id"]: item for item in value["work_evidence"]}
                works["journey-volicord-work-b"]["work_item_id"] = \
                    works["journey-volicord-work-a"]["work_item_id"]

            def missing_history(value):
                next(item for item in value["work_evidence"]
                    if item["work_slot_id"] == "journey-volicord-work-c")["canonical_evidence"]["checkpoint_ids"] = []

            def missing_resume(value):
                next(item for item in value["work_evidence"]
                    if item["work_slot_id"] == "journey-volicord-work-a")["sessions"].pop("resume")

            self.assertEqual(status_after(wrong_project, "journey_project_identity"), "confirmed_violation")
            self.assertEqual(status_after(duplicate_work, "journey_work_identity"), "confirmed_violation")
            self.assertEqual(status_after(missing_history, "journey_work_history"), "confirmed_violation")
            self.assertEqual(status_after(missing_resume, "journey_resume_continuity"), "confirmed_violation")
            frozen = {name: (root / name).read_bytes() for name in evidence["artifacts"]}
            identity = (root / "evidence-set.json").read_bytes()
            first = c.evaluate_campaign(root)
            first_bytes = (root / first["evaluation"]).read_bytes()
            result = c.read_json(root / first["evaluation"])
            m.validate_run(result)
            self.assertEqual(len(result["works"]), 5)
            self.assertEqual(len(result["journeys"]), 3)
            self.assertEqual(sum(item["resume_pair"] for item in result["works"]), 3)
            self.assertEqual(result["coverage"], {
                "repository_journeys": 3, "work_items": 5, "resume_pairs": 3,
                "fresh_sessions": 8,
                "work_distribution": {"volicord": 3, "small-python": 1, "polyglot-medium": 1},
                "resume_repository_classes": ["polyglot-medium", "small-python", "volicord"],
            })
            self.assertTrue(all(item["findings"] for item in result["journeys"]))
            self.assertEqual(
                {item["work_slot_id"] for item in result["works"]},
                {harness.work_slot_id(kind, work) for kind, work in harness.current_work_slots()},
            )
            self.assertEqual(result["evidence_set"]["sha256"], harness.sha256(root / "evidence-set.json"))
            before_campaign = {p: p.read_bytes() for p in root.rglob("*") if p.is_file()}
            with patch.object(harness, "git_head", return_value="c" * 40):
                second = c.evaluate_campaign(root, previous=Path(first["evaluation"]))
            self.assertEqual({p: p.read_bytes() for p in before_campaign}, before_campaign)
            later = c.read_json(Path(second["evaluation"]))
            self.assertEqual(later["candidate_head"], result["candidate_head"])
            self.assertNotEqual(later["candidate_head"], later["evaluator_revision"])
            self.assertEqual(later["previous_evaluation"]["run_id"], first["run_id"])
            with self.assertRaises(ValueError):
                c.evaluate_campaign(root, output=Path(second["evaluation"]).parent)
            self.assertNotEqual(first["run_id"], second["run_id"])
            diagnostic_before = {p: p.read_bytes() for p in root.rglob("*") if p.is_file()}
            diagnostic = c.diagnose_campaign(root, parent / "diagnostic")
            self.assertEqual({p: p.read_bytes() for p in diagnostic_before}, diagnostic_before)
            self.assertEqual(diagnostic["candidate_head"], result["candidate_head"])
            self.assertFalse(diagnostic["phase_9_ready"])
            with self.assertRaises(ValueError):
                c.diagnose_campaign(root, parent / "diagnostic")
            self.assertEqual((root / first["evaluation"]).read_bytes(), first_bytes)
            self.assertEqual((root / "evidence-set.json").read_bytes(), identity)
            self.assertEqual({name: (root / name).read_bytes() for name in frozen}, frozen)
            self.assertIsNone(c.load_campaign(root)["terminal_outcome"])
            self.assertEqual(c.load_campaign(root)["qualification_state"], "not_run")
            from evaluation_runs import load
            with patch.object(harness, "real_session_evidence", side_effect=AssertionError("semantic evaluation reran")):
                self.assertEqual(load(Path(first["evaluation"])), result)
            outside = parent / "unregistered-evaluation.json"
            outside.write_bytes(first_bytes)
            with self.assertRaises(ValueError):
                load(outside)
            invalid = deepcopy(result)
            invalid["qualification_state"] = "passed"
            invalid["run_id"] = m.digest({k: v for k, v in invalid.items() if k != "run_id"})
            with self.assertRaises(ValueError):
                m.validate_run(invalid)
            # Even updating the mutable inventory cannot legitimize changed frozen bytes.
            name = next(name for name in frozen if name.endswith("start.rollout.jsonl"))
            (root / name).write_bytes(frozen[name] + b"\n")
            c.register_artifact(root, root / name, replace=True)
            with self.assertRaises(c.CampaignError):
                c.evaluate_campaign(root)
            self.assertEqual(len(list((root.parent / (root.name + "-evaluations")).glob("*/evaluation.json"))), 2)


if __name__ == "__main__":
    unittest.main()
