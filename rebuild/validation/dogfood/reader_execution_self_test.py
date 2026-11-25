import hashlib
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

import reader_execution as reader


class ReaderExecutionTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.candidate = 'a' * 40
        self.config = {'candidate_head': self.candidate, 'works': {
            'waiting': {'session_slot_ids': ['a']},
            'worked': {'session_slot_ids': ['b', 'c']},
        }}

    def result(self, role, turn=1, **updates):
        directory = self.root / f'worked.{role}' / f'turn-{turn}'
        directory.mkdir(parents=True)
        receipt = {'candidate': self.candidate, 'slot': 'worked', 'role': role,
                   'exit_code': 0, 'turn_completed': True, **updates}
        (directory / 'result.json').write_text(json.dumps(receipt))
        return directory

    def preserve_capture(self):
        folder = self.root / 'worked.start' / 'first-completed-turn-public-reading'
        folder.mkdir()
        snapshots = []
        for language in ('en', 'ko'):
            name = f'first-{language}.html'
            body = language.encode()
            (folder / name).write_bytes(body)
            snapshots.append({'language': language, 'file': name, 'sha256': hashlib.sha256(body).hexdigest()})
        (folder / 'manifest.json').write_text(json.dumps({'candidate': self.candidate, 'slot': 'worked',
            'role': 'start', 'viewer_snapshots': snapshots}))
        return folder

    def test_failure_after_first_completion_stops_waiting_keeps_original_bytes(self):
        self.result('start')
        saved = self.preserve_capture()
        self.result('start', 2, exit_code=1, turn_completed=False, failure_code='usage_limit_exceeded')
        result = reader.wait(self.config, self.root, 100, wait_for=lambda _: self.fail('should stop immediately'))
        self.assertEqual(result['state'], 'interrupted')
        self.assertEqual([r['state'] for r in result['executions']], ['awaiting_execution', 'interrupted', 'awaiting_execution'])
        recorded = result['executions'][1]
        self.assertTrue(recorded['first_completion_captured'])
        self.assertEqual(recorded['failure_code'], 'usage_limit_exceeded')
        zip_path = self.root / 'first-reading.zip'
        reader.capture_diagnostic(result, self.root, zip_path)
        with zipfile.ZipFile(zip_path) as archive:
            self.assertIsNone(archive.testzip())
            self.assertEqual(archive.read('worked.start/first-ko.html'), (saved / 'first-ko.html').read_bytes())
            self.assertEqual(json.loads(archive.read('execution-status.json')), result)
        (saved / 'first-ko.html').write_bytes(b'altered')
        with self.assertRaisesRegex(ValueError, 'hash changed'):
            reader.capture_diagnostic(result, self.root, self.root / 'altered.zip')

    def test_controlled_interrupt_can_recover_and_missing_output_times_out(self):
        directory = self.result('start', mode='interrupt-after-edit', exit_code=1, turn_completed=False)
        (directory / 'operator-interruption.json').write_text(json.dumps({'candidate': self.candidate, 'signal': 'SIGINT'}))
        rows = reader.inspect_roles(self.config, self.root)
        self.assertEqual(rows[1]['state'], 'awaiting_controlled_resume')
        self.result('start', 2)
        self.preserve_capture()
        rows = reader.inspect_roles(self.config, self.root)
        self.assertEqual(rows[1]['state'], 'ready')
        now = iter([0, 2]).__next__
        self.assertEqual(reader.wait(self.config, self.root, 1, now=now)['state'], 'deadline_elapsed')

