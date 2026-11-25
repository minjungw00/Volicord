import unittest

import machine_findings as machine
import review_triage


class ReviewTriageTests(unittest.TestCase):
    def test_scoped_check_attribution_gap_routes_without_hiding_contradictions(self):
        basis = {'observations': [{'lifecycle_basis': {'scoped_check_receipt_attribution_gap': {'sequence': 5}}}]}
        unknown = machine.finding('shared_answer_integrity', 'indeterminate', basis)
        conflict = machine.finding('shared_answer_integrity', 'confirmed_violation', basis)
        self.assertEqual(review_triage.route(unknown), ('capture_gap', 'scoped_check_receipt_attribution'))
        self.assertEqual(review_triage.route(conflict), ('blocking_evidence', 'shared_answer_integrity'))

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
