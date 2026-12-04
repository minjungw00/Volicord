import hashlib
import json
from pathlib import Path
import subprocess
import sys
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
        directory.mkdir(parents=True, exist_ok=True)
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

    @unittest.skipUnless(sys.platform.startswith('linux'), 'Linux campaign supervisor locking')
    def test_killed_supervisor_seals_diagnostic_without_inventing_a_numeric_receipt(self):
        self.result('start')
        original = self.preserve_capture()
        attempt = self.root / 'worked.resume' / 'turn-1'
        child = subprocess.Popen([sys.executable, '-Bu', '-c', '''
import json
from pathlib import Path
import sys
import reader_execution

with reader_execution.supervise_attempt(json.loads(sys.argv[1]), Path(sys.argv[2]), 'worked', 'resume', 1):
    print('ready', flush=True)
    sys.stdin.read()
''', json.dumps(self.config), str(self.root)], cwd=Path(reader.__file__).parent, stdin=subprocess.PIPE,
            stdout=subprocess.PIPE, text=True)
        with child:
            try:
                self.assertEqual(child.stdout.readline(), 'ready\n')
                self.assertEqual(reader.inspect_roles(self.config, self.root)[2]['state'], 'in_progress')
            finally:
                child.kill()
                child.wait(timeout=5)

        report = reader.wait(self.config, self.root, 100, wait_for=lambda _: self.fail('should stop immediately'))
        self.assertEqual(report['state'], 'interrupted')
        row = report['executions'][2]
        self.assertEqual(row['failure_code'], 'supervisor_receipt_missing')
        self.assertNotIn('exit_code', row)
        self.assertFalse((attempt / 'result.json').exists())
        archive_path = self.root / 'interrupted.zip'
        reader.capture_diagnostic(report, self.root, archive_path)
        with zipfile.ZipFile(archive_path) as result:
            self.assertEqual(result.read('worked.start/first-en.html'), (original / 'first-en.html').read_bytes())
        with reader.supervise_attempt(self.config, self.root, 'worked', 'resume', 2):
            self.result('resume', 2)
        self.assertEqual(reader.inspect_roles(self.config, self.root)[2]['state'], 'awaiting_capture')
