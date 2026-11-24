import unittest

from reader_checks import inspect


class ReaderChecksTests(unittest.TestCase):
    def check(self, body):
        html = ('<section id="work-other"><section data-reading-group="work">'
                '<p>3.81 4.65</p><code data-example-language="json">{"project_id":"elsewhere","snapshot":"s"}</code>'
                '</section></section><section id="work-w"><section data-reading-group="work">'
                + body + '</section></section>')
        return inspect(html, 'w', {'json_examples': [['project_id', 'snapshot']],
                                  'measurements': [['3.81', '4.65'], ['2442.36', '14.73']]})

    def test_catches_incomplete_example_and_hidden_measurement(self):
        self.assertEqual(self.check('<code data-example-language="json">{"snapshot":"s"}</code>'
                                    '<p>2,442.36 to 14.73</p>'),
                         ['missing_executable_example:0:project_id,snapshot', 'missing_measurement:0:3.81,4.65'])

    def test_observes_exact_sample_and_both_workloads(self):
        self.assertEqual(self.check('<code data-example-language="json">{"project_id":"p","snapshot":"s"}</code>'
                                    '<p>3.81 to 4.65 and 2,442.36 to 14.73</p>'), [])
