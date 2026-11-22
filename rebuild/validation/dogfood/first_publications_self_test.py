import hashlib
import json
import sqlite3
import unittest

from first_publications import reading_html, retained_prose, select_first


class FirstPublicationTests(unittest.TestCase):
    project = '12' * 16
    work = '34' * 16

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
