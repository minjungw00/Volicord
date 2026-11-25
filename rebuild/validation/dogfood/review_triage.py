"""Route verified evaluation findings to shared evidence or missing prerequisites."""
from collections import Counter

import machine_findings as machine


SEMANTIC_FAMILIES = {
    'semantic_authority_requires_independent_review': 'authority_and_inquiry',
    'runtime_learning_active_requires_post_hoc_review': 'learning_exchange',
    'verified_resume_execution_requires_scope_review': 'resume_scope',
}


def route(finding):
    """Describe the next source of evidence without deciding any criterion."""
    kind = finding['check']
    basis = finding['basis']
    reason = basis.get('reason')
    if finding['disposition'] == machine.Disposition.HARD:
        return 'blocking_evidence', kind
    if reason == 'checkpoint_path_observation_gap':
        return 'capture_gap', 'checkpoint_path_observation_gap'
    if reason == 'resume_validation_execution_transport':
        return 'capture_gap', 'execution_transport'
    if finding['status'] == machine.Status.NOT_OBSERVED:
        if reason in {'no_preassigned_naturalistic_behavior', 'runtime_learning_participation_not_active',
                      'pre_write_baseline_outside_verification_only_resume'}:
            return 'observation_scope', reason
        return 'missing_observation', kind
    if kind == 'shared_answer_integrity':
        observations = basis.get('observations', [])
        if any(item.get('lifecycle_basis', {}).get('scoped_check_receipt_attribution_gap') for item in observations):
            return 'capture_gap', 'scoped_check_receipt_attribution'
        if any(item.get('invocation_sequence') is None for item in observations):
            return 'capture_gap', 'recall_invocation_binding'
        if any(item.get('status') == 'indeterminate' for item in observations):
            return 'missing_observation', 'recall_historical_basis'
    if kind == 'required_validation_execution' and basis.get('execution_coverage_limits'):
        return 'capture_gap', 'execution_transport'
    return 'independent_judgment', SEMANTIC_FAMILIES.get(reason, kind)


def build(evaluation):
    """One Work/evidence question per group, with every original finding preserved."""
    groups = {}
    for records, scope, identity in ((evaluation['works'], 'work', 'work_slot_id'),
                                      (evaluation['journeys'], 'journey', 'repository_class')):
        for record in records:
            for finding in record['findings']:
                if finding['disposition'] == machine.Disposition.ADVISORY:
                    continue
                destination, subject = route(finding)
                key = (destination, scope, record[identity], subject)
                groups.setdefault(key, []).append({
                    field: finding[field] for field in ('check', 'status', 'disposition')
                })
    entries = [dict(route=destination, scope=scope, identity=identity, subject=subject,
                    findings=sorted(findings, key=lambda finding: finding['check']))
               for (destination, scope, identity, subject), findings in sorted(groups.items())]
    diagnostic = evaluation['interaction_diagnostics']['counts']
    return {'kind': 'dogfood_review_triage', 'schema_version': 1,
            'evaluation_run_id': evaluation['run_id'], 'candidate_head': evaluation['candidate_head'],
            'finding_counts': dict(sorted(Counter(f['status'] for e in entries for f in e['findings']).items())),
            'group_counts': dict(sorted(Counter(e['route'] for e in entries).items())),
            'canonical_decisions_observed': diagnostic['canonical_decision_count'],
            'groups': entries, 'qualification_changed': False}
