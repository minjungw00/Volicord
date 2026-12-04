"""Exercise release packaging with a capsule-named evidence archive."""

from contextlib import redirect_stderr, redirect_stdout
from hashlib import sha256
import io
import json
from pathlib import Path
import platform
import runpy
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch


ROOT = Path(__file__).resolve().parents[2]
CANDIDATE = 'a' * 40


def elf_fixture(machine, content=b''):
    return b'\x7fELF\x02\x01\x01' + bytes(11) + machine.to_bytes(2, 'little') + content


class ReleasePackagingTests(unittest.TestCase):
    def test_packager_uses_the_capsule_archive_and_smokes_before_creating_output(self):
        main = runpy.run_path(str(ROOT / 'scripts/package-release'))['main']
        with tempfile.TemporaryDirectory() as temporary:
            gate = Path(temporary)
            capsule = gate / 'capsule.json'
            archive = gate / f'validation-evidence-{CANDIDATE[:12]}.tar.gz'
            archive.write_bytes(b'fixture technical evidence')
            capsule.write_text(json.dumps({'evidence_archive': {'filename': archive.name}}))
            binaries = gate / 'bin'
            binaries.mkdir()
            expected = {}
            for name in main.__globals__['PRODUCT_BINARIES']:
                executable = binaries / name
                content = elf_fixture(62, name.encode())
                executable.write_bytes(content)
                executable.chmod(0o700)
                expected[name] = sha256(content).hexdigest()
            output = gate / 'release'
            error = io.StringIO()
            from qualification_policy import TechnicalEvidence
            verified = TechnicalEvidence({'state': 'passed',
                'archive_sha256': sha256(archive.read_bytes()).hexdigest()}, expected)

            def read_technical(candidate, capsule_path, archive_path):
                self.assertEqual((candidate, capsule_path, archive_path), (CANDIDATE, capsule, archive))
                return verified

            def smoke(package, name, directory):
                self.assertTrue(package.is_file())
                self.assertIn('x86_64-linux', name)
                self.assertFalse(output.exists())

            smoke_install = Mock(side_effect=smoke)
            with patch.dict(main.__globals__, {'observe': lambda _: (CANDIDATE, []),
                                               'read_technical': read_technical,
                                               'smoke_install': smoke_install}), \
                    patch.object(platform, 'machine', return_value='x86_64'), \
                    patch.object(sys, 'argv', ['package-release', '--gate-capsule', str(capsule),
                        '--binaries', str(binaries), '--output', str(output)]), \
                    redirect_stdout(io.StringIO()), redirect_stderr(error):
                self.assertEqual(main(), 0, error.getvalue())
                smoke_install.assert_called_once()
                wrong_architecture = binaries / 'volicord-mcp'
                wrong_architecture.write_bytes(elf_fixture(183))
                self.assertEqual(main(), 1)
                self.assertIn('does not match the packaging host: volicord-mcp', error.getvalue())
                smoke_install.assert_called_once()
            self.assertEqual((output / 'validation-evidence.tar.gz').read_bytes(), archive.read_bytes())
            self.assertTrue((output / 'SHA256SUMS').is_file())

    def test_capsule_archive_name_stays_in_the_capsule_directory(self):
        recorded_archive = runpy.run_path(str(ROOT / 'scripts/package-release'))['recorded_archive']
        with tempfile.TemporaryDirectory() as temporary:
            capsule = Path(temporary) / 'capsule.json'
            for filename in (None, 'other/archive.tar.gz', '../archive.tar.gz'):
                with self.subTest(filename=filename):
                    capsule.write_text(json.dumps({'evidence_archive': {'filename': filename}}))
                    with self.assertRaisesRegex(ValueError, 'must name a sibling evidence archive'):
                        recorded_archive(capsule)


if __name__ == '__main__':
    unittest.main()
