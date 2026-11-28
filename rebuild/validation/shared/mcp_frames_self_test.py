"""Checks bounded MCP pipe framing without a provider or real host."""
import os
import subprocess
import sys
import time
import unittest

import mcp_frames


class FrameTests(unittest.TestCase):
    def exchange(self, script, expected):
        with subprocess.Popen([sys.executable, "-c", script], stdin=subprocess.PIPE,
                stdout=subprocess.PIPE) as process:
            os.set_blocking(process.stdin.fileno(), False)
            os.set_blocking(process.stdout.fileno(), False)
            try:
                deadline = time.monotonic() + 0.3
                if expected:
                    self.assertEqual(mcp_frames.exchange(process.stdin, process.stdout,
                        {"id": 1}, deadline, bytearray()), b'{"id": 1}')
                else:
                    with self.assertRaisesRegex(TimeoutError, "deadline"):
                        mcp_frames.exchange(process.stdin, process.stdout, {"id": 1},
                            deadline, bytearray())
            finally:
                if process.poll() is None:
                    process.terminate()
                process.wait(timeout=3)

    def test_reads_complete_reply(self):
        self.exchange("""import sys; sys.stdin.readline(); print('{"id": 1}', flush=True)""", True)

    def test_open_silent_child_times_out(self):
        self.exchange("import sys,time; sys.stdin.readline(); time.sleep(10)", False)


if __name__ == "__main__":
    unittest.main()
