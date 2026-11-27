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

    def test_observes_only_declared_json_lines_in_text_examples(self):
        sample = '{"project_id":"p","snapshot":"s"}'
        contract = {'json_lines': [{'prefix': 'Result: ', 'fields': ['project_id', 'snapshot']}]}

        def check(block):
            return inspect('<section id="work-w" data-reading-group="work">' + block + '</section>',
                           'w', contract)

        self.assertEqual(check(f'<code data-example-language="text">log\nResult: {sample}</code>'), [])
        for block in (f'<p>Result: {sample}</p>', f'<code data-example-language="text">Other: {sample}</code>',
                      f'<code data-example-language="json">{sample}</code>',
                      '<code data-example-language="text">Result: {"project_id":"p"}</code>'):
            with self.subTest(block=block):
                self.assertEqual(check(block), ['missing_prefixed_json_example:0:project_id,snapshot'])

    def test_checks_published_input_with_its_literal_extraction(self):
        from html import escape

        sample = 'Result: {"project_id":"p","snapshot":"s"}'
        shell = "sed -n 's/^Result: //p' input.stderr > result.json\njq -er '[.project_id, .snapshot] | @tsv' result.json"
        contract = {'json_lines': [{'prefix': 'Result: ', 'fields': ['project_id', 'snapshot'],
                                    'extract_fields': ['project_id', 'snapshot']}]}

        def check(data, expression=shell):
            block = (f'<code data-example-language="text">{escape(data)}</code>'
                     f'<code data-example-language="sh">{escape(expression)}</code>')
            return inspect('<section id="work-w" data-reading-group="work">' + block + '</section>', 'w', contract)

        self.assertEqual(check(sample), [])
        self.assertEqual(check(sample.removeprefix('Result: ')), ['missing_prefixed_json_example:0:project_id,snapshot'])
        direct = "sed -n 's/^Result: //p' 'input stderr.txt' | jq '{project_id, snapshot}'"
        wrapped = direct.replace(' | jq ', ' |\n  jq ')
        self.assertEqual(check(sample, direct), [])
        self.assertEqual(check(sample, direct.replace(" | jq '", "|jq -ce '")), [])
        self.assertEqual(check(sample, wrapped), [])
        self.assertEqual(check(sample, wrapped.replace('  jq ', '\tjq -ce ')), [])
        for invalid in (shell.replace('.snapshot', '.missing'), shell.replace('Result:', 'Other:'),
                        shell.replace('@tsv\' result.json', '@tsv\' other.json'),
                        direct.replace('snapshot', 'missing'), direct.replace('snapshot', 'project_id'),
                        direct.replace("'{project_id, snapshot}'", '{project_id,snapshot}'),
                        direct.replace(' | jq ', " ' | jq ' "),
                        direct.replace("'input stderr.txt'", 'input.stderr;false'),
                        wrapped.replace('snapshot', 'missing'), wrapped.replace(' |\n', '\n'),
                        wrapped.replace('  jq ', '  false; jq '),
                        direct + ' unrelated.json'):
            self.assertEqual(check(sample, invalid), ['unusable_published_extraction:0:project_id,snapshot'])
