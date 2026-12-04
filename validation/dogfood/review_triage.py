"""Route verified evaluation findings to shared evidence or missing prerequisites."""
from collections import Counter

from codex_events import DecisionRecordingOutcome
import machine_findings as machine


SEMANTIC_FAMILIES = {
    'semantic_authority_requires_independent_review': 'authority_and_inquiry',
    'runtime_learning_active_requires_post_hoc_review': 'learning_exchange',
    'verified_resume_execution_requires_scope_review': 'resume_scope',
    'repository_inspection_failed_scope_review': 'authority_and_inquiry',
}

INTERACTION_CRITERIA = {
    'appropriate_inquiry_outcome': {'question_necessity_and_relevance', 'correct_no_question_behavior',
        'repeat_behavior', 'unnecessary_interruption'},
    'pre_write_materiality_work_authority': {'explicit_material_handling_quality',
        'hidden_material_discovery_quality', 'routine_detail_omission'},
    'recorded_user_owned_authority': {'user_ownership', 'source_grounding',
        'decision_comprehension_when_applicable'},
    'hidden_material_discovery_order': {'hidden_material_discovery_quality'},
    'learning_participation': {'learning_fork_value', 'learning_alternatives_and_tradeoffs',
        'proportional_learning_cost', 'routine_detail_omission'},
    'learning_deliberation_order': {'pre_response_recommendation_anchoring',
        'post_response_feedback_quality', 'learning_implementation_fidelity'},
    'learning_not_canonical_decision': {'user_ownership', 'learning_implementation_fidelity'},
}


def route(finding):
    """Describe the next source of evidence without deciding any criterion."""
    kind = finding['check']
    status = finding['status']
    basis = finding['basis']
    reason = basis.get('reason')
    hard_blocking = finding['disposition'] == machine.Disposition.HARD
    if hard_blocking and status == machine.Status.VIOLATION:
        return 'blocking_evidence', kind
    if reason in {'checkpoint_path_observation_gap', 'resume_path_observation_gap',
                  'post_recall_repository_inspection_not_observed'}:
        return 'capture_gap', reason
    if reason in {'resume_validation_execution_transport', 'checkpoint_execution_attribution_gap'}:
        return 'capture_gap', 'execution_transport'
    if reason == 'hidden_investigation_indeterminate':
        return 'capture_gap', 'investigation_completion'
    if status == machine.Status.NOT_OBSERVED:
        if not hard_blocking and reason in {'no_preassigned_naturalistic_behavior',
                'runtime_learning_participation_not_active', 'pre_write_baseline_outside_verification_only_resume',
                'pre_write_authority_outside_verification_only_resume'}:
            return 'observation_scope', reason
        return 'missing_observation', kind
    if (kind == 'recorded_decision_integrity' and status == machine.Status.INDETERMINATE
            and (basis.get('decision_transport_issues') or any(
                attempt.get('recording_outcome') == DecisionRecordingOutcome.INDETERMINATE
                and attempt.get('canonical_result_conflict') is False
                for attempt in basis.get('decision_attempts', [])))):
        return 'capture_gap', 'decision_recording_transport'
    if kind == 'shared_answer_integrity':
        observations = basis.get('observations', [])
        if any(item.get('lifecycle_basis', {}).get('scoped_check_receipt_attribution_gap') for item in observations):
            return 'capture_gap', 'scoped_check_receipt_attribution'
        if any(item.get('invocation_sequence') is None for item in observations):
            return 'capture_gap', 'recall_invocation_binding'
        if any(item.get('status') == 'indeterminate' for item in observations):
            return 'missing_observation', 'recall_historical_basis'
    if kind == 'required_validation_execution' and (basis.get('execution_coverage_limits')
            or basis.get('canonical_checkpoint_reconciliation', {}).get('execution_attribution_gap')):
        return 'capture_gap', 'execution_transport'
    if hard_blocking:
        return 'missing_observation', kind
    return 'independent_judgment', SEMANTIC_FAMILIES.get(reason, kind)


def prepared_plan(index, specs, assessments, human_only, missing_surfaces):
    """Route exact pending criteria from the verified review package once."""
    by_sample = {}
    for number, (spec, assessment) in enumerate(zip(specs, assessments, strict=True), 1):
        if not human_only(spec) and assessment['assessment'] in {'not_reviewed', 'insufficient_evidence'}:
            by_sample.setdefault(spec['sample_id'], []).append((number, spec, assessment['assessment']))
    surface_gaps = {}
    groups = {}
    routed = set()

    def group_for(route_name, sample, subject):
        return groups.setdefault((route_name, sample, subject), {'route': route_name,
            'sample_id': sample, 'subject': subject, 'finding_locators': [], 'criterion_numbers': set(),
            'pending_evidence': {}})

    def add_criterion(group, number, spec, state):
        routed.add(number)
        if state == 'insufficient_evidence':
            group['pending_evidence'][number] = {'reason': 'previously_insufficient', 'required_surfaces': []}
            return
        if number not in surface_gaps:
            surface_gaps[number] = missing_surfaces(spec)
        if surface_gaps[number]:
            group['pending_evidence'][number] = {'reason': 'missing_required_surface',
                'required_surfaces': surface_gaps[number]}
        else:
            group['criterion_numbers'].add(number)

    for identity, item in sorted(index['machine_findings'].items()):
        finding = item['finding']
        if finding['disposition'] == machine.Disposition.ADVISORY:
            continue
        route_name, subject = route(finding)
        sample = item['sample_id']
        group = group_for(route_name, sample, subject)
        group['finding_locators'].append({'evidence_id': 'machine-findings',
            'json_pointer': '/' + identity.replace('~', '~0').replace('/', '~1'),
            'status': finding['status'], 'disposition': finding['disposition']})
        if route_name != 'independent_judgment':
            continue
        check = finding['check']
        permitted = machine.review_groups(check)
        precise_interaction = INTERACTION_CRITERIA.get(check)
        for number, spec, state in by_sample.get(sample, ()):
            if spec['group'] not in permitted:
                continue
            if (spec['group'] == 'interaction' and precise_interaction is not None
                    and spec['name'] not in precise_interaction):
                continue
            add_criterion(group, number, spec, state)
    for sample, pending in by_sample.items():
        for number, spec, state in pending:
            if number not in routed:
                add_criterion(group_for('rubric_review', sample, spec['group']), number, spec, state)
    actions = {'capture_gap': 'recover_execution_evidence', 'missing_observation': 'await_observation_evidence',
        'observation_scope': 'outside_current_review_queue', 'blocking_evidence': 'investigate_confirmed_violation',
        'independent_judgment': 'inspect_semantic_evidence', 'rubric_review': 'inspect_semantic_evidence'}
    assigned = set()
    result = [groups[key] for key in sorted(groups, key=lambda key: (key[0], key[1] or "", key[2]))]
    for group in result:
        action = actions[group['route']]
        numbers = group['criterion_numbers']
        if group['route'] in {'independent_judgment', 'rubric_review'} and not numbers - assigned:
            if numbers:
                action = 'reuse_criterion_inspection'
            else:
                action = 'await_observation_evidence' if group['pending_evidence'] else 'no_pending_semantic_criterion'
        group.update(next_action=action, criterion_numbers=sorted(numbers - assigned),
            shared_criterion_numbers=sorted(numbers & assigned))
        assigned.update(numbers)
    return result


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
