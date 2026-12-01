"""Authored old-candidate support; never measured user evidence."""
import copy
from contextlib import redirect_stdout
import errno
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch
import zipfile

import campaign as c
import campaign_self_test as fixtures
import cli_observations
import collection_runs as runs
import first_publications
from reprocess_collection import reprocess
import harness
import machine_findings as machine
import review_operations
import result_lineage


class CollectionTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.parent = Path(self.temporary.name)
        self.binary = self.parent / 'candidate/bin/volicord'
        fixtures.write_fake_binary(self.binary)
        old = '12' * 20
        for target, name, value in ((harness, 'git_clean', lambda _: True),
                (c, 'revision_is_bound', fixtures.fixture_revision_is_bound),
                (c, 'committed_delta_paths', fixtures.fixture_committed_delta_paths),
                (c.repository_state, 'observe', fixtures.observe_fixture_repository),
                (c.repository_state, 'commit_history', fixtures.fixture_commit_history)):
            replacement = patch.object(target, name, value)
            replacement.start()
            self.addCleanup(replacement.stop)
        # Authored target history is a fixture, not a checkout of the real campaign.
        with patch.object(harness, 'git_head', return_value=old):
            self.source, self.raw, self.bundles = fixtures.prepared_batch(
                self.parent, 'source', self.binary, reader_languages=['en', 'ko'])
        for journey in c.load_campaign(self.source)['journeys'].values():
            runtime = Path(journey['runtime_home'])
            (runtime / 'canonical.sqlite3').write_bytes(b'Authored canonical seam, not a Product database')
        self.rejected = self.source / 'steward/rejected.json'
        c.write_json(self.rejected, {'kind': 'dogfood_integrity_rejection', 'collection_state': 'rejected',
            'qualification_state': 'not_run', 'candidate_head': old})
        self.before = runs.tree_identity(self.source)
        self.hash = harness.sha256(self.source / 'campaign.json')
        self.output = self.parent / 'publication'
        self.expected_collector = harness.git_head(c.ROOT)
        self.expected_producers = {name: runs.binding(path) for name, path in runs.producer_paths().items()}

        def authored_revision(value):
            # No fake Git blob history is asserted. This seam independently binds
            # the authored fixture to exact currently running source hashes.
            self.assertEqual(value['collector_revision'], self.expected_collector)
            self.assertEqual(value['producers'], self.expected_producers)
        replacement = patch.object(runs, 'verify_collector_revision', authored_revision)
        replacement.start()
        self.addCleanup(replacement.stop)

    def process(self, **changes):
        observed = []
        exporter = fixtures.batch_exporter(self.bundles)

        def export(binary, runtime, repository, destination):
            self.assertEqual(binary, self.binary)
            self.assertTrue(runtime.is_relative_to(self.output.parent))
            self.assertFalse(runtime.is_relative_to(self.source))
            self.assertEqual((runtime / 'canonical.sqlite3').read_bytes(), b'Authored canonical seam, not a Product database')
            observed.append((binary, runtime))
            exporter(binary, runtime, repository, destination)
        options = {'source_sha256': self.hash, 'rejected': [self.rejected],
            'exporter': export, 'documenter': fixtures.documenter, 'snapshotter': fixtures.snapshotter}
        options.update(changes)
        result = reprocess(self.source, self.raw, self.output, **options)
        self.assertEqual(runs.tree_identity(self.source), self.before)
        return result, observed

    def test_old_candidate_new_collector_immutable_publication_and_copy(self):
        result, observed = self.process()
        self.assertEqual(result['collection_state'], 'collected')
        self.assertEqual(len(observed), 3)
        self.assertEqual(c.load_campaign(self.source)['collection_state'], 'pending')
        manifest = c.load_evidence_set(self.output)
        self.assertTrue(all(entry['resume_evidence']['runtime_home_copied']
            for entry in c.read_json(self.output / 'batch-intake-summary.json')['works']
            if entry['work_label'] == 'A'))
        run = runs.verify_run(self.output, manifest)
        self.assertEqual(run['candidate_head'], '12' * 20)
        self.assertEqual(run['collector_revision'], self.expected_collector)
        self.assertNotEqual(run['candidate_head'], run['collector_revision'])
        self.assertEqual((self.output / 'collection/inputs/rejected/0').read_bytes(), self.rejected.read_bytes())
        with patch.object(harness, 'parse_capture_member', wraps=harness.parse_capture_member) as parse:
            first = c.evaluate_campaign(self.output, self.parent / 'evaluation-1')
        self.assertEqual(parse.call_count, len(self.raw))
        second = c.evaluate_campaign(self.output, self.parent / 'evaluation-2')
        self.assertNotEqual(first['run_id'], second['run_id'])
        copied = self.parent / 'copied'
        shutil.copytree(self.output, copied)
        self.source.rename(self.parent / 'source-unavailable')
        self.output.rename(self.parent / 'publication-unavailable')
        self.assertEqual(runs.verify_publication(copied)['state'], 'verified')

    def test_wrong_source_hash_fails_before_product_reads(self):
        with self.assertRaisesRegex(c.CampaignError, 'source campaign hash'):
            self.process(source_sha256='00' * 32)
        self.assertFalse(self.output.exists())

    def collect_original(self):
        with patch.object(harness, 'git_head', return_value='12' * 20):
            c.collect_batch(self.source, self.raw, exporter=fixtures.batch_exporter(self.bundles),
                documenter=fixtures.documenter, snapshotter=fixtures.snapshotter)
        self.before = runs.tree_identity(self.source)
        self.hash = harness.sha256(self.source / 'campaign.json')

    def process_streams(self, stdout, stderr=b''):
        directory = Path(tempfile.mkdtemp(prefix="fixture-streams-", dir=self.parent))
        streams = {name: directory / name for name in ("stdout", "stderr")}
        for name, data in (("stdout", stdout), ("stderr", stderr)):
            streams[name].write_bytes(data)
        return streams, {name: runs.binding(path) for name, path in streams.items()}

    def test_reader_commands_accept_direct_and_reprocessed_collections(self):
        for journey in c.load_campaign(self.source)['journeys'].values():
            path = Path(journey['runtime_home']) / 'privacy.sqlite3'
            with sqlite3.connect(path) as db:
                db.execute("CREATE TABLE privacy_metadata(singleton, schema_kind, schema_version)")
                db.execute("INSERT INTO privacy_metadata VALUES (1, 'volicord-project-privacy', 2)")
        def publication_index(_binary, _runtime, project, args):
            self.assertEqual(args, ['advanced', 'first-publication-evidence', '--index'])
            return {'operation': 'first_publication_index', 'schema_version': 1, 'project_id': project,
                    'records': []}, None
        with patch.object(first_publications.explanation_evidence, 'invoke', publication_index):
            self.collect_original()
        self.before = runs.tree_identity(self.source)
        replay, _ = self.process()
        for root, publication_id in ((self.source, None), (self.output, replay['publication_id'])):
            with self.subTest(root=root.name):
                evidence = c.load_evidence_set(root)
                receipt = runs.verify_publication(root)
                self.assertEqual(receipt['collection_run_id'], evidence['collection_run']['run_id'])
                self.assertEqual(receipt['publication_id'], publication_id)
                self.assertEqual(receipt['collection_state'], 'collected')
                stdout = io.StringIO()
                with patch.object(sys, 'argv', ['dogfood-campaign', 'verify-reader-delivery',
                        '--campaign-root', str(root)]), redirect_stdout(stdout):
                    self.assertEqual(c.main(), 1)
                reading = json.loads(stdout.getvalue())
                self.assertEqual(reading['state'], 'incomplete')
                self.assertEqual(reading['collection_run_id'], receipt['collection_run_id'])
                self.assertEqual(reading['collection_publication'], publication_id)
                self.assertEqual(len(reading['rows']), 6)
                self.assertTrue(all(row['missing'] for row in reading['rows']))
                self.assertTrue(all('snapshot_sha256' in row for row in reading['rows']))

                archive = self.parent / (root.name + '-first.zip')
                first_publications.export(root, archive)
                with zipfile.ZipFile(archive) as output:
                    self.assertIsNone(output.testzip())
                    first = json.loads(output.read('first-publications.json'))
                self.assertEqual(first['collection_run_id'], receipt['collection_run_id'])
                self.assertEqual(first['collection_publication'], publication_id)
                self.assertEqual(first['first_publication_index_sha256'],
                    evidence['artifacts'][first_publications.INDEX_PATH]['sha256'])
                self.assertEqual(set(first['journeys']), {
                    journey['journey_id'] for journey in evidence['journey_final_evidence']})
                copied = self.parent / (root.name + '-reader-copy')
                shutil.copytree(root, copied)
                from reader_delivery import verify
                self.assertEqual(verify(copied, ('en', 'ko')), reading)

    def test_first_publication_zip_remains_bound_to_editions_observed_at_collection(self):
        capture = c.load_codex_capture(self.raw[0])
        project, = c.observed_project_ids(capture)
        work, = c.observed_work_item_ids(capture, 'start')
        campaign = c.load_campaign(self.source)
        identity = c.journey_id('volicord')
        database = Path(campaign['journeys'][identity]['runtime_home']) / 'privacy.sqlite3'
        with sqlite3.connect(database) as db:
            db.execute("CREATE TABLE privacy_metadata(singleton, schema_kind, schema_version)")
            db.execute("INSERT INTO privacy_metadata VALUES (1, 'volicord-project-privacy', 2)")
            db.execute("CREATE TABLE managed_derived(id BLOB, project_id BLOB, record_json TEXT)")

        def record(publication, language, text):
            body = {'subject': {'kind': 'work', 'identity': work}, 'project_id': project,
                    'realization': {'language': language, 'diagrams': [],
                                    'paragraphs': [{'question': 'narrative', 'text': text}]}}
            with sqlite3.connect(database) as db:
                db.execute('INSERT INTO managed_derived VALUES (?,?,?)', (
                    bytes.fromhex(publication), bytes.fromhex(project), json.dumps({
                        'id': publication, 'kind': 'cached_summary', 'state': 'current',
                        'purpose': f'explanation:work:{work}:{language}',
                        'created_at_unix_micros': 1, 'content': json.dumps(body),
                    })))

        def lifecycle(_binary, runtime, project, args):
            self.assertNotEqual(runtime, database.parent)
            with sqlite3.connect(runtime / 'privacy.sqlite3') as db:
                records = [json.loads(row[0]) for row in db.execute('SELECT record_json FROM managed_derived ORDER BY rowid')]
            if args == ['advanced', 'first-publication-evidence', '--index']:
                status = {'operation': 'first_publication_index', 'schema_version': 1, 'project_id': project,
                          'records': [{k: v for k, v in row.items() if k != 'content'} for row in records]}
            else:
                self.assertEqual(args[:3], ['advanced', 'first-publication-evidence', '--input'])
                requests = json.loads(Path(args[3]).read_bytes())
                results = []
                for request in requests:
                    identity = request['id']
                    row = next(r for r in records if r['id'] == identity)
                    if row['state'] == 'deleted':
                        results.append({'id': identity, 'state': 'unavailable', 'reason': 'deleted'})
                        continue
                    realization = json.loads(row['content'])['realization']
                    body = json.dumps({key: realization[key] for key in ('paragraphs', 'diagrams')})
                    digest = 'sha256:' + hashlib.sha256(body.encode()).hexdigest()
                    proof = {'id': identity, 'state': 'available', 'body_sha256': digest,
                             'publication': {k: v for k, v in row.items() if k != 'content'}}
                    if 'body_sha256' in request:
                        proof = (proof | {'body_json': body} if request['body_sha256'] == digest
                                 else {'id': identity, 'state': 'unavailable', 'reason': 'body_changed'})
                    results.append(proof)
                status = {'operation': 'first_publication_evidence', 'schema_version': 2,
                          'project_id': project, 'records': results}
            streams, bindings = self.process_streams(c.json_bytes(status))
            runs.record_product_read({'command': args, 'authored_fixture': True, **bindings}, streams)
            return status, None

        record('a1' * 16, 'ko', 'original Korean publication')
        with patch.object(first_publications.explanation_evidence, 'invoke', lifecycle):
            self.before = runs.tree_identity(self.source)
            self.output = self.parent / 'pending-reprocessed'
            self.process()
            pending_reprocessed = self.output
            pending_evidence = c.load_evidence_set(pending_reprocessed)
            receipts = {path for path in pending_evidence['artifacts']
                        if path.startswith('collection/post-session-processes/')}
            self.assertTrue(any(path.endswith('/process.json') for path in receipts))
            self.collect_original()
            direct = c.load_evidence_set(self.source)
            live_receipts = {path for path in direct['artifacts']
                             if path.startswith(runs.PRODUCT_READS_PATH + '/')}
            self.assertEqual(sorted(Path(path).name for path in live_receipts),
                             sorted(runs.PRODUCT_READ_MEMBERS * 2))
            record('a2' * 16, 'ko', 'later Korean revision')
            record('a3' * 16, 'en', 'first English edition after collection')
            self.before = runs.tree_identity(self.source)
            self.output = self.parent / 'collected-reprocessed'
            self.process()
            self.assertEqual((self.source / first_publications.INDEX_PATH).read_bytes(),
                             (self.output / first_publications.INDEX_PATH).read_bytes())
            for root in (self.source, pending_reprocessed, self.output):
                with self.subTest(root=root.name):
                    destination = self.parent / (root.name + '.zip')
                    first_publications.export(root, destination)
                    with zipfile.ZipFile(destination) as package:
                        archived = json.loads(package.read('first-publications.json'))
                    entries = {row['language']: row for row in archived['journeys'][identity]['entries']
                               if row['kind'] == 'work' and row['subject'] == work}
                    self.assertEqual(entries['ko']['publication'], 'a1' * 16)
                    self.assertEqual(entries['ko']['paragraphs'][0]['text'], 'original Korean publication')
                    self.assertTrue(first_publications.valid_body_digest(entries['ko']['body_sha256']))
                    self.assertEqual(entries['en']['state'], 'not_observed')
                    self.assertNotIn('publication', entries['en'])
            with sqlite3.connect(database) as db:
                db.execute("UPDATE managed_derived SET record_json=replace(record_json, ?, ?) WHERE id=?",
                           ('original Korean publication', 'same identity with a changed body', bytes.fromhex('a1' * 16)))
            destination = self.parent / 'changed-first.zip'
            first_publications.export(self.source, destination)
            with zipfile.ZipFile(destination) as package:
                archived = json.loads(package.read('first-publications.json'))
            changed = next(row for row in archived['journeys'][identity]['entries']
                           if row.get('publication') == 'a1' * 16)
            self.assertEqual(changed['state'], 'unavailable')
            self.assertEqual(changed['reason'], 'body_changed')
            self.assertNotIn('paragraphs', changed)
            with sqlite3.connect(database) as db:
                db.execute("UPDATE managed_derived SET record_json=json_set(record_json, '$.state', 'deleted', '$.content', NULL) WHERE id=?",
                           (bytes.fromhex('a1' * 16),))
            destination = self.parent / 'withheld-first.zip'
            first_publications.export(self.source, destination)
            with zipfile.ZipFile(destination) as package:
                archived = json.loads(package.read('first-publications.json'))
            withheld = next(row for row in archived['journeys'][identity]['entries']
                            if row.get('publication') == 'a1' * 16)
            self.assertEqual(withheld['state'], 'unavailable')
            self.assertNotIn('paragraphs', withheld)

    def test_first_publication_archive_keeps_verified_batches_and_journeys(self):
        campaign = c.load_campaign(self.source)
        for journey in campaign['journeys'].values():
            with sqlite3.connect(Path(journey['runtime_home']) / 'privacy.sqlite3') as db:
                db.execute("CREATE TABLE privacy_metadata(singleton, schema_kind, schema_version)")
                db.execute("INSERT INTO privacy_metadata VALUES (1, 'volicord-project-privacy', 2)")

        metadata = [{'id': f'{number + 100:032x}', 'kind': 'cached_summary', 'state': 'current',
                     'purpose': f'explanation:decision:{number:032x}:ko', 'created_at_unix_micros': number + 1}
                    for number in range(33)]
        records = {record['id']: record for record in metadata}
        body = json.dumps({'paragraphs': [{'question': 'narrative', 'text': 'Authored first publication'}],
                           'diagrams': []})
        digest = 'sha256:' + hashlib.sha256(body.encode()).hexdigest()
        projects = []

        def product(_binary, _runtime, project, args):
            if args[-1] == '--index':
                projects.append(project)
                return {'operation': 'first_publication_index', 'schema_version': 1, 'project_id': project,
                        'records': metadata if len(projects) == 1 else metadata[:1]}, None
            requests = json.loads(Path(args[-1]).read_bytes())
            if requests[0]['id'] == metadata[16]['id']:
                raise c.CampaignError('test interruption during collection')
            if requests[0].get('body_sha256') and requests[0]['id'] == metadata[32]['id']:
                raise c.CampaignError('test interruption during export')
            proofs = []
            for request in requests:
                proof = {'id': request['id'], 'state': 'available',
                         'publication': records[request['id']], 'body_sha256': digest}
                if 'body_sha256' in request:
                    self.assertEqual(request['body_sha256'], digest)
                    proof['body_json'] = body
                proofs.append(proof)
            return {'operation': 'first_publication_evidence', 'schema_version': 2, 'project_id': project,
                    'records': proofs}, None

        with patch.object(first_publications.explanation_evidence, 'invoke', product):
            self.collect_original()
            collected = c.read_collected_evidence(self.source)
            first, lost, healthy = [journey['journey_id'] for journey in collected.manifest['journey_final_evidence']]
            self.assertEqual(len(projects), 3)
            _, sealed = first_publications.read_index(self.source, collected.manifest)
            frozen = sealed['journeys'][first]['records']
            self.assertEqual([record['body_sha256'] for record in frozen], [digest] * 16 + [None] * 16 + [digest])
            reason = 'Product first publication batch could not be read'
            self.assertEqual({record['unavailable_reason'] for record in frozen[16:32]}, {reason})

            runtime = Path(campaign['journeys'][lost]['runtime_home'])
            (runtime / 'privacy.sqlite3').unlink()
            destination = self.parent / 'partial-first.zip'
            result = first_publications.export(self.source, destination)

        with zipfile.ZipFile(destination) as package:
            self.assertIsNone(package.testzip())
            archived = json.loads(package.read('first-publications.json'))['journeys']
            self.assertIn('게시 확인 기록 없음', package.read(f'{lost}-ko.html').decode())
            self.assertIn('본문 열람 불가', package.read(f'{lost}-ko.html').decode())
            self.assertIn(reason, package.read(f'{first}-ko.html').decode())

        self.assertEqual(result['states']['preserved'], 17)
        self.assertEqual(result['states']['unavailable'], 18)
        for label, expected in ((first, ['preserved'] * 16 + ['unavailable'] * 17),
                                (lost, ['unavailable']), (healthy, ['preserved'])):
            editions = [row for row in archived[label]['entries'] if row['kind'] == 'decision']
            self.assertEqual([row['state'] for row in editions], expected)
            for row in editions:
                if row['state'] == 'preserved':
                    self.assertEqual(row['paragraphs'][0]['text'], 'Authored first publication')
                else:
                    self.assertNotIn('paragraphs', row)

    def test_interrupted_product_read_receipt_never_seals_fragments(self):
        root = self.parent / 'process-receipts'
        receipts = root / runs.PRODUCT_READS_PATH
        streams, bindings = self.process_streams(b'complete stdout', b'complete stderr')
        finished = {'exit_code': 0, 'termination': 'exited', 'duration_ms': 1, **bindings}
        with runs.runtime_scope({}, receipts):
            with patch.object(runs, 'write_json', side_effect=OSError('fixture interrupted receipt')):
                with self.assertRaisesRegex(runs.ProductReadReceiptError, 'receipt could not be retained'):
                    runs.record_product_read(finished, streams)
            runs.record_product_read(finished, streams)
        # A killed writer can leave its private staging directory on disk.
        abandoned = receipts / '.receipt-interrupted'
        abandoned.mkdir()
        (abandoned / 'stdout').write_bytes(b'unpublished')
        runs.register_product_reads(root)
        runs.register_product_reads(root)
        artifacts = c.load_inventory(root)['artifacts']
        self.assertEqual(sorted(Path(name).name for name in artifacts), sorted(runs.PRODUCT_READ_MEMBERS))
        paths = {Path(name).name: root / name for name in artifacts}
        self.assertEqual(paths['stdout'].read_bytes(), b'complete stdout')
        self.assertEqual(paths['stderr'].read_bytes(), b'complete stderr')
        self.assertEqual(c.read_json(paths['process.json']), finished | {'phase': 'post_session_collection'})

    def test_materialization_rejects_timeout_after_output_and_zero_exit(self):
        root = self.parent / 'timeouts'
        root.mkdir()
        program = '''import json, signal, sys, time
from pathlib import Path

def stop_after_timeout(_signal, _frame):
    raise SystemExit(0)

signal.signal(signal.SIGTERM, stop_after_timeout)
option = '--snapshot' if '--snapshot' in sys.argv else '--output'
destination = sys.argv[sys.argv.index(option) + 1]
Path(destination).write_text('output written before timeout', encoding='utf-8')
if 'document' in sys.argv:
    print(json.dumps(dict(operation='document_export', kind='guide', format='markdown',
        destination=destination)), flush=True)
print('fixture stderr before timeout', file=sys.stderr, flush=True)
time.sleep(30)
'''
        for binary in (self.binary, self.binary.with_name('volicord-viewer')):
            binary.write_text('#!' + sys.executable + ' -B\n' + program, encoding='utf-8')
            binary.chmod(0o700)
        snapshot_path, bundle_path = root / 'viewer.html', root / 'bundle.json'
        document_path = root / 'documents' / 'guide.md'
        document_path.parent.mkdir()

        class ShortRecorder(runs.Recorder):
            def run(self, *args, **kwargs):
                kwargs["timeout"] = 0.6
                return super().run(*args, **kwargs)

        receipts = root / runs.PRODUCT_READS_PATH
        with runs.runtime_scope({}, receipts), patch.object(runs, 'Recorder', ShortRecorder):
            with self.assertRaisesRegex(c.CampaignError, 'context export stopped due to timeout'):
                c.default_export(self.binary, root, root, bundle_path)
            snapshot = c.generate_viewer_snapshot(self.binary, root, 'fixture-project', snapshot_path, 'en', 'en')
            document = c.generate_document(self.binary, root, root, 'guide', 'markdown',
                                           document_path, 'en', 'en')
        self.assertEqual(snapshot['status'], 'failed')
        self.assertIn('timeout', snapshot['basis'])
        self.assertEqual(document['status'], 'failed')
        self.assertIn('timeout', document['basis'])
        self.assertTrue(all(path.is_file() for path in (snapshot_path, bundle_path, document_path)))
        runs.register_product_reads(root)
        metadata = [c.read_json(path) for path in receipts.glob('*/process.json')]
        self.assertEqual(len(metadata), 2)
        for result in [*metadata, document['_process_result']]:
            self.assertEqual(result['outcome'], 'terminated')
            self.assertEqual(result['exit_code'], 0)
            self.assertEqual(result['stop_cause']['kind'], 'timeout')
        self.assertTrue(all(b'fixture stderr before timeout' in path.read_bytes()
                            for path in receipts.glob('*/stderr')))

    def test_oversized_read_keeps_local_streams_and_copied_lineage_verifies(self):
        root = self.parent / 'lineage'
        source = root / 'source'
        diagnostics = self.parent / 'private-process-diagnostics'
        self.binary.write_text('#!' + sys.executable + ' -B\n' + '''import json, sys

if 'oversized' in sys.argv:
    sys.stdout.buffer.write(b'x' * ((32 << 20) + 1))
    sys.stderr.buffer.write(b'y' * ((1 << 20) + 1))
else:
    print(json.dumps({'state': 'healthy'}))
''', encoding='utf-8')
        self.binary.chmod(0o700)
        receipts = source / runs.PRODUCT_READS_PATH
        with runs.runtime_scope({}, receipts), patch.object(runs, 'PROCESS_DIAGNOSTICS', diagnostics):
            import explanation_evidence as explanation
            healthy, _ = explanation.invoke(self.binary, source, 'fixture-project', ['healthy'])
            with self.assertRaisesRegex(runs.ProductOutputLimitError, 'output size limit'):
                explanation.invoke(self.binary, source, 'fixture-project', ['oversized'])
        self.assertEqual(healthy, {'state': 'healthy'})
        runs.register_product_reads(source)
        artifacts = c.load_inventory(source)['artifacts']
        self.assertEqual(len(artifacts), 4)
        for name, binding in artifacts.items():
            result_lineage.verify_member(root, 'source/' + name, binding)

        restored = [c.read_json(path) for path in receipts.glob('*/process.json')]
        overflow, = [receipt for receipt in restored if 'output_limit_exceeded' in receipt]
        self.assertEqual(overflow['output_limit_exceeded'], {'stdout': 32 << 20, 'stderr': 1 << 20})
        private = diagnostics / overflow['local_diagnostic_id']
        for name in ('stdout', 'stderr'):
            self.assertEqual(runs.binding(private / (name + '.log')), overflow[name])
            self.assertEqual(overflow[name]['bytes'], overflow['output_limit_exceeded'][name] + 1)

    def test_interrupted_operation_keeps_local_record_and_propagates_original_error(self):
        root = self.parent / 'interruption'
        root.mkdir()
        ready = root / 'ready'
        diagnostics = root / 'diagnostics'
        source = """import sys, time
from pathlib import Path
print('stdout before interruption', flush=True)
print('stderr before interruption', file=sys.stderr, flush=True)
Path(sys.argv[1]).touch()
time.sleep(30)
"""
        spawn = subprocess.Popen
        interrupted = KeyboardInterrupt("fixture cancellation")

        def spawn_child(*args, **kwargs):
            child = spawn(*args, **kwargs)
            original_wait = child.wait

            def wait_until_observed(*args, **kwargs):
                child.wait = original_wait
                deadline = time.monotonic() + 5
                while not ready.is_file() and time.monotonic() < deadline:
                    time.sleep(.01)
                if not ready.is_file():
                    raise AssertionError("fixture streams did not become ready")
                raise interrupted

            child.wait = wait_until_observed
            return child

        with patch.object(subprocess, 'Popen', side_effect=spawn_child), \
             patch.object(runs, 'PROCESS_DIAGNOSTICS', diagnostics), \
             runs.runtime_scope({}, root / runs.PRODUCT_READS_PATH):
            with self.assertRaises(KeyboardInterrupt) as raised:
                with runs.product_process('interrupted', [sys.executable, '-B', '-c', source, str(ready)]):
                    self.fail("interrupted operation returned a result")
        self.assertIs(raised.exception, interrupted)
        retained, = diagnostics.iterdir()
        result = c.read_json(retained / 'result.json')
        metadata = c.read_json(retained / 'process.json')
        self.assertEqual(result["outcome"], "terminated")
        self.assertEqual(result["stop_cause"]["kind"], "interruption")
        self.assertTrue(result["cleanup"]["complete"])
        self.assertEqual(metadata["local_diagnostic_id"], retained.name)
        for channel in ("stdout", "stderr"):
            stream = retained / (channel + ".log")
            self.assertEqual(stream.read_text(), f"{channel} before interruption\n")
            self.assertEqual(metadata[channel], runs.binding(stream))
        self.assertFalse((root / runs.PRODUCT_READS_PATH).exists())

    def test_oversized_read_seals_metadata_when_local_diagnostics_cannot_be_copied(self):
        import explanation_evidence as explanation

        root = self.parent / 'quota-lineage'
        source = root / 'source'
        diagnostics = self.parent / 'private-process-diagnostics'
        excess = b'x' * ((1 << 20) + 1)
        self.binary.write_text('#!' + sys.executable + ' -B\n' + '''
import sys
sys.stderr.buffer.write(b'x' * ((1 << 20) + 1))
''', encoding='utf-8')
        self.binary.chmod(0o700)
        copyfile = runs.shutil.copyfile

        def copy_except_private_stream(src, dst, **kwargs):
            if Path(dst).is_relative_to(diagnostics) and Path(src).name == 'stderr.log':
                raise OSError(errno.ENOSPC, 'fixture private diagnostics quota')
            return copyfile(src, dst, **kwargs)

        with runs.runtime_scope({}, source / runs.PRODUCT_READS_PATH), \
             patch.object(runs, 'PROCESS_DIAGNOSTICS', diagnostics), \
             patch.object(runs.shutil, 'copyfile', side_effect=copy_except_private_stream):
            with self.assertRaisesRegex(runs.ProductOutputLimitError, 'output size limit') as raised:
                explanation.invoke(self.binary, source, 'fixture-project', ['oversized'])
        runs.register_product_reads(source)
        (name, binding), = c.load_inventory(source)['artifacts'].items()
        self.assertEqual(Path(name).name, 'process.json')
        result_lineage.verify_member(root, 'source/' + name, binding)
        metadata = c.read_json(source / name)
        self.assertEqual(metadata['output_limit_exceeded'], {'stderr': 1 << 20})
        self.assertEqual(metadata['stderr'], explanation.binding(excess))
        self.assertEqual(metadata['local_diagnostic_failure'],
                         {'error_kind': 'OSError', 'errno': errno.ENOSPC})
        self.assertNotIn('local_diagnostic_id', metadata)
        self.assertEqual(raised.exception.diagnostic['stderr'], metadata['stderr'])
        self.assertEqual(list(diagnostics.iterdir()), [])

    def test_first_reader_command_checks_both_snapshots_and_preserves_the_first_turn(self):
        from reader_delivery import first_completed_capture, verify_first_completion
        rollout = self.raw[0]
        capture = first_completed_capture(rollout.read_bytes())
        bundle_path = next(iter(self.bundles.values()))
        bundle = harness.load_canonical_bundle(bundle_path)
        work, = c.observed_work_item_ids(capture, 'start')
        snapshots = {}
        for language in ('en', 'ko'):
            path = self.parent / f'first-{language}.html'
            fixtures.snapshotter(self.binary, self.parent, bundle.project_id, path, language, language)
            snapshots[language] = str(path)
        stdout = io.StringIO()
        with patch.object(sys, 'argv', ['dogfood-campaign', 'verify-first-reader-delivery',
                '--rollout', str(rollout), '--bundle', str(bundle_path), '--role', 'start',
                '--snapshot-en', snapshots['en'], '--snapshot-ko', snapshots['ko']]), redirect_stdout(stdout):
            self.assertEqual(c.main(), 1)
        result = json.loads(stdout.getvalue())
        self.assertEqual(result['state'], 'incomplete')
        self.assertEqual(result['project_id'], bundle.project_id)
        self.assertEqual(result['work_item_id'], work)
        self.assertEqual(result['rollout_prefix_sha256'], capture.source_sha256)
        self.assertEqual(result['canonical_bundle_sha256'], bundle.source_sha256)
        self.assertEqual([row['language'] for row in result['rows']], ['en', 'ko'])
        same_project = [harness.load_canonical_bundle(path) for path in self.bundles.values()]
        other_work = next(earlier for earlier in same_project if earlier.project_id == bundle.project_id
            and earlier.one('context_items', id=work, project_id=bundle.project_id, role='goal') is None)
        with self.assertRaisesRegex(c.CampaignError, 'first completion Work Goal is missing'):
            verify_first_completion(rollout.read_bytes(), other_work,
                {language: Path(path).read_bytes() for language, path in snapshots.items()}, 'start')

    def test_viewer_reads_reject_inventory_that_differs_from_the_frozen_evidence_set(self):
        from reader_delivery import verify

        self.collect_original()
        self.process()
        for root in (self.source, self.output):
            manifest = c.load_evidence_set(root)
            journey = manifest['journey_final_evidence'][0]
            summary_path = root / journey['artifact_inventory']['viewer_snapshot']['file']
            summary = c.read_json(summary_path)
            snapshot_path = root / summary['reader_snapshots']['ko']['relative_evidence_path']
            inventory = c.inventory_path(root)
            inventory.chmod(0o600)
            original_inventory = inventory.read_bytes()
            for path in (summary_path, snapshot_path):
                with self.subTest(root=root.name, artifact=path.name):
                    original = path.read_bytes()
                    path.chmod(0o600)
                    path.write_bytes(original + b'\n')
                    c.register_artifact(root, path, replace=True)
                    try:
                        for read in (c.load_evidence_set, runs.verify_publication):
                            with self.assertRaisesRegex(c.CampaignError, 'immutable evidence-set artifact changed'):
                                read(root)
                        with self.assertRaisesRegex(c.CampaignError, 'immutable evidence-set artifact changed'):
                            verify(root, ('en', 'ko'))
                    finally:
                        path.write_bytes(original)
                        inventory.write_bytes(original_inventory)

    def test_reader_rechecks_snapshot_bytes_after_collection_verification(self):
        import reader_delivery

        self.collect_original()
        verified = runs.read_verified_publication

        def read_then_change_snapshot(root):
            result, evidence = verified(root)
            name = evidence['journey_final_evidence'][0]['artifact_inventory']['viewer_snapshot']['file']
            summary = c.read_json(root / name)
            path = root / summary['reader_snapshots']['ko']['relative_evidence_path']
            path.chmod(0o600)
            path.write_bytes(path.read_bytes() + b'\n')
            return result, evidence

        with patch.object(reader_delivery, 'read_verified_publication', read_then_change_snapshot):
            with self.assertRaisesRegex(c.CampaignError, 'cannot read immutable evidence-set artifact'):
                reader_delivery.verify(self.source, ('en', 'ko'))

    def test_collection_readers_require_one_bound_result_per_prepared_journey_and_work(self):
        from reader_delivery import verify

        self.collect_original()
        self.process()
        for root in (self.source, self.output):
            manifest = c.load_evidence_set(root)
            campaign = c.load_campaign(root)
            receipt = runs.read_publication(root)
            finals, entries = manifest['journey_final_evidence'], manifest['work_evidence']
            slot = entries[0]['work_slot_id']
            works = manifest['works']
            cases = (
                ({'journey_final_evidence': []}, 'result coverage'),
                ({'journey_final_evidence': [finals[1], *finals[1:]]}, 'result coverage'),
                ({'work_evidence': entries[1:]}, 'result coverage'),
                ({'work_evidence': [entries[1], *entries[1:]]}, 'result coverage'),
                ({'work_evidence': [entries[0] | {'project_id': 'ab' * 16}, *entries[1:]]},
                    'Work result binding'),
                ({'journey_final_evidence': [finals[0] | {'ordered_work_item_ids': []}, *finals[1:]]},
                    'Journey Work coverage'),
                ({'journeys': {key: value for key, value in manifest['journeys'].items()
                    if key != finals[0]['journey_id']}, 'journey_final_evidence': finals[1:]},
                    'retained preparation scope: journeys'),
                ({'works': works | {slot: works[slot] | {'work_label': 'different'}}},
                    'retained preparation scope: works'),
            )
            path = root / 'evidence-set.json'
            for member in (path, root / 'campaign.json', c.inventory_path(root)):
                member.chmod(0o600)
            if receipt:
                (root / runs.PUBLICATION_PATH).chmod(0o600)
            # Reseal the authored fixture's outer bindings so the coverage
            # verifier must compare the result itself with the retained plan.
            for updates, diagnostic in cases:
                revised = manifest | updates
                with self.subTest(root=root.name, changed=tuple(updates), diagnostic=diagnostic):
                    c.write_json(path, revised)
                    c.register_artifact(root, path, replace=True)
                    reference = {'path': path.name, 'sha256': harness.sha256(path)}
                    c.save_campaign(root, campaign | {
                        'evidence_set': reference, 'journeys': revised['journeys'], 'works': revised['works'],
                    })
                    if receipt:
                        value = {k: v for k, v in receipt.value.items() if k != 'publication_id'}
                        value['evidence_set'] = reference
                        value['publication_id'] = machine.digest(value)
                        c.write_json(root / runs.PUBLICATION_PATH, value)
                    for read in (c.load_evidence_set, runs.verify_publication):
                        with self.assertRaisesRegex(c.CampaignError, diagnostic):
                            read(root)
                    with self.assertRaisesRegex(c.CampaignError, diagnostic):
                        verify(root, ('en', 'ko'))

    def test_collection_readers_reject_unsealed_repository_state_members(self):
        self.collect_original()
        root = self.source
        manifest = c.load_evidence_set(root)
        campaign = c.load_campaign(root)
        path = root / 'evidence-set.json'
        path.chmod(0o600)
        c.inventory_path(root).chmod(0o600)
        original = manifest['journey_final_evidence'][0]['repository_revision_lineage']['attestation_artifacts']
        for field, name in original.items():
            with self.subTest(field=field):
                unsealed = root / ('unsealed-' + Path(name).name)
                shutil.copyfile(root / name, unsealed)
                revised = copy.deepcopy(manifest)
                revised['journey_final_evidence'][0]['repository_revision_lineage']['attestation_artifacts'][field] = unsealed.name
                c.write_json(path, revised)
                c.register_artifact(root, path, replace=True)
                c.save_campaign(root, campaign | {
                    'evidence_set': {'path': path.name, 'sha256': harness.sha256(path)},
                })
                for read in (c.load_evidence_set, runs.verify_publication):
                    with self.assertRaisesRegex(c.CampaignError, 'immutable evidence-set artifact binding changed'):
                        read(root)

    def test_current_collection_requires_first_index_and_git_observation_reference(self):
        self.collect_original()
        self.process()
        for root in (self.source, self.output):
            path = root / 'evidence-set.json'
            manifest = c.load_evidence_set(root)
            campaign = c.load_campaign(root)
            receipt = runs.read_publication(root)
            for member in (path, root / 'campaign.json', c.inventory_path(root)):
                member.chmod(0o600)
            if receipt is not None:
                (root / runs.PUBLICATION_PATH).chmod(0o600)
            for kind, diagnostic in (
                ('git', 'missing required members'), ('first', 'required sealed first publication index'),
            ):
                with self.subTest(root=root.name, missing=kind):
                    revised = copy.deepcopy(manifest)
                    if kind == 'git':
                        revised['journey_final_evidence'][0]['repository_revision_lineage'][
                            'attestation_artifacts'].pop('git_observations')
                    else:
                        revised['artifacts'].pop(first_publications.INDEX_PATH)
                    c.write_json(path, revised)
                    c.register_artifact(root, path, replace=True)
                    reference = {'path': path.name, 'sha256': harness.sha256(path)}
                    c.save_campaign(root, campaign | {'evidence_set': reference})
                    if receipt is not None:
                        value = {k: v for k, v in receipt.value.items() if k != 'publication_id'}
                        value['evidence_set'] = reference
                        value['publication_id'] = machine.digest(value)
                        c.write_json(root / runs.PUBLICATION_PATH, value)
                    for read in (c.load_evidence_set, runs.verify_publication):
                        with self.assertRaisesRegex(c.CampaignError, diagnostic):
                            read(root)

    def test_reader_verifies_each_requested_language_with_unavailable_snapshot_rows(self):
        from reader_delivery import verify

        def missing_korean(binary, runtime, project, destination, locale, language):
            if language == 'ko':
                return {'status': 'failed', 'basis': 'authored unavailable locale'}
            return fixtures.snapshotter(binary, runtime, project, destination, locale, language)

        self.process(snapshotter=missing_korean)
        evidence = c.load_evidence_set(self.output)
        self.assertEqual(runs.verify_publication(self.output)['collection_state'], 'collected')
        reading = verify(self.output, iter(('ko', 'ko')))
        expected = set(evidence['journeys'])
        self.assertEqual(len(reading['rows']), len(expected))
        self.assertEqual({(row['journey'], row['language']) for row in reading['rows']},
                         {(journey, 'ko') for journey in expected})
        self.assertTrue(all(row['missing'] == [{'work': None, 'scope': 'localized_snapshot'}]
                            for row in reading['rows']))
        self.assertEqual(reading['state'], 'incomplete')
        with self.assertRaisesRegex(c.CampaignError, 'at least one requested language'):
            verify(self.output, ())

    def test_unsupported_and_missing_reprocessing_receipts_fail_at_collection_read_boundaries(self):
        self.process()
        path = self.output / runs.PUBLICATION_PATH
        original = c.read_json(path)
        path.chmod(0o600)
        for change in ({'schema_version': 2}, {'kind': 'different_receipt'}, {'unowned': None}):
            with self.subTest(change=change):
                receipt = original | change
                receipt.pop('publication_id')
                receipt['publication_id'] = machine.digest(receipt)
                c.write_json(path, receipt)
                for read in (c.load_evidence_set, runs.verify_publication):
                    with self.assertRaisesRegex(c.CampaignError, 'invalid collection publication format or identity'):
                        read(self.output)
        path.parent.chmod(0o700)
        path.unlink()
        for read in (c.load_evidence_set, runs.verify_publication):
            with self.assertRaisesRegex(c.CampaignError, 'publication receipt is missing'):
                read(self.output)

    def test_copied_result_requires_the_same_reprocessing_receipt_schema(self):
        from qualification_policy import qualify
        import result_lineage

        self.process()
        evaluation_dir = self.parent / 'evaluation'
        c.evaluate_campaign(self.output, evaluation_dir)
        evaluation = evaluation_dir / 'evaluation.json'
        qualification_dir = self.parent / 'qualification'
        qualify(self.output, evaluation, qualification_dir,
                candidate=c.load_evidence_set(self.output)['candidate_head'])
        published = self.parent / 'result'
        result_lineage.publish(self.output, evaluation, [], qualification_dir / 'qualification.json',
                               output=published)
        copied = self.parent / 'result-copy'
        shutil.copytree(published, copied)
        self.output.rename(self.parent / 'original-collection-unavailable')
        self.assertFalse(result_lineage.verify(copied)['external_staging_paths_used'])

        name = 'source/' + runs.PUBLICATION_PATH
        member = copied / name
        version = c.read_json(member)
        version['schema_version'] = 2
        version.pop('publication_id')
        version['publication_id'] = machine.digest(version)
        member.chmod(0o600)
        c.write_json(member, version)
        outer_path = copied / 'receipt.json'
        outer = c.read_json(outer_path)
        outer_path.chmod(0o600)
        outer['artifacts'][name] = runs.binding(member)
        c.write_json(outer_path, outer)
        with self.assertRaisesRegex(c.CampaignError, 'invalid collection publication format or identity'):
            result_lineage.verify(copied)

    def test_collected_live_source_reprocesses_without_resetting_original(self):
        self.collect_original()
        original = c.load_evidence_set(self.source)
        result, observed = self.process()
        self.assertEqual(result['collection_state'], 'collected')
        self.assertEqual(len(observed), 3)
        self.assertEqual(c.load_evidence_set(self.source), original)
        retained = self.output / 'collection/inputs/source'
        self.assertEqual(c.read_json(retained / 'campaign.json')['collection_state'], 'collected')
        self.assertEqual(c.read_json(retained / 'collection/inputs/source/campaign.json')['collection_state'], 'pending')
        self.assertEqual(c.load_evidence_set(self.output)['raw_inputs'], original['raw_inputs'])
        self.assertEqual(runs.verify_publication(self.output)['state'], 'verified')
        copied = self.parent / 'copied-collected-source-publication'
        shutil.copytree(self.output, copied)
        self.source.rename(self.parent / 'original-live-source-unavailable')
        self.output.rename(self.parent / 'original-reprocessing-output-unavailable')
        self.assertEqual(runs.verify_publication(copied)['state'], 'verified')

    def test_reprocessing_rejects_a_resealed_index_that_disagrees_with_retained_source(self):
        self.collect_original()
        self.process()
        root = self.output
        manifest = c.load_evidence_set(root)
        index_path = root / first_publications.INDEX_PATH
        retained = root / 'collection/inputs/source' / first_publications.INDEX_PATH
        self.assertEqual(index_path.read_bytes(), retained.read_bytes())
        index = c.read_json(index_path)
        entry = next(iter(index['journeys'].values()))
        self.assertEqual(entry.pop('reason'), 'original Runtime lifecycle evidence was unavailable during collection')
        entry.update(state='observed', records=[{
            'id': 'ab' * 16, 'kind': 'cached_summary', 'state': 'current',
            'purpose': f"explanation:work:{entry['work_item_ids'][0]}:ko",
            'body_sha256': 'sha256:' + 'a' * 64, 'created_at_unix_micros': 1,
        }])
        manifest_path, receipt_path = root / 'evidence-set.json', root / runs.PUBLICATION_PATH
        for path in (index_path, manifest_path, receipt_path, root / 'campaign.json', c.inventory_path(root)):
            path.chmod(0o600)
        c.write_json(index_path, index)
        c.register_artifact(root, index_path, replace=True)
        manifest['artifacts'][first_publications.INDEX_PATH] = runs.binding(index_path)
        c.write_json(manifest_path, manifest)
        c.register_artifact(root, manifest_path, replace=True)
        reference = {'path': manifest_path.name, 'sha256': harness.sha256(manifest_path)}
        c.save_campaign(root, c.load_campaign(root) | {'evidence_set': reference})
        receipt = c.read_json(receipt_path)
        receipt.pop('publication_id')
        receipt['evidence_set'] = reference
        receipt['publication_id'] = machine.digest(receipt)
        c.write_json(receipt_path, receipt)

        for read in (c.load_evidence_set, runs.verify_publication):
            with self.assertRaisesRegex(c.CampaignError, 'index differs from the retained source'):
                read(root)

    def test_collected_source_rejects_different_raw_bytes_before_reads(self):
        self.collect_original()
        self.raw[0].write_bytes(self.raw[0].read_bytes() + b'\n')
        with self.assertRaisesRegex(c.CampaignError, 'same collected raw inputs'):
            self.process()
        self.assertFalse(self.output.exists())

    def test_collected_source_rejects_changed_original_input(self):
        self.collect_original()
        path = self.source / 'collection/inputs/source/campaign.json'
        path.write_bytes(path.read_bytes() + b'\n')
        with self.assertRaisesRegex(c.CampaignError, 'hash mismatch|changed'):
            self.process()
        self.assertFalse(self.output.exists())

    def test_recorded_producer_inventory_survives_current_dependency_addition(self):
        self.process()
        actual = runs.producer_paths()
        with patch.object(runs, 'producer_paths', return_value={**actual,
                'rebuild/validation/dogfood/future-support.py': self.parent / 'unavailable'}):
            self.assertEqual(runs.verify_publication(self.output)['state'], 'verified')
        # Recorded dependency loss is still rejected, independently of current inventory.
        path = self.output / 'collection/producers/rebuild/validation/dogfood/rehearsal_contract.py'
        path.chmod(0o600); path.write_bytes(path.read_bytes() + b'\n# changed producer\n')
        with self.assertRaises(ValueError):
            runs.verify_publication(self.output)

    def test_later_projection_policy_reads_unchanged_collection_and_rejects_tampering(self):
        import answer_projection
        self.process()
        manifest = c.load_evidence_set(self.output)
        measured = manifest['explanation_evidence']['measured_observations']
        self.assertTrue(any(row['review_meaning_sha256'] for row in measured))
        before = runs.tree_identity(self.output)
        changed_projection = self.parent / 'changed-projection.py'
        changed_projection.write_text('# A later evaluator projection implementation\n')
        with patch.object(answer_projection, '__file__', str(changed_projection)), patch.object(
                answer_projection, 'project', return_value={'later_policy': True}):
            self.assertEqual(c.load_evidence_set(self.output), manifest)
            self.assertEqual(runs.verify_publication(self.output)['state'], 'verified')
            evaluation = c.evaluate_campaign(self.output, self.parent / 'later-policy-evaluation')
            self.assertTrue(evaluation['run_id'])
            self.assertEqual(c.read_json(self.parent / 'later-policy-evaluation/evaluation.json')[
                'candidate_head'], manifest['candidate_head'])
            self.assertEqual(runs.tree_identity(self.output), before)
            # Producer-only hashes remain immutable, even when interpretation changes.
            path = self.output / 'evidence-set.json'
            path.chmod(0o600)
            altered = copy.deepcopy(manifest)
            altered['explanation_evidence']['measured_observations'][0]['review_meaning_sha256'] = '00' * 32
            c.write_json(path, altered)
            with self.assertRaises(c.CampaignError):
                c.load_evidence_set(self.output)

    def test_wrong_candidate_binary_retains_normalization_stops_dependents(self):
        self.binary.write_bytes(b'changed executable')
        result, observed = self.process()
        self.assertEqual(observed, [])
        self.assertEqual(result['collection_state'], 'incomplete')
        self.assertIn('content mismatch', result['blocker']['detail'])
        self.assertEqual(c.read_json(self.output / 'collection/normalization.json')['candidate_head'], '12' * 20)
        for stage in result['dependent_stages'].values():
            self.assertEqual(stage['status'], 'not_run')
            self.assertEqual(stage['invocation_count'], 0)
            self.assertEqual(stage['prerequisite']['reason'], result['blocker'])
        with self.assertRaises(c.CampaignError) as error:
            c.evaluate_campaign(self.output)
        self.assertEqual(error.exception.diagnostic['status'], 'not_run')
        self.assertEqual(runs.verify_publication(self.output)['state'], 'verified')
        publication = self.output / 'collection/publication.json'
        publication.chmod(0o600)
        altered = c.read_json(publication)
        altered['dependent_stages']['evaluation'].update(status='executed', invocation_count=1)
        altered['publication_id'] = machine.digest({k: v for k, v in altered.items() if k != 'publication_id'})
        c.write_json(publication, altered)
        with self.assertRaisesRegex(c.CampaignError, 'incomplete collection cannot supply evidence-set success or dependent stages'):
            runs.verify_publication(self.output)

    def test_source_mutation_during_product_read_rejects_publication(self):
        exporter = fixtures.batch_exporter(self.bundles)

        def mutate(*args):
            self.rejected.write_bytes(b'changed historical diagnostic')
            exporter(*args)
        with self.assertRaisesRegex(c.CampaignError, 'source or collector changed'):
            reprocess(self.source, self.raw, self.output, source_sha256=self.hash,
                rejected=[self.rejected], exporter=mutate, documenter=fixtures.documenter,
                snapshotter=fixtures.snapshotter)
        self.assertFalse(self.output.exists())

    def reject_run_mutation(self, key, changed):
        self.process()
        manifest = c.load_evidence_set(self.output)
        original = c.read_json(self.output / 'collection/run.json')
        (self.output / 'collection/run.json').chmod(0o600)
        altered = copy.deepcopy(original)
        altered[key] = changed
        altered['run_id'] = machine.digest({k: v for k, v in altered.items() if k != 'run_id'})
        c.write_json(self.output / 'collection/run.json', altered)
        manifest['collection_run'].update(run_id=altered['run_id'], sha256=harness.sha256(self.output / 'collection/run.json'))
        with self.assertRaises((ValueError, AssertionError)):
            runs.verify_run(self.output, manifest)

    def test_candidate_rebinding_rejected(self):
        self.reject_run_mutation('candidate_head', '34' * 20)

    def test_collector_tampering_rejected(self):
        self.reject_run_mutation('collector_revision', '56' * 20)

    def test_historical_rejection_omission_rejected(self):
        # Even retained unindexed source diagnostics require explicit references.
        self.reject_run_mutation('rejected_attempts', ['rejected/0'])

    def test_raw_mutation_rejected(self):
        self.process()
        manifest = c.load_evidence_set(self.output)
        raw = next((self.output / 'collection/inputs/raw').glob('*.jsonl'))
        raw.chmod(0o600)
        raw.write_bytes(raw.read_bytes() + b'\n')
        with self.assertRaisesRegex(c.CampaignError, 'retained input/producer changed'):
            runs.verify_run(self.output, manifest)


class CollectionCommandTests(unittest.TestCase):
    def test_first_publication_zip_can_retry_after_interruption_or_verification_failure(self):
        journey = {'journey_id': 'authored', 'project_id': 'fixture-project',
                   'ordered_work_item_ids': ['fixture-work']}
        collected = c.CollectedEvidence(
            campaign={'candidate_binary': sys.executable, 'candidate_head': '0' * 40,
                      'journeys': {'authored': {'runtime_home': 'unused'}}},
            manifest={'candidate_head': '0' * 40, 'campaign_id': 'fixture-campaign', 'artifacts': {},
                      'collection_run': {'run_id': 'fixture'}, 'journey_final_evidence': [journey]},
            data=b'', publication=None)
        with tempfile.TemporaryDirectory() as temporary, patch.object(c, 'read_collected_evidence',
                                                                    return_value=collected):
            root = Path(temporary)
            destination = root / 'first-publications.zip'
            write = zipfile.ZipFile.writestr

            def interrupted(archive, name, data):
                write(archive, name, data)
                self.assertFalse(destination.exists())
                raise SystemExit(143)

            with patch.object(zipfile.ZipFile, 'writestr', interrupted), self.assertRaises(SystemExit):
                first_publications.export(root, destination)
            self.assertEqual(list(root.iterdir()), [])
            with patch.object(zipfile.ZipFile, 'testzip', return_value='corrupt.html'), \
                    self.assertRaisesRegex(c.CampaignError, 'archive did not verify'):
                first_publications.export(root, destination)
            self.assertEqual(list(root.iterdir()), [])

            result = first_publications.export(root, destination)
            published = destination.read_bytes()
            self.assertEqual(result['sha256'], hashlib.sha256(published).hexdigest())
            with zipfile.ZipFile(destination) as archive:
                self.assertIsNone(archive.testzip())
                self.assertEqual(set(archive.namelist()),
                                 {'authored-ko.html', 'authored-en.html', 'index.html', 'first-publications.json'})
            with self.assertRaises(FileExistsError):
                first_publications.export(root, destination)
            self.assertEqual(list(root.iterdir()), [destination])
            self.assertEqual(destination.read_bytes(), published)

    def test_sigterm_keeps_process_receipt_through_both_entrypoints(self):
        driver = """import os, runpy, subprocess, sys, time
from pathlib import Path
from unittest.mock import patch

import collection_runs

entry, fixture, ready, diagnostics, phase = sys.argv[1:6]
sys.argv = [entry, *sys.argv[6:]]
collection_runs.PROCESS_DIAGNOSTICS = Path(diagnostics)

def run_fixture(*args, **kwargs):
    with collection_runs.product_process('fixture', [sys.executable, '-B', fixture, ready, phase], timeout=30):
        raise AssertionError('expected interruption')

original_read = os.read

def read_during_spawn(fd, length):
    if phase == 'spawn' and sys._getframe(1).f_code.co_name == '_execute_child':
        marker = Path(ready).with_suffix('.spawn')
        marker.touch()
        while not marker.with_suffix('.release').exists():
            time.sleep(.005)
    return original_read(fd, length)

target = ('reprocess_collection.reprocess' if Path(entry).name == 'campaign.py'
          else 'campaign.read_collected_evidence')
with patch(target, run_fixture), patch.object(subprocess.os, 'read', read_during_spawn):
    runpy.run_path(entry, run_name='__main__')
"""
        child = """import os, signal, sys
from pathlib import Path

print('stdout before SIGTERM', flush=True)
print('stderr before SIGTERM', file=sys.stderr, flush=True)
ready = Path(sys.argv[1])
if sys.argv[2] == 'cleanup':
    signal.signal(signal.SIGTERM, lambda *_: ready.with_suffix('.term').touch())
staged = ready.with_suffix('.tmp')
staged.write_text(str(os.getpid()))
staged.replace(ready)
while True:
    signal.pause()
"""
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            fixture = root / 'product.py'
            fixture.write_text(child)
            rollouts = root / 'rollouts'
            rollouts.mkdir()
            for index in range(c.BATCH_CAPTURE_COUNT):
                (rollouts / f'{index}.jsonl').touch()
            campaign_args = ['--campaign-root', str(root)]
            cases = {
                'campaign.py': ['reprocess-collection', *campaign_args,
                                '--rollout-directory', str(rollouts), '--source-campaign-sha256', '0' * 64,
                                '--output', str(root / 'publication')],
                'first_publications.py': [*campaign_args, '--archive', str(root / 'publications.zip')],
            }
            executions = [(name, 'wait') for name in cases]
            executions.extend(('campaign.py', phase) for phase in ('spawn', 'cleanup'))
            for name, phase in executions:
                with self.subTest(entrypoint=name, phase=phase):
                    ready = root / f'{name}-{phase}.ready'
                    diagnostics = root / f'{name}-{phase}.diagnostics'
                    source = Path(__file__).resolve().with_name(name)
                    with subprocess.Popen(
                        [sys.executable, '-B', '-c', driver, str(source), str(fixture),
                         str(ready), str(diagnostics), phase, *cases[name]],
                        cwd=source.parent, start_new_session=True,
                    ) as parent:
                        try:
                            deadline = time.monotonic() + 6
                            while not ready.exists() or (phase == 'spawn' and not ready.with_suffix('.spawn').exists()):
                                self.assertIsNone(parent.poll(), 'command exited before the Product read')
                                self.assertLess(time.monotonic(), deadline, 'Product read did not start')
                                time.sleep(.01)
                            parent.terminate()
                            if phase == 'spawn':
                                ready.with_suffix('.release').touch()
                            if phase == 'cleanup':
                                deadline = time.monotonic() + 5
                                while not ready.with_suffix('.term').exists():
                                    self.assertIsNone(parent.poll(), 'parent exited before cleanup')
                                    self.assertLess(time.monotonic(), deadline, 'cleanup did not start')
                                    time.sleep(.005)
                                parent.terminate()
                            self.assertEqual(parent.wait(timeout=5), 128 + signal.SIGTERM)
                            with self.assertRaises(ProcessLookupError):
                                os.kill(int(ready.read_text()), 0)
                        except BaseException:
                            if parent.poll() is None:
                                parent.kill()
                            if ready.exists():
                                try:
                                    os.killpg(int(ready.read_text()), signal.SIGKILL)
                                except ProcessLookupError:
                                    pass
                            raise
                    receipt, = diagnostics.glob('*/process.json')
                    metadata = c.read_json(receipt)
                    self.assertEqual(metadata['stop_cause']['kind'], 'interruption')
                    self.assertEqual(metadata['termination']['number'],
                                     signal.SIGKILL if phase == 'cleanup' else signal.SIGTERM)
                    self.assertTrue(metadata['cleanup']['complete'])
                    self.assertEqual(receipt.with_name('stdout.log').read_bytes(), b'stdout before SIGTERM\n')
                    self.assertEqual(receipt.with_name('stderr.log').read_bytes(), b'stderr before SIGTERM\n')

    def test_cli_observation_confirms_descendant_cleanup_before_reading_streams(self):
        source = """import os, signal, sys, time
from pathlib import Path

ready = Path(__file__).with_suffix('.ready')
mode = sys.argv[-1]
if mode == 'normal':
    print('normal stdout', flush=True)
    raise SystemExit(0)
if mode == 'timeout-exit-zero':
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
if os.fork() == 0:
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
    signal.alarm(12)
    print('descendant stdout', flush=True)
    staged = ready.with_suffix('.tmp')
    staged.write_text(str(os.getpid()))
    staged.replace(ready)
    signal.pause()
    raise SystemExit(0)
while not ready.exists():
    time.sleep(.005)
if mode.startswith('timeout'):
    signal.pause()
"""
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            for mode in ('normal', 'exit', 'timeout', 'timeout-exit-zero'):
                with self.subTest(mode=mode):
                    binary = root / f'cli-{mode}'
                    binary.write_text(f'#!{sys.executable}\n' + source)
                    binary.chmod(0o700)
                    ready = binary.with_suffix('.ready')
                    try:
                        with patch.object(cli_observations, 'COMMAND_TIMEOUT_SECONDS', 1.5):
                            result = cli_observations.run_process(binary, root, root, [mode], root / mode, 1, None)
                        self.assertEqual(result['stdout']['text'],
                                         'normal stdout\n' if mode == 'normal' else 'descendant stdout\n')
                        if mode.startswith('timeout'):
                            self.assertEqual(result['termination']['cleanup'], 'process_group_terminated')
                            self.assertEqual(result['exit_code'], 0 if mode == 'timeout-exit-zero' else None)
                            self.assertEqual(result['outcome'], 'terminated')
                        else:
                            self.assertEqual((result['termination'], result['exit_code']), ('exited', 0))
                            self.assertEqual(result['outcome'], 'succeeded' if mode == 'normal' else 'failed')
                        self.assertTrue(result['cleanup']['complete'])
                        self.assertEqual(bool(result['cleanup']['signals_sent']), mode != 'normal')
                        if mode != 'normal':
                            self.assertFalse(self.descendant_running(int(ready.read_text())))
                        for stream in ('stdout', 'stderr'):
                            result[stream] = cli_observations.project_stream(result[stream], [])
                        cli_observations.validate_process(result, None, [mode])
                    finally:
                        if ready.exists():
                            pid = int(ready.read_text())
                            if self.descendant_running(pid):
                                os.kill(pid, signal.SIGKILL)
            from collection_runs import product_process
            with product_process('forced-cleanup', ['sh', '-c', 'sleep 15 & printf "finished\\n"'], cwd=root) as observed:
                self.assertEqual(observed.metadata['exit_code'], 0)
                self.assertEqual(observed.metadata['outcome'], 'failed')
                self.assertTrue(observed.metadata['cleanup']['signals_sent'])
                self.assertEqual(observed.failure, 'required forced cleanup of the process group')

    def test_same_process_facts_through_capture_and_retained_readers(self):
        import runpy
        import rehearsal
        from rehearsal_contract import validate_processes
        from execution_evidence import command_passed

        validator = runpy.run_path(str(c.ROOT / 'rebuild/scripts/validate'))
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            logs = rehearsal.Processes(root / 'rehearsal', process_timeout=0.2)
            for label, body, outcome in (
                ('clean', 'printf "captured\\n"', 'succeeded'),
                ('nonzero', 'printf "captured\\n"; exit 7', 'failed'),
                ('forced', 'sleep 15 & printf "captured\\n"', 'failed'),
            ):
                with self.subTest(label=label):
                    binary = root / label
                    binary.write_text('#!/bin/sh\n' + body + '\n')
                    binary.chmod(0o700)
                    foreground = validator['run_in_directory'](root / ('gate-' + label), (str(binary),))
                    self.assertEqual(command_passed(foreground), outcome == 'succeeded')
                    self.assertEqual(c.read_json(root / ('gate-' + label) / 'result.json')['outcome'], outcome)
                    cli = cli_observations.run_process(binary, root, root, [], root / ('cli-' + label), 1, None)
                    for name in ('stdout', 'stderr'):
                        cli[name] = cli_observations.project_stream(cli[name], [])
                    cli_observations.validate_process(cli, None, [])
                    self.assertEqual(cli['outcome'], outcome)
                    if outcome == 'succeeded':
                        self.assertEqual(logs.run([binary], cwd=root), b'captured\n')
                    else:
                        with self.assertRaisesRegex(ValueError, 'Product/support process failed'):
                            logs.run([binary], cwd=root)
                    retained = c.read_json(logs.root / 'manifest.json')
                    validate_processes(retained)
                    self.assertEqual(retained[-1]['outcome'], outcome)
                    self.assertEqual(retained[-1]['exit_code'], cli['exit_code'])
                    self.assertEqual(bool(retained[-1]['cleanup']['signals_sent']), label == 'forced')

            with self.assertRaises(subprocess.TimeoutExpired) as timeout:
                logs.run(['sh', '-c', 'printf "before timeout\\n"; sleep 15'], cwd=root)
            self.assertEqual(timeout.exception.stdout, b'before timeout\n')
            retained = c.read_json(logs.root / 'manifest.json')
            validate_processes(retained)
            self.assertEqual((retained[-1]['termination'], retained[-1]['outcome']), ('timeout', 'terminated'))
            self.assertEqual((logs.root / (retained[-1]['identity'] + '.stdout')).read_bytes(), b'before timeout\n')
            for field, error in (('cleanup', 'receipt'), ('outcome', 'outcome')):
                changed = copy.deepcopy(retained)
                if field == 'cleanup':
                    del changed[0][field]
                else:
                    changed[-1][field] = 'succeeded'
                with self.assertRaisesRegex(ValueError, error):
                    validate_processes(changed)

            child = """import json, subprocess, sys, time
request = json.loads(sys.stdin.readline())
print(json.dumps({'jsonrpc': '2.0', 'id': request['id'], 'result': {}}), flush=True)
sys.stdin.read()
if sys.argv[0].endswith('forced'):
    subprocess.Popen(['sleep', '15'])
if sys.argv[0].endswith('timeout'):
    time.sleep(15)
"""
            for mode, outcome in (('clean', 'succeeded'), ('forced', 'failed'), ('timeout', 'terminated')):
                binary = root / ('mcp-' + mode)
                binary.write_text(f'#!{sys.executable}\n' + child)
                binary.chmod(0o700)
                host = rehearsal.Product(binary, root, root, logs, close_timeout=0.3)
                if outcome == 'succeeded':
                    host.close()
                else:
                    with self.assertRaisesRegex(ValueError, 'MCP did not tear down normally'):
                        host.close()
                self.assertNotIn(host, rehearsal.Product.active)
                retained = c.read_json(logs.root / 'manifest.json')
                validate_processes(retained)
                self.assertEqual(retained[-1]['outcome'], outcome)
                self.assertEqual(bool(retained[-1]['cleanup']['signals_sent']), mode != 'clean')

    @staticmethod
    def descendant_running(pid):
        try:
            state = Path(f'/proc/{pid}/stat').read_text().rsplit(')', 1)[1].split()[0]
        except FileNotFoundError:
            return False
        return state not in ('Z', 'X')


class LineageCaptureBoundsTests(unittest.TestCase):
    def test_capture_and_review_metadata_have_separate_limits(self):
        from result_lineage import read_lineage_artifact

        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            (root / 'source').mkdir()
            capture = root / 'source/active.rollout.jsonl'
            with capture.open('wb') as output:
                output.truncate((32 << 20) + 1)
            self.assertEqual(len(read_lineage_artifact(root, 'source/' + capture.name)), (32 << 20) + 1)
            metadata = capture.with_suffix('.json')
            capture.rename(metadata)
            with self.assertRaisesRegex(ValueError, 'oversized review artifact'):
                read_lineage_artifact(root, 'source/' + metadata.name)


def check_collection_reader_regressions():
    suite = unittest.TestSuite([
        CollectionCommandTests('test_first_publication_zip_can_retry_after_interruption_or_verification_failure'),
        CollectionCommandTests('test_sigterm_keeps_process_receipt_through_both_entrypoints'),
        CollectionCommandTests('test_cli_observation_confirms_descendant_cleanup_before_reading_streams'),
        CollectionTests('test_first_publication_zip_remains_bound_to_editions_observed_at_collection'),
        CollectionTests('test_first_publication_archive_keeps_verified_batches_and_journeys'),
        CollectionTests('test_interrupted_product_read_receipt_never_seals_fragments'),
        CollectionTests('test_materialization_rejects_timeout_after_output_and_zero_exit'),
        CollectionTests('test_oversized_read_keeps_local_streams_and_copied_lineage_verifies'),
        CollectionTests('test_interrupted_operation_keeps_local_record_and_propagates_original_error'),
        CollectionTests('test_oversized_read_seals_metadata_when_local_diagnostics_cannot_be_copied'),
        CollectionTests('test_reprocessing_rejects_a_resealed_index_that_disagrees_with_retained_source'),
        CollectionTests('test_current_collection_requires_first_index_and_git_observation_reference'),
        CollectionTests('test_collection_readers_require_one_bound_result_per_prepared_journey_and_work'),
        CollectionTests('test_collection_readers_reject_unsealed_repository_state_members'),
        CollectionTests('test_reader_verifies_each_requested_language_with_unavailable_snapshot_rows'),
    ])
    if not unittest.TextTestRunner().run(suite).wasSuccessful():
        raise AssertionError('collection reader coverage regressions failed')


if __name__ == '__main__':
    unittest.main()
