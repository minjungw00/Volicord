"""Local regression checks for the Linux host runner."""

import os
from pathlib import Path
import sys
import tempfile
import unittest

from harness import start_host, stop_host


class HostDiagnosticsTests(unittest.TestCase):
    def test_host_failure_keeps_the_end_of_oversized_stderr(self):
        with tempfile.TemporaryDirectory() as directory:
            binary = Path(directory) / "diagnostic-host"
            binary.write_text(
                f"#!{sys.executable}\n"
                "import sys\n"
                "sys.stdin.read()\n"
                "sys.stderr.write('old diagnostic\\n' + '.' * 100_000 + '\\nfinal failure cause\\n')\n"
                "sys.exit(3)\n",
                encoding="utf-8",
            )
            binary.chmod(0o700)
            process = start_host(binary, dict(os.environ))
            with process.stdout, self.assertRaises(AssertionError) as failure:
                stop_host(process)
            diagnostic = str(failure.exception)
            self.assertIn("clean up at EOF: 3", diagnostic)
            self.assertIn("earlier stderr bytes omitted", diagnostic)
            self.assertIn("final failure cause", diagnostic)
            self.assertNotIn("old diagnostic", diagnostic)
            self.assertLess(len(diagnostic), 66 * 1024)


if __name__ == "__main__":
    unittest.main()
