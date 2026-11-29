from harness_test_fixtures import real_session_fixture
import hashlib
import json
import sqlite3
from pathlib import Path
import tempfile
import unittest

import campaign
from codex_events import capture_events, parse_codex_capture
from first_publications import reading_html, retained_prose, select_first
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

    def test_retention_and_escaped_text(self):
        with sqlite3.connect(':memory:') as connection:
            connection.execute('CREATE TABLE managed_derived(id BLOB, project_id BLOB, record_json TEXT)')
            key = 'work', self.work, 'ko'
            publication = {'id': 'ab' * 16, 'created_at_unix_micros': 1, 'state': 'current',
                           'purpose': f'explanation:work:{self.work}:ko'}
            body = json.dumps({'subject': {'kind': 'work', 'identity': list(bytes.fromhex(self.work))},
                'project_id': self.project, 'realization': {'language': 'ko', 'diagrams': [],
                    'paragraphs': [{'question': 'narrative', 'text': '<script>원문</script>', 'citations': []}],
                    'citation_sources': ['must not be exported']}})
            connection.execute('INSERT INTO managed_derived VALUES(?,?,?)', (
                bytes.fromhex(publication['id']), bytes.fromhex(self.project),
                json.dumps({'state': 'current', 'purpose': publication['purpose'], 'content': body})))
            preserved = retained_prose(connection, self.project, key, publication)
            self.assertEqual(preserved['original_sha256'], hashlib.sha256(body.encode()).hexdigest())
            self.assertEqual(preserved['paragraphs'], [{'question': 'narrative', 'text': '<script>원문</script>'}])
            self.assertIn('&lt;script&gt;원문&lt;/script&gt;', reading_html([preserved], 'ko'))
            self.assertNotIn('must not be exported', json.dumps(preserved))
            withheld = retained_prose(connection, self.project, key, publication | {'state': 'invalidated'})
            self.assertEqual(withheld['state'], 'unavailable')
            self.assertNotIn('paragraphs', withheld)
            self.assertEqual(retained_prose(connection, 'ef' * 16, key, publication)['state'], 'unavailable')


if __name__ == '__main__':
    unittest.main()
