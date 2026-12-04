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

    def test_response_requires_exact_version_identity_and_envelope(self):
        valid = b'{"jsonrpc":"2.0","id":1,"result":{}}'
        self.assertEqual(mcp_frames.successful_response(valid, 1, time.monotonic() + 1)["result"], {})
        for invalid in (valid.replace(b'2.0', b'1.0'), valid.replace(b'"id":1', b'"id":true'),
                        valid.replace(b'"id":1', b'"id":1,"id":1'),
                        valid.replace(b'"result":{}', b'"result":{},"error":{}')):
            with self.subTest(frame=invalid), self.assertRaises(RuntimeError):
                mcp_frames.successful_response(invalid, 1, time.monotonic() + 1)


if __name__ == "__main__":
    unittest.main()
