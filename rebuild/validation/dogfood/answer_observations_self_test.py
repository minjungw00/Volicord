"""Actual Naturalistic consumer controls for identity and shared answer substitution."""
from harness_test_fixtures import real_session_fixture
import copy
from dataclasses import replace
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import harness as h
import machine_findings as m


class AnswerTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.descriptor = real_session_fixture('volicord', 1, '0' * 40, self.root)
        self.reference = self.descriptor['evidence']['captures']['resume']
        self.path = self.root / self.reference['file']
        self.events = [json.loads(line) for line in self.path.read_text().splitlines()]
        self.output = next(event['payload'] for event in self.events if event['payload'].get('type') == 'custom_tool_call_output'
            and 'recall-call' in event['payload'].get('call_id', ''))
        self.answer = json.loads(self.output['output'][1]['text'])

    def evaluate(self, answer=None, cli=None, cli_before=False):
        if answer is not None:
            self.output['output'][1]['text'] = json.dumps(answer)
            for event in self.events:
                payload = event['payload']
                if payload.get('type') == 'mcp_tool_call_end' and payload.get('call_id') == 'exec-' + self.output['call_id']:
                    payload['result']['Ok']['structuredContent'] = copy.deepcopy(answer)
                    payload['result']['Ok']['content'] = [{'type': 'text', 'text': json.dumps(answer)}]
        if cli is not None:
            turn = next(event['payload']['turn_id'] for event in self.events
                if event['payload'].get('type') == 'task_started')
            metadata = {'turn_id': turn}
            additions = [
                {'type': 'response_item', 'payload': {'type': 'custom_tool_call', 'call_id': 'cli-recall',
                    'name': 'exec', 'status': 'completed', 'id': 'ctc-cli-recall', 'input': 'const r=await tools.exec_command({"cmd":"volicord recall --json","workdir":"/phase8/repository"}); text(JSON.stringify(r));',
                    'internal_chat_message_metadata_passthrough': metadata}},
                {'type': 'response_item', 'payload': {'type': 'custom_tool_call_output', 'call_id': 'cli-recall',
                    'output': [{'type': 'input_text', 'text': 'Script completed\nWall time 0.1 seconds\nOutput:\n' + json.dumps({'output': json.dumps(cli), 'exit_code': 0})}],
                    'internal_chat_message_metadata_passthrough': metadata}}]
            # Place beside the measured Recall, before subsequent canonical writes.
            index = self.events.index(next(e for e in self.events if e['payload'] is self.output)) + 1
            if cli_before:
                index = next(i for i,e in enumerate(self.events) if e['payload'].get('type') == 'custom_tool_call'
                    and '__canonical_mutate(' in e['payload'].get('input', ''))
            for event in additions:
                event['timestamp'] = self.events[index]['timestamp']
            self.events[index:index] = additions
        self.path.write_text(''.join(json.dumps(event) + '\n' for event in self.events))
        self.reference['sha256'] = h.sha256(self.path)
        result = h.real_session_evidence(self.descriptor, kind='volicord', cycle=1, repository_revision='0' * 40)
        return result, result['machine_facts']['shared_answer_integrity']

    def initial_recall(self, *, after_goal=False, initialize=True, later_work=True):
        """Insert a measured read before creation, keeping the later export intact."""
        reference = self.descriptor['evidence']['captures']['work']
        path = self.root / reference['file']
        events = [json.loads(line) for line in path.read_text().splitlines()]
        operation = 'repository_analyze' if after_goal else 'context_record'
        index = next(i for i, event in enumerate(events) if event['payload'].get('type') == 'custom_tool_call'
            and f'__{operation}(' in event['payload'].get('input', ''))
        empty = {'project_id': '01' * 16, 'selected_work': None, 'checkpoint': None,
            'goal_basis': [], 'next_step': None, 'read_only': True}
        if after_goal:
            empty['goal_basis'] = copy.deepcopy(self.answer['goal_basis'])
            empty['selected_work'] = {'work_item_id': '08' * 16, 'checkpoint_ids': [],
                'answers': {'explanation_state': 'unavailable', 'provenance': None, 'prose': [],
                    'facts': [{'question': 'NextStepAvailability', 'role': 'unavailable',
                        'text': 'No next action is recorded: this Work has no Checkpoint.', 'evidence_keys': []}]}}
        turn = events[index]['payload']['internal_chat_message_metadata_passthrough']['turn_id']
        additions = [
            {'timestamp': events[index]['timestamp'], 'type': 'response_item', 'payload': {
                'type': 'custom_tool_call', 'name': 'exec', 'call_id': 'initial-wrapper', 'status': 'completed',
                'input': 'const r=await tools.mcp__volicord__recall({"project_id":"' + '01' * 16 + '"}); text(JSON.stringify(r));',
                'internal_chat_message_metadata_passthrough': {'turn_id': turn}}},
            {'timestamp': events[index]['timestamp'], 'type': 'event_msg', 'payload': {
                'type': 'mcp_tool_call_end', 'call_id': 'initial', 'turn_id': turn,
                'invocation': {'server': 'volicord', 'tool': 'recall', 'arguments': {'project_id': '01' * 16}},
                'result': {'Ok': {'content': [{'type': 'text', 'text': json.dumps(empty)}],
                    'structuredContent': empty, 'isError': False}}}}]
        events[index:index] = additions
        if not later_work:
            events = events[:index + len(additions)] + [events[-1]]
            self.descriptor['evidence']['captures'].pop('resume')
        if not initialize:
            events = [event for event in events if 'initialize-call' not in event['payload'].get('call_id', '')]
        path.write_text(''.join(json.dumps(event) + '\n' for event in events))
        reference['sha256'] = h.sha256(path)
        return self.evaluate(), empty

    def test_initial_empty_recall_and_later_creation_do_not_require_future_work(self):
        for later_work in (False, True):
            with self.subTest(later_work=later_work):
                self.setUp()
                (result, fact), _ = self.initial_recall(later_work=later_work)
                observation = fact['basis']['observations'][0]
                self.assertEqual(observation['status'], 'confirmed_pass', observation)
                self.assertEqual(observation['lifecycle_basis']['work'], 'absent')
                finding = next(f for f in m.from_observation(result) if f['check'] == 'shared_answer_integrity')
                self.assertEqual(finding['disposition'], 'advisory')

    def bounded_goal_answer(self):
        value = copy.deepcopy(self.answer)
        value['goal_basis'] = []
        value['omissions'] = [{'identity': '08' * 16, 'kind': 'context_goal',
            'reason': 'bound', 'expandable_basis': 'expand context_goal by identity'}]
        value['selected_work']['evidence'] = {'goal': {'basis': {
            'record_kind': 'context_item', 'identity': '08' * 16, 'revision': 1,
            'field': 'statement', 'source_ids': ['03' * 16]}}}
        return value

    def test_exact_goal_list_bound_uses_independently_grounded_selected_goal(self):
        _, fact = self.evaluate(self.bounded_goal_answer())
        self.assertEqual(fact['status'], 'confirmed_pass', fact)
        self.assertIn('supported omission: exact Goal identity omitted from bounded global list',
            fact['basis']['observations'][0]['limits'])

    def test_exact_goal_list_bound_without_selected_basis_is_indeterminate(self):
        value = self.bounded_goal_answer()
        del value['selected_work']['evidence']
        _, fact = self.evaluate(value)
        self.assertEqual(fact['status'], 'indeterminate', fact)
        self.assertEqual(fact['basis']['observations'][0]['errors'], [])

    def test_goal_list_bound_cannot_mask_wrong_scope_revision_sources_or_duplicates(self):
        for mutation in ('work', 'project', 'goal', 'revision', 'sources', 'duplicate', 'foreign_omission', 'missing_report'):
            with self.subTest(mutation=mutation):
                self.setUp()
                value = self.bounded_goal_answer()
                basis = value['selected_work']['evidence']['goal']['basis']
                if mutation == 'work': value['selected_work']['work_item_id'] = 'ff' * 16
                elif mutation == 'project': value['project_id'] = 'ff' * 16
                elif mutation == 'goal': basis['identity'] = 'ff' * 16
                elif mutation == 'revision': basis['revision'] = 2
                elif mutation == 'sources': basis['source_ids'] = ['ff' * 16]
                elif mutation == 'duplicate': value['goal_basis'] = [copy.deepcopy(self.answer['goal_basis'][0])] * 2
                elif mutation == 'foreign_omission': value['omissions'][0]['identity'] = 'ff' * 16
                else: del value['omissions']
                _, fact = self.evaluate(value)
                self.assertEqual(fact['status'], 'confirmed_violation', fact)
                self.assertEqual(m.disposition('shared_answer_integrity', fact['status']), 'hard_blocking')

    def test_initial_absence_without_independent_empty_state_is_indeterminate(self):
        (result, fact), _ = self.initial_recall(initialize=False)
        observation = fact['basis']['observations'][0]
        self.assertEqual(observation['status'], 'indeterminate', observation)
        self.assertEqual(observation['errors'], [])
        finding = next(f for f in m.from_observation(result) if f['check'] == 'shared_answer_integrity')
        self.assertEqual(finding['disposition'], 'qualitative_review_required')

    def test_native_mutation_within_one_event_row_remains_ordered_before_recall(self):
        import answer_observations as answers

        for after_goal in (False, True):
            with self.subTest(after_goal=after_goal):
                self.setUp()
                self.initial_recall(after_goal=after_goal)
                evidence = self.descriptor['evidence']
                work = h.load_codex_capture(self.root / evidence['captures']['work']['file'])
                bundle = h.load_canonical_bundle(self.root / evidence['canonical_bundle']['file'])
                mutations = {call.call_id: call.completion_sequence for call in work.tool_calls
                    if call.operation in {'project_initialize', 'context_record'} and call.outcome == 'succeeded'}
                metadata = {**work.observed_metadata, 'mcp_invocations': {
                    **work.observed_metadata['mcp_invocations'], **mutations}}
                for native in (True, False):
                    scoped = replace(work, observed_metadata={**metadata,
                        'mcp_native_invocation_boundaries': mutations if native else {}})
                    returned = answers.returned_recalls(scoped)[0]
                    lifecycle, _ = answers.lifecycle_at(scoped, None, scoped, returned,
                        bundle, '08' * 16, None)
                    self.assertEqual(lifecycle['selector_basis'],
                        ('latest_goal' if after_goal else 'empty_project') if native else 'unknown')

    def test_request_project_integrity_input_does_not_expand_return_index(self):
        import codex_events
        import explanation_evidence
        capture = codex_events.load_codex_capture(self.path)
        returned = __import__('answer_observations').returned_recalls(capture)
        self.assertTrue(returned)
        self.assertTrue(all(r['requested_project'] == '01' * 16 for r in returned))
        mapped = {('volicord', 'A', 'resume'): type('Retained', (), {'capture': capture})()}
        with patch.object(explanation_evidence, 'preparations', return_value=[]):
            index = explanation_evidence.collection_index(self.root, mapped)
        self.assertTrue(index['measured_observations'])
        self.assertTrue(all('requested_project' not in r for r in index['measured_observations']))
        self.assertTrue(all(r['returned_payload_sha256'] for r in index['measured_observations']))

    def test_new_goal_without_meaningful_checkpoint_is_supported(self):
        (_, fact), _ = self.initial_recall(after_goal=True)
        observation = fact['basis']['observations'][0]
        self.assertEqual(observation['status'], 'confirmed_pass', observation)
        self.assertEqual(observation['lifecycle_basis']['expected_work'], '08' * 16)
        self.assertEqual(observation['lifecycle_basis']['checkpoint'], 'absent')

    def test_earlier_project_sessions_require_resolution_and_disjoint_capture_times(self):
        import answer_observations as answers
        import codex_events as events

        evidence = self.descriptor['evidence']
        work = events.load_codex_capture(self.root / evidence['captures']['work']['file'])
        resume = events.load_codex_capture(self.path)
        bundle = events.load_canonical_bundle(self.root / evidence['canonical_bundle']['file'])
        returned = answers.returned_recalls(resume)[0]
        self.assertEqual(answers.preceding_project_captures(resume, returned, bundle, (work,)), (work,))
        for candidate in (replace(work, cwd=Path('/another')), replace(work, observed_metadata=resume.observed_metadata)):
            self.assertEqual(answers.preceding_project_captures(resume, returned, bundle, (candidate,)), ())

    def test_prior_verification_only_session_advances_latest_checkpoint(self):
        from datetime import datetime, timedelta
        import answer_observations as answers
        import codex_events as events

        evidence = self.descriptor['evidence']
        start = events.load_codex_capture(self.root / evidence['captures']['work']['file'])
        current = events.load_codex_capture(self.path)
        bundle = events.load_canonical_bundle(self.root / evidence['canonical_bundle']['file'])
        returned = answers.returned_recalls(current)[0]
        finish = datetime.fromisoformat(start.observed_metadata['capture_bounds']['last'])
        beginning = datetime.fromisoformat(current.observed_metadata['capture_bounds']['first'])
        middle = finish + (beginning - finish) / 2
        self.assertLess(finish, middle)
        prior = replace(start, session_id='earlier-verification-only', tool_calls=(), commands=(),
            observed_metadata={**start.observed_metadata, 'capture_bounds': {
                'first': middle.isoformat(), 'last': (beginning - timedelta(microseconds=1)).isoformat(),
                'last_sequence': 10}})
        project, work, checkpoint, source = bundle.project_id, '08' * 16, '33' * 16, '44' * 16
        receipt = events.ScopedCheckReceipt(8, 'scoped', project, work, checkpoint,
            1, source, (100, 200), process_succeeded=False, invocation_sequence=7)
        row = {'project_id': project, 'id': checkpoint, 'revision': 1,
            'work_item_id': work, 'checkpoint_kind': 'pause', 'next_step': 'Read the verification result.'}
        verification = {'project_id': project, 'checkpoint_id': checkpoint, 'position': 0,
            'source_id': source, 'scoped_run': 'stored'}
        bundle = replace(bundle, tables={**bundle.tables,
            'checkpoints': (*bundle.rows('checkpoints'), row),
            'checkpoint_verifications': (*bundle.rows('checkpoint_verifications'), verification)})
        candidate = replace(prior, scoped_check_receipts=(receipt,))
        earlier = answers.preceding_project_captures(current, returned, bundle, (candidate, start))
        self.assertEqual(earlier, (start, candidate))
        lifecycle, latest = answers.lifecycle_at(current, None, current, returned, bundle, work, None,
            earlier=earlier)
        self.assertEqual(lifecycle['selector_basis'], 'latest_checkpoint')
        self.assertEqual((latest.identity, latest.next_step), (checkpoint, row['next_step']))
        for invalid in (replace(receipt, source_id='55' * 16), replace(receipt, work_item_id='66' * 16),
                        replace(receipt, invocation_sequence=None), replace(receipt, sequence=11)):
            altered = replace(prior, scoped_check_receipts=(invalid,))
            self.assertEqual(answers.preceding_project_captures(current, returned, bundle, (altered,)), ())

    def test_scoped_check_record_is_an_observation_time_checkpoint_witness(self):
        import answer_observations as answers
        import codex_events as events

        reference = self.descriptor['evidence']['captures']['work']
        original = events.load_codex_capture(self.root / reference['file'])
        calls = tuple(call for call in original.tool_calls if call.operation in ('project_initialize', 'context_record'))
        boundary = max(call.completion_sequence for call in calls) + 10
        project, work, checkpoint, source = ('01' * 16, '08' * 16, '33' * 16, '44' * 16)
        returned = {'invocation_sequence': boundary, 'completion_sequence': boundary + 2,
                    'requested_project': project}
        receipt = events.ScopedCheckReceipt(boundary - 2, 'scoped', project, work, checkpoint,
            1, source, (100, 200), process_succeeded=False, invocation_sequence=boundary - 4)

        def evaluate(scoped):
            capture = replace(original, tool_calls=calls, scoped_check_receipts=(scoped,))
            return answers.lifecycle_at(capture, None, capture, returned, None, work, None)

        lifecycle, latest = evaluate(receipt)
        self.assertEqual(lifecycle['checkpoint'], 'required')
        self.assertEqual(lifecycle['selector_basis'], 'latest_checkpoint')
        self.assertEqual(latest.identity, checkpoint)
        self.assertFalse(latest.next_step_known)
        single_event, latest = evaluate(replace(receipt, invocation_sequence=receipt.sequence))
        self.assertEqual((single_event['checkpoint'], latest.identity), ('required', checkpoint))
        uncertain, unknown = evaluate(replace(receipt, invocation_sequence=None))
        self.assertEqual((uncertain['checkpoint'], uncertain['selector_basis'], unknown), ('required', 'unknown', None))
        future, _ = evaluate(replace(receipt, sequence=boundary + 6, invocation_sequence=boundary + 4))
        self.assertEqual(future['checkpoint'], 'absent')

        candidate = replace(receipt, sequence=boundary - 1, call_id='combined', checkpoint_id='55' * 16)
        matching = {'project_id': project, 'id': candidate.checkpoint_id, 'revision': 1,
            'work_item_id': work, 'checkpoint_kind': 'pause'}
        verification = {'project_id': project, 'checkpoint_id': candidate.checkpoint_id, 'source_id': source,
            'position': 0, 'scoped_run': 'stored'}
        bundle = events.CanonicalBundle('sealed', project,
            {'checkpoints': (matching,), 'checkpoint_verifications': (verification,)})
        answer = {**returned, 'result': {'checkpoint': {'identity': candidate.checkpoint_id, 'revision': 1}}}
        for evidence, expected_gap in ((candidate, True), (replace(candidate, sequence=boundary + 1), False),
                                       (replace(candidate, source_id='66' * 16), False)):
            capture = replace(original, tool_calls=calls, scoped_check_receipts=(receipt,),
                              unattributed_scoped_check_receipts=(evidence,))
            lifecycle, latest = answers.lifecycle_at(capture, None, capture, answer, bundle, work, None)
            self.assertEqual('scoped_check_receipt_attribution_gap' in lifecycle, expected_gap)
            self.assertEqual(latest.identity if latest else None, None if expected_gap else checkpoint)

    def test_resume_reading_reference_bound_preserves_visible_scope_checks(self):
        import answer_observations as answers

        project, work = '01' * 16, '08' * 16
        reference = {'explanation_state': 'missing', 'role': 'generated_interpretation',
            'inspect': {'tool': 'explanation_read', 'arguments': {'project_id': project,
                'subject_kind': 'work', 'subject_id': work, 'language': 'en', 'action': 'page', 'offset': 0}}}
        marker = {'reason': 'serialized_byte_budget', 'omitted_field_count': 2,
            'basis': 'inspect the authoritative record at this identity'}
        selected = {'reading_profile': 'resume', 'reading_references': {'article': reference,
            'transport_omission': marker}}
        errors, limits = answers.resume_reading_observation(selected, project, work, 'en')
        self.assertEqual(errors, [])
        self.assertIn('resume reading reference unavailable through scoped transport omission', limits)
        reference['inspect']['arguments']['subject_id'] = 'ff' * 16
        errors, _ = answers.resume_reading_observation(selected, project, work, 'en')
        self.assertIn('resume reading Project/Work/language scope', errors)
        marker['omitted_field_count'] = 1
        errors, _ = answers.resume_reading_observation(selected, project, work, 'en')
        self.assertIn('resume reading reference', errors)

    def test_resume_summary_bound_preserves_visible_role_and_checks_question(self):
        import answer_observations as answers

        project, work = '01' * 16, '08' * 16
        references = {name: {'explanation_state': 'current', 'role': 'generated_interpretation',
            'publication_id': 'publication', 'plan_fingerprint': 'fingerprint',
            'inspect': {'tool': 'explanation_read', 'arguments': {'project_id': project,
                'subject_kind': kind, 'subject_id': work, 'language': 'ko', 'action': 'page', 'offset': 0}}}
            for name, kind in (('name', 'work_name'), ('summary', 'work_summary'), ('article', 'work'))}
        selected = {'reading_profile': 'resume', 'reading_references': references}
        marker = {'reason': 'serialized_byte_budget', 'omitted_field_count': 3,
            'basis': 'inspect the authoritative record at this identity'}
        valid = {'role': 'generated_interpretation', 'citations': [], 'transport_omission': marker}
        for summary, expected_errors, expected_limit in (
                (valid, [], True),
                ({**valid, 'role': 'canonical_fact'}, ['resume summary role'], True),
                ({**valid, 'transport_omission': {**marker, 'omitted_field_count': 2}},
                    ['resume summary question'], False),
                ({**valid, 'question': 'Different question',
                    'transport_omission': {**marker, 'omitted_field_count': 2}},
                    ['resume summary question'], False),
                ({**valid, 'question': {'transport_omission': {'reason': 'serialized_byte_budget',
                    'basis': 'inspect the complete field on the authoritative parent record',
                    'exact_json_bytes': 160}}}, [], True),
                ({'role': 'generated_interpretation', 'question': 'Synopsis',
                    'text': 'A returned summary.', 'evidence_keys': ['goal']}, [], False)):
            with self.subTest(summary=summary):
                selected['reading_summary'] = summary
                errors, limits = answers.resume_reading_observation(selected, project, work, 'ko')
                self.assertEqual(errors, expected_errors)
                self.assertEqual('resume summary question unavailable through scoped transport omission' in limits,
                                 expected_limit)

    def test_resume_absence_and_present_identity_conflicts_remain_hard(self):
        for field in ('selected_work', 'checkpoint', 'project_id', 'work', 'goal', 'revision'):
            with self.subTest(field=field):
                self.setUp()
                wrong = copy.deepcopy(self.answer)
                if field in ('selected_work', 'checkpoint'):
                    wrong[field] = None
                elif field == 'project_id':
                    wrong[field] = 'ff' * 16
                elif field == 'work':
                    wrong['selected_work']['work_item_id'] = 'ff' * 16
                elif field == 'goal':
                    wrong['goal_basis'][0]['identity'] = 'ff' * 16
                else:
                    wrong['checkpoint']['revision'] = 2
                result, fact = self.evaluate(wrong)
                self.assertEqual(fact['status'], 'confirmed_violation', fact)
                finding = next(f for f in m.from_observation(result) if f['check'] == 'shared_answer_integrity')
                self.assertEqual(finding['disposition'], 'hard_blocking')

    def test_valid_unavailable_explanation_keeps_recorded_action(self):
        result, fact = self.evaluate()
        self.assertEqual(fact['status'], 'confirmed_pass', fact)
        self.assertEqual(result['checks']['recall_matches_checkpoint_decision_and_context'], 'passed')

    def test_unavailable_explanation_still_checks_goal_source_provenance(self):
        for sources in (['ff' * 16], ['malformed'], None):
            wrong = copy.deepcopy(self.answer)
            wrong['goal_basis'][0]['source_ids'] = sources
            _, fact = self.evaluate(wrong)
            self.assertEqual(fact['status'], 'confirmed_violation', fact)

    def test_cli_mcp_and_both_wrong_even_with_correct_legacy_fields(self):
        for transport in ('cli', 'mcp', 'both'):
            for mutation in ('identity', 'direction', 'basis'):
                with self.subTest(transport=transport, mutation=mutation):
                    self.setUp()
                    wrong = copy.deepcopy(self.answer)
                    if mutation == 'identity':
                        wrong['selected_work']['work_item_id'] = 'ff' * 16
                    elif mutation == 'direction':
                        wrong['next_step'] = 'Repair explanations instead of continuing the task'
                    else:
                        wrong['selected_work']['answers']['facts'][0]['recorded_action']['revision'] = 2
                    result, fact = self.evaluate(wrong if transport in {'mcp', 'both'} else self.answer,
                        wrong if transport in {'cli', 'both'} else None)
                    self.assertEqual(fact['status'], 'confirmed_violation', fact)
                    self.assertEqual(m.disposition('shared_answer_integrity', fact['status']), 'hard_blocking')
                    self.assertEqual(result['checks']['recall_matches_checkpoint_decision_and_context'], 'failed')

    def test_missing_historical_basis_is_indeterminate_but_wrong_identity_still_fails(self):
        bundle_ref = self.descriptor['evidence']['canonical_bundle']
        path = self.root / bundle_ref['file']
        bundle = json.loads(path.read_text())
        for table in bundle['payload']['tables']:
            if table['name'] == 'checkpoints':
                table['rows'] = []
        self.write_bundle(path, bundle)
        bundle_ref['sha256'] = h.sha256(path)
        _, fact = self.evaluate()
        self.assertEqual(fact['status'], 'indeterminate', fact)
        wrong = copy.deepcopy(self.answer)
        wrong['selected_work']['work_item_id'] = 'ff' * 16
        _, fact = self.evaluate(wrong)
        self.assertEqual(fact['status'], 'confirmed_violation')

    def write_bundle(self, path, bundle):
        payload = bundle['payload']
        state = {'project_id': payload['project_id'], 'tables': payload['tables']}
        payload['lineage']['history_basis'] = h.hashlib.sha256(h.json.dumps(state, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
        bundle['checksum'] = h.hashlib.sha256(h.json.dumps(payload, sort_keys=True, separators=(',', ':')).encode()).hexdigest()
        path.write_text(json.dumps(bundle))

    def test_equal_title_works_keep_canonical_identity(self):
        reference = self.descriptor['evidence']['canonical_bundle']
        path = self.root / reference['file']
        bundle = json.loads(path.read_text())
        for table in bundle['payload']['tables']:
            if table['name'] == 'context_items':
                row = copy.deepcopy(table['rows'][0])
                row[0]['value'] = 'ff' * 16
                row[-1]['value'] = 0
                table['rows'].append(row)
            if table['name'] == 'context_item_sources':
                row = copy.deepcopy(table['rows'][0])
                row[1]['value'] = 'ff' * 16
                table['rows'].append(row)
        self.write_bundle(path, bundle)
        reference['sha256'] = h.sha256(path)
        result, fact = self.evaluate()
        self.assertEqual(fact['status'], 'confirmed_pass')
        self.assertEqual(result['checks']['recall_matches_checkpoint_decision_and_context'], 'passed', result['task_goal_basis'])

    def test_marked_recorded_action_loss_remains_indeterminate(self):
        import runpy
        shared_answer_errors = runpy.run_path(str(Path(__file__).resolve().parents[1] /
            "end-to-end/multi-repository/restart_recall.py"))["shared_answer_errors"]
        tail = {'transport_omission': {'reason': 'serialized_byte_budget', 'omitted_count': 1,
            'first_omitted_identity': None,
            'basis': 'same parent identity, field and stable input order; inspect the authoritative record'}}
        whole = {'transport_omission': {'reason': 'serialized_byte_budget', 'exact_json_bytes': 1035,
            'basis': 'inspect the complete field on the authoritative parent record'}}
        for loss in ('fact_suffix', 'action_basis', 'whole_facts'):
            with self.subTest(loss=loss):
                self.setUp()
                value = copy.deepcopy(self.answer)
                answers = value['selected_work']['answers']
                action = copy.deepcopy(answers['facts'][0]['recorded_action'])
                if loss == 'fact_suffix': answers['facts'] = [copy.deepcopy(tail)]
                elif loss == 'action_basis': answers['facts'][0]['recorded_action'] = copy.deepcopy(whole)
                else: answers['facts'] = copy.deepcopy(whole)
                _, fact = self.evaluate(value)
                self.assertEqual(fact['status'], 'indeterminate', fact)
                observation = fact['basis']['observations'][0]
                self.assertEqual(observation['errors'], [], observation)
                self.assertTrue(any('recorded action' in limit for limit in observation['limits']))
                expected = {'project_id': value['project_id'], 'goal_id': action['work_item_id'],
                    'checkpoint_id': action['checkpoint_id'], 'checkpoint_revision': action['revision'],
                    'next_step': action['recorded_text'], 'checkpoint_sources': action['source_ids']}
                self.assertTrue(shared_answer_errors(expected, value),
                    'V11 requires complete expected continuation evidence; unknown is not a fixture pass')

    def test_recorded_action_marker_cannot_hide_visible_or_unmarked_errors(self):
        tail = {'transport_omission': {'reason': 'serialized_byte_budget', 'omitted_count': 1,
            'first_omitted_identity': None,
            'basis': 'same parent identity, field and stable input order; inspect the authoritative record'}}
        whole = {'transport_omission': {'reason': 'serialized_byte_budget', 'exact_json_bytes': 1035,
            'basis': 'inspect the complete field on the authoritative parent record'}}
        for mutation in ('wrong_direction', 'wrong_work', 'wrong_quotation', 'wrong_key',
                         'duplicate_fact', 'unmarked_basis', 'malformed_basis', 'wrong_basis',
                         'unmarked_fact', 'marker_before_fact', 'false_count', 'foreign_marker',
                         'whole_facts_wrong_prose'):
            with self.subTest(mutation=mutation):
                self.setUp()
                value = copy.deepcopy(self.answer); work = value['selected_work']; a = work['answers']
                fact = a['facts'][0]
                if mutation in ('wrong_direction', 'wrong_work', 'wrong_quotation', 'wrong_key'):
                    fact['recorded_action'] = copy.deepcopy(whole)
                if mutation == 'wrong_direction': value['next_step'] = 'Different task'
                elif mutation == 'wrong_work': work['work_item_id'] = 'ff' * 16
                elif mutation == 'wrong_quotation': fact['text'] = 'Different quotation'
                elif mutation == 'wrong_key': fact['evidence_keys'] = ['different']
                elif mutation == 'duplicate_fact': a['facts'].append(copy.deepcopy(fact))
                elif mutation == 'unmarked_basis': fact['recorded_action'] = {}
                elif mutation == 'malformed_basis': fact['recorded_action'] = copy.deepcopy(whole); fact['recorded_action']['transport_omission']['basis'] = 'wrong scope'
                elif mutation == 'wrong_basis': fact['recorded_action']['revision'] = 99; a['facts'].append(copy.deepcopy(tail))
                elif mutation == 'unmarked_fact': a['facts'] = []
                elif mutation == 'marker_before_fact': a['facts'] = [copy.deepcopy(tail), {'question': 'OtherFact'}]
                elif mutation == 'false_count': a['facts'] = [copy.deepcopy(tail)]; a['facts'][0]['transport_omission']['omitted_count'] = False
                elif mutation == 'whole_facts_wrong_prose': a['facts'] = copy.deepcopy(whole); a['prose'] = [copy.deepcopy(fact)]
                else: a['facts'] = []; a['transport_omission'] = copy.deepcopy(tail['transport_omission'])
                _, observed = self.evaluate(value)
                self.assertEqual(observed['status'], 'confirmed_violation', observed)

    def test_generic_omission_cannot_excuse_wrong_action(self):
        wrong = copy.deepcopy(self.answer)
        wrong['next_step'] = 'Wrong task'
        wrong['transport_omission'] = {'reason': 'serialized_byte_budget', 'exact_json_bytes': 90000}
        _, fact = self.evaluate(wrong)
        self.assertEqual(fact['status'], 'confirmed_violation')

    def generated_answer(self):
        correct = copy.deepcopy(self.answer)
        work = correct['selected_work']; action = work['answers']['facts'][0]['recorded_action']
        work['answers'].update(evidence_index=[], cautions=[], diagrams=[], sections=[], applicability={},
            source_excerpts=[], omitted_source_excerpt_count=0, embedded_source_scope=[],
            explanation_state='current', provenance={
            'project_id': correct['project_id'], 'subject': {'kind': 'work', 'identity': list(bytes.fromhex(work['work_item_id']))},
            'language': 'en', 'generator_identity_status': 'self_reported_not_independently_verified',
            'question': 'work', 'fingerprint': 'ab' * 32, 'generated_at_unix_micros': 1,
            'publication_id': None, 'realization_fingerprint': 'cd' * 32,
            'semantic_approval_status': 'not_established', 'citations': [], 'uncited_evidence_count': 0,
            'generator': {'host': 'fixture', 'session': 'fixture', 'agent': None, 'model': None},
            'source_status': [], 'conflicts': [],
            'evidence': [{'key': 'next_step', 'identity': action['checkpoint_id'], 'revision': 1,
                'field': 'next_step', 'sources': action['source_ids'], 'record_kind': 'checkpoint', 'content': None},
                {'key': 'goal', 'identity': work['work_item_id'], 'revision': 1, 'field': 'statement', 'sources': action['source_ids'], 'record_kind': 'context_item', 'content': None}]},
            prose=[{'question': 'NextStep', 'role': 'generated_interpretation',
                'text': 'Continue the task using the recorded action.', 'evidence_keys': ['next_step']}])
        return correct

    def test_serialized_provenance_omission_counts_publication_fields(self):
        value = self.generated_answer()
        provenance = value['selected_work']['answers']['provenance']
        # Current Product serializes sixteen provenance fields, including the
        # nullable publication ID and exact-output fingerprint. The bounded
        # Recall keeps six and explicitly omits the other ten.
        kept = {'fingerprint', 'generator_identity_status', 'language',
                'project_id', 'publication_id', 'source_status'}
        self.assertEqual(len(provenance), 16)
        for field in set(provenance) - kept:
            del provenance[field]
        provenance['transport_omission'] = {
            'reason': 'serialized_byte_budget', 'omitted_field_count': 10,
            'basis': 'inspect the authoritative record at this identity'}
        _, fact = self.evaluate(value, cli=value)
        self.assertEqual(fact['status'], 'indeterminate', fact)
        for observation in fact['basis']['observations']:
            self.assertEqual(observation['errors'], [])
            omitted = {r['field'] for r in observation['transport_omissions']}
            self.assertTrue({'subject', 'evidence'} <= omitted)
        self.assertEqual(m.disposition('shared_answer_integrity', fact['status']),
                         'qualitative_review_required')

        for mutation in ('project', 'language', 'too_few', 'too_many', 'foreign_field'):
            with self.subTest(mutation=mutation):
                self.setUp()
                wrong = copy.deepcopy(value)
                provenance = wrong['selected_work']['answers']['provenance']
                if mutation == 'project':
                    provenance['project_id'] = 'ff' * 16
                elif mutation == 'language':
                    provenance['language'] = 'ko'
                elif mutation == 'foreign_field':
                    provenance['foreign_scope'] = 'ff' * 16
                else:
                    provenance['transport_omission']['omitted_field_count'] = (
                        9 if mutation == 'too_few' else 11)
                _, fact = self.evaluate(wrong)
                self.assertEqual(fact['status'], 'confirmed_violation', fact)
                self.assertEqual(m.disposition('shared_answer_integrity', fact['status']),
                                 'hard_blocking')

    def dto_omitted_answer(self):
        value = self.generated_answer()
        answers = value['selected_work']['answers']
        # The actual serializer keeps these eight fields and marks seven omitted
        # Product fields. Four retained fields are outside the private projection.
        answers.update(evidence_index=[], cautions=[], applicability={}, embedded_source_scope=[])
        for field in ('prose', 'provenance', 'sections', 'source_excerpts', 'omitted_source_excerpt_count'):
            answers.pop(field)
        answers.setdefault('diagrams', [])
        answers['transport_omission'] = {'reason': 'serialized_byte_budget',
            'omitted_field_count': 7, 'basis': 'inspect the authoritative record at this identity'}
        return value

    def test_answer_omission_uses_current_product_dto_not_review_projection(self):
        value = self.dto_omitted_answer()
        _, fact = self.evaluate(value, cli=value)
        self.assertEqual(fact['status'], 'indeterminate', fact)
        for observation in fact['basis']['observations']:
            self.assertFalse(observation['errors'], observation)
            self.assertTrue(any(r['field'] == 'provenance' and r['scope'] == '/selected_work/answers'
                                for r in observation['transport_omissions']))

    def test_answer_dto_omission_cannot_hide_present_contradiction_or_bad_marker(self):
        for mode in ('missing', 'count', 'unknown_field', 'present_wrong_project'):
            value = self.dto_omitted_answer(); answers = value['selected_work']['answers']
            if mode == 'missing':
                del answers['transport_omission']
            elif mode == 'count':
                answers['transport_omission']['omitted_field_count'] = 99
            elif mode == 'unknown_field':
                answers['unexpected_private_field'] = 'not a Product DTO member'
            else:
                answers['provenance'] = self.generated_answer()['selected_work']['answers']['provenance']
                answers['provenance']['project_id'] = 'ff' * 16
                answers['transport_omission']['omitted_field_count'] = 6
            _, fact = self.evaluate(value)
            self.assertEqual(fact['status'], 'confirmed_violation', (mode, fact))

    def test_answer_dto_omission_fields_match_serialized_product_owner(self):
        import re
        from answer_observations import ANSWER_DTO_FIELDS, ANSWER_DTO_OPTIONAL
        source = (Path(__file__).resolve().parents[2] / 'crates/volicord-projections/src/answers.rs').read_text()
        body = source.split('pub struct QuestionAnswers {', 1)[1].split('\n}', 1)[0]
        fields = set(re.findall(r'^\s*pub\s+(\w+):', body, re.MULTILINE))
        optional = set(re.findall(r'#\[serde\(skip_serializing_if = "Option::is_none"\)\]\s*pub\s+(\w+):', body))
        self.assertEqual(ANSWER_DTO_FIELDS, fields)
        self.assertEqual(ANSWER_DTO_OPTIONAL, optional)

    def insert_correction(self, *, after=False, identity=None, expected=1, revision=2, failed=False, call_id='correction'):
        template = next(e for e in self.events if e['payload'].get('type') == 'mcp_tool_call_end'
            and e['payload'].get('invocation', {}).get('tool') == 'recall')
        event = copy.deepcopy(template)
        work = self.answer['selected_work']['work_item_id']
        args = {'project_id': self.answer['project_id'], 'action': 'correct_context', 'record_id': identity or work,
            'expected_revision': expected, 'corrected_text': self.answer['goal_basis'][0]['statement'] + '.',
            'user_turn': 'Correct punctuation only.'}
        receipt = {'action': 'correct_context', 'record_kind': 'context_item', 'identity': identity or work,
            'revision': revision, 'user_response_source_id': 'fa' * 16}
        event['payload'].update(call_id=call_id, invocation={'server': 'volicord', 'tool': 'canonical_mutate', 'arguments': args},
            result={'Err': 'revision conflict'} if failed else {'Ok': {'content': [{'type': 'text', 'text': json.dumps(receipt)}],
                'structuredContent': receipt, 'isError': False}})
        # The receipt and invocation are actual parser inputs, not resolver mocks.
        if after:
            index = len(self.events) - 1
        else:
            wrapper_id = template['payload']['call_id'].removeprefix('exec-')
            index = next(i for i,e in enumerate(self.events) if e['payload'].get('type') == 'custom_tool_call'
                and e['payload'].get('call_id') == wrapper_id)
        event['timestamp'] = self.events[index]['timestamp']
        turn = next(e['payload']['turn_id'] for e in self.events if e['payload'].get('type') == 'task_started')
        wrapper = {'timestamp': event['timestamp'], 'type': 'response_item', 'payload': {
            'type': 'custom_tool_call', 'name': 'exec', 'call_id': call_id + '-wrapper', 'status': 'completed',
            'input': 'const r=await tools.mcp__volicord__canonical_mutate(' + json.dumps(args) + '); text(JSON.stringify(r));',
            'internal_chat_message_metadata_passthrough': {'turn_id': turn}}}
        self.events[index:index] = [wrapper, event]
        return event

    def test_corrected_goal_revision_is_resolved_before_recall(self):
        self.insert_correction()
        correct = self.generated_answer()
        correct['goal_basis'][0]['revision'] = 2
        correct['selected_work']['answers']['provenance']['evidence'][1]['revision'] = 2
        _, fact = self.evaluate(correct)
        self.assertEqual(h.load_codex_capture(self.path).calls('canonical_mutate')[0].outcome, 'succeeded')
        self.assertEqual(fact['status'], 'confirmed_pass', fact)

    def test_old_goal_revision_cannot_be_claimed_current_after_correction(self):
        self.insert_correction()
        _, fact = self.evaluate(self.generated_answer())
        self.assertEqual(fact['status'], 'confirmed_violation', fact)
        self.assertEqual(m.disposition('shared_answer_integrity', fact['status']), 'hard_blocking')

    def test_missing_goal_revision_is_not_attested_by_generated_prose(self):
        answer = self.generated_answer()
        del answer['goal_basis'][0]['revision']
        _, fact = self.evaluate(answer)
        self.assertEqual(fact['status'], 'indeterminate', fact)
        self.assertIn('observation-time Goal revision unavailable', fact['basis']['observations'][0]['limits'])
        self.assertEqual(m.disposition('shared_answer_integrity', fact['status']), 'qualitative_review_required')

    def test_conflicting_creation_receipts_do_not_choose_a_revision_or_source(self):
        for conflict in ('revision', 'source'):
            with self.subTest(conflict=conflict):
                self.setUp()
                event = self.insert_correction()
                args = {'project_id': self.answer['project_id'], 'role': 'goal', 'work_transition': 'start'}
                receipt = {'project_id': self.answer['project_id'], 'role': 'goal',
                    'context_item_id': self.answer['selected_work']['work_item_id'],
                    'revision': 2 if conflict == 'revision' else 1,
                    'source_id': ('fa' if conflict == 'source' else '03') * 16}
                event['payload']['invocation'].update(tool='context_record', arguments=args)
                event['payload']['result']['Ok'].update(structuredContent=receipt,
                    content=[{'type': 'text', 'text': json.dumps(receipt)}])
                wrapper = next(e['payload'] for e in self.events if e['payload'].get('call_id') == 'correction-wrapper')
                wrapper['input'] = 'const r=await tools.mcp__volicord__context_record(' + json.dumps(args) + '); text(JSON.stringify(r));'
                answer = self.generated_answer()
                answer['selected_work']['answers']['provenance']['evidence'][1]['revision'] = 2
                _, fact = self.evaluate(answer)
                self.assertEqual(fact['status'], 'indeterminate', fact)
                self.assertIsNone(fact['basis']['observations'][0]['goal_basis']['revision'])
                answer['next_step'] = 'Wrong recorded action'
                _, fact = self.evaluate(answer)
                self.assertEqual(fact['status'], 'confirmed_violation', fact)

    def test_pre_and_post_correction_recalls_keep_their_own_basis(self):
        self.insert_correction()
        new = self.generated_answer()
        new['goal_basis'][0]['revision'] = 2
        new['selected_work']['answers']['provenance']['evidence'][1]['revision'] = 2
        _, fact = self.evaluate(new, cli=self.generated_answer(), cli_before=True)
        self.assertEqual(fact['status'], 'confirmed_pass', fact)
        observations = fact['basis']['observations']
        self.assertEqual([o['goal_basis']['revision'] for o in observations], [1, 2])
        self.assertEqual([o['transport'] for o in observations], ['cli', 'mcp'])

    def test_two_mcp_reads_keep_unavailable_then_current_observations(self):
        wrapper_id = self.output['call_id']
        original = [e for e in self.events if e['payload'].get('call_id') in
            {wrapper_id, 'exec-' + wrapper_id}]
        copies = copy.deepcopy(original)
        for event in copies:
            event['payload']['call_id'] = ('exec-first-' + wrapper_id
                if event['payload']['call_id'].startswith('exec-') else 'first-' + wrapper_id)
            event['timestamp'] = original[0]['timestamp']
        # A distinct wrapper/result pair, before the supported later read.
        index = self.events.index(original[0])
        records = []
        turn = next(e['payload']['turn_id'] for e in self.events if e['payload'].get('type') == 'task_started')
        for kind, identity in [('work', self.answer['selected_work']['work_item_id']), ('decision', '07' * 16)]:
            call_id = kind + '-explanation-record'
            receipt = {'operation': 'explanation_record', 'explanation': {
                'project_id': self.answer['project_id'], 'subject': {'kind': kind, 'identity': list(bytes.fromhex(identity))}}}
            common = {'timestamp': original[0]['timestamp'], 'type': 'response_item'}
            metadata = {'turn_id': turn}
            records += [common | {'payload': {'type': 'custom_tool_call', 'name': 'exec', 'status': 'completed',
                'call_id': call_id, 'input': 'text(await tools.exec_command(' + json.dumps({
                    'cmd': 'volicord --json ' + kind + ' explain record --' + kind + ' ' + identity}) + '));',
                'internal_chat_message_metadata_passthrough': metadata}},
                common | {'payload': {'type': 'custom_tool_call_output', 'call_id': call_id,
                    'output': [{'type': 'input_text', 'text': 'Script completed\nWall time 0.1 seconds\nOutput:\n'},
                        {'type': 'input_text', 'text': json.dumps({'exit_code': 0, 'output': json.dumps(receipt)})}],
                    'internal_chat_message_metadata_passthrough': metadata}}]
        self.events[index:index] = copies + records
        _, fact = self.evaluate(self.generated_answer())
        self.assertEqual(fact['status'], 'confirmed_pass', fact)
        reads = [o for o in fact['basis']['observations'] if o['transport'] == 'mcp']
        self.assertEqual(len(reads), 2)
        self.assertLess(reads[0]['sequence'], reads[1]['sequence'])
        cap = h.load_codex_capture(self.path)
        self.assertEqual([c.result['selected_work']['answers']['explanation_state']
            for c in cap.successful_calls('recall')], ['unavailable', 'current'])
        import explanation_evidence
        recorded = explanation_evidence.measured_cli_operations(cap)
        self.assertEqual([v['operation'] for v in recorded], ['explanation_record', 'explanation_record'])
        self.assertTrue(all(v['result'] is not None and v['exit_code'] == 0
            and reads[0]['sequence'] < v['sequence'] < reads[1]['sequence'] for v in recorded))

    def test_later_unrelated_and_failed_corrections_do_not_advance_basis(self):
        for kwargs in ({'after': True}, {'identity': 'fb' * 16}, {'failed': True}):
            with self.subTest(kwargs=kwargs):
                self.setUp(); self.insert_correction(**kwargs)
                _, fact = self.evaluate(self.generated_answer())
                self.assertEqual(fact['status'], 'confirmed_pass', fact)
                self.assertEqual(fact['basis']['observations'][0]['goal_basis']['revision'], 1)

    def test_replayed_receipts_do_not_increment_or_rewind_revision(self):
        self.insert_correction(call_id='correction-first')
        self.insert_correction(call_id='correction-replay')
        self.insert_correction(expected=2, revision=3, call_id='correction-third')
        self.insert_correction(call_id='old-replay-after-third')
        answer = self.generated_answer(); answer['goal_basis'][0]['revision'] = 3
        answer['selected_work']['answers']['provenance']['evidence'][1]['revision'] = 3
        _, fact = self.evaluate(answer)
        self.assertEqual(fact['status'], 'confirmed_pass', fact)
        basis = fact['basis']['observations'][0]['goal_basis']
        self.assertEqual(basis['revision'], 3)
        self.assertEqual(basis['sources'], ['03' * 16])
        self.assertEqual(sum(w.get('transition') == 'replayed_receipt_no_advance' for w in basis['witnesses']), 2)
        self.assertEqual({w['authorization_source_id'] for w in basis['witnesses'] if 'authorization_source_id' in w}, {'fa' * 16})
        answer['selected_work']['answers']['provenance']['evidence'][1]['sources'] = ['fa' * 16]
        _, fact = self.evaluate(answer)
        self.assertEqual(fact['status'], 'confirmed_violation', fact)

    def test_missing_temporal_basis_is_scoped_and_never_excuses_proven_errors(self):
        for gap in ('clock', 'overlap', 'handoff', 'predecessor', 'conflicting_predecessor', 'receipt'):
            with self.subTest(gap=gap):
                self.setUp()
                if gap in {'clock', 'overlap'}:
                    for event in self.events:
                        event.pop('timestamp', None) if gap == 'clock' else event.update(timestamp='2026-08-15T00:00:00Z')
                elif gap == 'handoff':
                    reference = self.descriptor['evidence']['captures']['work']; path = self.root / reference['file']
                    events = [json.loads(line) for line in path.read_text().splitlines()]
                    # Missing completion means session relationship is unproven;
                    # earlier valid receipts are retained unchanged.
                    events.pop()
                    path.write_text(''.join(json.dumps(e) + '\n' for e in events)); reference['sha256'] = h.sha256(path)
                elif gap == 'predecessor':
                    self.insert_correction(expected=2, revision=3)
                elif gap == 'conflicting_predecessor':
                    self.insert_correction(call_id='first-correction')
                    self.insert_correction(expected=2, revision=3, call_id='third-revision')
                    event = self.insert_correction(call_id='conflicting-correction')
                    event['payload']['invocation']['arguments']['corrected_text'] = 'Different correction.'
                    wrapper = next(e['payload'] for e in self.events if e['payload'].get('call_id') == 'conflicting-correction-wrapper')
                    wrapper['input'] = 'const r=await tools.mcp__volicord__canonical_mutate(' + json.dumps(event['payload']['invocation']['arguments']) + '); for(const c of (r.content||[])) if(c.type==="text") text(c.text);'
                else:
                    event = self.insert_correction(); receipt = event['payload']['result']['Ok']['structuredContent']
                    receipt.pop('revision'); event['payload']['result']['Ok']['content'][0]['text'] = json.dumps(receipt)
                answer = self.generated_answer()
                if gap == 'predecessor':
                    answer['selected_work']['answers']['provenance']['evidence'][1]['revision'] = 3
                _, fact = self.evaluate(answer)
                self.assertEqual(fact['status'], 'indeterminate', fact)
                self.assertEqual(m.disposition('shared_answer_integrity', fact['status']), 'qualitative_review_required')
                for error in ('Project', 'Work', 'action', 'grounding'):
                    wrong = copy.deepcopy(answer)
                    if error == 'Project': wrong['project_id'] = 'ff' * 16
                    elif error == 'Work': wrong['selected_work']['work_item_id'] = 'ff' * 16
                    elif error == 'action': wrong['next_step'] = 'Another task'
                    else: wrong['selected_work']['answers']['provenance']['evidence'][1]['revision'] = True
                    _, bad = self.evaluate(wrong)
                    self.assertEqual(bad['status'], 'confirmed_violation', (gap, error, bad))

    def test_missing_checkpoint_row_does_not_hide_generated_grounding_or_action_errors(self):
        reference = self.descriptor['evidence']['canonical_bundle']; path = self.root / reference['file']
        bundle = json.loads(path.read_text())
        next(table for table in bundle['payload']['tables'] if table['name'] == 'checkpoints')['rows'] = []
        self.write_bundle(path, bundle); reference['sha256'] = h.sha256(path)
        answer = self.generated_answer()
        _, fact = self.evaluate(answer)
        self.assertEqual(fact['status'], 'indeterminate', fact)
        answer['selected_work']['answers']['provenance']['evidence'][1]['field'] = 'another_field'
        _, fact = self.evaluate(answer)
        self.assertEqual(fact['status'], 'confirmed_violation', fact)

    def test_unavailable_bundle_keeps_generated_temporal_limits_and_typed_errors(self):
        self.descriptor['evidence']['canonical_bundle']['sha256'] = 'f' * 64
        answer = self.generated_answer()
        _, fact = self.evaluate(answer)
        self.assertEqual(fact['status'], 'indeterminate', fact)
        answer['selected_work']['answers']['provenance']['evidence'][1]['revision'] = True
        _, fact = self.evaluate(answer)
        self.assertEqual(fact['status'], 'confirmed_violation', fact)

    def test_supported_cli_correction_receipt_is_project_bound(self):
        for has_project in (True, False):
            with self.subTest(has_project=has_project):
                self.setUp()
                work = self.answer['selected_work']['work_item_id']
                project_flag = '--project ' + self.answer['project_id'] + ' ' if has_project else ''
                cmd = ('volicord ' + project_flag + '--json advanced records correct-context ' + work
                    + ' --revision 1 --source ' + 'fa' * 16 + ' --text "Punctuation correction."')
                receipt = {'operation': 'correct_context', 'record_kind': 'context_item', 'identity': work, 'revision': 2, 'replayed': False}
                index = next(i for i,e in enumerate(self.events) if e['payload'].get('type') == 'custom_tool_call'
                    and 'recall-call' in e['payload'].get('call_id', ''))
                stamp = self.events[index]['timestamp']; turn = next(e['payload']['turn_id'] for e in self.events if e['payload'].get('type') == 'task_started')
                self.events[index:index] = [
                    {'timestamp': stamp, 'type': 'response_item', 'payload': {'type': 'custom_tool_call', 'call_id': 'cli-correction',
                        'name': 'exec', 'status': 'completed', 'input': 'const r=await tools.exec_command(' + json.dumps({'cmd': cmd, 'workdir': '/phase8/repository'}) + '); text(JSON.stringify(r));',
                        'internal_chat_message_metadata_passthrough': {'turn_id': turn}}},
                    {'timestamp': stamp, 'type': 'response_item', 'payload': {'type': 'custom_tool_call_output', 'call_id': 'cli-correction',
                        'output': [{'type': 'input_text', 'text': 'Script completed\nWall time 0.1 seconds\nOutput:\n' + json.dumps({'output': json.dumps(receipt), 'exit_code': 0})}],
                        'internal_chat_message_metadata_passthrough': {'turn_id': turn}}}]
                answer = self.generated_answer(); answer['selected_work']['answers']['provenance']['evidence'][1]['revision'] = 2
                answer['goal_basis'][0]['revision'] = 2
                _, fact = self.evaluate(answer)
                self.assertEqual(fact['status'], 'confirmed_pass' if has_project else 'indeterminate', fact)
                if has_project:
                    answer['selected_work']['answers']['provenance']['evidence'][1]['revision'] = 1
                    _, wrong = self.evaluate(answer)
                    self.assertEqual(wrong['status'], 'confirmed_violation', wrong)

    def test_completion_order_does_not_guess_an_overlapping_or_unrecorded_invocation(self):
        for mode in ('overlap', 'missing_recall_start', 'missing_recall_start_without_correction', 'late_completion_only'):
            with self.subTest(mode=mode):
                self.setUp()
                event = (self.insert_correction(after=mode in {'overlap', 'late_completion_only'})
                    if mode != 'missing_recall_start_without_correction' else None)
                if mode.startswith('missing_recall_start'):
                    # A standalone completion remains readable, but its request
                    # boundary is absent; no revision is inferred from the answer.
                    wrapper_id = next(e['payload']['call_id'] for e in self.events if e['payload'].get('type') == 'custom_tool_call'
                        and 'recall-call' in e['payload'].get('call_id', ''))
                    self.events = [e for e in self.events if e['payload'].get('call_id') != wrapper_id]
                elif mode == 'late_completion_only':
                    self.events = [e for e in self.events if e['payload'].get('call_id') != 'correction-wrapper']
                else:
                    self.evaluate(self.generated_answer(), cli=self.generated_answer())
                    wrapper = next(e for e in self.events if e['payload'].get('call_id') == 'correction-wrapper')
                    self.events.remove(wrapper); self.events.remove(event)
                    index = next(i for i,e in enumerate(self.events) if e['payload'].get('type') == 'custom_tool_call'
                        and e['payload'].get('call_id') == 'cli-recall')
                    stamp = self.events[index]['timestamp']; wrapper['timestamp'] = stamp; event['timestamp'] = stamp
                    # The CLI request begins while correction is in flight. Its
                    # intact response cannot tell when the canonical read occurred.
                    self.events.insert(index, wrapper)
                    self.events.insert(index + 2, event)
                _, fact = self.evaluate(self.generated_answer())
                self.assertEqual(fact['status'], 'indeterminate', fact)
                wrong = self.generated_answer(); wrong['selected_work']['answers']['provenance']['evidence'][1]['field'] = 'wrong'
                _, fact = self.evaluate(wrong)
                self.assertEqual(fact['status'], 'confirmed_violation', fact)

    def test_start_correction_folds_into_a_proven_fresh_resume(self):
        event = self.insert_correction()
        wrapper = next(e for e in self.events if e['payload'].get('call_id') == 'correction-wrapper')
        self.events.remove(event); self.events.remove(wrapper)
        reference = self.descriptor['evidence']['captures']['work']; path = self.root / reference['file']
        events = [json.loads(line) for line in path.read_text().splitlines()]
        stamp = events[-1]['timestamp']; turn = events[-1]['payload']['turn_id']
        for value in (wrapper, event): value['timestamp'] = stamp
        wrapper['payload']['internal_chat_message_metadata_passthrough']['turn_id'] = turn
        events[-1:-1] = [wrapper, event]
        path.write_text(''.join(json.dumps(e) + '\n' for e in events)); reference['sha256'] = h.sha256(path)
        answer = self.generated_answer(); answer['selected_work']['answers']['provenance']['evidence'][1]['revision'] = 2
        answer['goal_basis'][0]['revision'] = 2
        _, fact = self.evaluate(answer)
        self.assertEqual(fact['status'], 'confirmed_pass', fact)
        basis = fact['basis']['observations'][0]['goal_basis']
        self.assertEqual(basis['revision'], 2)
        self.assertEqual(len({w['raw_capture_sha256'] for w in basis['witnesses']}), 1)

    def test_generated_grounding_types_language_and_provenance_are_factual(self):
        correct = self.generated_answer()
        _, fact = self.evaluate(correct)
        self.assertEqual(fact['status'], 'confirmed_pass', fact)
        self.assertIn('generated prose adequacy requires qualitative review', fact['basis']['observations'][-1]['limits'])
        for mutation in ('claim_key', 'record_key', 'revision', 'language', 'provenance'):
            wrong = copy.deepcopy(correct); answers = wrong['selected_work']['answers']
            if mutation == 'claim_key':
                answers['prose'][0]['evidence_keys'] = [{'unexpected': 'typed value'}]
            elif mutation == 'record_key':
                answers['provenance']['evidence'][0]['key'] = ['unexpected']
            elif mutation == 'revision':
                answers['provenance']['evidence'][0]['revision'] = True
            elif mutation == 'language':
                answers['provenance']['language'] = 'ko'
            else:
                answers['provenance']['generator_identity_status'] = 'verified'
            _, fact = self.evaluate(wrong)
            self.assertEqual(fact['status'], 'confirmed_violation', (mutation, fact))
            self.assertEqual(m.disposition('shared_answer_integrity', fact['status']), 'hard_blocking')

    def subject_omitted_answer(self):
        value = self.generated_answer()
        provenance = value['selected_work']['answers']['provenance']
        del provenance['subject']
        provenance['transport_omission'] = {'reason': 'serialized_byte_budget',
            'omitted_field_count': 1, 'basis': 'inspect the authoritative record at this identity'}
        return value

    def test_generated_subject_parent_omission_retains_exact_reason_and_scope(self):
        for shape in ('subject_only', 'reviewed_seven_fields', 'whole_subject'):
            with self.subTest(shape=shape):
                self.setUp()
                value = self.subject_omitted_answer()
                provenance = value['selected_work']['answers']['provenance']
                if shape == 'reviewed_seven_fields':
                    for field in ('generator', 'generator_identity_status', 'fingerprint',
                            'generated_at_unix_micros', 'question', 'source_status'):
                        del provenance[field]
                    provenance['transport_omission']['omitted_field_count'] = 7
                elif shape == 'whole_subject':
                    del provenance['transport_omission']
                    provenance['subject'] = {'transport_omission': {'reason': 'serialized_byte_budget',
                        'exact_json_bytes': 92, 'basis': 'inspect the complete field on the authoritative parent record'}}
                result, fact = self.evaluate(value, cli=value)
                self.assertEqual(fact['status'], 'indeterminate', fact)
                for observation in fact['basis']['observations']:
                    self.assertNotIn('generated Work/Project scope', observation['errors'])
                    report = next(r for r in observation['transport_omissions'] if r['field'] == 'subject')
                    self.assertEqual(report['scope'], '/selected_work/answers/provenance')
                    expected_marker = provenance.get('transport_omission', provenance.get('subject', {}).get('transport_omission'))
                    self.assertEqual(report['marker'], expected_marker)
                    self.assertIn('generated prose adequacy requires qualitative review', observation['limits'])
                finding = next(f for f in m.from_observation(result) if f['check'] == 'shared_answer_integrity')
                self.assertEqual(finding['disposition'], 'qualitative_review_required')
                self.assertEqual(len(finding['basis']['answer_observation_states']['supported_omission']), 2)

    def test_absent_subject_requires_same_provenance_field_marker(self):
        for mode in ('no_marker', 'answers_ancestor', 'recall_ancestor', 'sibling_paragraph',
                'suffix_marker', 'wrong_reason', 'wrong_basis', 'foreign_scope', 'too_many_fields', 'multiple_counts', 'bool_count'):
            with self.subTest(mode=mode):
                self.setUp()
                value = self.subject_omitted_answer(); answers = value['selected_work']['answers']
                provenance = answers['provenance']; marker = provenance['transport_omission']
                if mode == 'no_marker':
                    del provenance['transport_omission']
                elif mode in ('answers_ancestor', 'recall_ancestor', 'sibling_paragraph'):
                    del provenance['transport_omission']
                    destination = answers if mode == 'answers_ancestor' else value if mode == 'recall_ancestor' else answers['prose'][0]
                    destination['transport_omission'] = marker
                elif mode == 'suffix_marker':
                    del marker['omitted_field_count']; marker.update(omitted_count=1,
                        basis='same parent identity, field and stable input order; inspect the authoritative record')
                elif mode == 'wrong_reason':
                    marker['reason'] = 'scope'
                elif mode == 'wrong_basis':
                    marker['basis'] = 'any missing field'
                elif mode == 'foreign_scope':
                    marker['project_id'] = 'ff' * 16
                elif mode == 'too_many_fields':
                    marker['omitted_field_count'] = 99
                elif mode == 'multiple_counts':
                    marker['exact_json_bytes'] = 900
                else:
                    marker['omitted_field_count'] = True
                _, fact = self.evaluate(value)
                self.assertEqual(fact['status'], 'confirmed_violation', fact)
                self.assertIn('generated Work/Project scope', fact['basis']['observations'][0]['errors'])

    def test_supported_subject_omission_cannot_mask_present_contradictions(self):
        for field in ('subject', 'project', 'work', 'language', 'revision', 'source', 'identity'):
            with self.subTest(field=field):
                self.setUp()
                value = self.subject_omitted_answer(); provenance = value['selected_work']['answers']['provenance']
                if field == 'subject':
                    provenance['subject'] = {'kind': 'work', 'identity': [255] * 16}
                    del provenance['fingerprint']  # Marker remains a valid one-field omission.
                elif field == 'project':
                    provenance['project_id'] = 'ff' * 16
                elif field == 'work':
                    value['selected_work']['work_item_id'] = 'malformed'
                elif field == 'language':
                    provenance['language'] = 'ko'
                elif field == 'revision':
                    provenance['evidence'][1]['revision'] = 2
                elif field == 'source':
                    provenance['evidence'][1]['sources'] = ['ff' * 16]
                else:
                    provenance['evidence'][1]['identity'] = 'ff' * 16
                result, fact = self.evaluate(value)
                self.assertEqual(fact['status'], 'confirmed_violation', fact)
                finding = next(f for f in m.from_observation(result) if f['check'] == 'shared_answer_integrity')
                self.assertEqual(finding['disposition'], 'hard_blocking')
                if field in ('project', 'work'):
                    self.assertEqual(finding['basis']['answer_observation_states']['supported_omission'], [])
                    self.assertTrue(all(r['scope_status'] == 'contradicted'
                        for r in fact['basis']['observations'][0]['transport_omissions']))

    def test_requested_project_conflict_remains_hard_without_bundle(self):
        self.descriptor['evidence']['canonical_bundle']['sha256'] = 'f' * 64
        value = self.subject_omitted_answer()
        value['selected_work']['answers']['provenance']['project_id'] = 'ff' * 16
        _, fact = self.evaluate(value)
        self.assertEqual(fact['status'], 'confirmed_violation', fact)
        self.assertIn('generated Work/Project scope', fact['basis']['observations'][0]['errors'])
        value = self.subject_omitted_answer(); value['project_id'] = 'ff' * 16
        _, fact = self.evaluate(value)
        self.assertEqual(fact['status'], 'confirmed_violation', fact)
        self.assertIn('Project identity', fact['basis']['observations'][0]['errors'])

    def test_coupled_generated_fields_use_same_scoped_omission_contract(self):
        for field in ('project_id', 'evidence_identity', 'evidence_revision', 'evidence_sources',
                'prose_parent', 'provenance_parent'):
            with self.subTest(field=field):
                self.setUp()
                value = self.generated_answer(); answers = value['selected_work']['answers']
                target = answers['provenance']
                if field.startswith('evidence_'):
                    target = target['evidence'][0]; member = field.removeprefix('evidence_')
                elif field.endswith('_parent'):
                    target = answers; member = field.removesuffix('_parent')
                    answers['diagnostic'] = None
                else:
                    member = field
                del target[member]
                target['transport_omission'] = {'reason': 'serialized_byte_budget', 'omitted_field_count': 1,
                    'basis': 'inspect the authoritative record at this identity'}
                _, fact = self.evaluate(value)
                self.assertEqual(fact['status'], 'indeterminate', (field, fact))
                value['next_step'] = 'Wrong recorded direction'
                _, fact = self.evaluate(value)
                self.assertEqual(fact['status'], 'confirmed_violation', (field, fact))

    def test_scoped_generated_omissions_are_indeterminate_without_excusing_wrong_values(self):
        marker = {'transport_omission': {'reason': 'serialized_byte_budget', 'omitted_count': 1,
            'basis': 'same parent identity, field and stable input order; inspect the authoritative record'}}
        whole_field = {'transport_omission': {'reason': 'serialized_byte_budget', 'exact_json_bytes': 400,
            'basis': 'inspect the complete field on the authoritative parent record'}}
        for field in ('evidence', 'evidence_keys', 'text', 'language', 'generator_identity_status', 'prose'):
            value = self.generated_answer(); answers = value['selected_work']['answers']
            if field == 'evidence':
                answers['provenance']['evidence'] = [answers['provenance']['evidence'][0], marker]
            elif field == 'evidence_keys':
                answers['prose'][0]['evidence_keys'] = ['next_step', marker]
            elif field == 'text':
                answers['prose'][0]['text'] = whole_field
            elif field == 'prose':
                answers['prose'] = whole_field
            else:
                answers['provenance'][field] = whole_field
            _, fact = self.evaluate(value)
            self.assertEqual(fact['status'], 'indeterminate', (field, fact))
            value['next_step'] = 'Wrong direction despite a legitimate unrelated omission'
            _, fact = self.evaluate(value)
            self.assertEqual(fact['status'], 'confirmed_violation', (field, fact))
        wrong = self.generated_answer()
        wrong['selected_work']['answers']['prose'][0].update(text=whole_field, evidence_keys=['undeclared'])
        _, fact = self.evaluate(wrong)
        self.assertEqual(fact['status'], 'confirmed_violation', fact)
        wrong = self.generated_answer()
        wrong['selected_work']['answers']['provenance']['language'] = 'ko'
        wrong['selected_work']['answers']['provenance']['transport_omission'] = marker['transport_omission']
        _, fact = self.evaluate(wrong)
        self.assertEqual(fact['status'], 'confirmed_violation', fact)


if __name__ == '__main__':
    unittest.main()
