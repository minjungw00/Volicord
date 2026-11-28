"""Fixture-only lifecycle linkage; actual-host proof remains separate private evidence."""
from harness_test_fixtures import real_session_fixture
import copy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import campaign as c
import explanation_evidence as e
import capture_self_test as captures


class CurrentBundleTests(unittest.TestCase):
    def test_current_product_format_and_fixture_preserve_unknown_scoped_verification(self):
        import re
        import harness
        import codex_events
        writer = (Path(__file__).resolve().parents[2] /
                  'crates/volicord-context/src/portable.rs').read_text()
        version = re.search(r'pub const BUNDLE_FORMAT_VERSION: u32 = (\d+);', writer)
        self.assertIsNotNone(version)
        self.assertEqual(codex_events.CURRENT_BUNDLE_FORMAT_VERSION, int(version.group(1)))
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            descriptor = real_session_fixture('volicord', 1, '0' * 40, root)
            path = root / descriptor['evidence']['canonical_bundle']['file']
            raw = path.read_bytes()
            bundle = codex_events.load_canonical_bundle(path)
            self.assertEqual(path.read_bytes(), raw)
            self.assertTrue(bundle.rows('checkpoint_verifications'))
            self.assertTrue(all(row['scoped_run'] is None for row in
                                bundle.rows('checkpoint_verifications')))
            envelope = json.loads(raw)
            for unsupported in (9, 10, codex_events.CURRENT_BUNDLE_FORMAT_VERSION + 1):
                with self.subTest(version=unsupported):
                    envelope['format_version'] = unsupported
                    changed = root / ('unsupported-' + str(unsupported) + '.json')
                    changed.write_text(json.dumps(envelope))
                    with self.assertRaisesRegex(codex_events.EvidenceError, 'supported current version'):
                        codex_events.load_canonical_bundle(changed)


class MeasuredExecutionTests(unittest.TestCase):
    def test_privacy_status_is_not_a_work_status_answer(self):
        from types import SimpleNamespace
        import answer_projection
        command = 'volicord --runtime /private/runtime --project status --json privacy status'
        result = {'operation': 'privacy_status', 'settings': {}}
        capture = captures.CurrentExecutionTests().command(
            'text(await tools.exec_command(' + json.dumps({'cmd': command}) + '));',
            [json.dumps({'output': json.dumps(result), 'exit_code': 0})])
        observed = e.measured_cli_operations(capture)
        self.assertEqual([v['operation'] for v in observed], ['privacy_status'])
        self.assertEqual(observed[0]['result'], result)
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            mapped = {('volicord', 'A', 'start'): SimpleNamespace(capture=capture)}
            index = e.collection_index(root, mapped)
            row = index['measured_observations'][0]
            self.assertIsNone(row['review_meaning_sha256'])
            self.assertEqual(row['state'], 'returned_no_subject_answer')
            producers = {name: e.binding(Path(module.__file__).read_bytes()) for name, module in
                [('rebuild/validation/dogfood/answer_projection.py', answer_projection),
                 ('rebuild/validation/dogfood/explanation_evidence.py', e)]}
            old = copy.deepcopy(index)
            old['measured_observations'][0].update(operation='project_status', review_meaning_sha256='0' * 64)
            with self.assertRaises(c.CampaignError):
                e.verify_collection_index(root, mapped, old, producers)
            historical = producers | {'rebuild/validation/dogfood/explanation_evidence.py':
                {'bytes': 1, 'sha256': '0' * 64}}
            self.assertEqual(e.verify_collection_index(root, mapped, old, historical), index)
            for field, changed in [('returned_payload_sha256', '0' * 64),
                    ('sequence', 999), ('exit_code', 1), ('raw_call_id', 'foreign'),
                    ('state', 'unresolvable'), ('operation', 'invented_operation'),
                    ('review_meaning_sha256', 'invalid')]:
                altered = copy.deepcopy(old)
                altered['measured_observations'][0][field] = changed
                with self.subTest(field=field), self.assertRaises(c.CampaignError):
                    e.verify_collection_index(root, mapped, altered, historical)
            mcp_index = copy.deepcopy(index)
            mcp_index['measured_observations'][0].update(transport='mcp', operation='recall',
                review_meaning_sha256='1' * 64)
            with patch.object(e, 'collection_index', return_value=mcp_index):
                e.verify_collection_index(root, mapped, mcp_index, historical)
                for field, changed in [('operation', 'project_status'),
                        ('review_meaning_sha256', '2' * 64)]:
                    altered = copy.deepcopy(mcp_index)
                    altered['measured_observations'][0][field] = changed
                    with self.subTest(mcp_field=field), self.assertRaises(c.CampaignError):
                        e.verify_collection_index(root, mapped, altered, historical)

    def test_cli_routes_primary_path_without_option_value_matches(self):
        for argv, expected in [
                (['volicord', '--project', 'privacy', '--json', 'status'], 'project_status'),
                (['volicord', '--project=status', '--json', 'privacy', 'status'], 'privacy_status'),
                (['volicord', '--repository', 'decisions', '--json', 'work', 'list'], None),
                (['volicord', '--json', 'work', 'list', '--language', 'status'], None),
                (['volicord', '--json', 'work', 'explain', 'record'], 'explanation_record'),
                (['volicord', '--json', 'decision', 'explain', 'prepare'], 'explanation_prepare'),
                (['volicord', '--unknown', 'status'], None),
                (['volicord', '--runtime'], None)]:
            with self.subTest(argv=argv):
                self.assertEqual(e._cli_operation(argv), expected)

    def test_corpus_shaped_explanation_lifecycle_reaches_final_consumer(self):
        helper = captures.CurrentExecutionTests()
        for kind in ('work', 'decision'):
            preparation, _, record, readback = lifecycle(kind)
            commands = [f'volicord --runtime /private/runtime --repository /phase8/repository --json {kind} explain prepare --{kind} {"08" * 16} --language en',
                f'volicord --runtime /private/runtime --repository /phase8/repository --json {kind} explain record --plan /private/plan.json --response /private/response.json',
                'volicord --json status' if kind == 'work' else 'volicord --json decisions']
            source = '\n'.join('text(await tools.exec_command(' + json.dumps({'cmd': cmd}) + '));' for cmd in commands)
            returned = [{'plan': preparation['plan']}, record, readback]
            capture = helper.command(source, [json.dumps({'output': json.dumps(result), 'exit_code': 0}) for result in returned])
            observed = e.measured_cli_operations(capture)
            self.assertEqual([v['operation'] for v in observed], ['explanation_prepare', 'explanation_record',
                'project_status' if kind == 'work' else 'decisions'])
            self.assertEqual([v['result'] for v in observed], returned)
            self.assertEqual([v['exit_code'] for v in observed], [0, 0, 0])
            self.assertEqual(len({v['call_id'] for v in observed}), 3)
            from types import SimpleNamespace
            with tempfile.TemporaryDirectory() as temporary:
                index = e.collection_index(Path(temporary), {('volicord', 'A', 'start'): SimpleNamespace(capture=capture)})
                self.assertEqual(json.loads(json.dumps(index)), index)
                measured = index['measured_observations']
                # The authored readback contains both a Work and a Decision answer.
                self.assertEqual([v['exit_code'] for v in measured], [0, 0, 0, 0])
                self.assertTrue(all(v['raw_call_id'] == 'test' for v in measured))
                import answer_projection
                producers = {'rebuild/validation/dogfood/answer_projection.py':
                    e.binding(Path(answer_projection.__file__).read_bytes()),
                    'rebuild/validation/dogfood/explanation_evidence.py':
                    e.binding(Path(e.__file__).read_bytes())}
                mapped = {('volicord', 'A', 'start'): SimpleNamespace(capture=capture)}
                e.verify_collection_index(Path(temporary), mapped, index, producers)
                changed = copy.deepcopy(index)
                changed['measured_observations'][0]['review_meaning_sha256'] = '00' * 32
                with self.assertRaises(c.CampaignError):
                    e.verify_collection_index(Path(temporary), mapped, changed, producers)
                historical = {name: {'bytes': 1, 'sha256': '00' * 32} for name in producers}
                # A changed interpretation permits only the producer's meaning
                # hash to differ; raw coordinates and all content bindings stay exact.
                e.verify_collection_index(Path(temporary), mapped, changed, historical)
                for key, value in [('returned_payload_sha256', '00' * 32),
                        ('raw_call_id', 'foreign-call'), ('exit_code', 1),
                        ('review_meaning_sha256', 'invalid')]:
                    altered = copy.deepcopy(changed)
                    altered['measured_observations'][0][key] = value
                    with self.subTest(field=key), self.assertRaises(c.CampaignError):
                        e.verify_collection_index(Path(temporary), mapped, altered, historical)
            # A numeric failure cannot acquire a successful Product receipt.
            failed = helper.command(source, [json.dumps({'output': json.dumps(result), 'exit_code': 143}) for result in returned])
            self.assertTrue(all(v['result'] is None and v['exit_code'] == 143 for v in e.measured_cli_operations(failed)))

    def test_corpus_shaped_test_execution_reaches_validation_consumer(self):
        import harness
        capture = captures.CurrentExecutionTests().command(
            'text(await tools.exec_command({cmd:"rebuild/scripts/validate focused reuse -- cargo test --manifest-path rebuild/Cargo.toml -p volicord-operations --test analysis_reuse"}));',
            ['{"output":"tests passed","exit_code":143}'])
        result = harness.meaningful_resume_validation(capture, 0)
        self.assertFalse(result['qualified'])
        self.assertTrue(result['unresolved_terminal_failure'])
        self.assertEqual(result['terminal_execution_identity'], 'custom_call:test:0')


def lifecycle(kind='work', language='en', before_state='unavailable'):
    project, identity, source = '01' * 16, '08' * 16, '03' * 16
    subject = {'kind': kind, 'identity': identity}
    questions = sorted(e.WORK_QUESTIONS if kind == 'work' else e.DECISION_QUESTIONS)
    evidence = [{'key': 'goal' if kind == 'work' else 'choice',
        'record_kind': 'context_item' if kind == 'work' else 'decision', 'identity': identity,
        'revision': 1, 'field': 'statement' if kind == 'work' else 'choice', 'sources': [source],
        'content': 'Independently authored structural fixture; no prose adequacy claim'}]
    plan = {'project_id': project, 'subject': {'kind': kind, 'identity': list(bytes.fromhex(identity))},
        'question': 'work_outcome' if kind == 'work' else 'decision_rationale', 'requested_language': language,
        'evidence': evidence, 'source_status': [{'identity': source, 'availability': 'Available',
            'freshness': 'Current', 'snapshot': 'a' * 40, 'observation': 'fixture'}],
        'conflicts': [], 'instructions': 'fixture only', 'fingerprint': 'sha256:' + 'a' * 64}
    reserve = e.retention_metadata_bytes(plan)
    plan['retention_budget'] = {'response_byte_limit': e.RESPONSE_BYTE_LIMIT, 'retained_byte_limit': e.RETAINED_BYTE_LIMIT,
        'metadata_byte_reserve': reserve, 'response_byte_capacity': min(e.RESPONSE_BYTE_LIMIT, e.RETAINED_BYTE_LIMIT - reserve)}
    response = {'format_kind': 'volicord_explanation', 'format_version': 10, 'diagrams': [],
        'plan_fingerprint': plan['fingerprint'], 'language': language,
        'generator': {'host': 'authored fixture', 'session': 'fixture-only', 'agent': None, 'model': None},
        'paragraphs': [{'question': q, 'text': '구조 검사 예제입니다.' if language == 'ko' else 'Structural example only.',
            'citations': [], 'evidence_keys': [evidence[0]['key']]} for q in questions]}
    stripped = copy.deepcopy(evidence); stripped[0]['content'] = None
    statuses = [{k: v for k, v in value.items() if k != 'observation'} for value in plan['source_status']]
    retained = {'realization': response, 'project_id': project, 'subject': plan['subject'],
        'question': plan['question'], 'evidence': stripped, 'source_status': statuses, 'conflicts': [],
        'generated_at_unix_micros': 100, 'generator_identity_status': 'self_reported_not_independently_verified', 'semantic_approval_status': 'not_established'}
    answers = {'diagrams': [], 'diagnostic': None, 'explanation_state': 'current', 'facts': ([{'question':'NextStepAvailability', 'text':'No Checkpoint is recorded in this structural fixture.',
        'role':'unavailable', 'evidence_keys':[]}] if kind == 'work' else []),
        'prose': [{'question': ''.join(word.title() for word in p['question'].split('_')),
            'text': p['text'], 'citations': p['citations'], 'role': 'generated_interpretation', 'evidence_keys': p['evidence_keys']} for p in response['paragraphs']],
        'provenance': {k: v for k, v in retained.items() if k != 'realization'} | {
            'language': language, 'fingerprint': plan['fingerprint'], 'generator': response['generator'],
            'uncited_evidence_count': 0, 'citations': []}}
    readback = {'project_id': project, 'selected_work': {'work_item_id': identity, 'checkpoint_ids': [], 'answers': answers},
        'decisions': [{'identity': identity, 'answers': answers}]}
    preparation = {'kind': 'dogfood_explanation_preparation', 'schema_version': e.SCHEMA_VERSION,
        'identity': 'bb' * 16, 'evidence_purpose': 'naturalistic', 'project_id': project, 'subject': subject, 'language': language,
        'plan': plan, 'journey_id': 'journey-volicord', 'candidate_head': 'a' * 40,
        'candidate_executable_sha256': 'c' * 64, 'phase': 'post_session_steward',
        'observed_at': '2026-10-03T00:00:00+00:00', 'raw_inputs': [],
        'before_observation': {'state': before_state, 'answers': None},
        'canonical_bundle_sha256': 'd' * 64,
        'generation_authority': 'current_active_host_interaction_required_no_provider_dispatch',
        'generator_identity_limit': 'self_reported_not_independently_verified'}
    return preparation, response, {'operation': 'explanation_record', 'explanation': retained}, readback


def publish_fixture(root, *, kind='work', language='en', before_state='unavailable', mapped=None, candidate=None, subject_id=None, project_id=None, identity=None, paragraph_text=None, revision=1, extra_evidence=()):
    preparation, response, record, after = lifecycle(kind, language, before_state)
    for offered in extra_evidence:
        preparation['plan']['evidence'].append(copy.deepcopy(offered))
        retained = copy.deepcopy(offered); retained['content'] = None
        record['explanation']['evidence'].append(retained)
    after['selected_work']['answers']['provenance']['evidence'] = [copy.deepcopy(record['explanation']['evidence'][0])]
    after['selected_work']['answers']['provenance']['uncited_evidence_count'] = len(extra_evidence)
    if revision != 1:
        fingerprint = 'sha256:' + str(revision) * 64
        preparation['plan']['fingerprint'] = fingerprint
        response['plan_fingerprint'] = fingerprint
        for value in (preparation['plan'], record['explanation'], after['selected_work']['answers']['provenance']):
            value['evidence'][0]['revision'] = revision
        after['selected_work']['answers']['provenance']['fingerprint'] = fingerprint
    if paragraph_text is not None:
        for paragraph in response['paragraphs']:
            paragraph['text'] = paragraph_text
        for selected in (after['selected_work'], after['decisions'][0]):
            for paragraph in selected['answers']['prose']:
                paragraph['text'] = paragraph_text
    if identity:
        preparation['identity'] = identity
    if project_id:
        preparation, response, record, after = [json.loads(json.dumps(v).replace('01' * 16, project_id))
            for v in (preparation, response, record, after)]
    if subject_id:
        old = preparation['subject']['identity']
        preparation, response, record, after = [json.loads(json.dumps(v).replace(old, subject_id))
            for v in (preparation, response, record, after)]
        for value in (preparation['plan'], record['explanation'], after['selected_work']['answers']['provenance'],
                after['decisions'][0]['answers']['provenance']):
            value['subject']['identity'] = list(bytes.fromhex(subject_id))
    preparation['plan']['retention_budget']['metadata_byte_reserve'] = e.retention_metadata_bytes(preparation['plan'])
    if candidate:
        preparation['candidate_head'] = candidate['candidate_head']
        preparation['candidate_executable_sha256'] = candidate['candidate_artifacts']['volicord']['sha256']
    if mapped:
        preparation['raw_inputs'] = e.document_realization.raw_binding(mapped)
    before = copy.deepcopy(after)
    for answer in (before['selected_work']['answers'], before['decisions'][0]['answers']):
        if before_state != 'current':
            answer.update(explanation_state=before_state, provenance=None, prose=[{'question':'ExplanationAvailability',
                'text':'Fixture explanation is unavailable.', 'role':'unavailable', 'evidence_keys':[]}])
    preparation['before_observation'] = e.subject_answers(before, preparation['subject'])
    directory = e.entry_path(root, preparation['identity'])
    preparation['observation_order'] = e.declare_attempt(root, preparation)
    values = {'before': c.json_bytes(before), 'preparation': c.json_bytes(preparation), 'response': c.json_bytes(response),
        'record': c.json_bytes(record), 'after': c.json_bytes(after)}
    receipt = {'kind': 'dogfood_explanation_receipt', 'schema_version': e.SCHEMA_VERSION,
        'identity': preparation['identity'], 'observation_order': preparation['observation_order'], 'phase': 'post_session_steward',
        'observed_at': '2026-10-03T00:01:00+00:00',
        'preparation': e.binding(values['preparation']), 'response': e.binding(values['response']),
        'record': e.binding(values['record']), 'readback': e.binding(values['after']),
        'evidence_purpose': preparation['evidence_purpose'], 'candidate_head': preparation['candidate_head'], 'candidate_executable_sha256': preparation['candidate_executable_sha256'],
        'generator_identity_status': 'self_reported_not_independently_verified', 'after_state': 'current',
        'host_response_locator': {'kind': 'submitted_response_file', 'sha256': e.binding(values['response'])['sha256'],
            'session': response['generator']['session'], 'raw_capture_sha256': None, 'turn_id': None,
            'limit': 'no independent response authorship or host-turn attestation'}}
    values['receipt'] = c.json_bytes(receipt)
    e.document_realization.publish(root, {directory / (name + '.json'): data for name, data in values.items()})
    return directory


class ReaderApplicabilityTests(unittest.TestCase):
    """Independent structural controls, never actual prospective evidence."""
    def read(self, *, source='04' * 16, kind='file', before=None, observed=10, until=100):
        p, _, _, _ = lifecycle()
        plan = p['plan']
        obs = {'format_kind': 'volicord_source_observation', 'format_version': 4,
            'project_id': plan['project_id'], 'work_item_id': plan['subject']['identity'],
            'work_revision': 1, 'source_id': source, 'source_revision': 1,
            'analysis_snapshot_id': 'analysis', 'repository_snapshot_id': 'repository',
            'observed_at_unix_micros': observed,
            'detail': {'kind': kind, 'path': 'main.custom', 'body': f'observed fixture bytes {observed}',
                'sha256': e.binding(f'observed fixture bytes {observed}'.encode())['sha256'],
                'before_source_id': before, 'comparison': 'changed' if before else 'missing_before_state',
                'representation': 'whole_file'}}
        result = {'observation': obs, 'read_only': True, 'observation_fingerprint': 'sha256:' + '4' * 64,
            'citation_basis': {'source_id': source, 'source_revision': 1,
                'analysis_snapshot_id': 'analysis', 'repository_snapshot_id': 'repository',
                'observation_fingerprint': 'sha256:' + '4' * 64},
            'metadata': {'retained_state': 'available', 'retained_until_unix_micros': until}}
        if kind == 'command':
            obs['detail'] = {'kind': 'command', 'operation_id': 'named-operation',
                'started_at_unix_micros': 1, 'ended_at_unix_micros': 2,
                'exit_code': 13, 'termination': 'exited', 'repository_state': 'selected_analysis_only_not_rechecked'}
            result['command_source'] = {'command_label': 'Named failed control',
                'invocation_fingerprint': 'sha256:' + '3' * 64, 'exit_code': 13, 'termination': 'exited'}
        return result

    def assess(self, *reads, **kwargs):
        return e.reader_applicability(lifecycle()[0]['plan'], source_reads=reads,
            origin='authored_control', now_unix_micros=50, **kwargs)

    def test_self_reported_authority_and_prospective_label_never_attest_capture(self):
        value = e.reader_applicability(lifecycle()[0]['plan'], source_reads=[self.read()],
            origin='prospective', host_authority='available', now_unix_micros=50)
        self.assertEqual(value['claims']['task_time_capture']['state'], 'not_established')
        self.assertEqual(value['qualification'], 'not_established')

    def test_record_positive_survives_missing_code_and_blocked_capture(self):
        value = self.assess(host_authority='unavailable')['claims']
        self.assertEqual(value['record_reading']['state'], 'eligible_for_assessment')
        self.assertEqual(value['code_body_read']['state'], 'not_observed')
        self.assertEqual(value['task_time_capture']['state'], 'blocked')
        self.assertEqual(value['human_acceptance']['state'], 'pending')

    def test_recommendation_present_user_reason_absent_source_unavailable(self):
        p, _, _, _ = lifecycle('decision')
        plan = p['plan']
        plan['evidence'].extend([
            {'key': 'recommendation', 'content': {'alternative_key': 'compact', 'rationale': 'Retained contemporaneous reason'}},
            {'key': 'user_rationale', 'content': None}])
        plan['source_status'][0]['availability'] = 'Unavailable'
        value = e.reader_applicability(plan, origin='historical_record')['claims']
        self.assertEqual(value['recommendation_reason']['state'], 'eligible_for_assessment')
        self.assertEqual(value['user_reason']['state'], 'absent')
        self.assertEqual(value['code_body_read']['state'], 'not_observed')

    def test_observed_pair_positive_and_missing_before_control(self):
        before = self.read()
        after = self.read(source='05' * 16, before='04' * 16, observed=20)
        self.assertEqual(self.assess(after)['claims']['two_observed_states']['reason'], 'missing_before_inspection')
        value = self.assess(before, after)
        self.assertEqual(value['claims']['two_observed_states']['state'], 'eligible_for_assessment')
        self.assertEqual(value['claims']['task_time_capture']['state'], 'not_established')
        self.assertEqual(len(value['input_bindings']['source_reads']), 2)
        self.assertNotIn('observed fixture bytes', json.dumps(value))
        after['observation']['detail']['path'] = 'other.custom'
        self.assertEqual(self.assess(before, after)['claims']['two_observed_states']['state'], 'not_observed')

    def test_comparison_positive_and_missing_inspection_are_both_retained(self):
        before = self.read()
        after = self.read(source='05' * 16, before='04' * 16, observed=20)
        missing = self.read(source='06' * 16, before='07' * 16, observed=30)
        for reads in [(before, after, missing), (missing, after, before)]:
            comparison = self.assess(*reads)['claims']['two_observed_states']
            self.assertEqual(comparison['state'], 'eligible_for_assessment')
            self.assertTrue(any(g['reason'] == 'missing_before_inspection'
                for g in comparison['gaps']))

    def test_expired_deleted_before_and_read_are_inaccessible(self):
        expired = self.read(until=50)
        self.assertEqual(self.assess(expired)['claims']['code_body_read']['reason'], 'expired_retention')
        deleted = self.read()
        deleted['metadata']['retained_state'] = 'source_body_deleted'
        self.assertEqual(self.assess(deleted)['claims']['code_body_read']['state'], 'inaccessible')
        after = self.read(source='05' * 16, before='04' * 16, observed=20)
        self.assertEqual(self.assess(expired, after)['claims']['two_observed_states']['reason'], 'expired_retention')

    def test_wrong_project_work_source_snapshot_revision_and_format_rejected(self):
        for section, key, value in [('observation', 'project_id', '09' * 16),
                ('observation', 'work_item_id', '09' * 16), ('observation', 'work_revision', 2),
                ('observation', 'format_version', 99), ('citation_basis', 'source_id', '09' * 16),
                ('citation_basis', 'analysis_snapshot_id', 'foreign'),
                ('citation_basis', 'repository_snapshot_id', 'foreign')]:
            read = self.read(); read[section][key] = value
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, 'reader Source'):
                self.assess(read)

    def test_named_failure_never_establishes_retest_or_erases_original(self):
        failed = self.read(kind='command')
        original = copy.deepcopy(failed)
        passed = copy.deepcopy(failed)
        passed['observation']['source_id'] = passed['citation_basis']['source_id'] = '05' * 16
        passed['observation']['detail']['exit_code'] = passed['command_source']['exit_code'] = 0
        value = self.assess(failed, passed)['claims']
        self.assertEqual(value['named_command']['state'], 'eligible_for_assessment')
        self.assertEqual(value['retest_coverage']['state'], 'not_observed')
        self.assertEqual(failed, original)
        self.assertEqual(value['task_time_capture']['state'], 'not_established')

    def verification(self):
        plan = lifecycle()[0]['plan']
        def row(checkpoint, source):
            return {'original': {'checkpoint_id': checkpoint, 'checkpoint_revision': 1, 'verification_index': 0},
                'source_id': source, 'scoped_run': {'state': 'observed', 'value': {
                    'work_item_id': bytes(plan['subject']['identity']).hex(), 'work_revision': 1}},
                'retest_comparison': {'state': 'unresolved'}}
        first, later = row('10' * 16, '11' * 16), row('12' * 16, '13' * 16)
        later['retest_comparison'] = {'state': 'comparable', 'previous': first['original'],
            'source_id': first['source_id']}
        return {'operation': 'work_verification_read', 'read_only': True,
            'project_id': plan['project_id'], 'work_item_id': bytes(plan['subject']['identity']).hex(),
            'verification_report': {'checks': [first, later], 'executions': []}}

    def test_public_comparison_is_eligible_without_renewing_expired_bodies_or_capture(self):
        read = self.verification()
        original = copy.deepcopy(read)
        value = self.assess(self.read(until=50), verification_read=read)
        self.assertEqual(value['claims']['retest_coverage']['state'], 'eligible_for_assessment')
        self.assertEqual([r['state'] for r in value['claims']['retest_coverage']['comparisons']], ['unresolved', 'comparable'])
        self.assertEqual(value['claims']['code_body_read']['reason'], 'expired_retention')
        self.assertEqual(value['claims']['task_time_capture']['state'], 'not_established')
        self.assertEqual(value['input_bindings']['verification_read'], e.binding(e.compact_bytes(read)))
        self.assertEqual(read, original)

    def test_noncomparable_and_unresolved_rows_cannot_be_dropped_to_manufacture_positive(self):
        read = self.verification()
        read['verification_report']['checks'][1]['retest_comparison'] = {
            'state': 'not_comparable', 'reason': 'environment_missing_or_different'}
        result = self.assess(verification_read=read)['claims']['retest_coverage']
        self.assertEqual(result['state'], 'not_observed')
        self.assertEqual(result['comparisons'][1]['reason'], 'environment_missing_or_different')

    def test_foreign_or_inconsistent_public_comparison_is_rejected(self):
        for mutate in [lambda r: r.update(project_id='foreign'), lambda r: r.update(work_item_id='foreign'),
                lambda r: r.update(read_only=False), lambda r: r.update(operation='status'),
                lambda r: r['verification_report']['checks'][1]['scoped_run']['value'].update(work_item_id='foreign'),
                lambda r: r['verification_report']['checks'][1]['scoped_run']['value'].update(work_revision=2),
                lambda r: r['verification_report']['checks'][1]['retest_comparison'].update(source_id='foreign'),
                lambda r: r['verification_report']['checks'].pop(0)]:
            read = self.verification(); mutate(read)
            with self.assertRaisesRegex(ValueError, 'reader verification'):
                self.assess(verification_read=read)

    def test_historical_format_not_rewritten_as_current_article(self):
        p, response, _, _ = lifecycle()
        original = copy.deepcopy(response)
        response['format_version'] = 2
        value = e.reader_applicability(p['plan'], response, origin='historical_record')['claims']
        self.assertEqual(value['article']['state'], 'unsupported')
        self.assertEqual(value['record_reading']['state'], 'eligible_for_assessment')
        self.assertEqual(response['format_version'], 2)
        self.assertEqual(original['format_version'], 10)

    def test_campaign_inspection_consumes_applicability_without_rewriting_inputs(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            c.write_json(c.inventory_path(root), {'kind': 'phase8_dogfood_evidence_inventory',
                'schema_version': 1, 'artifacts': {}})
            publish_fixture(root)
            original = {str(p): p.read_bytes() for p in root.rglob('*') if p.is_file()}
            inspected = e.inspect(root)
            claims = inspected['explanations'][0]['reader_applicability']['claims']
            self.assertEqual(claims['article']['state'], 'eligible_for_assessment')
            self.assertEqual(claims['code_body_read']['state'], 'not_observed')
            self.assertEqual(claims['task_time_capture']['state'], 'not_established')
            self.assertEqual(original, {str(p): p.read_bytes() for p in root.rglob('*') if p.is_file()})

    def test_current_record_only_response_is_positive_without_code_capture(self):
        p, response, _, _ = lifecycle()
        value = e.reader_applicability(p['plan'], response)['claims']
        self.assertEqual(value['article']['state'], 'eligible_for_assessment')
        self.assertEqual(value['code_body_read']['state'], 'not_observed')
        self.assertEqual(value['task_time_capture']['state'], 'not_established')

    def test_conflicting_reads_cannot_select_a_favorable_copy_of_one_source(self):
        permitted = self.read()
        expired = copy.deepcopy(permitted)
        expired['metadata']['retained_until_unix_micros'] = 50
        for reads in [(permitted, expired), (expired, permitted)]:
            with self.subTest(order=reads[0]['metadata']), self.assertRaisesRegex(
                    ValueError, 'conflicting reader Source'):
                self.assess(*reads)
        # Repeating exactly the same read is harmless and retains both input hashes.
        report = self.assess(permitted, copy.deepcopy(permitted))
        self.assertEqual(len(report['input_bindings']['source_reads']), 2)

    def test_comparison_label_requires_original_file_hash_agreement(self):
        before = self.read()
        after = self.read(source='05' * 16, before='04' * 16, observed=20)
        before['observation']['detail']['sha256'] = '1' * 64
        after['observation']['detail']['sha256'] = '1' * 64
        comparison = self.assess(before, after)['claims']['two_observed_states']
        self.assertEqual(comparison['state'], 'not_observed')
        self.assertEqual(comparison['reason'], 'inconsistent_observed_comparison')
        after['observation']['detail']['comparison'] = 'no_change'
        self.assertEqual(self.assess(before, after)['claims']['two_observed_states']['state'],
            'eligible_for_assessment')

    def test_missing_pair_is_retained_beside_a_qualifying_pair(self):
        before = self.read()
        after = self.read(source='05' * 16, before='04' * 16, observed=20)
        unpaired = self.read(source='06' * 16, observed=30)
        comparison = self.assess(before, after, unpaired)['claims']['two_observed_states']
        self.assertEqual(comparison['state'], 'eligible_for_assessment')
        self.assertTrue(any(g['source_id'] == '06' * 16 and
            g['reason'] == 'missing_before_state' for g in comparison['gaps']))


class CitationWireTests(unittest.TestCase):
    def fixture(self):
        preparation, response, receipt, after = lifecycle()
        context = {'analysis_snapshot_id': 'a' * 64, 'repository_snapshot_id': 'b' * 64,
                   'repository_source_id': '02' * 16}
        source = {'context': 0, 'source_id': '03' * 16, 'source_revision': 2,
                  'observation_fingerprint': 'sha256:' + 'c' * 64,
                  'locator': 'src/example.py', 'field': 'body', 'use_kind': 'before_code'}
        item = [0, 12, 48, 2, 4, 'sha256:' + 'd' * 64, 0, 5, 'sha256:' + 'e' * 64]
        response.update(citation_contexts=[context], citation_sources=[source])
        response['paragraphs'][0]['citations'] = [item, list(item)]
        expected = dict(context, **{k: v for k, v in source.items() if k != 'context'},
                        start_byte=12, end_byte=48, start_line=2, end_line=4,
                        range_sha256='sha256:' + 'd' * 64, claim_start_byte=0,
                        claim_end_byte=5, claim_sha256='sha256:' + 'e' * 64)
        after['selected_work']['answers']['prose'][0]['citations'] = [expected, expected]
        after['selected_work']['answers']['provenance']['citations'] = [expected, expected]
        return preparation, response, receipt, after, expected

    def test_complete_public_readback_compares_expanded_facts_to_compact_receipt(self):
        p, response, receipt, after, expected = self.fixture()
        original = copy.deepcopy(response)
        self.assertEqual(e.expanded_response_paragraphs(response)[0]['citations'], [expected, expected])
        e.validate_lifecycle(p, response, receipt, after)
        self.assertEqual(response, original)
        after['selected_work']['answers']['prose'][0]['citations'][0] = dict(expected, locator='wrong.py')
        with self.assertRaisesRegex(ValueError, 'changed recorded claims'):
            e.validate_lifecycle(p, response, receipt, after)

    def test_current_wire_is_complete_in_measured_and_steward_review_projections(self):
        import answer_projection as projection
        import review_captures
        _, response, receipt, _, _ = self.fixture()
        selected = projection.select(response, projection.RESPONSE)
        self.assertEqual(selected, response)
        self.assertEqual(projection.omissions(selected), [])
        receipt['publication_id'] = '03' * 16
        receipt['explanation']['publication_id'] = '03' * 16
        returned = projection.project(receipt, 'explanation_record')
        self.assertTrue(returned['semantic_complete'])
        self.assertEqual(returned['value']['explanation']['realization'], response)
        self.assertEqual(returned['value'], receipt)
        self.assertEqual(projection.validate(copy.deepcopy(returned)), returned)
        self.assertEqual(review_captures.body_projection(returned)['state'], 'retained')
        old = copy.deepcopy(returned); old['schema_version'] = 1
        with self.assertRaisesRegex(ValueError, 'unsupported returned answer projection'):
            projection.validate(old)

    def test_current_diagram_roles_and_paged_evidence_references_survive_selection(self):
        import answer_projection as projection
        preparation, response, _, _, _ = self.fixture()
        role = {'text': 'Authored role', 'unit': 0, 'start_byte': 0, 'end_byte': 5}
        response['diagrams'] = [{'id': 'support', 'title': role, 'caption_unit': 0,
            'semantic_fingerprint': 'sha256:' + 'f' * 64,
            'meaning': {'kind': 'state', 'owner': role,
                'nodes': [{'id': 'state', 'kind': 'state', 'label': role, 'identifier': None}],
                'relations': [{'id': 'edge', 'kind': 'transition', 'from': 'state', 'to': 'state',
                    'label': role, 'condition': role}]}}]
        selected = projection.select(response, projection.RESPONSE)
        self.assertEqual(selected, response)
        self.assertEqual(projection.omissions(selected), [])
        reference = {'content_kind': 'paged_canonical_evidence', 'byte_length': 8000,
                     'sha256': 'sha256:' + 'a' * 64}
        preparation['plan']['evidence'][0]['content'] = reference
        preparation['plan']['question_grounding'] = [{'question': 'observation', 'required_any_evidence_keys': ['goal']}]
        prepared = projection.project({'operation': 'explanation_prepare', 'plan': preparation['plan']},
                                      'explanation_prepare')
        self.assertTrue(prepared['semantic_complete'])
        self.assertEqual(prepared['value']['plan']['evidence'][0]['content'], reference)
        self.assertEqual(prepared['value']['plan']['question_grounding'], preparation['plan']['question_grounding'])

    def test_review_tuple_errors_and_unapproved_fields_remain_explicit_omissions(self):
        import answer_projection as projection
        _, response, _, _, _ = self.fixture()
        original = copy.deepcopy(response)
        response['paragraphs'][0]['citations'][0].pop()
        self.assertTrue(projection.omissions(projection.select(response, projection.RESPONSE)))
        response = original
        response['citation_sources'][0]['body'] = 'UNAPPROVED_SOURCE_BODY'
        selected = projection.select(response, projection.RESPONSE)
        self.assertTrue(projection.omissions(selected))
        self.assertNotIn('UNAPPROVED_SOURCE_BODY', json.dumps(selected))

    def test_invalid_and_old_references_never_become_public_citations(self):
        _, original, _, _, _ = self.fixture()
        for mutation in [lambda r: r.update(format_version=9),
                         lambda r: r.update(format_version=10.0),
                         lambda r: r['paragraphs'][0]['citations'][0].__setitem__(0, 1),
                         lambda r: r['paragraphs'][0]['citations'][0].pop(),
                         lambda r: r['paragraphs'][0]['citations'][0].__setitem__(1, True),
                         lambda r: r['citation_sources'][0].update(context=1),
                         lambda r: r['citation_sources'].append(dict(r['citation_sources'][0])),
                         lambda r: r['citation_contexts'].append(dict(r['citation_contexts'][0])),
                         lambda r: r['paragraphs'][0].update(citations=[r['paragraphs'][0]['citations'][0]] * 33)]:
            response = copy.deepcopy(original); mutation(response)
            with self.assertRaisesRegex(ValueError, 'citation provenance'):
                e.expanded_response_paragraphs(response)


class LifecycleTests(unittest.TestCase):
    def test_review_preserves_missing_deleted_and_withheld_before_states(self):
        import review_explanations as review
        for kind in ('work', 'decision'):
            for state in ('missing', 'deleted', 'withheld'):
                with tempfile.TemporaryDirectory() as temporary:
                    root = Path(temporary)
                    c.write_json(c.inventory_path(root), {'kind': 'phase8_dogfood_evidence_inventory',
                        'schema_version': 1, 'artifacts': {}})
                    directory = publish_fixture(root, kind=kind, before_state=state)
                    data, _ = review.project(root, directory / 'preparation.json',
                        evidence_set_sha256='a' * 64)
                    copied = review.validate(data)
                    self.assertEqual(copied['before_state'], state)
                    self.assertEqual(copied['after_state'], 'current')
                    before = copied['stages']['before']['value']['value']
                    row = before['selected_work'] if kind == 'work' else before['decisions'][0]
                    self.assertEqual(row['answers']['explanation_state'], state)
                    bad = copy.deepcopy(copied)
                    bad['before_state'] = bad['before_observation']['state'] = 'invented'
                    with self.assertRaisesRegex(ValueError, 'invalid earlier explanation observation'):
                        review.validate(c.json_bytes(bad))

    def test_existing_consumer_accepts_question_context_and_scoped_history(self):
        for kind in ('work', 'decision'):
            p, response, _, _ = lifecycle(kind)
            plan = p['plan']
            plan['evidence'].append({'key': 'question_context' if kind == 'decision' else 'decision:09:question_context',
                'record_kind': 'question', 'identity': '09' * 16, 'revision': 1,
                'field': 'prompt_basis', 'sources': [], 'content': {'problem': 'Recorded boundary question'}})
            plan['evidence'].append({'key': 'change:10', 'record_kind': 'checkpoint',
                'identity': '10' * 16, 'revision': 1, 'field': 'state_change', 'sources': [],
                'content': {'reported_change': 'Earlier same-Work change'}})
            reserve = e.retention_metadata_bytes(plan)
            plan['retention_budget']['metadata_byte_reserve'] = reserve
            e.validate_plan(plan, p['project_id'], p['subject'], 'en')
            response['paragraphs'][0]['evidence_keys'].append(plan['evidence'][-2]['key'])
            e.validate_response(plan, response)
            bad = copy.deepcopy(plan)
            bad['evidence'][-2]['record_kind'] = 'learning_selection_as_decision'
            bad['retention_budget']['metadata_byte_reserve'] = e.retention_metadata_bytes(bad)
            with self.assertRaisesRegex(c.CampaignError, 'keys/revisions are malformed'):
                e.validate_plan(bad, p['project_id'], p['subject'], 'en')


    def test_compact_response_budget_counts_unicode_escaping_and_generator_metadata(self):
        for kind in ('work', 'decision'):
            for language in ('en', 'ko'):
                p, original, _, _ = lifecycle(kind, language)
                capacity = p['plan']['retention_budget']['response_byte_capacity']
                for target in (capacity - 1, capacity, capacity + 1):
                    response = copy.deepcopy(original)
                    response['generator']['model'] = '모델 "model"\\' * 100
                    response['paragraphs'][0]['text'] += '한글 "quoted"\\\n'
                    remaining = target - len(e.compact_bytes(response))
                    for paragraph in response['paragraphs']:
                        padding = min(remaining, e.PARAGRAPH_CHARACTER_LIMIT - len(paragraph['text']))
                        paragraph['text'] += 'x' * padding
                        remaining -= padding
                    self.assertEqual(remaining, 0)
                    self.assertEqual(len(e.compact_bytes(response)), target)
                    self.assertGreater(len(json.dumps(response, ensure_ascii=False, indent=2).encode()), 16384)
                    if target <= capacity:
                        e.validate_response(p['plan'], response)
                    else:
                        with self.assertRaisesRegex(c.CampaignError, f'compact realization JSON is {capacity + 1} bytes; prepared response capacity {capacity}'):
                            e.validate_response(p['plan'], response)
                oversized = copy.deepcopy(original)
                oversized['paragraphs'][0]['text'] = 'x' * (e.PARAGRAPH_CHARACTER_LIMIT + 1)
                with self.assertRaisesRegex(c.CampaignError, 'claims/grounding missing or malformed'):
                    e.validate_response(p['plan'], oversized)
                bad = copy.deepcopy(p['plan']); bad['retention_budget']['metadata_byte_reserve'] += 1
                with self.assertRaisesRegex(c.CampaignError, 'budget mismatch'):
                    e.validate_plan(bad, p['project_id'], p['subject'], language)

    def test_completed_history_survives_changed_current_basis(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            c.write_json(c.inventory_path(root), c.load_inventory(root))
            old = publish_fixture(root, identity='ff' * 16)
            old_bytes = {p.name: p.read_bytes() for p in old.glob('*.json')}
            new = publish_fixture(root, identity='aa' * 16, revision=2)
            current = json.loads((new / 'preparation.json').read_bytes())
            campaign = {'evidence_purpose': 'naturalistic', 'candidate_head': 'a' * 40,
                'candidate_artifacts': {'volicord': {'sha256': 'c' * 64}},
                'candidate_binary': '/unused/volicord',
                'candidate_artifacts': {'volicord': {'sha256': 'c' * 64}},
                'journeys': {'journey-volicord': {'runtime_home': '/unused/runtime'}}}
            with patch.object(c, 'candidate_artifact_use'), patch.object(e, 'invoke', return_value=({'plan': current['plan']}, {})), \
                    patch.object(e, 'read', return_value=(json.loads((new / 'after.json').read_bytes()), {})):
                e.require_ready(root, campaign, {})
            self.assertEqual({p.name: p.read_bytes() for p in old.glob('*.json')}, old_bytes)

    def test_publication_scope_history_tampering_and_failed_obligations(self):
        import review_explanations as review
        for kind in ('work', 'decision'):
            with self.subTest(kind=kind), tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary); c.write_json(c.inventory_path(root), c.load_inventory(root))
                old = publish_fixture(root, kind=kind, identity='ff' * 16)
                new = publish_fixture(root, kind=kind, identity='aa' * 16, revision=2)
                ko = publish_fixture(root, kind=kind, language='ko', identity='bb' * 16)
                other = publish_fixture(root, kind=kind, subject_id='09' * 16, identity='cc' * 16)
                repeated = publish_fixture(root, kind=kind, identity='dd' * 16, revision=2)
                relations = e.publication_relations(root)
                self.assertEqual(relations['ff' * 16], {'publication_role': 'historical', 'selected_identity': 'dd' * 16})
                self.assertEqual(relations['aa' * 16]['publication_role'], 'historical')
                self.assertEqual({k for k,v in relations.items() if v['publication_role'] == 'final'}, {'bb' * 16, 'cc' * 16, 'dd' * 16})
                indexed = e.collection_index(root, {})
                review.validate_publication_index(indexed)
                bad = copy.deepcopy(indexed)
                bad['steward_lifecycles'][0]['publication_role'] = 'historical'
                bad['steward_lifecycles'][0]['selected_identity'] = 'ee' * 16
                with self.assertRaises(ValueError):
                    review.validate_publication_index(bad)
                (old / 'response.json').write_bytes(b'{}')
                with self.assertRaises(c.CampaignError):
                    e.publication_relations(root)
        # A declared attempt whose Product preparation failed remains an obligation,
        # even when a later valid observation completes on the same basis.
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary); c.write_json(c.inventory_path(root), c.load_inventory(root))
            publish_fixture(root, identity='aa' * 16)
            context = lifecycle()[0]; context['identity'] = 'bb' * 16
            e.declare_attempt(root, context)
            publish_fixture(root, identity='cc' * 16)
            with self.assertRaisesRegex(c.CampaignError, 'pending or failed'):
                e.publication_relations(root)

    def test_predecessor_scope_hash_fork_and_schema_cannot_supply_selection(self):
        for mutation in ('scope', 'hash', 'fork', 'schema'):
            with tempfile.TemporaryDirectory() as temporary:
                root = Path(temporary); c.write_json(c.inventory_path(root), c.load_inventory(root))
                publish_fixture(root, identity='aa' * 16)
                directory = publish_fixture(root, identity='bb' * 16)
                path = directory / 'attempt.json'; value = json.loads(path.read_bytes())
                if mutation == 'scope':
                    value['language'] = 'ko'
                elif mutation == 'hash':
                    value['previous']['attempt']['sha256'] = '0' * 64
                elif mutation == 'fork':
                    value['previous'] = None
                else:
                    value['schema_version'] = 1
                # Refresh outer inventory: independently specified relationship
                # rejection must survive cooperative filesystem rehashing.
                path.write_bytes(c.json_bytes(value))
                inventory = c.load_inventory(root)
                inventory['artifacts'][c.relative(root, path)] = e.binding(path.read_bytes())
                c.write_json(c.inventory_path(root), inventory)
                with self.assertRaises(c.CampaignError):
                    e.ordered_attempts(root)

    def test_actual_producer_prepare_record_and_collection_index(self):
        import contextlib
        import shutil
        from types import SimpleNamespace
        import harness as h
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            fixture_root = root / 'fixture'; fixture_root.mkdir()
            descriptor = real_session_fixture('volicord', 1, '0' * 40, fixture_root)
            source = fixture_root / descriptor['evidence']['captures']['work']['file']
            mapped = {('volicord', 'A', 'start'): SimpleNamespace(source=source, capture=h.load_codex_capture(source))}
            p,response,product_receipt,after = lifecycle()
            candidate = {'evidence_purpose': 'naturalistic', 'candidate_head': p['candidate_head'], 'candidate_binary': '/unused/volicord',
                'document_language': 'en', 'candidate_artifacts': {'volicord': {'sha256': p['candidate_executable_sha256']}},
                'journeys': {'journey-volicord': {'repository_class': 'volicord', 'runtime_home': '/unused/runtime',
                    'repository_path': '/unused/repository'}}}
            c.write_json(c.inventory_path(root), c.load_inventory(root))
            recorded = []
            def invoke(binary, runtime, project, args):
                if 'record' in args:
                    recorded.append(True)
                    return product_receipt, {}
                return {'operation': 'explanation_prepare', 'plan': p['plan']}, {}
            def read(*args):
                value = copy.deepcopy(after)
                if not recorded:
                    value['selected_work']['answers'].update(explanation_state='unavailable', provenance=None, prose=[])
                return value, {}
            def export(binary, runtime, repository, target):
                shutil.copyfile(fixture_root / descriptor['evidence']['canonical_bundle']['file'], target)
            with patch.object(c, 'load_campaign_for_mutation', return_value=candidate), \
                    patch.object(c, 'verify_frozen_campaign'), patch.object(c, 'verify_inventory'), \
                    patch.object(c, 'candidate_artifact_use', side_effect=lambda *args: contextlib.nullcontext()), \
                    patch.object(c, 'default_export', side_effect=export), \
                    patch.object(c, 'map_batch_rollouts', return_value=mapped), \
                    patch.object(e, 'invoke', side_effect=invoke), patch.object(e, 'read', side_effect=read):
                prepared = e.prepare(root, [source], work_ids=[p['subject']['identity']])
                identity = prepared['explanations'][0]['identity']
                with self.assertRaisesRegex(c.CampaignError, 'missing host response'):
                    e.require_ready(root, candidate, mapped)
                input_path = root / 'host-response.json'; input_path.write_bytes(c.json_bytes(response))
                result = e.record(root, identity, input_path)
                self.assertEqual(result['state'], 'recorded')
                e.require_ready(root, candidate, mapped)
                observed = e.collection_index(root, mapped)
                self.assertEqual(observed['steward_lifecycles'][0]['before_state'], 'unavailable')
                self.assertEqual(observed['steward_lifecycles'][0]['after_state'], 'current')
                original = (e.entry_path(root, identity) / 'preparation.json').read_bytes()
                with self.assertRaisesRegex(c.CampaignError, 'immutable'):
                    e.record(root, identity, input_path)
                newer = e.prepare(root, [source], work_ids=[p['subject']['identity']])
                new_id = newer['explanations'][0]['identity']
                newer_value = json.loads(e.bound(root, e.entry_path(root, new_id) / 'preparation.json'))
                self.assertEqual(newer_value['before_observation']['state'], 'current')
                self.assertEqual((e.entry_path(root, identity) / 'preparation.json').read_bytes(), original)

    def test_work_and_decision_same_and_cross_language_linkage(self):
        for kind in ['work', 'decision']:
            for language in ['en', 'ko']:
                for state in ['unavailable', 'stale', 'current']:
                    prepared, response, record, after = lifecycle(kind, language, state)
                    self.assertEqual(e.validate_lifecycle(prepared, response, record, after)['state'], 'current')
                    self.assertEqual(prepared['before_observation']['state'], state)
                    self.assertNotIn('verified', response['generator'])

    def test_sparse_citations_keep_complete_receipt_and_exact_readback_accounting(self):
        for kind in ('work', 'decision'):
            for language in ('en', 'ko'):
                prepared, response, record, after = lifecycle(kind, language)
                offered = copy.deepcopy(prepared['plan']['evidence'][0])
                offered.update(key='unused-history', field='historical-observation')
                prepared['plan']['evidence'].append(offered)
                prepared['plan']['retention_budget']['metadata_byte_reserve'] = e.retention_metadata_bytes(prepared['plan'])
                retained = copy.deepcopy(offered); retained['content'] = None
                record['explanation']['evidence'].append(retained)
                answers = after['decisions'][0]['answers'] if kind == 'decision' else after['selected_work']['answers']
                answers['provenance']['evidence'] = [copy.deepcopy(record['explanation']['evidence'][0])]
                answers['provenance']['uncited_evidence_count'] = 1
                import answer_projection
                import review_explanations
                subject_read, _, operation = review_explanations.subject_read(after, prepared['subject'])
                projected = answer_projection.project(subject_read, operation)
                answer_projection.validate(projected)
                self.assertTrue(projected['semantic_complete'])
                projected_answers = (projected['value']['selected_work']['answers'] if kind == 'work'
                    else projected['value']['decisions'][0]['answers'])
                self.assertEqual(projected_answers['provenance']['uncited_evidence_count'], 1)
                self.assertEqual(projected_answers['provenance']['evidence'], answers['provenance']['evidence'])
                self.assertTrue(answer_projection.project(record, 'explanation_record')['semantic_complete'])
                self.assertEqual(e.validate_lifecycle(prepared, response, record, after)['state'], 'current')
                self.assertEqual(len(record['explanation']['evidence']), 2)
                self.assertEqual(len(answers['provenance']['evidence']), 1)
                for mutation in (
                        lambda c,p: p['evidence'].clear(),
                        lambda c,p: p['evidence'].append(retained),
                        lambda c,p: p['evidence'][0].update(revision=2),
                        lambda c,p: p['evidence'][0].update(sources=['ff' * 16]),
                        lambda c,p: p.pop('uncited_evidence_count'),
                        lambda c,p: p.update(uncited_evidence_count=0),
                        lambda c,p: p.update(uncited_evidence_count=True),
                        lambda c,p: c['explanation']['evidence'].pop()):
                    bad_record, bad_after = copy.deepcopy((record, after))
                    bad_answers = bad_after['decisions'][0]['answers'] if kind == 'decision' else bad_after['selected_work']['answers']
                    mutation(bad_record, bad_answers['provenance'])
                    with self.assertRaises(c.CampaignError):
                        e.validate_lifecycle(prepared, response, bad_record, bad_after)

    def test_wrong_subject_language_plan_revision_source_and_provenance(self):
        for mutation in [lambda p,r,c,a: r.update(language='de'),
                lambda p,r,c,a: r.update(plan_fingerprint='sha256:' + 'b' * 64),
                lambda p,r,c,a: c['explanation']['subject'].update(identity=[0] * 16),
                lambda p,r,c,a: c['explanation']['evidence'][0].update(revision=2),
                lambda p,r,c,a: c['explanation']['evidence'][0].update(sources=['ff' * 16]),
                lambda p,r,c,a: a['selected_work']['answers']['provenance'].update(generator_identity_status='verified'),
                lambda p,r,c,a: a['selected_work']['answers']['prose'].pop(),
                lambda p,r,c,a: r['paragraphs'][0].update(evidence_keys=['unknown'])]:
            p,r,record,a = copy.deepcopy(lifecycle())
            mutation(p,r,record,a)
            with self.assertRaises(c.CampaignError):
                e.validate_lifecycle(p,r,record,a)

    def test_inventory_mutation_missing_response_and_source_independent_verification(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            c.write_json(c.inventory_path(root), {'kind': 'phase8_dogfood_evidence_inventory', 'schema_version': 1, 'artifacts': {}})
            directory = publish_fixture(root, before_state='stale')
            p, receipt = e.verify(root, directory / 'preparation.json')
            self.assertEqual(p['before_observation']['state'], 'stale')
            self.assertEqual(receipt['after_state'], 'current')
            # Copy only package bytes; no Runtime, executable or staging paths needed.
            import shutil
            copied = root / 'copy'; copied.mkdir()
            shutil.copytree(directory, copied / 'explanations' / p['identity'])
            c.write_json(c.inventory_path(copied), c.load_inventory(root))
            e.verify(copied, copied / 'explanations' / p['identity'] / 'preparation.json')
            (directory / 'response.json').write_text('{}')
            with self.assertRaises(c.CampaignError):
                e.verify(root, directory / 'preparation.json')
            (directory / 'response.json').unlink()
            with self.assertRaises(c.CampaignError):
                e.verify(root, directory / 'preparation.json')

    def test_missing_receipt_and_changed_basis_before_collection(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary);c.write_json(c.inventory_path(root), {'kind': 'phase8_dogfood_evidence_inventory', 'schema_version': 1, 'artifacts': {}})
            directory = publish_fixture(root)
            campaign = {'evidence_purpose': 'naturalistic', 'candidate_head': 'a' * 40, 'candidate_binary': '/unused/volicord',
                'candidate_artifacts': {'volicord': {'sha256': 'c' * 64}},
                'journeys': {'journey-volicord': {'runtime_home': '/unused/runtime'}}}
            with patch.object(c, 'candidate_artifact_use'), patch.object(e, 'invoke', return_value=({'plan': {}}, {})):
                with self.assertRaisesRegex(c.CampaignError, 'basis changed'):
                    e.require_ready(root, campaign, {})
            (directory / 'receipt.json').unlink()
            with self.assertRaisesRegex(c.CampaignError, 'missing host response'):
                e.require_ready(root, campaign, {})


if __name__ == '__main__':
    unittest.main()
