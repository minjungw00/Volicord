import unittest

import machine_findings as machine
import review_triage


class ReviewTriageTests(unittest.TestCase):
    def test_observed_investigation_failure_requests_scope_review(self):
        observation = {'capture_sha256': {'work': 'a' * 64},
            'evaluation_contract': 'naturalistic-observation-1',
            'checks': {'hidden_material_discovery_order': 'passed'},
            'work_evidence_basis': {'hidden_investigation_state': 'indeterminate',
                'hidden_investigation_unresolved_inspections_all_failed': True}}
        finding, = machine.from_observation(observation)
        self.assertEqual(review_triage.route(finding), ('independent_judgment', 'authority_and_inquiry'))
        observation['work_evidence_basis']['hidden_investigation_unresolved_inspections_all_failed'] = False
        finding, = machine.from_observation(observation)
        self.assertEqual(review_triage.route(finding), ('capture_gap', 'investigation_completion'))

    def test_authority_and_learning_select_relevant_criteria_and_share_one_inspection(self):
        cases = {
            'appropriate_inquiry_outcome': 'semantic_authority_requires_independent_review',
            'pre_write_materiality_work_authority': 'semantic_authority_requires_independent_review',
            'resume_materiality_work_authority': 'semantic_authority_requires_independent_review',
            'learning_participation': 'runtime_learning_active_requires_post_hoc_review',
            'learning_recall_continuity': 'runtime_learning_active_requires_post_hoc_review',
        }
        index = {'machine_findings': {f'w/{check}': {'sample_id': 'w', 'finding':
            machine.finding(check, 'indeterminate', {'reason': reason})}
            for check, reason in cases.items()}}
        specs = [{'sample_id': 'w', 'group': group, 'name': name} for group, name in (
            ('interaction', 'question_necessity_and_relevance'), ('interaction', 'learning_fork_value'),
            ('interaction', 'routine_detail_omission'), ('context_recovery', 'goal_decision_rationale_state_and_open_questions'),
            ('interaction', 'decision_comprehension_when_applicable'))]
        inspected = []
        plan = review_triage.prepared_plan(index, specs, [{'assessment': 'not_reviewed'}] * len(specs),
            lambda _: False, lambda spec: inspected.append(spec['name']) or [])
        self.assertEqual([(p['subject'], p['criterion_numbers'], p['shared_criterion_numbers']) for p in plan],
            [('authority_and_inquiry', [1, 3, 4], []), ('learning_exchange', [2], [3, 4]),
             ('interaction', [5], [])])
        self.assertEqual(len(inspected), 5)

    def test_preparation_routes_unready_criteria_without_repeating_inspection(self):
        items = {
            'w/pre_write_materiality_work_authority': {'sample_id': 'w', 'finding': machine.finding(
                'pre_write_materiality_work_authority', 'indeterminate', {'reason': 'semantic_authority_requires_independent_review'})},
            'w/hidden_material_discovery_order': {'sample_id': 'w', 'finding': machine.finding(
                'hidden_material_discovery_order', 'indeterminate', {'reason': 'hidden_investigation_indeterminate'})},
        }
        specs = [{'sample_id': 'w', 'group': 'authority', 'name': name}
                 for name in ('pending', 'already-resolved', 'insufficient', 'missing', 'human')]
        assessments = [{'assessment': state} for state in ('not_reviewed', 'satisfied', 'insufficient_evidence',
                                                             'not_reviewed', 'not_reviewed')]
        plan = review_triage.prepared_plan({'machine_findings': items}, specs, assessments,
            lambda spec: spec['name'] == 'human', lambda spec: ['rollback'] if spec['name'] == 'missing' else [])
        routes = {item['route']: item for item in plan}
        self.assertEqual(routes['capture_gap']['criterion_numbers'], [])
        self.assertEqual(routes['independent_judgment']['criterion_numbers'], [1])
        self.assertEqual(set(routes['independent_judgment']['pending_evidence']), {3, 4})
        self.assertEqual(routes['capture_gap']['finding_locators'][0]['json_pointer'], '/w~1hidden_material_discovery_order')

    def test_verification_only_resume_reuses_the_execution_transport_review(self):
        continuation = {'fresh_resume_session': True, 'repository_bound_project_resolution': True,
            'recall_before_inspection_and_continuation': True, 'recalled_checkpoint_work_state': 'completed',
            'last_material_change_sequence': None, 'final_behavior_contradicts_completed_state': False,
            'failure_basis': 'post_change_validation_missing'}
        validation = {'status': 'indeterminate', 'basis': {'execution_coverage_limits': [{'state': 'unsupported'}]}}
        observation = {'capture_sha256': {'work': 'a' * 64},
            'evaluation_contract': 'naturalistic-observation-1', 'continuation_basis': continuation,
            'checks': {'resume_pre_work_repository_baseline': 'failed', 'meaningful_recalled_continuation': 'failed'},
            'machine_facts': {'required_validation_execution': validation}}

        findings = {f['check']: f for f in machine.from_observation(observation)}
        baseline = findings['resume_pre_work_repository_baseline']
        resumed = findings['meaningful_recalled_continuation']
        execution = findings['required_validation_execution']
        self.assertEqual(baseline['status'], 'not_observed')
        self.assertEqual(review_triage.route(baseline)[0], 'observation_scope')
        self.assertEqual(resumed['status'], 'indeterminate')
        self.assertEqual(review_triage.route(resumed), review_triage.route(execution))
        for field, incompatible in (('last_material_change_sequence', 25),
                                    ('final_behavior_contradicts_completed_state', True)):
            changed = {**observation, 'continuation_basis': {**continuation, field: incompatible}}
            result = {f['check']: f['status'] for f in machine.from_observation(changed)}
            self.assertEqual(result['resume_pre_work_repository_baseline'], 'confirmed_violation')
            self.assertEqual(result['meaningful_recalled_continuation'], 'confirmed_violation')

    def test_scoped_check_attribution_gap_routes_without_hiding_contradictions(self):
        basis = {'observations': [{'lifecycle_basis': {'scoped_check_receipt_attribution_gap': {'sequence': 5}}}]}
        unknown = machine.finding('shared_answer_integrity', 'indeterminate', basis)
        conflict = machine.finding('shared_answer_integrity', 'confirmed_violation', basis)
        self.assertEqual(review_triage.route(unknown), ('capture_gap', 'scoped_check_receipt_attribution'))
        self.assertEqual(review_triage.route(conflict), ('blocking_evidence', 'shared_answer_integrity'))

    def test_hard_findings_route_by_certainty_and_evidence(self):
        decision = 'recorded_decision_integrity'
        transport = {'decision_transport_issues': [{'session_role': 'resume'}]}
        unclear = {'decision_attempts': [{'recording_outcome': 'indeterminate',
            'canonical_result_conflict': False}]}
        conflicting_result = {'decision_attempts': [{'recording_outcome': 'indeterminate',
            'canonical_result_conflict': True}]}
        cases = (
            (decision, 'confirmed_violation', transport, 'blocking_evidence', decision,
                'investigate_confirmed_violation'),
            (decision, 'not_observed', {'required_session_captures_observed': False},
                'missing_observation', decision, 'await_observation_evidence'),
            (decision, 'indeterminate', transport, 'capture_gap', 'decision_recording_transport',
                'recover_execution_evidence'),
            (decision, 'indeterminate', unclear, 'capture_gap', 'decision_recording_transport',
                'recover_execution_evidence'),
            (decision, 'indeterminate', conflicting_result, 'missing_observation', decision,
                'await_observation_evidence'),
            ('raw_hash', 'indeterminate', {'expected': 'exact'}, 'missing_observation', 'raw_hash',
                'await_observation_evidence'),
        )
        for check, status, basis, route, subject, action in cases:
            with self.subTest(check=check, status=status, basis=basis):
                finding = machine.finding(check, status, basis)
                self.assertEqual(machine.evaluation_state([finding]), 'hard_blocked')
                index = {'machine_findings': {f'work/{check}': {'sample_id': 'work', 'finding': finding}}}
                group, = review_triage.prepared_plan(index, [], [], lambda _: False, lambda _: [])
                self.assertEqual((group['route'], group['subject'], group['next_action']), (route, subject, action))
                self.assertEqual(group['criterion_numbers'], [])
                locator, = group['finding_locators']
                self.assertEqual((locator['status'], locator['disposition']), (status, 'hard_blocking'))
                result = review_triage.build({'works': [{'work_slot_id': 'work', 'findings': [finding]}],
                    'journeys': [], 'candidate_head': 'candidate', 'run_id': 'run',
                    'interaction_diagnostics': {'counts': {'canonical_decision_count': 0}}})
                triage, = result['groups']
                self.assertEqual((triage['route'], triage['subject']), (route, subject))
                self.assertEqual(triage['findings'], [{'check': check, 'status': status, 'disposition': 'hard_blocking'}])
                self.assertFalse(result['qualification_changed'])

    def test_confirmed_records_with_incomplete_host_path_coverage_share_one_followup(self):
        dependent = ['source_grounded_checkpoint', 'plain_task_goal_linkage',
                     'recall_matches_checkpoint_decision_and_context']
        observation = {'capture_sha256': {'work': 'a' * 64},
                       'evaluation_contract': 'naturalistic-observation-1',
                       'checks': {check: 'failed' for check in [*dependent, 'meaningful_recalled_continuation']},
                       'task_goal_basis': {'checkpoint_verification_reconciliation': {
                           'path_observation_gap': {'unobserved_reported_paths': ['src/main.rs'],
                                                    'dependent_checks': dependent}}}}
        findings = machine.from_observation(observation)
        result = review_triage.build({'works': [{'work_slot_id': 'work-a', 'findings': findings}],
                                      'journeys': [], 'candidate_head': 'candidate', 'run_id': 'run',
                                      'interaction_diagnostics': {'counts': {'canonical_decision_count': 0}}})
        grouped = next(group for group in result['groups'] if group['route'] == 'capture_gap')
        self.assertEqual({finding['check'] for finding in grouped['findings']}, set(dependent))
        self.assertEqual({finding['status'] for finding in grouped['findings']}, {'indeterminate'})
        self.assertEqual(next(group for group in result['groups'] if group['route'] == 'independent_judgment')
                         ['findings'][0]['status'], 'confirmed_violation')

    def test_groups_shared_evidence_and_preserves_outcomes(self):
        authority = {'reason': 'semantic_authority_requires_independent_review'}
        scoped = {'execution_coverage_limits': [{'state': 'unsupported'}],
                  'canonical_checkpoint_reconciliation': {'valid': True}}
        findings = [
            machine.finding('appropriate_inquiry_outcome', 'indeterminate', authority),
            machine.finding('recorded_user_owned_authority', 'indeterminate', authority),
            machine.finding('required_validation_execution', 'indeterminate', scoped),
            machine.finding('behavior_classification', 'not_observed',
                            {'reason': 'no_preassigned_naturalistic_behavior'}),
            machine.finding('raw_hash', 'confirmed_violation', {'expected': 'exact'}),
        ]
        plan = review_triage.build({'works': [{'work_slot_id': 'work-a', 'findings': findings}],
                                   'journeys': [], 'candidate_head': 'candidate', 'run_id': 'run',
                                   'interaction_diagnostics': {'counts': {'canonical_decision_count': 0}}})
        self.assertEqual(plan['group_counts'], {'blocking_evidence': 1, 'capture_gap': 1,
                                                'independent_judgment': 1, 'observation_scope': 1})
        self.assertEqual(plan['finding_counts'], {'confirmed_violation': 1, 'indeterminate': 3, 'not_observed': 1})
        self.assertEqual(len(next(group for group in plan['groups'] if group['route'] == 'independent_judgment')['findings']), 2)
        self.assertFalse(plan['qualification_changed'])
