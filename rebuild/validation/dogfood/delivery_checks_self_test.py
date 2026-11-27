import hashlib
import unittest

from delivery_checks import stdout_assertion


class DeliveryChecksTests(unittest.TestCase):
    def test_requires_completed_execution_and_a_unique_complete_result_line(self):
        expected = '검증 성공'
        detail = {'exit_code': 0, 'termination': 'exited', 'timeout_detected': False,
                  'cancellation_requested': False, 'check_capture': {'target_unchanged_during_run': True},
                  'stdout': {'body': f'이전 출력\n{expected}\r\n마지막 줄\n', 'capture_completeness': 'complete',
                             'representation': 'whole_stream'}}
        assertion = stdout_assertion(detail, expected)
        body = detail['stdout']['body'].encode()
        self.assertEqual(body[assertion['start_byte']:assertion['end_byte']], expected.encode())
        self.assertEqual(assertion['sha256'], hashlib.sha256(expected.encode()).hexdigest())

        for changed in (
            {'exit_code': 1}, {'termination': 'signaled'}, {'timeout_detected': True},
            {'cancellation_requested': True}, {'check_capture': {'target_unchanged_during_run': False}},
            {'stdout': {**detail['stdout'], 'capture_completeness': 'incomplete'}},
            {'stdout': {**detail['stdout'], 'representation': 'bounded_excerpt'}},
            {'stdout': {**detail['stdout'], 'body': expected}},
            {'stdout': {**detail['stdout'], 'body': f'{expected}\n{expected}\n'}},
            {'stdout': {**detail['stdout'], 'body': f'prefix: {expected}\n'}},
        ):
            self.assertIsNone(stdout_assertion({**detail, **changed}, expected), changed)


if __name__ == '__main__':
    unittest.main()
