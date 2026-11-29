from harness_test_fixtures import real_session_fixture
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from campaign_artifacts import CampaignError, json_bytes
from codex_events import capture_events, parse_codex_capture
from first_publications import (
    INDEX_KIND, INDEX_PATH, export_entries, freeze_index, product_first_publications, reading_html, select_first,
)
from reader_delivery import first_completed_capture


class FirstPublicationTests(unittest.TestCase):
    project = '12' * 16
    work = '34' * 16

    def fixture_rollout(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            descriptor = real_session_fixture(
                "volicord", 1, "0" * 40, root, materiality_obligations="research_or_no_question",
            )
            return (root / descriptor["evidence"]["captures"]["work"]["file"]).read_bytes()

    def test_first_successful_turn_keeps_original_prefix_and_prior_error(self):
        raw = self.fixture_rollout()
        lines = raw.splitlines(keepends=True)
        first_end = next(index for index, line in enumerate(lines)
            if json.loads(line)["payload"].get("type") == "task_complete")
        expected = hashlib.sha256(b"".join(lines[:first_end + 1])).hexdigest()
        captured = first_completed_capture(raw)
        self.assertEqual(captured.source_sha256, expected)
        self.assertEqual(len(captured.turn_lifecycle.turns), 1)
        interrupted = json.loads(lines[first_end])
        interrupted["payload"]["error"] = {"message": "test interruption"}
        lines[first_end] = (json.dumps(interrupted) + "\n").encode()
        recovered = first_completed_capture(b"".join(lines))
        self.assertEqual(recovered.turn_lifecycle.state, "completed_after_interruption")
        self.assertEqual(recovered.turn_lifecycle.last_interruption, first_end)
        self.assertNotEqual(recovered.source_sha256, expected)

    def test_unicode_separators_preserve_events_and_exact_first_completion_bytes(self):
        lines = self.fixture_rollout().splitlines()
        first_end = next(index for index, line in enumerate(lines)
            if json.loads(line)["payload"].get("type") == "task_complete")
        self.assertLess(first_end, len(lines) - 1)
        meta = json.loads(lines[0])
        text = "첫째\u0085둘째\u2028셋째\u2029넷째"
        meta["payload"]["fixture_note"] = text
        lines[0] = json.dumps(meta, ensure_ascii=False).encode("utf-8")
        for separator in (b"\n", b"\r\n", b"\r"):
            with self.subTest(separator=separator):
                prefix = separator.join(lines[:first_end + 1]) + separator
                raw = prefix + separator.join(lines[first_end + 1:])
                self.assertEqual(capture_events(raw)[0]["payload"]["fixture_note"], text)
                self.assertEqual(parse_codex_capture(raw).source_sha256, hashlib.sha256(raw).hexdigest())
                captured = first_completed_capture(raw)
                self.assertEqual(captured.source_sha256, hashlib.sha256(prefix).hexdigest())
                self.assertEqual(len(captured.turn_lifecycle.turns), 1)

    def test_selection_preserves_original_edition_across_replacements(self):
        records = [
            {'purpose': f'explanation:work:{self.work}:ko', 'id': '1', 'kind': 'cached_summary', 'state': 'deleted'},
            {'purpose': f'explanation:work:{self.work}:ko', 'id': '2', 'kind': 'cached_summary', 'state': 'current'},
            {'purpose': f'explanation:work:{self.work}:en', 'id': '3', 'kind': 'cached_summary', 'state': 'current'},
            {'purpose': f'explanation:work:{"56" * 16}:ko', 'id': '4', 'kind': 'cached_summary', 'state': 'current'},
            {'purpose': f'explanation:repository:{"78" * 32}:ko', 'id': '5', 'kind': 'cached_summary', 'state': 'current'},
            {'purpose': f'explanation:repository:{"9a" * 32}:ko', 'id': '6', 'kind': 'cached_summary', 'state': 'current'},
        ]
        selected = select_first(records, {self.work})
        self.assertIs(selected['work', self.work, 'ko'], records[0])
        self.assertIs(selected['work', self.work, 'en'], records[2])
        self.assertIs(selected['repository', '', 'ko'], records[4])
        self.assertIsNone(selected['work_summary', self.work, 'en'])
        self.assertEqual(len(selected), 8)

    def test_product_body_proof_and_escaped_text(self):
        publication = 'ab' * 16
        body = json.dumps({'paragraphs': [{'question': 'narrative', 'text': '<script>원문</script>'}],
            'diagrams': []}, ensure_ascii=False)
        digest = 'sha256:' + hashlib.sha256(body.encode()).hexdigest()
        proof = {'id': publication, 'state': 'available', 'body_sha256': digest, 'body_json': body}
        response = {'operation': 'first_publication_evidence', 'schema_version': 1,
                    'project_id': self.project, 'records': [proof]}
        requests = [{'id': publication, 'body_sha256': digest}]
        with patch('first_publications.explanation_evidence.invoke', return_value=(response, None)):
            preserved = product_first_publications(None, None, self.project, requests)[publication]
        entry = preserved['body'] | {'language': 'ko', 'publication': publication, 'kind': 'work',
                                     'state': 'preserved'}
        self.assertIn('&lt;script&gt;원문&lt;/script&gt;', reading_html([entry], 'ko'))
        proof['body_json'] = body.replace('원문', '변경된 본문')
        with patch('first_publications.explanation_evidence.invoke', return_value=(response, None)):
            with self.assertRaisesRegex(CampaignError, 'sealed digest'):
                product_first_publications(None, None, self.project, requests)
        metadata = {'id': publication, 'kind': 'cached_summary', 'state': 'current',
                    'created_at_unix_micros': 1, 'purpose': f'explanation:work:{self.work}:ko'}
        response.update(schema_version=2)
        proof.update(body_json=body, publication=metadata)
        with patch('first_publications.explanation_evidence.invoke', return_value=(response, None)):
            self.assertIn(publication, product_first_publications(None, None, self.project, requests,
                bindings={publication: metadata}))
            with self.assertRaisesRegex(CampaignError, 'retained first publication identity changed'):
                product_first_publications(None, None, self.project, requests,
                    bindings={publication: metadata | {'created_at_unix_micros': 0}})

    def test_reprocessing_an_identity_only_index_cannot_capture_a_later_body(self):
        record = {'id': 'a1' * 16, 'kind': 'cached_summary', 'state': 'current',
                  'purpose': f'explanation:work:{self.work}:ko', 'created_at_unix_micros': 1}
        journey = {'journey_id': 'journey-fixture', 'project_id': self.project,
                   'ordered_work_item_ids': [self.work]}
        original = {'candidate_head': '1' * 40, 'campaign_id': 'authored-fixture',
                    'journeys': {'journey-fixture': {}}, 'journey_final_evidence': [journey]}
        index = {'kind': INDEX_KIND, 'schema_version': 1, 'candidate_head': original['candidate_head'],
                 'campaign_id': original['campaign_id'], 'journeys': {'journey-fixture': {
                     'project_id': self.project, 'work_item_ids': [self.work], 'state': 'observed',
                     'records': [record],
                 }}}
        data = json_bytes(index)
        original['artifacts'] = {INDEX_PATH: {'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest()}}
        with tempfile.TemporaryDirectory() as directory:
            source, destination = Path(directory) / 'original', Path(directory) / 'reprocessed'
            path = source / INDEX_PATH
            path.parent.mkdir(parents=True)
            path.write_bytes(data)
            with patch('first_publications.private_runtime', side_effect=AssertionError('live read')):
                freeze_index(destination, original, [journey], collected_source=(source, original))
                revised = json.loads((destination / INDEX_PATH).read_bytes())
                self.assertEqual(revised['schema_version'], 2)
                entries = export_entries(None, None, revised['journeys']['journey-fixture'])
            self.assertEqual(path.read_bytes(), data)
        retained = next(entry for entry in entries if entry.get('publication') == record['id'])
        self.assertEqual(retained['state'], 'unavailable')
        self.assertNotIn('paragraphs', retained)


if __name__ == '__main__':
    unittest.main()
