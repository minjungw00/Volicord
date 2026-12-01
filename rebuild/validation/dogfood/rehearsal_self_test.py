"""Isolated contract controls; never a real Product-backed rehearsal receipt."""
import copy
import json
from pathlib import Path
import unittest

import evidence_purpose as purpose
import rehearsal_contract as contract
import rehearsal  # Import the actual runner and its bounded workflow builders.


from rehearsal_test_support import passed_result


class RepositoryInputTests(unittest.TestCase):
    def test_rehearsal_persists_exact_local_origin_for_qualification_and_clone(self):
        import subprocess
        import tempfile
        from unittest.mock import patch

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            candidate = root / "candidate"
            candidate.mkdir()

            def git(repository, *args):
                return subprocess.check_output(["git", "-C", str(repository), *args],
                    stderr=subprocess.PIPE)

            git(candidate, "init", "-q")
            (candidate / "README.md").write_text("local candidate\n")
            git(candidate, "add", "README.md")
            git(candidate, "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                "commit", "-qm", "baseline")
            harness = rehearsal.c.harness
            revision = harness.git_head(candidate)
            definition = harness.load_definition()
            with patch.object(rehearsal.c, "ROOT", candidate), patch.object(harness, "ROOT", candidate):
                for label, name in (("space", "local origin "), ("newline", "local origin\n"),
                        ("missing", None)):
                    with self.subTest(origin=label):
                        origin = None if name is None else str(root / name)
                        if origin is not None:
                            remote = Path(origin)
                            remote.mkdir()
                            git(remote, "init", "-q", "--bare")
                            git(candidate, "remote", "add", "origin", origin)
                        run = root / label
                        run.mkdir()
                        inputs = rehearsal.repositories(run, revision, rehearsal.Processes(run / "logs"))
                        spec = rehearsal.c.read_json(inputs)["repositories"][0]
                        self.assertEqual(spec["origin"], origin)
                        identity = harness.repository_identity("volicord", spec, definition)
                        self.assertEqual(identity["status"], "passed", identity)
                        checkout = run / "checkout"
                        rehearsal.c.clone_repository(candidate, checkout, revision)
                        rehearsal.c.verify_qualified_checkout(checkout, spec, identity, definition)
                        if origin is not None:
                            for wrong in (origin.rstrip(), None):
                                observed = harness.repository_identity("volicord",
                                    dict(spec, origin=wrong), definition)
                                self.assertIn("configured origin does not match the source repository",
                                    observed["blockers"])
                            git(candidate, "remote", "remove", "origin")


class ProductProcessTests(unittest.TestCase):
    """Real pipe/EOF/exit controls, never candidate rehearsal receipts."""

    def child(self, root, ending):
        script = root / 'stdio-child'
        script.write_text('#!/usr/bin/python3\nimport json, sys, time\n'
            'request = json.loads(sys.stdin.readline())\n'
            'print(json.dumps({"id": request["id"], "result": {}}), flush=True)\n'
            + ending)
        script.chmod(0o700)
        return rehearsal.Product(script, root / 'runtime', root,
            rehearsal.Processes(root / 'processes'), response_timeout=2, close_timeout=2)

    def assert_reaped(self, client):
        import os
        self.assertIsNotNone(client.process.poll())
        with self.assertRaises(ChildProcessError):
            os.waitpid(client.process.pid, os.WNOHANG)
        self.assertNotIn(client, rehearsal.Product.active)

    def test_rpc_timeout_preserves_primary_and_separate_forced_teardown(self):
        import tempfile
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            client = self.child(root, 'sys.stdin.readline()\n'
                'print("analysis still pending", file=sys.stderr, flush=True)\n'
                'time.sleep(60)\n')
            client.response_timeout = 0.05
            client.close_timeout = 0.05
            with self.assertRaisesRegex(ValueError,
                    r'MCP response timed out \(request 2, tools/call repository_analyze, 0.05s limit\)'):
                with rehearsal.product_session(client):
                    client.tool('repository_analyze', {'private_argument': 'must not enter diagnostics'})
            self.assert_reaped(client)
            self.assertEqual(client.logs.teardown_errors, [client.label])
            self.assertLess(client.logs.records[0]['exit_code'], 0)
            failure = (client.logs.root / 'teardown-failures-private.txt').read_text()
            self.assertIn('MCP did not tear down normally', failure)
            self.assertNotIn('private_argument', failure)
            self.assertEqual((client.logs.root / (client.label + '.stderr')).read_bytes(),
                b'analysis still pending\n')
            diagnostic_path = client.logs.root / (client.label + '.request-failure.json')
            original = diagnostic_path.read_bytes()
            diagnostic = json.loads(original)
            self.assertEqual(diagnostic['operation'], 'repository_analyze')
            self.assertEqual(diagnostic['outcome'], 'timeout')
            self.assertEqual(diagnostic['stage'], 'response_wait')
            self.assertIsNone(diagnostic['process_exit_code'])
            self.assertEqual(len(diagnostic['executable_sha256']), 64)
            self.assertNotIn('private_argument', original.decode())
            self.assertNotIn('must not enter diagnostics', original.decode())
            client.close()
            self.assertEqual(len(client.logs.records), 1)

    def test_tool_rejection_survives_a_later_fast_success(self):
        import tempfile
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            client = self.child(root,
                'request = json.loads(sys.stdin.readline())\n'
                'print(json.dumps({"id": request["id"], "result": {"isError": True, "content": "SECRET failure body"}}), flush=True)\n'
                'request = json.loads(sys.stdin.readline())\n'
                'print(json.dumps({"id": request["id"], "result": {"isError": False, "structuredContent": {"ok": True}}}), flush=True)\n'
                'sys.stdin.read()\n')
            with rehearsal.product_session(client):
                with self.assertRaisesRegex(ValueError, 'Product tool rejected'):
                    client.tool('repository_analyze', {'SECRET argument': 'SECRET body'})
                path = client.logs.root / (client.label + '.request-failure.json')
                original = path.read_bytes()
                self.assertEqual(client.first_request_failure['stage'], 'tool_result')
                self.assertEqual(client.first_request_failure['outcome'], 'failed')
                self.assertEqual(client.tool('status', {}), {'ok': True})
                self.assertEqual(path.read_bytes(), original)
                self.assertNotIn('SECRET', original.decode())
            self.assert_reaped(client)
            self.assertEqual(client.logs.records[0]['exit_code'], 0)

    def test_request_diagnostic_write_failure_cannot_mask_timeout(self):
        import tempfile
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            client = self.child(root, 'sys.stdin.readline()\ntime.sleep(60)\n')
            client.response_timeout = client.close_timeout = 0.02
            with self.assertRaisesRegex(ValueError, 'MCP response timed out'):
                with rehearsal.product_session(client):
                    with patch.object(rehearsal.c, 'write_json', side_effect=OSError('private path')):
                        client.tool('repository_analyze', {'secret': 'not retained'})
            self.assert_reaped(client)
            self.assertEqual(client.first_request_failure['outcome'], 'timeout')
            self.assertIn(client.label + ':request_diagnostic_unavailable', client.logs.teardown_errors)

    def test_eof_drains_more_than_pipe_capacity_before_waiting_for_exit(self):
        import tempfile
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            client = self.child(root, 'sys.stdin.read()\n'
                'sys.stdout.write("x" * (512 * 1024))\n'
                'sys.stdout.flush()\n')
            client.close()
            self.assert_reaped(client)
            self.assertEqual(client.logs.records[0]['exit_code'], 0)
            self.assertTrue((client.logs.root / (client.label + '.stdout')).read_bytes()
                .endswith(b'x' * (512 * 1024)))

    def test_operation_error_survives_a_real_nonzero_child_exit(self):
        import tempfile
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            client = self.child(root, 'sys.stdin.read()\nsys.exit(7)\n')
            original = LookupError('original operation failure')
            with self.assertRaises(LookupError) as caught:
                with rehearsal.product_session(client):
                    raise original
            self.assertIs(caught.exception, original)
            self.assert_reaped(client)
            self.assertEqual(client.logs.records[0]['exit_code'], 7)
            self.assertEqual(client.logs.teardown_errors, [client.label])

    def test_nonzero_exit_without_primary_is_still_a_failure(self):
        import tempfile
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            client = self.child(root, 'sys.stdin.read()\nsys.exit(9)\n')
            with self.assertRaisesRegex(ValueError, 'MCP did not tear down normally'):
                with rehearsal.product_session(client):
                    pass
            self.assert_reaped(client)
            self.assertEqual(client.logs.records[0]['exit_code'], 9)
            self.assertEqual(client.logs.teardown_errors, [client.label])

    def test_top_level_cleanup_preserves_primary_failure_kind_and_traceback(self):
        import tempfile
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            client = self.child(root, 'sys.stdin.read()\nsys.exit(7)\n')
            output = root / 'rehearsal'
            def fail_pipeline(*args):
                client.logs = args[-1]
                raise LookupError('original pipeline failure')
            with patch.object(rehearsal.sys, 'argv', ['rehearsal.py',
                    '--candidate-head', 'a' * 40, '--output', str(output), '--bin-dir', str(root)]), \
                    patch.object(rehearsal.c, 'require_current_candidate'), \
                    patch.object(rehearsal.c.harness, 'sha256', return_value='b' * 64), \
                    patch.object(rehearsal, 'pipeline', side_effect=fail_pipeline):
                self.assertEqual(rehearsal.main(), 1)
            self.assert_reaped(client)
            result = json.loads((output / 'result.json').read_text())
            self.assertEqual(result['failure_kind'], 'LookupError')
            self.assertEqual(result['teardown'], 'failed')
            self.assertEqual(result['processes'][0]['exit_code'], 7)
            self.assertIn('LookupError: original pipeline failure', (output / 'failure.txt').read_text())
            self.assertIn('MCP did not tear down normally',
                (output / 'processes/teardown-failures-private.txt').read_text())

    def test_repeated_signal_during_owned_cleanup_preserves_result(self):
        import os
        import signal
        import subprocess
        import sys
        import tempfile
        import time

        worker = """#!/usr/bin/python3
import json, os, signal, sys
from pathlib import Path
root = Path.cwd()
signal.signal(signal.SIGTERM, lambda *_: (root / "term").touch())
if len(sys.argv) == 1:
    request = json.loads(sys.stdin.readline())
    print(json.dumps({"id": request["id"], "result": {}}), flush=True)
(root / "pid").write_text(str(os.getpid()) + "\\n")
while True:
    signal.pause()
"""
        driver = """
from pathlib import Path
import signal
import sys
sys.path.insert(0, sys.argv[1])
import rehearsal
root, mode = Path(sys.argv[2]), sys.argv[3]
def pipeline(_output, _candidate, binary, logs):
    if mode == "command":
        logs.run([sys.executable, str(root / "volicord-mcp"), "command"], cwd=root)
    else:
        client = rehearsal.Product(binary.with_name("volicord-mcp"), root / "runtime", root, logs,
                                  close_timeout=0.02)
        with rehearsal.product_session(client):
            (root / "armed").touch()
            signal.pause()
rehearsal.pipeline = pipeline
rehearsal.c.require_current_candidate = lambda _head: None
sys.argv = ["rehearsal.py", "--candidate-head", "a" * 40, "--bin-dir", str(root),
            "--output", str(root / "rehearsal")]
raise SystemExit(rehearsal.main())
"""

        def wait_file(path, parent, *, content=False):
            deadline = time.monotonic() + 10
            while not path.is_file() or (content and not path.read_text().endswith("\n")):
                self.assertIsNone(parent.poll())
                self.assertLess(time.monotonic(), deadline, path.name)
                time.sleep(0.005)

        for mode, followup in (('command', signal.SIGTERM), ('command', signal.SIGALRM),
                               ('mcp', signal.SIGINT)):
            with self.subTest(mode=mode, followup=followup), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                binary = root / 'volicord-mcp'
                binary.write_text(worker)
                binary.chmod(0o700)
                (root / 'volicord').touch()
                (root / 'volicord-viewer').touch()
                argv = [sys.executable, '-B', '-c', driver, str(Path(__file__).resolve().parent), str(root), mode]
                with subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as parent:
                    pid = None
                    try:
                        wait_file(root / 'pid', parent, content=True)
                        pid = int((root / 'pid').read_text())
                        if mode == 'mcp':
                            wait_file(root / 'armed', parent)
                        parent.send_signal(signal.SIGTERM)
                        wait_file(root / 'term', parent)
                        parent.send_signal(followup)
                        _, stderr = parent.communicate(timeout=8)
                        self.assertEqual(parent.returncode, 1, stderr.decode())
                        with self.assertRaises(ProcessLookupError):
                            os.kill(pid, 0)
                        pid = None
                    finally:
                        if parent.poll() is None:
                            parent.kill()
                        if pid is not None:
                            try:
                                os.killpg(pid, signal.SIGKILL)
                            except ProcessLookupError:
                                pass
                output = root / 'rehearsal'
                result = json.loads((output / 'result.json').read_bytes())
                retained = json.loads((output / 'processes/manifest.json').read_bytes())
                contract.validate_processes(retained)
                self.assertEqual(result['processes'], retained)
                self.assertEqual(result['status'], 'failed')
                self.assertEqual(result['failure_kind'], 'TerminationSignal')
                self.assertEqual(result['teardown'], 'failed' if mode == 'mcp' else 'completed')
                receipt, = retained
                self.assertEqual((receipt['termination'], receipt['outcome']), ('interrupted', 'terminated'))
                self.assertEqual(receipt['cleanup'], {'complete': True, 'signals_sent': [15, 9], 'error_kinds': []})


class TerminalPublicationTests(unittest.TestCase):
    def test_atomic_publication_and_interruptions_keep_a_readable_terminal_verdict(self):
        import os
        import signal
        import sys
        import tempfile
        from unittest.mock import patch

        candidate = 'a' * 40
        sync, replace, atomic = os.fsync, os.replace, rehearsal.c.atomic_write_bytes
        cases = (
            ('normal', False, 0, 'passed', None),
            ('before-replace', False, 1, 'failed', 'TerminationSignal'),
            ('after-replace', False, 0, 'passed', None),
            ('before-replace', True, 1, 'failed', 'LookupError'),
            ('after-replace', True, 1, 'failed', 'LookupError'),
            ('diagnostic-io', True, 1, 'failed', 'LookupError'),
            ('terminal-io', True, None, None, None),
            ('invalid-pipeline', False, 1, 'failed', 'ResultContractError'),
            ('malformed-pipeline', False, 1, 'failed', 'ResultContractError'),
        )
        for fault, primary_failed, code, verdict, failure_kind in cases:
            with self.subTest(fault=fault, primary_failed=primary_failed), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                output = root / 'rehearsal'
                destination = output / 'result.json'
                signalled = False

                def pipeline(_output, _candidate, _binary, logs):
                    logs.run([sys.executable, '-c', 'print("captured process")'])
                    if primary_failed:
                        raise LookupError('first pipeline failure')
                    positive = passed_result(candidate)
                    logs.records.extend(positive['processes'])
                    if fault == 'invalid-pipeline':
                        positive['pipeline']['expected_inner_verdict'] = 'qualified'
                    elif fault == 'malformed-pipeline':
                        positive['pipeline']['temporal_evidence'] = {}
                    return positive['pipeline']

                def signal_during_sync(descriptor):
                    nonlocal signalled
                    sync(descriptor)
                    if fault == 'terminal-io':
                        raise OSError('terminal result storage failure')
                    if not signalled:
                        signalled = True
                        os.kill(os.getpid(), signal.SIGTERM)

                def replace_then_signal(source, target):
                    nonlocal signalled
                    replace(source, target)
                    if Path(target) == destination and fault == 'after-replace':
                        signalled = True
                        os.kill(os.getpid(), signal.SIGTERM)

                def write(path, body, **options):
                    if fault == 'diagnostic-io' and path.name == 'failure.txt':
                        raise OSError('private diagnostic storage failure')
                    if path == destination and fault in ('before-replace', 'terminal-io'):
                        with patch.object(os, 'fsync', side_effect=signal_during_sync):
                            return atomic(path, body, **options)
                    return atomic(path, body, **options)

                with patch.object(rehearsal.sys, 'argv', ['rehearsal.py', '--candidate-head', candidate,
                        '--bin-dir', str(root), '--output', str(output)]), \
                        patch.object(rehearsal.c, 'require_current_candidate'), \
                        patch.object(rehearsal.c.harness, 'sha256', return_value='b' * 64), \
                        patch.object(rehearsal, 'pipeline', side_effect=pipeline), \
                        patch.object(rehearsal.c, 'atomic_write_bytes', side_effect=write), \
                        patch.object(os, 'replace', side_effect=replace_then_signal):
                    if fault == 'terminal-io':
                        with self.assertRaisesRegex(OSError, 'terminal result storage failure'):
                            rehearsal.main()
                    else:
                        self.assertEqual(rehearsal.main(), code)
                self.assertFalse(list(output.glob('.result.json.*')))
                manifest = json.loads((output / 'processes/manifest.json').read_bytes())
                contract.validate_processes(manifest, require_success=False)
                if fault == 'terminal-io':
                    self.assertEqual(contract.gate_evidence.read_artifact(destination).error, 'missing_result')
                else:
                    retained = contract.gate_evidence.read_artifact(destination)
                    self.assertIsNone(retained.error)
                    self.assertEqual(retained.sha256, contract.gate_evidence.evidence_sha256(retained.value))
                    self.assertEqual(retained.value['status'], verdict)
                    self.assertEqual(retained.value.get('failure_kind'), failure_kind)
                    self.assertEqual(retained.value['processes'][:len(manifest)], manifest)
                    contract.validate_retained_result(retained.value, candidate, contract.identities())
                if primary_failed and fault != 'diagnostic-io':
                    self.assertIn('LookupError: first pipeline failure', (output / 'failure.txt').read_text())
                if fault in ('before-replace', 'after-replace'):
                    self.assertTrue(signalled)


class ObservationFailureTests(unittest.TestCase):
    def test_rejected_observation_is_retained_before_teardown_and_stops_the_session(self):
        import tempfile
        from unittest.mock import Mock, patch
        from resource_coverage_self_test import observation
        cases = {'gap': 'incomplete: partial', 'not_observed': 'incomplete: not_observed',
            'measured': 'past observation admission', 'child_failed': 'authored child failed',
            'missing': 'no resource evidence', 'wrong_candidate': 'invalid resource evidence',
            'wrong_runtime': 'observed Runtime/repository binding mismatch',
            'wrong_executable': 'executable path mismatch',
            'wrong_purpose': 'purpose or cadence mismatch', 'wrong_cadence': 'purpose or cadence mismatch'}
        for kind, error_text in cases.items():
            with self.subTest(kind=kind), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                runtime = root / 'runtime'; runtime.mkdir()
                (root / 'task.txt').write_text('Authored observation boundary control.')
                value = observation(0 if kind == 'not_observed' else 1,
                    candidate=('d' if kind == 'wrong_candidate' else 'a') * 64,
                    purpose=purpose.NATURALISTIC if kind == 'wrong_purpose' else purpose.REHEARSAL)
                runtime_binding = ('e' * 64 if kind == 'wrong_runtime'
                    else rehearsal.resource_observer.path_binding(runtime))
                value['runtimes'][0]['runtime_binding'] = runtime_binding
                for tick in value['ticks']:
                    tick['runtimes'][0]['runtime_binding'] = runtime_binding
                for instance in value['instances']:
                    instance['identity'].update(runtime_binding=runtime_binding,
                        cwd_binding=rehearsal.resource_observer.path_binding(root),
                        executable_path='/wrong/executable' if kind == 'wrong_executable'
                            else str(root / 'volicord-mcp'))
                if kind != 'wrong_cadence':
                    value['interval_ns'] *= 5; value['duration_ns'] *= 5
                    for tick in value['ticks']: tick['elapsed_ns'] *= 5
                    for instance in value['instances']:
                        for sample in instance['samples']: sample['elapsed_ns'] *= 5
                if kind == 'gap':
                    value['ticks'][1]['errors'] = ['gap']
                    value['measurement']['measurement_errors'] = ['gap']
                    value['status'] = 'partial'
                elif kind == 'not_observed':
                    value['status'] = 'not_observed'
                    value['measurement']['measurement_errors'] = ['unknown_coverage']
                rehearsal.resource_observer.validate(value)
                artifacts = {'volicord-mcp': {'sha256': 'a' * 64, 'path': str(root / 'volicord-mcp')}}
                prepared = {'candidate_artifacts': artifacts,
                    'works': {rehearsal.c.work_key('volicord', 'A'): {
                        'repository_path': str(root), 'runtime_home': str(runtime),
                        'operator_task_artifacts': {'start': {'path': 'task.txt'}}}}}
                def execute(argv, **kwargs):
                    if argv[0] != rehearsal.sys.executable:
                        return b'{"hookSpecificOutput":{"additionalContext":"authored fixture"}}'
                    if kind != 'missing':
                        output = root / 'candidate-resource-observation'; output.mkdir()
                        rehearsal.c.write_json(output / 'resource.json', value)
                    if kind == 'child_failed': raise ValueError('authored child failed')
                    return b'authored observer support'
                logs = Mock(); logs.run.side_effect = execute
                client = Mock(); client.tool.side_effect = RuntimeError('past observation admission')
                expected = RuntimeError if kind == 'measured' else ValueError
                with patch.object(rehearsal.c, 'load_campaign', return_value=prepared), \
                        patch.object(rehearsal.c.harness, 'current_session_slots', return_value=[('volicord', 'A', 'start')]), \
                        patch.object(rehearsal, 'Product', return_value=client), \
                        patch.object(rehearsal.c, 'record_resources') as record:
                    with self.assertRaises(expected) as caught:
                        rehearsal.run_sessions(root, root, root / 'volicord', logs)
                    self.assertIn(error_text, str(caught.exception))
                    record.assert_not_called()
                self.assertEqual(logs.run.call_args_list[1].args[0], [
                    rehearsal.sys.executable, '-B', Path(rehearsal.resource_observer.__file__).resolve(),
                    'attach', '--binary', artifacts['volicord-mcp']['path'], '--runtime', runtime,
                    '--output', root / 'candidate-resource-observation', '--duration-seconds', '1',
                    '--interval-ms', '250', '--evidence-purpose', purpose.REHEARSAL])
                if kind == 'missing':
                    self.assertFalse((root / 'actual-resource.json').exists())
                else:
                    self.assertEqual(json.loads((root / 'actual-resource.json').read_text()), value)
                client.close.assert_called_once_with()
                if kind == 'measured':
                    client.tool.assert_called_once_with('project_resolve', {'repository': str(root)})
                else:
                    client.tool.assert_not_called()


class ByteOversizeTests(unittest.TestCase):
    def test_byte_control_exceeds_current_capacity_without_exceeding_characters(self):
        import retention_support
        response = {'generator': {'host': 'Authored support', 'model': None},
            'paragraphs': [{'question': question, 'text': '직접 작성한 한도 검사',
                'evidence_keys': ['goal'], 'citations': []}
                for question in ('purpose', 'reported_change', 'expected_effect', 'verification', 'next_step')]}
        original = copy.deepcopy(response)
        for capacity in (16384, 25000, 32768, 40960, 49152):
            with self.subTest(capacity=capacity):
                plan = {'retention_budget': {'response_byte_capacity': capacity}}
                oversized = retention_support.byte_oversize_response(plan, response)
                # Independent UTF-8/JSON arithmetic, including the exact excess.
                encoded = json.dumps(oversized, ensure_ascii=False, separators=(',', ':')).encode()
                self.assertEqual(len(encoded), capacity + 1)
                self.assertTrue(all(len(p['text']) <= 16384 for p in oversized['paragraphs']))
                self.assertEqual(oversized['paragraphs'][1:], original['paragraphs'][1:])
                self.assertEqual(oversized['paragraphs'][0]['evidence_keys'], ['goal'])
                self.assertEqual(oversized['generator'], original['generator'])
                self.assertEqual(response, original)

    def test_byte_control_rejects_a_fixture_that_cannot_isolate_the_byte_boundary(self):
        import retention_support
        for text, capacity in [('already beyond capacity', 10), ('x' * 16384, 32768)]:
            with self.subTest(capacity=capacity), self.assertRaises(ValueError):
                retention_support.byte_oversize_response(
                    {'retention_budget': {'response_byte_capacity': capacity}},
                    {'paragraphs': [{'text': text}]})

    def test_byte_control_spreads_padding_when_the_first_paragraph_is_already_filled(self):
        import retention_support
        for first_text in ('x' * 2700, 'x' * 16384):
            response = {'paragraphs': [{'text': first_text, 'evidence_keys': ['goal']},
                {'text': 'Keep the second claim.', 'evidence_keys': ['result']}]}
            original = copy.deepcopy(response)
            oversized = retention_support.byte_oversize_response(
                {'retention_budget': {'response_byte_capacity': 49152}}, response)
            encoded = json.dumps(oversized, ensure_ascii=False, separators=(',', ':')).encode()
            self.assertEqual(len(encoded), 49153)
            self.assertEqual(response, original)
            self.assertEqual(len(oversized['paragraphs']), len(original['paragraphs']))
            self.assertNotEqual(oversized['paragraphs'][1]['text'], original['paragraphs'][1]['text'])
            for paragraph, before in zip(oversized['paragraphs'], original['paragraphs']):
                self.assertLessEqual(len(paragraph['text']), 16384)
                self.assertTrue(paragraph['text'].startswith(before['text']))
                self.assertEqual(paragraph['evidence_keys'], before['evidence_keys'])


class ContractTests(unittest.TestCase):
    def test_portable_temporal_errors_use_actual_emitter_and_closed_consumer(self):
        import tempfile
        original = passed_result()
        contract.validate_result(original, 'a' * 40)
        for name, errors in (
                ('post_correction_old_revision', [contract.GOAL_BASIS_ERROR]),
                ('future_correction_scope', [contract.GOAL_BASIS_ERROR]),
                ('missing_temporal_evidence_with_violation', [contract.NEXT_ACTION_ERROR]),
                ('missing_temporal_evidence', [])):
            with tempfile.TemporaryDirectory() as directory:
                basis = {'observations': [{'status': contract.TEMPORAL_CONTROLS[name][2],
                    'goal_basis': {'revision': 2}, 'errors': errors}]}
                emitted = rehearsal.control_evidence(Path(directory), name, 'shared_answer_integrity',
                    contract.TEMPORAL_CONTROLS[name][2], 'naturalistic_observation', basis,
                    [{'bytes': 1, 'sha256': '1' * 64}])
                self.assertEqual(emitted['error_classes'], errors)
                contract.validate_control_error_classes(name, emitted['error_classes'])
        for errors in (['generated goal revision basis'], ['private body /home/secret'],
                ['unknown'], [contract.NEXT_ACTION_ERROR], [],
                [contract.GOAL_BASIS_ERROR] * 3, [contract.GOAL_BASIS_ERROR, contract.NEXT_ACTION_ERROR]):
            value = copy.deepcopy(original)
            value['pipeline']['temporal_evidence']['outcomes']['post_correction_old_revision']['error_classes'] = errors
            value['result_id'] = contract.digest({k: v for k, v in value.items() if k != 'result_id'})
            with self.subTest(errors=errors), self.assertRaises(ValueError):
                contract.validate_result(value, 'a' * 40)
            if errors == [contract.GOAL_BASIS_ERROR] * 3:
                # The emitter deliberately deduplicates observation errors;
                # this mutation targets the closed portable field itself.
                continue
            with tempfile.TemporaryDirectory() as directory:
                basis = {'observations': [{'errors': errors}]}
                with self.assertRaises(ValueError):
                    rehearsal.control_evidence(Path(directory), 'post_correction_old_revision',
                        'shared_answer_integrity', 'confirmed_violation', 'naturalistic_observation', basis, [])
                self.assertEqual(list(Path(directory).iterdir()), [])

    def test_temporal_receipt_accepts_missing_before_recording_without_reviving_old_content(self):
        value = passed_result()
        temporal = value['pipeline']['temporal_evidence']
        for life in temporal['regeneration']['lifecycles']:
            if life['publication_role'] == 'historical':
                life['before_state'] = 'missing'
        outcome = temporal['outcomes']['historical_explanation_regeneration']
        outcome['basis_sha256'] = contract.digest({'lifecycles': temporal['regeneration']['lifecycles']})
        contract.validate_temporal(temporal, value['processes'])
        for mutation in ('unknown_before', 'missing_after', 'missing_final_before'):
            wrong = copy.deepcopy(temporal)
            lives = wrong['regeneration']['lifecycles']
            if mutation == 'unknown_before': lives[0]['before_state'] = 'invented'
            elif mutation == 'missing_after': lives[0]['after_state'] = 'missing'
            else:
                next(life for life in lives if life['publication_role'] == 'final')['before_state'] = 'missing'
            wrong['outcomes']['historical_explanation_regeneration']['basis_sha256'] = contract.digest({'lifecycles': lives})
            with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                contract.validate_temporal(wrong, value['processes'])

    def test_copied_partial_lifecycle_preserves_facts_without_semantic_promotion(self):
        import tempfile
        from unittest.mock import patch
        import explanation_evidence_self_test as fixtures
        import review_explanations
        actual = fixtures.lifecycle
        def partial(*args, **kwargs):
            preparation, response, record, after = actual(*args, **kwargs)
            after['selected_work']['answers']['unrecognized_support_metadata'] = {'scope': 'fixture'}
            return preparation, response, record, after
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            rehearsal.c.write_json(rehearsal.c.inventory_path(root), rehearsal.c.load_inventory(root))
            with patch.object(fixtures, 'lifecycle', side_effect=partial):
                source = fixtures.publish_fixture(root)
            data, _ = review_explanations.project(root, source / 'preparation.json', evidence_set_sha256='a' * 64)
            value = review_explanations.validate(data)
            self.assertFalse(value['semantic_complete'])
            self.assertTrue(value['stages']['after']['value']['omissions'])
            target = root / 'copied-lifecycle.json'; target.write_bytes(data)
            entry = {'path': target.name}
            goal = rehearsal.rehearsal_support.goal_evidence(value['stages']['plan']['value']['value']['plan'])
            life = {**value['publication'], 'stages': value['private_artifacts'],
                'goal_revision': goal['revision'], 'goal_sources': goal['sources']}
            self.assertEqual(rehearsal.copied_lifecycle_binding(root, entry, life),
                rehearsal.explanation_evidence.binding(data))
            for mutation in ('classification', 'private_bytes', 'revision', 'sources'):
                wrong = copy.deepcopy(life)
                if mutation == 'classification': wrong['selected_identity'] = '0' * 32
                elif mutation == 'private_bytes': wrong['stages']['after']['sha256'] = '0' * 64
                elif mutation == 'revision': wrong['goal_revision'] += 1
                else: wrong['goal_sources'] = ['0' * 32]
                with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                    rehearsal.copied_lifecycle_binding(root, entry, wrong)
            for mutation in ('false_completeness', 'missing_locator'):
                wrong = copy.deepcopy(value)
                if mutation == 'false_completeness': wrong['semantic_complete'] = True
                else: wrong['readback_subject_locators']['after'] = []
                target.write_bytes(rehearsal.review.encoded(wrong))
                with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                    rehearsal.copied_lifecycle_binding(root, entry, life)
            target.write_bytes(data)
            self.assertFalse(review_explanations.validate(target.read_bytes())['semantic_complete'])

    def test_collection_support_rejects_rehashed_omission_and_false_execution(self):
        for mutation in ('missing', 'labels_only', 'not_run', 'drop_check', 'different_test', 'no_process', 'wrong_output'):
            value = passed_result()
            support = value['pipeline']['collection_support']
            if mutation == 'missing': value['pipeline'].pop('collection_support')
            elif mutation == 'labels_only': support['result']['checks'] = dict.fromkeys(contract.COLLECTION_CONTROLS, 'passed')
            elif mutation == 'not_run': support['result']['checks'][0].update(tests_run=0, status='not_run')
            elif mutation == 'drop_check': support['result']['checks'].pop()
            elif mutation == 'different_test': support['result']['checks'][0]['test_name'] = 'unrelated_test'
            elif mutation == 'no_process': support['process_identity'] = 'not-executed'
            else: value['processes'][-1]['stdout']['sha256'] = '0' * 64
            if mutation != 'missing':
                support['result']['result_id'] = contract.digest({k: v for k, v in support['result'].items() if k != 'result_id'})
            value['result_id'] = contract.digest({k: v for k, v in value.items() if k != 'result_id'})
            with self.subTest(mutation=mutation), self.assertRaises((ValueError, TypeError, KeyError)):
                contract.validate_result(value, 'a' * 40)

    def test_latest_work_control_cannot_be_deleted_from_rehashed_receipt(self):
        value = passed_result()
        support = value['pipeline']['collection_support']['result']
        name = 'latest_work_raw_transition_reaches_campaign_and_machine_consumers'
        support['checks'] = [check for check in support['checks'] if check['id'] != name]
        support['result_id'] = contract.digest({k: v for k, v in support.items() if k != 'result_id'})
        value['result_id'] = contract.digest({k: v for k, v in value.items() if k != 'result_id'})
        with self.assertRaises(ValueError):
            contract.validate_result(value, 'a' * 40)

    def test_authored_transport_retains_supported_request_coordinates(self):
        # A maintained fake capture tests transport only, never Product behavior.
        from answer_observations_self_test import AnswerTests
        fixture = AnswerTests()
        fixture.setUp()
        try:
            path = fixture.root / fixture.descriptor['evidence']['captures']['work']['file']
            capture = rehearsal.codex_events.load_codex_capture(path)
            events = [json.loads(line) for line in path.read_text().splitlines()]
            activation = next(e['payload']['content'][0]['text'] for e in events
                if e['payload'].get('role') == 'developer')
            call = capture.calls('context_record')[0]
            target = fixture.root / 'authored-transport.jsonl'
            rehearsal.authored_capture(target, capture.cwd, '0' * 40, capture.session_id,
                'Explicitly fake transport support.', activation,
                [('context_record', call.arguments, call.result, 1,
                    '2026-10-03T00:00:00+00:00', '2026-10-03T00:00:01+00:00')])
            normalized = rehearsal.codex_events.load_codex_capture(target)
            result = normalized.calls('context_record')[0]
            self.assertEqual(normalized.observed_metadata['mcp_invocations'][result.call_id], 4)
            self.assertEqual(result.completion_sequence, 5)
        finally:
            fixture.doCleanups()

    def test_actual_child_timeout_is_reaped_and_streams_retained(self):
        import os
        import subprocess
        import sys
        import tempfile
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as directory:
            processes = rehearsal.Processes(Path(directory) / 'processes', process_timeout=0.05)
            children = []
            spawn = subprocess.Popen
            def observed_spawn(*args, **kwargs):
                child = spawn(*args, **kwargs)
                children.append(child)
                return child
            with patch.object(rehearsal.subprocess, 'Popen', side_effect=observed_spawn):
                with self.assertRaises(subprocess.TimeoutExpired):
                    processes.run([sys.executable, '-c', 'import time; time.sleep(60)'])
            self.assertEqual(len(children), 1)
            self.assertIsNotNone(children[0].poll())
            with self.assertRaises(ChildProcessError): os.waitpid(children[0].pid, os.WNOHANG)
            self.assertEqual(processes.records[0]['termination'], 'timeout')
            self.assertEqual(processes.records[0]['outcome'], 'terminated')
            self.assertTrue(processes.records[0]['cleanup']['complete'])
            self.assertLess(processes.records[0]['exit_code'], 0)
            for name in ('stdout', 'stderr'):
                body = (processes.root / ('process-0000.' + name)).read_bytes()
                self.assertEqual(processes.records[0][name], rehearsal.explanation_evidence.binding(body))

    def test_independent_contract_matches_maintained_inputs(self):
        fixture = json.loads(contract.FIXTURE.read_bytes())
        self.assertEqual(fixture['expected_inner']['replacement_qualification'], contract.EXPECTED_INNER)
        self.assertEqual(tuple(fixture['controls']), contract.CONTROLS)
        self.assertEqual(json.loads(Path(__file__).with_name('evaluation.json').read_bytes())['qualification_policy']['campaign_topology'], contract.TOPOLOGY)

    def test_support_memory_and_obligations_use_the_same_purpose(self):
        import campaign
        import resource_observer
        artifacts = {"volicord-mcp": {"sha256": "a" * 64}}
        memory = resource_observer.initial(artifacts, purpose=purpose.REHEARSAL)
        obligations = campaign.live_evidence_obligations(artifacts, memory)
        self.assertEqual(obligations["naturalistic_resource"], memory)
        self.assertEqual(memory["process_ownership"], "test_support_owned_candidate_process")
        resource_observer.validate(memory, "a" * 64)

    def test_authored_provenance_cannot_lose_its_purpose(self):
        from types import SimpleNamespace
        for metadata in ({}, {"evidence_purpose": purpose.NATURALISTIC}):
            capture = SimpleNamespace(observed_metadata={"session_meta": {
                "source": "self_authored_test_support", "source_metadata": metadata}})
            with self.assertRaises(ValueError):
                purpose.capture_purpose(capture)

    def test_closed_purpose_and_no_measured_approval(self):
        for value in (None, "support", "vscode"):
            with self.assertRaises(ValueError):
                purpose.validate(value)
        with self.assertRaises(ValueError):
            purpose.require_measured({"evidence_purpose": purpose.REHEARSAL})
        with self.assertRaises(ValueError):
            purpose.require_same({"evidence_purpose": purpose.REHEARSAL}, {"evidence_purpose": purpose.NATURALISTIC})

    def test_passed_claim_requires_pipeline_execution_and_inner_limits(self):
        original = passed_result()
        contract.validate_result(original, "a" * 40)
        for mutation in ("candidate", "fixture", "producer", "processes", "exit", "signal", "inner", "human", "samples", "controls", "approval", "teardown", "purpose", "binary", "raw"):
            value = copy.deepcopy(original)
            if mutation == "candidate": value["candidate_head"] = "0" * 40
            elif mutation == "fixture": value["fixture_sha256"] = "0" * 64
            elif mutation == "producer": value["producer_sha256"]["rehearsal.py"] = "0" * 64
            elif mutation == "processes": value["processes"] = []
            elif mutation == "exit": value["processes"][0]["exit_code"] = 1
            elif mutation == "signal": value["processes"][0]["termination"] = "signal"
            elif mutation == "inner": value["pipeline"]["expected_inner_verdict"] = "qualified"
            elif mutation == "human": value["pipeline"]["human_observations"] = "passed"
            elif mutation == "samples": value["pipeline"]["resource_sample_count"] = 0
            elif mutation == "controls": value["pipeline"]["controls"].popitem()
            elif mutation == "approval": value["operator_approval"] = "approved"
            elif mutation == "teardown": value["teardown"] = "pending"
            elif mutation == "binary": value["executables"]["volicord-mcp"] = "0" * 64
            elif mutation == "raw": value["raw_source_body"] = "private source must stay local"
            elif mutation == "purpose": value["evidence_purpose"] = purpose.NATURALISTIC
            value["result_id"] = contract.digest({k: v for k, v in value.items() if k != "result_id"})
            with self.subTest(mutation=mutation), self.assertRaises(ValueError):
                contract.validate_result(value, "a" * 40)

    def test_rehashed_boundary_claims_require_actual_semantic_and_process_evidence(self):
        original=passed_result()
        for mutation in ('missing','labels_only','missing_process','missing_stage','old_limit','locale','oversize_success',
                'few_sources','wrong_cli','hide_shadow','host_claim','active_gap_as_measured','gone_as_eof','zero_as_measured','no_identity','changed_output',
                'sequential_deadline','sequential_interrupted','sequential_active','sequential_gap','active_stop_as_elapsed'):
            value=copy.deepcopy(original); boundary=value['pipeline']['boundary_evidence']
            if mutation=='missing': value['pipeline'].pop('boundary_evidence')
            elif mutation=='labels_only': value['pipeline']['boundary_evidence']=dict.fromkeys(contract.BOUNDARY_CONTROLS,'passed')
            elif mutation=='missing_process': boundary['retention']['process']='missing-process'
            elif mutation=='missing_stage': boundary['retention']['result']['lifecycles'][0]['stages'].pop('record')
            elif mutation=='old_limit': boundary['retention']['result']['lifecycles'][0]['retained_bytes']=16000
            elif mutation=='locale': boundary['retention']['result']['lifecycles'][0]['language']='ko'
            elif mutation=='oversize_success': boundary['retention']['result']['oversize']['exit_code']=0
            elif mutation=='few_sources': boundary['retention']['result']['lifecycles'][0]['source_count']=3
            elif mutation=='wrong_cli': boundary['launch']['routes'][0]['cli_sha256']='0'*64
            elif mutation=='hide_shadow': boundary['launch']['routes'][1]['bare_matches_candidate']=True
            elif mutation=='host_claim': boundary['launch']['actual_host_proof']='passed'
            elif mutation=='active_gap_as_measured': boundary['resource']['result']['results']['missing_expected']['status']='measured'
            elif mutation=='gone_as_eof': boundary['resource']['result']['results']['abrupt_exit']['lifecycles']=['stopped']
            elif mutation=='zero_as_measured': boundary['resource']['result']['results']['zero_expected_samples']['status']='measured'
            elif mutation=='no_identity': boundary['resource']['identity_controls'].pop('pid_reuse')
            elif mutation=='changed_output': boundary['retention']['output']['sha256']='0'*64
            elif mutation=='sequential_deadline': boundary['resource']['result']['results']['sequential_eof']['termination']='duration_elapsed'
            elif mutation=='sequential_interrupted': boundary['resource']['result']['results']['sequential_eof']['termination']='interrupted'
            elif mutation=='sequential_active': boundary['resource']['result']['results']['sequential_eof']['lifecycles'][-1]='running_at_detach'
            elif mutation=='sequential_gap': boundary['resource']['result']['results']['sequential_eof']['status']='partial'
            elif mutation=='active_stop_as_elapsed': boundary['resource']['result']['results']['stop_during_active']['termination']='duration_elapsed'
            value['result_id']=contract.digest({k:v for k,v in value.items() if k!='result_id'})
            with self.subTest(mutation=mutation),self.assertRaises((ValueError,TypeError,KeyError)):
                contract.validate_result(value,'a'*40)

    def test_partial_sampling_requires_independently_checked_primitives_after_rehash(self):
        from unittest.mock import patch
        import resource_observer
        original = passed_result()
        # Portable verification has no dependency on rerunning the resource
        # validator or trusting the generator's declared rejection.
        with patch.object(resource_observer, 'validate', side_effect=AssertionError('observer oracle reused')):
            contract.validate_result(original, 'a' * 40)
            for mutation in ('missing','label_only','no_samples','other_instance_sample','other_reference',
                    'wrong_instance','wrong_tick','passed','wrong_reason','missing_restoration','derived_peak'):
                value = copy.deepcopy(original)
                results = value['pipeline']['boundary_evidence']['resource']['result']['results']
                control = results['partial_process_sampling']
                if mutation == 'missing': results.pop('partial_process_sampling')
                elif mutation == 'label_only': results['partial_process_sampling'] = 'passed'
                elif mutation == 'no_samples': control['original']['instances'][0]['samples'] = []
                elif mutation == 'other_instance_sample':
                    control['mutated']['instances'][0]['samples'].insert(1,
                        copy.deepcopy(control['mutated']['instances'][1]['samples'][1]))
                elif mutation == 'other_reference':
                    control['mutated']['ticks'][1]['runtimes'][0]['sampled'] = [control['omitted_instance_id']]
                elif mutation == 'wrong_instance': control['omitted_instance_id'] = control['original']['instances'][1]['identity']['instance_id']
                elif mutation == 'wrong_tick': control['tick_index'] = 2
                elif mutation == 'passed': control['status'] = 'passed'
                elif mutation == 'wrong_reason': control['rejection'] = 'sample timing outside tick'
                elif mutation == 'missing_restoration': control.pop('restored_sha256')
                elif mutation == 'derived_peak': control['mutated']['measurement']['peak_rss_bytes'] = 0
                if isinstance(results.get('partial_process_sampling'), dict):
                    # Recompute hashes too: rejection must follow the primitive
                    # contradiction or missing evidence, rather than a stale hash.
                    control['basis_sha256'] = control['restored_sha256'] = contract.digest(control['original'])
                    results['concurrent_runtime']['artifact_sha256'] = control['basis_sha256']
                    control['mutated_sha256'] = contract.digest(control['mutated'])
                    if mutation == 'missing_restoration': control.pop('restored_sha256')
                value['result_id'] = contract.digest({k:v for k,v in value.items() if k != 'result_id'})
                with self.subTest(mutation=mutation), self.assertRaises((ValueError, TypeError, KeyError)):
                    contract.validate_result(value, 'a' * 40)

    def test_rehashed_temporal_claims_require_actual_retained_evidence(self):
        original = passed_result()
        for mutation in ('missing', 'labels_only', 'no_process', 'no_receipt', 'drop_history',
                'other_locale', 'old_final', 'authorization_as_support', 'unordered', 'gap_as_pass',
                'hide_hard_error', 'no_copy', 'missing_outcome'):
            value = copy.deepcopy(original)
            temporal = value['pipeline']['temporal_evidence']
            if mutation == 'missing': value['pipeline'].pop('temporal_evidence')
            elif mutation == 'labels_only': temporal['outcomes'] = dict.fromkeys(contract.TEMPORAL_CONTROLS, 'passed')
            elif mutation == 'no_process': temporal['regeneration']['correction_process'] = 'absent-process'
            elif mutation == 'no_receipt': temporal['regeneration']['lifecycles'][0]['stages'].pop('receipt')
            elif mutation == 'drop_history': temporal['regeneration']['lifecycles'].pop(0)
            elif mutation == 'other_locale': temporal['regeneration']['lifecycles'][0]['language'] = 'ko'
            elif mutation == 'old_final': temporal['regeneration']['lifecycles'][1]['goal_revision'] = 1
            elif mutation == 'authorization_as_support': temporal['recall']['supporting_sources'] = [temporal['recall']['authorization_source_id']]
            elif mutation == 'unordered': temporal['recall']['correction']['invocation_sequence'] = 5
            elif mutation == 'gap_as_pass': temporal['outcomes']['missing_temporal_evidence']['status'] = 'confirmed_pass'
            elif mutation == 'hide_hard_error': temporal['outcomes']['missing_temporal_evidence_with_violation']['error_classes'] = []
            elif mutation == 'no_copy': temporal['copied']['lifecycles'].popitem()
            elif mutation == 'missing_outcome': temporal['outcomes'].popitem()
            value['result_id'] = contract.digest({k: v for k, v in value.items() if k != 'result_id'})
            with self.subTest(mutation=mutation), self.assertRaises((ValueError, TypeError, KeyError)):
                contract.validate_result(value, 'a' * 40)


if __name__ == "__main__":
    unittest.main()
