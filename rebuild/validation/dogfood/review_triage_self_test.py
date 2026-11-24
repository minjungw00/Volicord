import unittest

import machine_findings as machine
import review_triage


class ReviewTriageTests(unittest.TestCase):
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
