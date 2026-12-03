"""Typed resume failures and numeric verification chronology regressions."""
from harness_test_fixtures import real_session_fixture
from dataclasses import replace
import json
from pathlib import Path
import shlex
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import campaign
import harness as h
import machine_findings
import review_triage
from codex_events import EvidenceTransportIssue, NativePathWriteCandidate, command_is_repository_inspection


class ResumeTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.descriptor = real_session_fixture("volicord", 1, "0" * 40, self.root)
        self.path = self.root / self.descriptor["evidence"]["captures"]["resume"]["file"]
        self.capture = h.load_codex_capture(self.path)
        self.state = {"repository_revision": "0" * 40, "repository_path": "/phase8/repository",
            "project_id": "01" * 16, "work_item_id": "08" * 16,
            "work_session_id": "other"}
        self.verification = next(c for c in self.capture.commands if not command_is_repository_inspection(c.parsed_command))

    def inspect(self, capture=None):
        return campaign.inspect_resume(capture or self.capture, self.descriptor, self.state)

    def unresolved_project_lookup(self):
        recall = self.capture.successful_calls('recall')[0]
        return replace(recall, operation='project_resolve', call_id='authored-not-found',
            arguments={'repository': '/phase8/repository'}, result={'status': 'not_found'})

    def test_project_not_found_before_initialization_is_not_an_identity(self):
        absent = self.unresolved_project_lookup()
        initialized = replace(absent, operation='project_initialize', call_id='authored-initialize',
            result={'project_id': self.state['project_id']})
        capture = replace(self.capture, tool_calls=(absent, initialized, *self.capture.tool_calls))
        self.assertEqual(campaign.observed_project_ids(capture), [self.state['project_id']])
        self.assertEqual(campaign.observed_project_ids(replace(capture, tool_calls=(absent,))), [])

    def test_project_not_found_cannot_hide_identity_conflicts(self):
        absent = self.unresolved_project_lookup()
        cases = [replace(absent, result={'status': 'not_found', 'project_id': value})
            for value in (None, 'malformed', self.state['project_id'])]
        cases += [replace(absent, arguments={**absent.arguments, 'project_id': self.state['project_id']}),
            replace(absent, result={'status': 'resolved'})]
        for call in cases:
            with self.subTest(call=call), self.assertRaises(campaign.CampaignError):
                campaign.observed_project_ids(replace(self.capture, tool_calls=(call, *self.capture.tool_calls)))

    def failure(self, capture, basis, domain):
        with self.assertRaises(campaign.ResumeContractError) as raised:
            self.inspect(capture)
        self.assertEqual((raised.exception.basis, raised.exception.domain), (basis, domain))
        attribution = campaign.bounded_failure_attribution("resume", domain, basis, [raised.exception.check])
        self.assertEqual(attribution["failed_checks"], [basis])

    def test_large_bounded_recall_round_trips_through_capture_parser(self):
        events = [json.loads(line) for line in self.path.read_text().splitlines()]
        def enlarge(result):
            result["snapshots"] = [{"identity": f"{i:064x}", "known_limits": ["sanitized scope" * 30]} for i in range(100)]
            result["transport_omission"] = {"omitted_count": 900, "reason": "transport_budget"}
            self.assertLess(len(json.dumps(result, separators=(",", ":")).encode()), 80 * 1024)
        for event in events:
            payload = event.get("payload", {})
            if "recall-call" not in str(payload.get("call_id", "")):
                continue
            if payload.get("type") == "custom_tool_call_output":
                result = json.loads(payload["output"][1]["text"])
                enlarge(result)
                payload["output"][1]["text"] = json.dumps(result, separators=(",", ":"))
            elif payload.get("type") == "mcp_tool_call_end":
                enlarge(payload["result"]["Ok"]["structuredContent"])
        self.path.write_text("".join(json.dumps(event) + "\n" for event in events))
        capture = h.load_codex_capture(self.path)
        self.assertEqual(len(capture.successful_calls("recall")[0].result["snapshots"]), 100)
        self.assertEqual(self.inspect(capture), "01" * 16)

    def test_inspection_after_verification_including_indeterminate_transport(self):
        for command in ("git -C /phase8/repository diff --stat", "git status --short && git diff", "bash -lc 'git diff --stat'"):
            inspection = replace(self.verification, sequence=self.verification.completion_sequence + 1,
                completion_sequence=self.verification.completion_sequence + 2,
                parsed_command={"cmd": command}, exit_code=None, termination=None, evidence_state="indeterminate")
            self.assertEqual(self.inspect(replace(self.capture, commands=(*self.capture.commands, inspection))), "01" * 16)

    def exploratory_capture(self):
        command = replace(self.verification, parsed_command={"cmd": "env PYTHONPATH=src python3 /tmp/probe.py"})
        checkpoint = h.terminal_checkpoint_call(self.capture)
        claim = {**checkpoint.arguments["verification"][0], "command_invocation": command.parsed_command["cmd"]}
        checkpoint = replace(checkpoint, arguments={**checkpoint.arguments, "verification": [claim]},
            result={**checkpoint.result, "changed_paths": []})
        inspection = replace(self.capture.successful_calls("repository_understanding")[0],
            call_id="fresh-experiment-inspection", sequence=26, completion_sequence=27)
        return replace(self.capture, path_observations=(), commands=(command,),
            tool_calls=tuple(checkpoint if c.call_id == checkpoint.call_id else c for c in self.capture.tool_calls)
                + (inspection,))

    def completed_no_write(self):
        recall = self.capture.successful_calls("recall")[0]
        checkpoint = {**recall.result["checkpoint"], "work_state": "completed"}
        recalled = replace(recall, result={**recall.result, "checkpoint": checkpoint})
        return replace(self.capture, path_observations=(), tool_calls=tuple(
            recalled if call is recall else call for call in self.capture.tool_calls
            if call.operation != "checkpoint_record"))

    def test_completed_no_write_resume_uses_recalled_work_identity(self):
        capture = self.completed_no_write()
        self.assertEqual(self.inspect(capture), self.state["project_id"])
        self.assertEqual(campaign.observed_work_item_ids(capture, "resume"), ["08" * 16])
        self.assertFalse(capture.successful_calls("checkpoint_record"))
        facts = h.resume_continuation_facts(capture, capture.successful_calls("recall")[0],
            checkpoint_work_state="completed", recalled_work_state="completed",
            common_identity_and_freshness_ok=True, change_baseline_ok=False,
            executable_work_scope=None, descriptor_scope_paths=[])
        self.assertEqual(facts["mode"], "verified_state_continuation")

    def test_missing_repository_inspection_does_not_claim_pre_recall_access(self):
        capture = self.completed_no_write()
        recall = capture.successful_calls("recall")[0]
        capture = replace(capture, tool_calls=tuple(
            call for call in capture.tool_calls if not h.repository_operation_is_inspection(call)),
            commands=(self.verification,), inspection_completed_at_micros={})
        self.failure(capture, "post_recall_repository_inspection_not_observed", "evidence")
        facts = h.resume_continuation_facts(capture, recall,
            checkpoint_work_state="completed", recalled_work_state="completed",
            common_identity_and_freshness_ok=True, change_baseline_ok=False,
            executable_work_scope=None, descriptor_scope_paths=[])
        observation = {
            "evaluation_contract": "naturalistic-observation-1",
            "capture_sha256": {"work": capture.source_sha256},
            "continuation_basis": facts,
            "checks": {"recall_precedes_inspection_and_continuation": "failed",
                       "meaningful_recalled_continuation": "failed"},
        }
        for finding in machine_findings.from_observation(observation):
            self.assertEqual(finding["status"], "indeterminate")
            self.assertEqual(review_triage.route(finding),
                             ("capture_gap", "post_recall_repository_inspection_not_observed"))
        early = replace(capture, inspection_completed_at_micros={recall.sequence - 1: 42})
        self.failure(early, "pre_recall_repository_access_or_order_violation", "behavior_contract")

    def test_unconfirmed_compound_target_does_not_establish_a_read_only_resume(self):
        capture = self.completed_no_write()
        target = NativePathWriteCandidate(self.verification.sequence, "native-python-edit",
                                         self.verification.turn_id, ("src/pending.rs",))
        capture = replace(capture, native_path_write_candidates=(target,))
        facts = h.resume_continuation_facts(capture, capture.successful_calls("recall")[0],
            checkpoint_work_state="completed", recalled_work_state="completed",
            common_identity_and_freshness_ok=True, change_baseline_ok=False,
            executable_work_scope=None, descriptor_scope_paths=[])
        self.assertEqual(facts["failure_basis"], "resume_path_observation_gap")
        self.assertEqual(facts["unconfirmed_path_targets"], ["src/pending.rs"])
        self.assertTrue(facts["post_inspection_numeric_exit_validation"])
        self.assertFalse(facts["verified_state_continuation_qualified"])
        observation = {
            "evaluation_contract": "naturalistic-observation-1",
            "capture_sha256": {"work": self.capture.source_sha256},
            "continuation_basis": facts,
            "checks": {"meaningful_recalled_continuation": "failed",
                       "resume_pre_work_repository_baseline": "failed"},
        }
        for finding in machine_findings.from_observation(observation):
            self.assertEqual(finding["status"], "indeterminate")
            self.assertEqual(review_triage.route(finding), ("capture_gap", "resume_path_observation_gap"))

    def test_reconciled_resume_validator_requires_execution_after_inspection(self):
        capture = self.completed_no_write()
        closing = replace(capture.successful_calls('recall')[0], sequence=1000, arguments={
            'verification': [
                {'state': 'not_run'},
                {'command_invocation': '{"program":"cargo","args":["test"]}'},
                {'command_invocation': '{"program":"git","args":["status"]}'},
            ],
        })
        fact = {'state': 'passed', 'outcome': {'exit_code': 0, 'termination': 'exited'},
            'position': 1, 'source_id': 'f' * 32, 'raw_execution': {'sequence': 501}}
        unexecuted = {'state': 'not_run', 'position': 0, 'source_id': None,
            'reconciliation': 'canonical_not_run'}
        evidence = {'valid': True, 'facts': [unexecuted, fact, {**fact, 'position': 2}]}
        self.assertEqual([row['position'] for row in h.checkpoint_validator_executions(
            capture, closing, evidence, after_sequence=500)], [1])
        self.assertEqual(h.checkpoint_validator_executions(capture, closing,
            {**evidence, 'facts': [unexecuted]}, after_sequence=500), [])
        self.assertEqual(h.checkpoint_validator_executions(capture, closing, evidence,
            after_sequence=501), [])
        self.assertEqual(h.checkpoint_validator_executions(capture, closing,
            {**evidence, 'valid': False}, after_sequence=500), [])
        self.assertEqual(h.checkpoint_validator_executions(capture, closing,
            {**evidence, 'checkpoint_path_corroboration': [{'sequence': 502}]},
            after_sequence=500), [])

    def test_scoped_resume_checks_require_an_exact_native_execution_and_passed_assertion(self):
        import codex_events as events

        capture = self.completed_no_write()
        project, work, checkpoint, source = '01' * 16, '08' * 16, 'ab' * 16, 'ac' * 16
        fingerprint = 'sha256:' + 'de' * 32
        observed = events.NativeScopedSourceReceipt(30, 'command', project, work, source,
            fingerprint, 'test', 120, (100, 130))
        recorded = events.ScopedCheckReceipt(40, 'report', project, work, checkpoint, 1,
            source, (100, 150), True, 39)
        run = {'invocation_fingerprint': fingerprint, 'work_item_id': work,
            'started_at_unix_micros': 110, 'ended_at_unix_micros': 120,
            'target_unchanged_during_run': True, 'artifacts': [{'path': 'src/main.rs'}],
            'assertion_state': 'passed', 'assertion_evidence': {'stream': 'stdout'}}
        row = {'project_id': project, 'checkpoint_id': checkpoint, 'position': 0,
            'source_id': source, 'verification_state': 'passed', 'scoped_run': json.dumps(run)}
        bundle = events.CanonicalBundle('sealed', project, {
            'checkpoints': ({'id': checkpoint, 'project_id': project, 'work_item_id': work,
                'revision': 1, 'checkpoint_kind': 'pause'},),
            'checkpoint_verifications': (row,),
            'sources': ({'id': source, 'project_id': project, 'source_kind': 'command_execution',
                'detail_one': fingerprint, 'exit_code': 0, 'termination': 'exited'},),
        })
        capture = replace(capture, native_scoped_source_receipts=(observed,), scoped_check_receipts=(recorded,),
            inspection_completed_at_micros={29: 105, 30: 105})
        self.assertEqual(h.scoped_check_executions_after_inspection(capture, bundle, work, 29), [
            {'source_id': source, 'checkpoint_id': checkpoint, 'execution_sequence': 30, 'report_sequence': 40,
             'inspection_sequence': 29, 'inspection_completed_at_micros': 105, 'invocation_fingerprint': fingerprint}])
        # The first model-facing read can remain untimed if another proven read
        # completed before the scoped check started.
        self.assertEqual(h.scoped_check_executions_after_inspection(capture, bundle, work, 28),
                         h.scoped_check_executions_after_inspection(capture, bundle, work, 29))
        self.assertEqual(h.scoped_check_executions_after_inspection(capture, bundle, work, 30), [])
        for bad_capture in (replace(capture, native_scoped_source_receipts=(observed, observed)),
                            replace(capture, native_scoped_source_receipts=(replace(observed, work_item_id='aa' * 16),)),
                            replace(capture, native_scoped_source_receipts=()),
                            replace(capture, inspection_completed_at_micros={29: 110}),
                            replace(capture, inspection_completed_at_micros={31: 105}),
                            replace(capture, inspection_completed_at_micros={}),
                            replace(capture, scoped_check_receipts=(replace(recorded, invocation_sequence=30),)),
                            replace(capture, turn_lifecycle=events.TurnLifecycle(
                                'completed_after_interruption',
                                (events.WorkTurn('interrupted', 1, 32, 'interrupted'),), ())),
                            replace(capture, scoped_check_receipts=(replace(recorded, process_succeeded=False),))):
            self.assertEqual(h.scoped_check_executions_after_inspection(bad_capture, bundle, work, 29), [])
        for field, value in (('assertion_state', 'not_observed'), ('target_unchanged_during_run', False),
                             ('ended_at_unix_micros', 131), ('invocation_fingerprint', 'foreign')):
            invalid = replace(bundle, tables={**bundle.tables, 'checkpoint_verifications': (
                {**row, 'scoped_run': json.dumps({**run, field: value})},)})
            self.assertEqual(h.scoped_check_executions_after_inspection(capture, invalid, work, 29), [])

    def test_goal_receipt_identifies_start_without_claiming_handoff(self):
        (self.root / "goal-only").mkdir()
        descriptor = real_session_fixture("volicord", 2, "0" * 40, self.root / "goal-only")
        start = h.load_codex_capture(self.root / "goal-only" / descriptor["evidence"]["captures"]["work"]["file"])
        goal = next(c for c in start.successful_calls("context_record") if c.arguments.get("role") == "goal")
        no_checkpoint = replace(start, tool_calls=tuple(c for c in start.tool_calls
            if c.operation != "checkpoint_record"))
        self.assertEqual(campaign.observed_work_item_ids(no_checkpoint, "start"), [goal.result["context_item_id"]])
        self.assertFalse(h.terminal_checkpoint_call(no_checkpoint))
        for result in ({**goal.result, "context_item_id": None},
                {**goal.result, "project_id": "ff" * 16}, {**goal.result, "role": "learning"},
                {**goal.result, "revision": True}):
            changed = replace(goal, result=result)
            with self.subTest(result=result), self.assertRaises(campaign.CampaignError):
                campaign.observed_work_item_ids(replace(no_checkpoint, tool_calls=(changed,)), "start")
        conflicting = replace(goal, call_id="another-goal", result={**goal.result, "context_item_id": "ff" * 16})
        with self.assertRaises(campaign.CampaignError):
            campaign.observed_work_item_ids(replace(no_checkpoint, tool_calls=(goal, conflicting)), "start")

    def test_selected_work_identifies_checkpoint_free_resume_but_does_not_qualify_it(self):
        capture = self.completed_no_write()
        recall = capture.successful_calls("recall")[0]
        changed = replace(recall, result={**recall.result, "checkpoint": None})
        capture = replace(capture, tool_calls=tuple(changed if c is recall else c for c in capture.tool_calls))
        self.assertEqual(campaign.observed_work_item_ids(capture, "resume"), [self.state["work_item_id"]])
        self.failure(capture, "recall_identity_or_project_invalid", "evidence")
        terminal = self.capture.successful_calls("checkpoint_record")[0]
        later_checkpoint = replace(capture, tool_calls=(*capture.tool_calls, terminal))
        self.assertEqual(campaign.observed_work_item_ids(later_checkpoint, "resume"), [self.state["work_item_id"]])
        self.failure(later_checkpoint, "recall_identity_or_project_invalid", "evidence")
        for result in ({k:v for k,v in changed.result.items() if k != "checkpoint"},
                {**changed.result, "selected_work": None}, {**changed.result, "goal_basis": []},
                {**changed.result, "read_only": False}):
            bad = replace(changed, result=result)
            with self.subTest(result=result), self.assertRaises(campaign.CampaignError):
                campaign.observed_work_item_ids(replace(capture, tool_calls=(bad,)), "resume")

    def repeated_capture(self, count=2):
        """Authored control: same paused Work, explanation recorded between reads.

        Derived from the reviewed Volicord A resume interaction shape, without
        copying private transcript bodies or treating it as a new measured chat.
        """
        capture = self.completed_no_write()
        recall = capture.successful_calls("recall")[0]
        reads = [recall]
        for index in range(1, count):
            reads.append(replace(recall, call_id=f"repeated-recall-{index}",
                sequence=100 + index * 2, completion_sequence=101 + index * 2,
                result={**recall.result, 'selected_work': {**recall.result['selected_work'],
                    'answers': {**recall.result['selected_work']['answers'], 'explanation_state': 'current'}}}))
        return replace(capture, tool_calls=(*capture.tool_calls, *reads[1:]))

    def test_repeated_same_work_recalls_preserve_identity(self):
        for count in (2, 3):
            capture = self.repeated_capture(count)
            self.assertEqual(campaign.observed_work_item_ids(capture, "resume"), [self.state["work_item_id"]])
            self.assertEqual(self.inspect(capture), self.state["project_id"])
            self.assertEqual(len(capture.successful_calls("recall")), count)

    def test_repeated_project_resolution_is_not_identity_failure(self):
        capture = self.repeated_capture()
        resolve = capture.successful_calls('project_resolve')[0]
        duplicate = replace(resolve, call_id='resolve-again', sequence=90, completion_sequence=91)
        self.assertEqual(self.inspect(replace(capture, tool_calls=(*capture.tool_calls, duplicate))), self.state['project_id'])
        wrong = replace(duplicate, result={**duplicate.result, 'project_id': 'ff' * 16})
        self.failure(replace(capture, tool_calls=(*capture.tool_calls, wrong)), 'recall_identity_or_project_invalid', 'evidence')

    def test_later_recall_conflict_or_malformed_identity_is_hard(self):
        capture = self.repeated_capture()
        later = capture.successful_calls('recall')[-1]
        for result in ({**later.result, 'project_id': 'ff' * 16},
                {**later.result, 'selected_work': {**later.result['selected_work'], 'work_item_id': 'ff' * 16}},
                {**later.result, 'checkpoint': {**later.result['checkpoint'], 'revision': True}},
                {**later.result, 'goal_basis': []}):
            changed = replace(later, result=result)
            bad = replace(capture, tool_calls=tuple(changed if c is later else c for c in capture.tool_calls))
            self.failure(bad, 'recall_identity_or_project_invalid', 'evidence')
        issue = EvidenceTransportIssue(later.sequence, later.turn_id, later.call_id,
            'volicord', 'recall', 'malformed_mcp_completion')
        self.failure(replace(capture, evidence_transport_issues=(issue,)), 'recall_transport_incomplete', 'evidence')
        wrong_work = replace(later, result={**later.result,
            'checkpoint': {**later.result['checkpoint'], 'work_item_id': 'ff' * 16},
            'selected_work': {**later.result['selected_work'], 'work_item_id': 'ff' * 16},
            'goal_basis': [{'role': 'goal', 'identity': 'ff' * 16}]})
        self.failure(replace(capture, tool_calls=tuple(wrong_work if c is later else c
            for c in capture.tool_calls)), 'recall_identity_or_project_invalid', 'evidence')

    def test_failed_read_before_or_after_success_does_not_erase_identity(self):
        capture = self.completed_no_write()
        recall = capture.successful_calls('recall')[0]
        for sequence in (recall.sequence - 1, 102):
            failed = replace(recall, call_id='failed-read', sequence=sequence,
                completion_sequence=sequence + 1, outcome='failed', result={})
            changed = replace(capture, tool_calls=(*capture.tool_calls, failed))
            self.assertEqual(self.inspect(changed), self.state['project_id'])
            self.assertEqual(len(changed.calls('recall')), 2)

    def test_completed_no_write_resume_can_start_on_committed_descendant(self):
        repository = self.root / "repository"
        repository.mkdir()
        def git(*args):
            return subprocess.run(["git", *args], cwd=repository, check=True,
                stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout.decode().strip()
        git("init", "-q")
        git("config", "user.name", "Fixture")
        git("config", "user.email", "fixture@example.invalid")
        (repository / "work.txt").write_text("start\n")
        git("add", "work.txt")
        git("commit", "-qm", "start")
        baseline = git("rev-parse", "HEAD")
        (repository / "work.txt").write_text("complete\n")
        git("commit", "-qam", "completed Work")
        capture = replace(self.completed_no_write(), cwd=repository,
            git_revision=git("rev-parse", "HEAD"))
        state = {**self.state, "repository_revision": baseline,
            "repository_path": str(repository)}
        self.assertEqual(campaign.inspect_resume(capture, self.descriptor, state),
            self.state["project_id"])

    def test_recalled_work_identity_rejects_wrong_missing_malformed_and_conflict(self):
        capture = self.completed_no_write()
        recall = capture.successful_calls("recall")[0]
        for value in ("ff" * 16, None, "invalid"):
            changed = replace(recall, result={**recall.result,
                "checkpoint": {**recall.result["checkpoint"], "work_item_id": value}})
            self.failure(replace(capture, tool_calls=tuple(changed if c is recall else c
                for c in capture.tool_calls)), "recall_identity_or_project_invalid", "evidence")
        for goals in (None, [], [{"identity": "08" * 16, "role": "goal"}] * 2,
                [{"identity": "invalid", "role": "goal"}]):
            changed = replace(recall, result={**recall.result, "goal_basis": goals})
            self.failure(replace(capture, tool_calls=tuple(changed if c is recall else c
                for c in capture.tool_calls)), "recall_identity_or_project_invalid", "evidence")
        other_work = "ff" * 16
        changed = replace(recall, result={**recall.result,
            "checkpoint": {**recall.result["checkpoint"], "work_item_id": other_work},
            "selected_work": {**recall.result['selected_work'], 'work_item_id': other_work},
            "goal_basis": [{"identity": other_work, "role": "goal"}]})
        wrong_work = replace(capture, tool_calls=tuple(changed if c is recall else c
            for c in capture.tool_calls))
        self.assertEqual(campaign.observed_work_item_ids(wrong_work, "resume"), [other_work])
        self.failure(wrong_work, "recall_identity_or_project_invalid", "evidence")
        checkpoint = self.capture.successful_calls("checkpoint_record")[0]
        wrong = replace(checkpoint, arguments={**checkpoint.arguments, "goal_context_id": "ff" * 16})
        self.failure(replace(self.capture, tool_calls=tuple(wrong if c is checkpoint else c
            for c in self.capture.tool_calls)), "recall_identity_or_project_invalid", "evidence")
        self.assertEqual(self.inspect(self.capture), self.state["project_id"])
        changed = replace(recall, result={**recall.result, "project_id": "ff" * 16})
        self.failure(replace(capture, tool_calls=tuple(changed if c is recall else c
            for c in capture.tool_calls)), "recall_identity_or_project_invalid", "evidence")

    def test_no_write_exploratory_resume_uses_explicit_mode(self):
        capture = self.exploratory_capture()
        self.assertEqual(self.inspect(capture), "01" * 16)
        facts = h.resume_continuation_facts(capture, capture.successful_calls("recall")[0],
            checkpoint_work_state="paused", recalled_work_state="paused", common_identity_and_freshness_ok=True,
            change_baseline_ok=False, executable_work_scope=None, descriptor_scope_paths=[])
        self.assertEqual(facts["mode"], "exploratory_continuation")
        self.assertFalse(facts["post_inspection_numeric_exit_validation"])
        self.assertTrue(facts["exploratory_continuation_qualified"])

    def test_terminal_exploration_allows_prior_diagnostics_and_later_inspection(self):
        capture = self.exploratory_capture()
        terminal = capture.commands[0]
        diagnostic = replace(terminal, sequence=28, completion_sequence=29,
            parsed_command={"cmd": "python3 -c 'print(2 ** 10)'"})
        self.assertEqual(h.dogfood_command_role(diagnostic.parsed_command, capture.cwd), "unknown")
        for command in ("git diff --stat", "cat README.md", "printf 'Exploration complete\\n'"):
            with self.subTest(command=command):
                inspection = replace(terminal, sequence=33, completion_sequence=34,
                    parsed_command={"cmd": command})
                changed = replace(capture, commands=(diagnostic, terminal, inspection))
                self.assertEqual(self.inspect(changed), "01" * 16)
                evidence = h.exploratory_resume_evidence(changed, changed.successful_calls("recall")[0])
                self.assertEqual(evidence["terminal_experiment_sequence"], terminal.sequence)
                self.assertFalse(h.meaningful_resume_validation(changed, 0)["qualified"])

    def test_later_diagnostic_requires_later_experiment_and_its_checkpoint_evidence(self):
        capture = self.exploratory_capture()
        first = capture.commands[0]
        diagnostic = replace(first, sequence=33, completion_sequence=34,
            parsed_command={"cmd": "python3 -c 'print(2 ** 10)'"})
        changed = replace(capture, commands=(first, diagnostic))
        self.failure(changed, "terminal_validation_indeterminate", "evidence")
        # Leave room for a later bounded run before the concluding Checkpoint.
        checkpoint = h.terminal_checkpoint_call(changed)
        changed = replace(changed, tool_calls=tuple(replace(c, sequence=c.sequence + 10,
            completion_sequence=c.completion_sequence + 10) if c.sequence >= checkpoint.sequence else c
            for c in changed.tool_calls))
        later = replace(first, sequence=35, completion_sequence=36,
            parsed_command={"cmd": "env PYTHONPATH=src python3 /tmp/final-probe.py"})
        changed = replace(changed, commands=(*changed.commands, later))
        recall = changed.successful_calls("recall")[0]
        self.assertFalse(h.exploratory_resume_evidence(changed, recall)["qualified"],
            "the earlier experiment claim cannot certify the later execution")
        checkpoint = h.terminal_checkpoint_call(changed)
        claim = {**checkpoint.arguments["verification"][0], "command_invocation": later.parsed_command["cmd"]}
        changed = replace(changed, tool_calls=tuple(replace(c,
            arguments={**c.arguments, "verification": [claim]}) if c is checkpoint else c
            for c in changed.tool_calls))
        self.assertEqual(self.inspect(changed), "01" * 16)
        self.assertEqual(h.exploratory_resume_evidence(changed, recall)["terminal_experiment_sequence"], 35)
        self.assertFalse(h.meaningful_resume_validation(changed, 0)["qualified"])
        for fields, basis, domain in (
            ({"exit_code": 1}, "terminal_validation_failed", "product_integration"),
            ({"exit_code": None, "termination": None, "evidence_state": "indeterminate"},
             "terminal_validation_indeterminate", "evidence"),
        ):
            self.failure(replace(changed, commands=(*changed.commands[:-1], replace(later, **fields))),
                basis, domain)

    def test_exploratory_resume_rejects_missing_or_contradictory_evidence(self):
        capture = self.exploratory_capture()
        for operation in ("repository_analyze", "checkpoint_record", "materiality_review", "repository_understanding"):
            changed = replace(capture, tool_calls=tuple(c for c in capture.tool_calls if c.operation != operation))
            self.assertFalse(h.exploratory_resume_evidence(changed, changed.successful_calls("recall")[0])["qualified"], operation)
        for fields in ({"exit_code": 1}, {"exit_code": None}, {"exit_code": True},
                       {"termination": None}, {"evidence_state": "indeterminate"}):
            changed = replace(capture, commands=(replace(capture.commands[0], **fields),))
            self.assertFalse(h.exploratory_resume_evidence(changed, changed.successful_calls("recall")[0])["qualified"])
        for changes in ({"parsed_command": {"cmd": "python3 scripts/probe.py"}},
                        {"sequence": 12, "completion_sequence": 13}):
            changed = replace(capture, commands=(replace(capture.commands[0], **changes),))
            self.assertFalse(h.exploratory_resume_evidence(changed, changed.successful_calls("recall")[0])["qualified"])
        checkpoint = h.terminal_checkpoint_call(capture)
        for fields in ({"verification": [{"state": "passed", "command_invocation": "invented"}]},
                       {"next_step": ""}, {"work_state": "unknown"}):
            changed = replace(capture, tool_calls=tuple(replace(c, arguments={**c.arguments, **fields})
                if c is checkpoint else c for c in capture.tool_calls))
            self.assertFalse(h.exploratory_resume_evidence(changed, changed.successful_calls("recall")[0])["qualified"])
        for cmd in ("unknown-validator", "cargo test || true"):
            unknown = replace(capture.commands[0], sequence=33, completion_sequence=33, parsed_command={"cmd": cmd})
            self.failure(replace(capture, commands=(*capture.commands, unknown)),
                         "terminal_validation_indeterminate", "evidence")
        for code, state, basis, domain in ((1, "completed", "terminal_validation_failed", "product_integration"),
                (None, "indeterminate", "terminal_validation_indeterminate", "evidence")):
            validator = replace(self.verification, sequence=28, completion_sequence=29, exit_code=code,
                evidence_state=state, termination="exited" if code is not None else None)
            self.failure(replace(capture, commands=(validator, *capture.commands)), basis, domain)
        # An experiment never verifies a repository mutation, even in an unrelated path.
        for paths in (("src/resume.rs",), ("requirements.txt",)):
            mutation = replace(self.capture.path_observations[0], paths=paths)
            changed = replace(capture, path_observations=(mutation,))
            facts = h.resume_continuation_facts(changed, changed.successful_calls("recall")[0],
                checkpoint_work_state="paused", recalled_work_state="paused", common_identity_and_freshness_ok=True,
                change_baseline_ok=True, executable_work_scope={"paths": list(paths)}, descriptor_scope_paths=[])
            self.assertIsNone(facts["mode"])
            self.assertEqual(facts["failure_basis"], "post_change_validation_missing")

    def test_second_edit_requires_retest(self):
        mutation = replace(self.capture.path_observations[-1], sequence=self.verification.completion_sequence + 1)
        changed = replace(self.capture, path_observations=(*self.capture.path_observations, mutation))
        self.failure(changed, "post_change_validation_missing", "behavior_contract")
        retest = replace(self.verification, sequence=mutation.sequence + 1, completion_sequence=mutation.sequence + 2)
        self.assertEqual(self.inspect(replace(changed, commands=(*changed.commands, retest))), "01" * 16)

    def test_text_manifest_mutation_also_requires_retest(self):
        mutation = replace(self.capture.path_observations[-1], paths=("requirements.txt",),
            sequence=self.verification.completion_sequence + 1)
        changed = replace(self.capture, path_observations=(*self.capture.path_observations, mutation))
        self.assertEqual(h.resume_continuation_facts(changed, changed.successful_calls("recall")[0],
            checkpoint_work_state="paused", recalled_work_state="paused", common_identity_and_freshness_ok=True,
            change_baseline_ok=True, executable_work_scope={"paths": ["src/resume.rs", "requirements.txt"]},
            descriptor_scope_paths=[])["failure_basis"], "post_change_validation_missing")

    def test_nonzero_and_indeterminate_validation_are_distinct(self):
        for command, basis, domain in (
            (replace(self.verification, exit_code=2), "terminal_validation_failed", "product_integration"),
            (replace(self.verification, exit_code=None, termination=None, evidence_state="indeterminate"), "terminal_validation_indeterminate", "evidence"),
        ):
            self.failure(replace(self.capture, commands=tuple(command if c is self.verification else c for c in self.capture.commands)), basis, domain)

    def test_nonzero_validation_followed_by_campaign_source_listing(self):
        validation = replace(self.verification,
            parsed_command={"cmd": "env XDG_CACHE_HOME=/tmp/test-cache cargo test -p cli tags --lib"}, exit_code=101)
        listing = replace(validation, sequence=validation.completion_sequence + 1,
            completion_sequence=validation.completion_sequence + 2,
            parsed_command={"cmd": "nl -ba src/main.rs | sed -n '560,585p;1870,2020p'; "
                "nl -ba src/tags.rs | sed -n '13,220p'\n"
                "nl -ba docs/tags.md | sed -n '20,90p'"},
            exit_code=None, termination=None, evidence_state="indeterminate")
        changed = replace(self.capture, commands=tuple(validation if c is self.verification else c
            for c in self.capture.commands) + (listing,))
        result = h.meaningful_resume_validation(changed, 0)
        self.assertEqual(result["terminal_exit_code"], 101)
        self.failure(changed, "terminal_validation_failed", "product_integration")
        recovered = replace(validation, sequence=listing.completion_sequence + 1,
            completion_sequence=listing.completion_sequence + 2, exit_code=0)
        result = h.meaningful_resume_validation(replace(changed, commands=(*changed.commands, recovered)), 0)
        self.assertTrue(result["qualified"])
        self.assertTrue(result["recovered_intermediate_failure"])

    def test_arbitrary_command_cannot_be_validation(self):
        for cmd in ("echo tests passed", "python3 scripts/edit.py", "touch src/a.rs", "unknown-validator"):
            command = replace(self.verification, parsed_command={"cmd": cmd})
            self.assertFalse(h.meaningful_resume_validation(replace(self.capture, commands=(command,)), 0)["qualified"])

    def test_python_execution_role_requires_an_actual_validator(self):
        cases = (
            ("python prototype.py", "unknown", "not_applicable"),
            ("python3 scripts/prototype.py", "unknown", "not_applicable"),
            ("python3 /tmp/prototype.py", "exploration", "not_applicable"),
            ("python -m pytest", "validation", "pytest"),
            ("python3 -B -m pytest -q", "validation", "pytest"),
            ("python3 focused_self_test.py", "validation", "python3"),
            ("unknown-validator", "unknown", "not_applicable"),
        )
        for cmd, role, validator in cases:
            with self.subTest(cmd=cmd):
                command = replace(
                    self.verification,
                    parsed_command={"cmd": cmd, "workdir": str(self.capture.cwd)},
                )
                self.assertEqual(
                    h.dogfood_command_role(command.parsed_command, self.capture.cwd),
                    role,
                )
                profile = h.validation_execution_profile(command, self.capture.cwd)
                self.assertEqual(profile["execution_role"], role)
                self.assertEqual(profile["validator"], validator)

    def test_unknown_compound_cannot_recover_failure_or_certify_success(self):
        for exit_code in (0, 101):
            validation = replace(self.verification, exit_code=exit_code)
            ambiguous = replace(validation, sequence=validation.completion_sequence + 1,
                completion_sequence=validation.completion_sequence + 2,
                parsed_command={"cmd": "cargo test || true"}, exit_code=0)
            result = h.meaningful_resume_validation(replace(self.capture, commands=(validation, ambiguous)), 0)
            self.assertFalse(result["qualified"])
            self.assertEqual(result["terminal_exit_code"], exit_code)
            self.assertEqual(result["unresolved_terminal_failure"], exit_code != 0)
        for changes in ({"exit_code": None}, {"exit_code": True}, {"termination": None},
            {"termination": "signaled"}, {"evidence_state": "indeterminate"}):
            result = h.meaningful_resume_validation(replace(self.capture,
                commands=(replace(self.verification, **changes),)), 0)
            self.assertFalse(result["qualified"])

    def test_assertion_heredoc_and_bounded_find_report_controls(self):
        assertion = "command -v python3; PYTHONPATH=src python3 - <<'PY'\nfrom package import Signer\n" \
            "signer = Signer(b'key')\nfor mode in ('concat', 'hmac'):\n" \
            "    signed = signer.sign(mode.encode())\n    assert signer.unsign(signed) == mode.encode()\nPY\n"
        validation = replace(self.verification, parsed_command={"cmd": assertion})
        result = h.meaningful_resume_validation(replace(self.capture, commands=(validation,)), 0)
        self.assertTrue(result["qualified"])
        for exit_code, state in ((101, "completed"), (None, "indeterminate")):
            failed = replace(validation, exit_code=exit_code, evidence_state=state,
                termination="exited" if exit_code is not None else None)
            self.assertFalse(h.meaningful_resume_validation(replace(self.capture, commands=(failed,)), 0)["qualified"])
        report = replace(validation, sequence=validation.completion_sequence + 1,
            completion_sequence=validation.completion_sequence + 2,
            parsed_command={"cmd": "find rebuild/.local/validation/checks -maxdepth 1 -type f -print -exec sed -n '1,220p' {} \\;"})
        result = h.meaningful_resume_validation(replace(self.capture, commands=(validation, report)), 0)
        self.assertTrue(result["qualified"])
        self.assertEqual(result["terminal_sequence"], validation.sequence)

    def test_assertion_script_and_find_execution_fail_closed(self):
        for body in ("print('tests passed')", "assert True", "import os\nos.system('touch changed')\nassert actual == expected",
            "try:\n    assert actual == expected\nexcept:\n    pass", "for item in []:\n    assert item == expected",
            "items = [1]\nitems = []\nfor item in items:\n    assert item == expected"):
            command = "python3 - <<'PY'\n" + body + "\nPY\n"
            self.assertEqual(h.command_role({"cmd": command}), "unknown")
        for command in ("find logs -maxdepth 1 -type f -print -exec sed -i '1,220p' {} \\;",
            "find logs -maxdepth 1 -type f -print -exec sh -c 'echo success' {} \\;",
            "find logs -maxdepth 1 -type f -print -exec sed -n '1,220p' {} \\; ; touch changed"):
            self.assertEqual(h.command_role({"cmd": command}), "unknown")

    def test_validation_help_is_reporting_and_cannot_recover_failure(self):
        validation = replace(self.verification, exit_code=101)
        for cmd in ("cargo test --help", "python3 -m unittest --help", "pytest --version",
            "rebuild/scripts/validate focused help -- cargo test --help"):
            report = replace(validation, sequence=validation.completion_sequence + 1,
                completion_sequence=validation.completion_sequence + 2, parsed_command={"cmd": cmd}, exit_code=0)
            result = h.meaningful_resume_validation(replace(self.capture, commands=(validation, report)), 0)
            self.assertTrue(result["unresolved_terminal_failure"])
            self.assertEqual(result["terminal_exit_code"], 101)

    def assert_nonexecuting_verification(self, cmd):
        report = replace(self.verification, parsed_command={"cmd": cmd}, exit_code=0)
        only = replace(self.capture, commands=(report,))
        result = h.meaningful_resume_validation(only, 0)
        self.assertFalse(result["qualified"])
        self.assertIsNone(result["terminal_sequence"])
        self.failure(only, "post_change_validation_missing", "behavior_contract")

        failed = replace(self.verification, parsed_command={"cmd": "pytest"}, exit_code=1)
        report = replace(report, sequence=failed.completion_sequence + 1,
            completion_sequence=failed.completion_sequence + 2)
        changed = replace(self.capture, commands=(failed, report))
        result = h.meaningful_resume_validation(changed, 0)
        self.assertFalse(result["qualified"])
        self.assertFalse(result["recovered_intermediate_failure"])
        self.assertTrue(result["unresolved_terminal_failure"])
        self.assertEqual(result["terminal_sequence"], failed.sequence)
        self.assertEqual(result["terminal_exit_code"], 1)
        self.failure(changed, "terminal_validation_failed", "product_integration")

        # Reporting also leaves an existing genuine success intact.
        successful = replace(changed, commands=(replace(failed, exit_code=0), report))
        self.assertTrue(h.meaningful_resume_validation(successful, 0)["qualified"])
        self.assertEqual(self.inspect(successful), "01" * 16)

        succeeded = replace(failed, sequence=report.completion_sequence + 1,
            completion_sequence=report.completion_sequence + 2, exit_code=0)
        recovered = replace(changed, commands=(*changed.commands, succeeded))
        result = h.meaningful_resume_validation(recovered, 0)
        self.assertTrue(result["qualified"])
        self.assertTrue(result["recovered_intermediate_failure"])
        self.assertFalse(result["unresolved_terminal_failure"])
        self.assertEqual(result["intermediate_failure_count"], 1)
        self.assertEqual(result["terminal_sequence"], succeeded.sequence)
        self.assertEqual(self.inspect(recovered), "01" * 16)

    def test_nonexecuting_modes_cannot_verify_or_recover_through_intake(self):
        for cmd in (
            "pytest --collect-only", "pytest --co", "pytest --collectonly",
            "pytest --setup-plan", "pytest --fixtures", "pytest --funcargs", "pytest --fixtures-per-test",
            "ctest -N", "ctest --show-only", "ctest --show-only=human",
            "ctest --show-only=json-v1", "ctest --list-presets",
            "cargo test -- --list", "cargo +stable test -- --list",
            "ruff check --show-files", "ruff check --show-settings",
            "go test -list .", "go test -list=.", "go test -args -test.list=.",
            "go test -test.list .", "go test -n", "go build -n=true", "go vet -n",
            "make -n test", "make check --just-print", "make check --dry-run", "make check --recon",
            "gradle test -m", "gradle check --dry-run", "./gradlew test --task-graph",
        ):
            with self.subTest(cmd=cmd):
                self.assert_nonexecuting_verification(cmd)

    def test_nonexecuting_modes_keep_existing_wrapper_semantics(self):
        for cmd in ("pytest --collect-only", "ctest --show-only=json-v1", "ruff check --show-files"):
            wrapped = [cmd, "env TEST_MODE=1 " + cmd,
                "bash -lc " + shlex.quote(cmd), "sh -c " + shlex.quote(cmd),
                "zsh -lc " + shlex.quote(cmd),
                "rebuild/scripts/validate focused collection -- " + cmd]
            if cmd.startswith(("pytest ", "ruff ")):
                wrapped += [python + " -m " + cmd for python in ("python", "python3", "python3 -B")]
                wrapped += ["rebuild/scripts/validate focused collection -- env TEST_MODE=1 python3 -m " + cmd]
            for command in wrapped:
                with self.subTest(cmd=command):
                    self.assert_nonexecuting_verification(command)
            argv = shlex.split(cmd)
            for parsed in (cmd, argv, {"argv": argv}, {"command": cmd},
                {"program": argv[0], "args": argv[1:]}):
                with self.subTest(parsed=parsed):
                    command = replace(self.verification, parsed_command=parsed)
                    self.failure(replace(self.capture, commands=(command,)),
                        "post_change_validation_missing", "behavior_contract")

    def test_legitimate_validation_and_recovery_remain_accepted(self):
        for cmd in (
            "pytest -q", "pytest --setup-show", "pytest -- tests/--collect-only",
            "python -m pytest", "python3 -B -m pytest -q", "python3 -m unittest discover",
            "python3 -m compileall src", "python3 -m sphinx docs build", "sphinx-build docs build",
            "python3 check_self_test.py", "python3 harness.py self-test",
            "cargo test", "cargo +stable test --no-run", "cargo test -- --nocapture",
            "cargo check", "cargo build", "cargo clippy", "cargo-clippy", "cargo fmt -- --check",
            "ruff check .", "ruff format --check .", "python3 -m ruff check .",
            "npm test", "pnpm run check", "yarn lint", "npm run build",
            "go test ./...", "go test -list=", "go test -n=false", "go build ./...", "go vet ./...",
            "make test", "cmake --build build", "ctest --output-on-failure", "ctest -R selected",
            "mvn verify", "gradle test", "./gradlew check",
            "env TEST_MODE=1 cargo check", "bash -lc 'cargo build'",
            "rebuild/scripts/validate focused tests -- python3 -m pytest",
        ):
            with self.subTest(cmd=cmd):
                failed = replace(self.verification, parsed_command={"cmd": cmd}, exit_code=1)
                succeeded = replace(failed, sequence=failed.completion_sequence + 1,
                    completion_sequence=failed.completion_sequence + 2, exit_code=0)
                for commands in ((succeeded,), (failed, succeeded)):
                    capture = replace(self.capture, commands=commands)
                    result = h.meaningful_resume_validation(capture, 0)
                    self.assertTrue(result["qualified"])
                    self.assertEqual(result["recovered_intermediate_failure"], len(commands) == 2)
                    self.assertEqual(self.inspect(capture), "01" * 16)

    def test_recall_transport_and_identity_are_evidence_failures(self):
        recall = self.capture.successful_calls("recall")[0]
        issue = EvidenceTransportIssue(recall.sequence, recall.turn_id, recall.call_id, "volicord", "recall", "malformed_mcp_completion")
        self.failure(replace(self.capture, evidence_transport_issues=(issue,)), "recall_transport_incomplete", "evidence")
        malformed = replace(recall, result={"project_id": "01" * 16})
        bad_identity = replace(recall, result={**recall.result, "project_id": "ab" * 16})
        for call, basis in ((malformed, "recall_transport_incomplete"), (bad_identity, "recall_identity_or_project_invalid")):
            self.failure(replace(self.capture, tool_calls=tuple(call if c is recall else c for c in self.capture.tool_calls)), basis, "evidence")

    def test_mutating_commands_cannot_be_ignored_as_inspection(self):
        for command in ("sed -i s/a/b/ src/a.rs", "find . -delete", "git diff --output=report", "git status --short && python3 scripts/edit.py"):
            self.assertFalse(command_is_repository_inspection({"cmd": command}))

    def test_textual_success_report_is_not_verification(self):
        report = replace(self.verification, parsed_command={"cmd": "echo tests passed"})
        self.failure(replace(self.capture, commands=tuple(report if c is self.verification else c for c in self.capture.commands)),
            "post_change_validation_missing", "behavior_contract")

    def test_order_baseline_and_scope_have_separate_bases(self):
        recall = self.capture.successful_calls("recall")[0]
        early = replace(self.capture.path_observations[0], sequence=recall.sequence - 1)
        self.failure(replace(self.capture, path_observations=(early, *self.capture.path_observations)),
            "pre_recall_repository_access_or_order_violation", "behavior_contract")
        checkpoint = self.capture.successful_calls("checkpoint_record")[-1]
        wrong = replace(checkpoint, arguments={**checkpoint.arguments, "baseline_analysis_snapshot_id": "ff" * 32})
        self.failure(replace(self.capture, tool_calls=tuple(wrong if c is checkpoint else c for c in self.capture.tool_calls)),
            "baseline_invalid", "behavior_contract")
        self.failure(replace(self.capture, tool_calls=tuple(c for c in self.capture.tool_calls
            if not(c.operation == "materiality_review" and c.arguments.get("action") == "inspect"))),
            "scope_or_authority_missing", "behavior_contract")

    def test_unknown_failure_basis_is_an_internal_invariant(self):
        with self.assertRaises(AssertionError):
            campaign.ResumeContractError("unmaintained")
        error = campaign.ResumeContractError("validator_invariant_failure")
        self.assertEqual(error.domain, "validation_internal")


class LearningContinuityTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self.descriptor = real_session_fixture("volicord", 1, "0" * 40, self.root,
            materiality_obligations="learning_deliberation")
        captures = self.descriptor["evidence"]["captures"]
        self.work = h.load_codex_capture(self.root / captures["work"]["file"])
        self.resume = h.load_codex_capture(self.root / captures["resume"]["file"])
        self.begin = next(c for c in self.work.calls("learning_deliberation") if c.arguments["action"] == "begin")
        self.frontier = min(c.sequence for c in h.meaningful_work_path_observations(self.work))
        self.recall = self.resume.successful_calls("recall")[0]
        self.item = self.recall.result["learning_context"][0]

    def evaluate_capture(self, resume):
        loader = h.parse_capture_member
        resume_name = self.descriptor["evidence"]["captures"]["resume"]["file"]
        with patch.object(h, "parse_capture_member", side_effect=lambda member:
            resume if member.path.name == Path(resume_name).name else loader(member)):
            return h.real_session_evidence(self.descriptor, kind="volicord", cycle=1, repository_revision="0" * 40)

    def test_redundant_recall_is_reviewable_but_project_conflict_is_hard(self):
        import machine_findings as machine
        repeated = replace(self.recall, call_id="redundant-recall", sequence=self.recall.sequence + 1,
            completion_sequence=self.recall.completion_sequence + 1)
        value = self.evaluate_capture(replace(self.resume, tool_calls=(*self.resume.tool_calls, repeated)))
        findings = {f["check"]: f for f in machine.from_observation(value)}
        self.assertEqual(findings["procedure_invocation_counts"]["disposition"], "advisory")
        self.assertEqual(findings["repository_bound_project_resolution"]["status"], "confirmed_pass")
        self.assertEqual(findings["measured_project_identity"]["status"], "confirmed_pass")
        conflict = replace(repeated, result={**repeated.result, "project_id": "ff" * 16})
        value = self.evaluate_capture(replace(self.resume, tool_calls=(*self.resume.tool_calls, conflict)))
        finding = next(f for f in machine.from_observation(value) if f["check"] == "measured_project_identity")
        self.assertEqual(finding["status"], "confirmed_violation")
        self.assertEqual(finding["disposition"], "hard_blocking")

    def test_numeric_failed_validation_and_unknown_command_have_distinct_authority(self):
        import machine_findings as machine
        verification = next(c for c in reversed(self.resume.commands) if h.dogfood_command_role(c.parsed_command, self.resume.cwd) == "validation")
        for changed, expected_status, expected_disposition in (
            (replace(verification, exit_code=1), "confirmed_violation", "hard_blocking"),
            (replace(verification, exit_code=None, evidence_state="indeterminate"), "indeterminate", "qualitative_review_required"),
        ):
            value = self.evaluate_capture(replace(self.resume, commands=tuple(changed if c is verification else c for c in self.resume.commands)))
            finding = next(f for f in machine.from_observation(value) if f["check"] == "required_validation_execution")
            self.assertEqual(finding["status"], expected_status)
            self.assertEqual(finding["disposition"], expected_disposition)

    def trace(self, work=None):
        return h.learning_deliberation_trace(work or self.work,
            review_id=self.begin.arguments["review_candidate_id"],
            dimension_id=self.begin.arguments["dimension_id"], first_write_sequence=self.frontier)

    def recalled(self, items, health=None, basis=None, project=None):
        result = {**self.recall.result, "learning_context": items,
            "learning_context_health": health or {"state": "available"}}
        if project is not None:
            result["project_id"] = project
        recall = replace(self.recall, result=result)
        resume = replace(self.resume, tool_calls=tuple(recall if c is self.recall else c for c in self.resume.tool_calls))
        return h.learning_recall_facts(resume, "learning_deliberation", basis if basis is not None else self.trace()[1])[0]

    def with_other_deliberation(self, same_review=False):
        calls = []
        for call in self.work.calls("learning_deliberation"):
            arguments = {**call.arguments}
            result = {**call.result, "deliberation_candidate_id": "af" * 16}
            if arguments["action"] == "begin":
                arguments.update(review_candidate_id=self.begin.arguments["review_candidate_id"] if same_review else "ae" * 16,
                    dimension_id="other-dimension")
                result.update(materiality_review_candidate_id=arguments["review_candidate_id"], dimension_id="other-dimension")
            else:
                arguments["deliberation_candidate_id"] = "af" * 16
            calls.append(replace(call, call_id="other-" + call.call_id, arguments=arguments, result=result))
        return replace(self.work, tool_calls=(*self.work.tool_calls, *calls))

    def test_relevant_trace_among_multiple_completed_deliberations(self):
        for same_review in (False, True):
            work = self.with_other_deliberation(same_review)
            valid, basis = self.trace(work)
            self.assertTrue(valid, basis)
            self.assertEqual(basis["deliberation_candidate_id"], self.item["candidate_id"])
            self.assertEqual(basis["transition_count"], 4)
            baseline = work.successful_calls("repository_analyze")[0]
            self.assertTrue(h.work_blocker_behavior_observations(work, "learning_deliberation", baseline, self.frontier)[0])

    def test_full_evaluator_carries_selected_identity_into_flat_recall(self):
        work = self.with_other_deliberation()
        historical = {**self.item, "candidate_id": "af" * 16, "materiality_review_candidate_id": "ae" * 16}
        for items, expected in (([historical, self.item], "passed"), ([historical], "failed")):
            recall = replace(self.recall, result={**self.recall.result, "learning_context": items})
            resume = replace(self.resume, tool_calls=tuple(recall if c is self.recall else c for c in self.resume.tool_calls))
            loader = h.parse_capture_member
            work_name = self.descriptor["evidence"]["captures"]["work"]["file"]
            resume_name = self.descriptor["evidence"]["captures"]["resume"]["file"]
            with patch.object(h, "parse_capture_member", side_effect=lambda member:
                work if member.path.name == Path(work_name).name else resume if member.path.name == Path(resume_name).name else loader(member)):
                result = h.real_session_evidence(self.descriptor, kind="volicord", cycle=1, repository_revision="0" * 40)
            self.assertEqual(result["checks"]["learning_deliberation_order"], "passed")
            self.assertEqual(result["checks"]["learning_recall_continuity"], expected)

    def test_duplicate_relevant_begins_and_candidate_identity_are_ambiguous(self):
        for candidate_id in (self.item["candidate_id"], "af" * 16):
            duplicate = replace(self.begin, call_id="duplicate-begin",
                result={**self.begin.result, "deliberation_candidate_id": candidate_id})
            self.assertFalse(self.trace(replace(self.work, tool_calls=(*self.work.tool_calls, duplicate)))[0])
        other = self.with_other_deliberation()
        self.assertFalse(self.trace(replace(other, tool_calls=tuple(c for c in other.tool_calls if c is not self.begin)))[0])

    def test_orphan_cross_candidate_and_wrong_project_transitions_fail(self):
        work = self.with_other_deliberation()
        response = next(c for c in work.calls("learning_deliberation") if c.arguments["action"] == "respond_select")
        for arguments, result in (
            ({**response.arguments, "deliberation_candidate_id": "af" * 16}, response.result),
            (response.arguments, {**response.result, "deliberation_candidate_id": "af" * 16}),
            ({**response.arguments, "deliberation_candidate_id": "ff" * 16}, {**response.result, "deliberation_candidate_id": "ff" * 16}),
            ({**response.arguments, "project_id": "ff" * 16}, response.result),
        ):
            changed = replace(response, arguments=arguments, result=result)
            self.assertFalse(self.trace(replace(work, tool_calls=tuple(changed if c is response else c for c in work.tool_calls)))[0])
        orphan = replace(response, call_id="orphan", arguments={**response.arguments, "deliberation_candidate_id": "ff" * 16},
            result={**response.result, "deliberation_candidate_id": "ff" * 16})
        self.assertFalse(self.trace(replace(work, tool_calls=(*work.tool_calls, orphan)))[0])

    def test_selected_state_chronology_and_non_decision_invariants(self):
        complete = next(c for c in self.work.calls("learning_deliberation") if c.arguments["action"] == "complete")
        response = next(c for c in self.work.calls("learning_deliberation") if c.arguments["action"] == "respond_select")
        for original, changed in (
            (complete, replace(complete, completion_sequence=self.frontier + 1)),
            (complete, replace(complete, result={**complete.result, "canonical_decision": True})),
            (complete, replace(complete, result={**complete.result, "state": {"state": "feedback_provided"}})),
            (response, replace(response, arguments={**response.arguments, "user_turn": "Uncaptured answer"})),
            (self.begin, replace(self.begin, result={**self.begin.result, "recommendation": "Choose now"})),
        ):
            self.assertFalse(self.trace(replace(self.work, tool_calls=tuple(changed if c is original else c for c in self.work.tool_calls)))[0])

    def test_flat_recall_selects_exact_current_candidate_among_history(self):
        historical = {**self.item, "candidate_id": "af" * 16, "materiality_review_candidate_id": "ae" * 16,
            "baseline_analysis_snapshot_id": "bf" * 32}
        self.assertTrue(self.recalled([historical, self.item]))
        self.assertTrue(self.recalled([self.item, historical], {"state": "available", "omitted_count": 8}))
        self.assertFalse(self.recalled([historical]))
        self.assertFalse(self.recalled([self.item, self.item]))
        self.assertFalse(self.recalled([self.item], basis={}))
        self.assertFalse(self.recalled([self.item], project="ff" * 16))

    def test_recall_rejects_wrong_basis_or_nonterminal_canonical_item(self):
        for field in ("candidate_id", "goal_context_id", "baseline_analysis_snapshot_id",
            "engineering_choice_discovery_candidate_id", "materiality_review_candidate_id", "dimension_id"):
            self.assertFalse(self.recalled([{**self.item, field: "unrelated"}]), field)
        for field, value in (("canonical_decision", True), ("state", {"state": "awaiting_agent_feedback"}),
            ("state", {"state": "skipped"}), ("state", None)):
            self.assertFalse(self.recalled([{**self.item, field: value}]))
        self.assertFalse(self.recalled([{"learning_deliberation": self.item}]))

    def test_required_learning_evidence_cannot_be_withheld(self):
        for health in ({"state": "unavailable"}, {"state": "degraded", "withheld_count": 1}):
            for items in ([], [self.item]):
                self.assertFalse(self.recalled(items, health))
        self.assertFalse(self.recalled([], {"state": "available", "omitted_count": 1}))

    def test_non_deliberation_controls_keep_empty_context_precision(self):
        for behavior in ("learning_routine_control", "research_or_no_question"):
            self.assertFalse(h.learning_recall_facts(self.resume, behavior, None)[0])
            empty = replace(self.recall, result={**self.recall.result, "learning_context": []})
            resume = replace(self.resume, tool_calls=tuple(empty if c is self.recall else c for c in self.resume.tool_calls))
            self.assertTrue(h.learning_recall_facts(resume, behavior, None)[0])


def check_resume_regressions():
    result = unittest.TextTestRunner().run(unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromTestCase(case)
        for case in (ResumeTests, LearningContinuityTests)))
    if not result.wasSuccessful():
        raise AssertionError("resume evidence regressions failed")


if __name__ == "__main__":
    check_resume_regressions()
