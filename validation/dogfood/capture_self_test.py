"""Sanitized transport regressions, also run by the maintained Dogfood self-test."""
from harness_test_fixtures import real_session_fixture
from copy import deepcopy
import json
from pathlib import Path
import unittest
import tempfile
from dataclasses import replace
from datetime import datetime, timedelta, timezone

from codex_events import (
    CommandObservation, EvidenceError, MAX_MCP_CONTENT_RESULT_CHARS,
    activation_cli_route, capture_bounds, load_codex_capture, native_execution_receipts,
    native_invocation_boundary,
    normalize_current_mcp_completion, normalize_mcp_completion,
    parse_custom_call, scoped_check_receipts, ScopedCheckReceipt, ToolCall, TurnLifecycle, WorkTurn,
)

HERE = Path(__file__).resolve().parent


class CaptureProvenanceTests(unittest.TestCase):
    def test_question_candidate_host_route_preserves_candidate_evidence(self):
        result = {"state": "stored", "candidate_id": "1" * 32}
        payload = {"type": "item_completed", "thread_id": "session", "turn_id": "turn",
                   "item": {"type": "McpToolCall", "id": "call", "server": "volicord",
                            "tool": "question_candidate", "status": "completed",
                            "arguments": {"action": "submit_question_from_materiality"},
                            "result": {"isError": False, "structuredContent": result, "content": []}}}
        self.assertEqual(normalize_current_mcp_completion(payload, "session"),
                         ("call", "candidate_manage", payload["item"]["arguments"], result, "succeeded", None))

    def test_native_source_read_anchors_resume_without_decoding_dynamic_wrapper(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = real_session_fixture('volicord', 1, '0' * 40, root)
            path = root / fixture['evidence']['captures']['resume']['file']
            original = [json.loads(line) for line in path.read_text().splitlines()]
            capture = load_codex_capture(path)
            recall = capture.successful_calls('recall')[0]
            sequence = recall.completion_sequence + 2
            started = datetime(2026, 8, 15, tzinfo=timezone.utc)
            command = "rg -n 'one|two' src/main.rs"
            output = 'src/main.rs:1:' + 'one ' * 10 + '\nsrc/main.rs:2:' + 'two ' * 10
            metadata = {'turn_id': recall.turn_id}
            wrapper = {'type': 'response_item', 'payload': {'type': 'custom_tool_call',
                'name': 'exec', 'status': 'completed', 'call_id': 'dynamic-read',
                'internal_chat_message_metadata_passthrough': metadata,
                'input': 'text(await tools.exec_command({cmd:load("read")}));'}}
            item = {'type': 'CommandExecution', 'id': 'native-read', 'source': 'unified_exec_startup',
                'cwd': capture.cwd.as_uri(), 'command': ['/bin/zsh', '-lc', command],
                'status': 'completed', 'exit_code': 0, 'aggregated_output': output}

            def inspect(*, position=sequence, changed_item=None, **changes):
                event = {'type': 'event_msg', 'payload': {'type': 'item_completed',
                    'thread_id': capture.session_id, **metadata,
                    'started_at_ms': int(started.timestamp() * 1000) + (position - 1) * 10,
                    'completed_at_ms': int(started.timestamp() * 1000) + position * 10,
                    'item': {**item, **(changed_item or {})}, **changes}}
                events = deepcopy(original)
                events[position - 1:position - 1] = [deepcopy(wrapper), event]
                for index, row in enumerate(events):
                    row['timestamp'] = (started + timedelta(milliseconds=index * 10)).isoformat()
                path.write_text(''.join(json.dumps(row) + '\n' for row in events))
                return load_codex_capture(path)

            measured = inspect()
            self.assertEqual(measured.first_inspection_after(recall.completion_sequence), sequence - 1)
            self.assertEqual(measured.inspection_completed_at_micros[sequence - 1],
                int(started.timestamp() * 1_000_000) + sequence * 10_000 + 999)
            self.assertTrue(any(w.call_id == 'dynamic-read' and w.state == 'unsupported'
                                for w in measured.execution_wrappers))
            self.assertTrue(all(c.raw_call_id != 'dynamic-read' for c in measured.commands))
            piped = {
                'command': ['/bin/zsh', '-lc',
                    "git status --short && rg -n 'one|two' src -g '*.rs' -g '*.js' | head -90"],
                'aggregated_output': 'rg: missing-other-scope (os error 2)\n' + output.splitlines()[0] + ' ' + 'one ' * 10,
            }
            self.assertIn(sequence - 1, inspect(changed_item=piped).inspection_completed_at_micros)
            for argv in (
                "git status --short && rg -n 'one|two' src --glob '*.rs'",
                "rg --glob='*.rs' --line-number --ignore-case 'one|two' src",
            ):
                with self.subTest(argv=argv):
                    self.assertIn(sequence - 1, inspect(changed_item={
                        'command': ['/bin/zsh', '-lc', argv]}).inspection_completed_at_micros)
            grouped = {
                'command': ['/bin/zsh', '-lc',
                    "rg -ni 'one|two' src/earlier.rs; rg -n 'one|two' src; cat README.md"],
                'aggregated_output': '82:' + 'earlier result ' * 6 + '\nsrc/main.rs:8:short match\nRepository instructions',
            }
            self.assertIn(sequence - 1, inspect(changed_item=grouped).inspection_completed_at_micros)
            for change in (
                {'command': ['/bin/zsh', '-lc', 'cat /outside/repository.txt']},
                {'command': ['/bin/zsh', '-lc', command + ' && true']},
                {'command': ['/bin/zsh', '-lc', "echo 'src/main.rs:1:claimed source' "]},
                {'cwd': 'file:///outside'}, {'aggregated_output': ''},
                {'exit_code': 1, 'status': 'failed'},
                {**piped, 'aggregated_output': piped['aggregated_output'].replace('src/main.rs', 'outside/main.rs')},
                {**piped, 'command': ['/bin/zsh', '-lc', piped['command'][2].replace('status --short', 'add src')]},
                {**piped, 'command': ['/bin/zsh', '-lc', piped['command'][2].replace(' && ', ' || ')]},
                {**piped, 'command': ['/bin/zsh', '-lc', piped['command'][2] + '; printf fabricated']},
                {'command': ['/bin/zsh', '-lc', "git status --short && rg -n 'never matches' . | head -90"],
                 'aggregated_output': '?? note:1:' + 'x' * 80},
                {**grouped, 'command': ['/bin/zsh', '-lc', grouped['command'][2].replace('README.md', '/outside/README.md')]},
                {**grouped, 'command': ['/bin/zsh', '-lc', grouped['command'][2].replace('README.md', '{../outside.md,README.md}')]},
                {**grouped, 'command': ['/bin/zsh', '-lc', grouped['command'][2].replace('cat README.md', 'printf forged')]},
                {**grouped, 'aggregated_output': grouped['aggregated_output'].replace('src/main.rs:8:short match\n', '')},
            ):
                with self.subTest(change=change):
                    self.assertNotIn(sequence - 1, inspect(changed_item=change).inspection_completed_at_micros)
            for changes in ({'thread_id': 'other'}, {'turn_id': 'other'}, {'started_at_ms': None}):
                with self.subTest(changes=changes):
                    self.assertNotIn(sequence - 1, inspect(**changes).inspection_completed_at_micros)
            earlier = inspect(position=recall.sequence - 1)
            before = earlier.successful_calls('recall')[0].sequence
            self.assertIn(recall.sequence - 2, earlier.inspection_completed_at_micros)
            self.assertNotEqual(earlier.first_inspection_after(before), recall.sequence - 2)

    def test_static_python_write_is_observed_at_the_exact_repository_path(self):
        from shlex import quote
        from codex_events import literal_python_write_paths

        repo = Path('/repo')
        sample = 'from pathlib import Path\np=Path("notes.txt")\np.write_text("text $quote \'")'
        command = lambda body: quote('/usr/bin/python3') + ' -c ' + quote(body)
        self.assertEqual(literal_python_write_paths(command(sample), repo / 'sub', repo), ('sub/notes.txt',))
        for invalid in (command(sample.replace('notes.txt', '/outside/notes.txt')),
                        command(sample.replace('"notes.txt"', 'get_path()')),
                        command(sample.replace('p.write_text', 'exit(0)\np.write_text')),
                        command(sample) + ' && echo done'):
            self.assertEqual(literal_python_write_paths(invalid, repo / 'sub', repo), ())

    def test_literal_python_heredoc_preserves_each_direct_write_before_rebinding(self):
        from codex_events import literal_python_write_paths

        repo = Path('/repo')
        body = 'from pathlib import Path\np=Path("a.rs"); p.write_text("one")\np=Path("b.rs"); p.write_bytes(b"two")'
        command = f"python3 - <<'PY'\n{body}\nPY"
        self.assertEqual(literal_python_write_paths(command, repo / 'sub', repo), ('sub/a.rs', 'sub/b.rs'))
        for invalid in (command.replace("'PY'", 'PY'), command + '\ntrue',
                        command.replace('p=Path("b.rs")', 'PY\np=Path("b.rs")'),
                        command.replace('"b.rs"', 'get_path()'), command.replace('"b.rs"', '"/outside/b.rs"'),
                        command.replace('p.write_text("one")', 'q = p; q.write_text("one")')):
            self.assertEqual(literal_python_write_paths(invalid, repo / 'sub', repo), ())

    def test_compound_python_transfer_retains_both_paths_as_candidates(self):
        from codex_events import compound_python_write_paths, literal_python_write_paths

        repository = Path('/repo')
        command = """python3 - <<'PYTHON'
from pathlib import Path
root = Path('src')
previous = root / 'old.rs'
suite = root / 'new.rs'
text = previous.read_text()
previous.write_text('')
with suite.open('a') as dest:
    dest.write(text)
PYTHON
rustfmt --edition 2021 --config skip_children=true src/new.rs
git diff --check
ls -l /tmp/local-library*
"""
        expected = ('src/old.rs', 'src/new.rs')
        self.assertEqual(compound_python_write_paths(command, repository, repository), expected)
        self.assertEqual(literal_python_write_paths(command, repository, repository), ())
        for unsafe in (command.replace("'new.rs'", 'input()'),
                       command.replace("dest.write(text)", "dest = other; dest.write(text)"),
                       command.replace('src/new.rs', 'src/unrelated.rs'),
                       command.replace('git diff --check', 'touch outside')):
            with self.subTest(command=unsafe):
                self.assertEqual(compound_python_write_paths(unsafe, repository, repository), ())

    def test_compound_python_targets_require_the_checkpoint_snapshot_delta(self):
        from harness import checkpoint_facts, terminal_checkpoint_call
        from codex_events import load_canonical_bundle

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = real_session_fixture("volicord", 1, "0" * 40, root)
            evidence = fixture["evidence"]
            raw = root / evidence["captures"]["work"]["file"]
            events = [json.loads(line) for line in raw.read_text().splitlines()]
            bundle = load_canonical_bundle(root / evidence["canonical_bundle"]["file"])
            checkpoint = bundle.one("checkpoints", id="09" * 16)
            source_id = "a6" * 16
            relation = {"project_id": bundle.project_id, "checkpoint_id": checkpoint["id"],
                        "source_id": source_id}
            bundle = replace(bundle, tables={**bundle.tables,
                "sources": (*bundle.rows("sources"),
                    {"id": source_id, "project_id": bundle.project_id, "source_kind": "repository_snapshot",
                     "actor_kind": "repository", "snapshot_basis": "observed-snapshot"}),
                "checkpoint_source_relations": (
                    *(row for row in bundle.rows("checkpoint_source_relations")
                      if row.get("checkpoint_id") != checkpoint["id"] or row["relation_kind"] != "changed_basis"),
                    dict(relation, relation_kind="changed_basis"), dict(relation, relation_kind="supported_by")),
                })
            patch_index = next(i for i, row in enumerate(events) if row["payload"].get("type") == "patch_apply_end")
            path = "src/existing.rs"
            del events[patch_index]["payload"]["changes"][f"/phase8/repository/{path}"]
            turn = events[patch_index]["payload"]["turn_id"]
            session = events[0]["payload"]["id"]
            command = ("python3 - <<'PY'\nfrom pathlib import Path\n"
                       f"p = Path('{path}')\np.write_text('new')\nPY\n"
                       "head -5 src/existing.rs\nrg -n 'new' src/existing.rs | tail -4")
            native = {"type": "CommandExecution", "id": "native-python-edit", "source": "unified_exec_startup",
                      "command": ["/bin/zsh", "-lc", command], "cwd": "file:///phase8/repository",
                      "exit_code": 0, "status": "completed", "aggregated_output": "new"}
            input_path = root / "native-path.jsonl"

            def assess(item=None, result_changes=None, *, after_checkpoint=False, alternative_bundle=bundle,
                       temporary_path=None):
                modified = deepcopy(events)
                insertion = patch_index
                if temporary_path:
                    changes = modified[patch_index]["payload"]["changes"]
                    changes[f"/phase8/repository/{temporary_path}"] = deepcopy(next(iter(changes.values())))
                    insertion += 1
                if item is not None:
                    modified.insert(len(events) - 1 if after_checkpoint else insertion, {
                        **events[patch_index], "payload": {"type": "item_completed",
                            "thread_id": session, "turn_id": turn, "item": item}})
                input_path.write_text("".join(json.dumps(row) + "\n" for row in modified))
                capture = load_codex_capture(input_path)
                call = terminal_checkpoint_call(capture)
                updated = replace(call, result={**call.result, "current_repository_source_id": source_id,
                                               **(result_changes or {})})
                capture = replace(capture, tool_calls=tuple(updated if row is call else row for row in capture.tool_calls))
                self.assertNotIn(path, capture.paths_before(call.sequence))
                self.assertFalse(any(c.exit_code == 0 and "head -5" in str(c.parsed_command)
                                     for c in capture.commands))
                outcome = checkpoint_facts(capture, alternative_bundle, ["07" * 16], "08" * 16,
                                           "03" * 16, "0b" * 32, checkpoint["goal"])
                return capture, outcome

            capture, outcome = assess(native)
            self.assertEqual([item.paths for item in capture.native_path_write_candidates], [(path,)])
            self.assertTrue(outcome[0], outcome[-1])
            self.assertEqual(outcome[4], ["src/existing.rs", "tests/existing.rs"])
            self.assertEqual(outcome[-1]["checkpoint_path_corroboration"][0]["call_id"], native["id"])
            for label, item, changes, late in (
                ("missing completion", None, None, False),
                ("failed compound", {**native, "exit_code": 1, "status": "failed"}, None, False),
                ("other repository", {**native, "cwd": "file:///elsewhere"}, None, False),
                ("dynamic target", {**native, "command": ["/bin/zsh", "-lc",
                    command.replace(f"Path('{path}')", "Path(input())")]}, None, False),
                ("write in tail", {**native, "command": ["/bin/zsh", "-lc",
                    command + "\ntouch extra"]}, None, False),
                ("after checkpoint", native, None, True),
                ("pre-existing path", native, {"pre_existing_dirty_paths": [path]}, False),
                ("baseline mismatch", native, {"baseline_repository_snapshot_id": "5f" * 32}, False),
                ("source mismatch", native, {"current_repository_source_id": "5e" * 16}, False),
            ):
                with self.subTest(label=label):
                    _, outcome = assess(item, changes, after_checkpoint=late)
                    self.assertFalse(outcome[0])
                    self.assertNotIn("checkpoint_path_corroboration", outcome[-1])
            temporary = "src/temporary.rs"
            # The same compound completion can witness the new net target
            # and a later touch of a previously observed temporary path.
            transfer = {**native, "command": ["/bin/zsh", "-lc",
                command.replace("\nPY\n", f"\np=Path('{temporary}'); p.write_text('restored')\nPY\n")]}
            _, outcome = assess(transfer, temporary_path=temporary)
            self.assertTrue(outcome[0], outcome[-1])
            self.assertEqual(outcome[-1]["historical_paths_outside_snapshot_delta"][0]["paths"], [temporary])
            _, outcome = assess(native, temporary_path=temporary)
            self.assertFalse(outcome[0])
            self.assertNotIn("historical_paths_outside_snapshot_delta", outcome[-1])
            without_source = replace(bundle, tables={**bundle.tables, "sources":
                tuple(row for row in bundle.rows("sources") if row.get("id") != source_id)})
            _, outcome = assess(native, alternative_bundle=without_source)
            self.assertFalse(outcome[0])
            self.assertNotIn("checkpoint_path_corroboration", outcome[-1])

    def test_native_clock_envelope_tolerates_late_rows_without_moving_the_invocation_forward(self):
        event = lambda seconds: {'timestamp': f'2026-01-01T00:00:0{seconds}Z'}
        events = [event(seconds) for seconds in (0, 1, 3, 2, 4, 5)]
        bounds = capture_bounds(events)
        self.assertEqual((bounds['first'], bounds['last']),
                         ('2026-01-01T00:00:00+00:00', '2026-01-01T00:00:05+00:00'))
        self.assertIsNone(capture_bounds([event(1), event(0), event(2)]))
        self.assertIsNone(capture_bounds([event(0), event(4), event(2)]))
        turn = WorkTurn('turn', 0, 5, 'completed')
        timestamps = [second * 1_000_000 for second in (0, 1, 3, 2, 4, 5)]
        self.assertEqual(native_invocation_boundary(timestamps, turn, 4, {
            'started_at_ms': 2500, 'completed_at_ms': 4000}), 2)
        self.assertIsNone(native_invocation_boundary(timestamps, turn, 4, {
            'started_at_ms': 2500, 'completed_at_ms': 4100}))

    def load(self, events):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "arbitrary-name.jsonl"
            raw = "".join(json.dumps(event) + "\n" for event in events).encode()
            path.write_bytes(raw)
            capture = load_codex_capture(path)
            import hashlib
            self.assertEqual(capture.source_sha256, hashlib.sha256(raw).hexdigest())
            return capture

    def test_scoped_cli_receipt_requires_the_activation_route_and_unmodified_output(self):
        prefix = "/trusted/volicord --runtime /runtime --repository /repo"
        route = activation_cli_route(f"CLI route: {prefix}. Use this prefix for CLI operations;",
                                     Path("/repo/nested"))
        self.assertIsNotNone(route)
        events = [
            {"type": "event_msg", "timestamp": f"2026-01-01T00:00:0{i}Z", "payload": {}}
            for i in range(4)
        ]
        lifecycle = TurnLifecycle("completed", (WorkTurn("turn", 0, 3, "completed"),), ())
        outcome = {
            "operation": "work_check_record", "project_id": "1" * 32,
            "receipt": {"work_item_id": "2" * 32, "checkpoint_id": "3" * 32,
                        "checkpoint_revision": 1, "source_id": "4" * 32},
        }
        invocation = prefix + " --json work check --input /tmp/check.json"
        observed = CommandObservation(
            1, 2, "turn", 0, {"cmd": invocation}, 0, "exited", json.dumps(outcome), False,
            evidence_state="completed", raw_call_id="actual-call", output_state="retained",
        )
        def inspect(command, authority=route):
            return scoped_check_receipts(events, "session", lifecycle,
                                         commands=(command,), cli_route=authority)

        receipt, = inspect(observed)
        self.assertEqual(receipt.source_id, "4" * 32)
        self.assertEqual(receipt.sequence, 2)
        self.assertEqual(inspect(observed, authority=None), ())
        for change in (
            {"parsed_command": {"cmd": "echo " + invocation}},
            {"parsed_command": {"cmd": invocation.replace("/runtime", "/another-runtime")}},
            {"parsed_command": {"cmd": invocation + "\ntrue"}},
            {"output": json.dumps({"result": outcome})},
            {"exit_code": 1},
            {"output_state": "truncated"},
        ):
            with self.subTest(change=change):
                self.assertEqual(inspect(replace(observed, **change)), ())

    def test_native_direct_check_receipt_survives_an_unsupported_execution_wrapper(self):
        route = ("/installed/volicord", "--runtime", "/runtime", "--repository", "/repo")
        result = {
            "operation": "work_check_record", "project_id": "1" * 32,
            "receipt": {"work_item_id": "2" * 32, "checkpoint_id": "3" * 32,
                        "checkpoint_revision": 1, "source_id": "4" * 32,
                        "process_outcome": {"exit_code": 0, "termination": "exited"}},
        }
        invocation = " ".join(route) + " --json work check --input /tmp/check.json"
        item = {"type": "CommandExecution", "id": "native-checked", "source": "unified_exec_startup",
                "command": ["/bin/zsh", "-lc", invocation], "cwd": "file:///repo",
                "status": "completed", "exit_code": 0, "aggregated_output": json.dumps(result)}
        events = [
            {"type": "event_msg", "timestamp": f"2026-01-01T00:00:0{i}Z", "payload": {}}
            for i in range(3)
        ]
        events[1]["payload"] = {"type": "item_completed", "thread_id": "session",
                                "turn_id": "turn", "item": item}
        lifecycle = TurnLifecycle("completed", (WorkTurn("turn", 0, 2, "completed"),), ())

        def inspect(authority=route):
            native, _ = native_execution_receipts(events, "session", Path("/repo"), lifecycle, authority)
            return scoped_check_receipts(events, "session", lifecycle,
                                         native_commands=native, cli_route=authority)

        receipt, = inspect()
        self.assertEqual(receipt.source_id, "4" * 32)
        self.assertTrue(receipt.process_succeeded)
        for selector in ("1" * 32, "5" * 32):
            item["command"][2] = " ".join(route) + f" --project {selector} --json work check --input /tmp/check.json"
            with self.subTest(selector=selector):
                self.assertEqual(inspect(), (receipt,) if selector == result["project_id"] else ())
        item["command"][2] = invocation + f" --project={result['project_id']}"
        self.assertEqual(inspect(), (receipt,))
        item["command"][2] = invocation
        self.assertEqual(inspect(authority=None), ())
        item["command"][2] = "echo " + invocation
        self.assertEqual(inspect(), ())
        item["command"][2] = "prepare-input\n" + invocation
        native, _ = native_execution_receipts(events, "session", Path("/repo"), lifecycle, route)
        unattributed = []
        self.assertEqual(scoped_check_receipts(events, "session", lifecycle, native_commands=native,
            cli_route=route, unattributed_cli_receipts=unattributed), ())
        possible, = unattributed
        self.assertEqual(possible.checkpoint_id, receipt.checkpoint_id)
        self.assertFalse(possible.process_succeeded)
        item["command"][2] = invocation
        result["receipt"]["process_outcome"]["exit_code"] = False
        item["aggregated_output"] = json.dumps(result)
        receipt, = inspect()
        self.assertFalse(receipt.process_succeeded)

    def test_native_completion_and_scoped_capture_have_independent_identity(self):
        import hashlib

        route = ("/installed/volicord", "--runtime", "/runtime", "--repository", "/repo")
        project, work, source = (value * 32 for value in ("a", "2", "3"))
        scoped = " ".join(route) + f" work source run --work {work} --label 'focused test' --check-input /tmp/check.json --json -- cargo test"
        minute = 1767225600000000
        body = {"operation": "work_source_capture", "source_id": source, "read_command": "read",
                "observation": {"project_id": list(bytes.fromhex(project)), "work_item_id": list(bytes.fromhex(work)),
                                "source_id": list(bytes.fromhex(source)), "source_revision": 1,
                                "observed_at_unix_micros": minute + 1_000_000}}
        item = {"type": "CommandExecution", "id": "native-checked", "source": "unified_exec_startup",
                "command": ["/bin/zsh", "-lc", scoped], "cwd": "file:///repo",
                "status": "completed", "exit_code": 0, "aggregated_output": json.dumps(body)}
        events = [{"type": "event_msg", "timestamp": f"2026-01-01T00:00:0{i}Z", "payload": {}}
                  for i in range(4)]
        events[2]["payload"] = {"type": "item_completed", "thread_id": "thread", "turn_id": "turn", "item": item}
        lifecycle = TurnLifecycle("completed", (WorkTurn("turn", 0, 3, "completed"),), ())

        def inspect(value=events, authority=route):
            return native_execution_receipts(value, "thread", Path("/repo"), lifecycle, authority)

        commands, sources = inspect()
        self.assertEqual(commands[0].invocation_fingerprint, "sha256:" + hashlib.sha256(scoped.encode()).hexdigest())
        direct = deepcopy(events)
        direct_item = direct[2]['payload']['item']
        direct_item['command'][2] = "cargo fmt --manifest-path 'repo path/Cargo.toml' -- --check"
        direct_commands, _ = inspect(direct)
        self.assertEqual(direct_commands[0].direct_argv_fingerprint, 'sha256:' + hashlib.sha256(
            b'["cargo",["fmt","--manifest-path","repo path/Cargo.toml","--","--check"]]').hexdigest())
        for script in ('MODE=x cargo fmt', 'cd repo && cargo fmt', 'cargo fmt > log', 'cargo fmt "$flags"',
                       'command cargo fmt', 'time cargo fmt'):
            with self.subTest(script=script):
                direct_item['command'][2] = script
                direct_commands, _ = inspect(direct)
                self.assertIsNone(direct_commands[0].direct_argv_fingerprint)
        self.assertEqual((sources[0].project_id, sources[0].source_id), (project, source))
        self.assertEqual(sources[0].command_label, "focused test")
        self.assertEqual(sources[0].invocation_fingerprint, "sha256:" + hashlib.sha256(b'["cargo",["test"]]').hexdigest())
        for prefix, expected in (
            ("CFLAGS=-g0 CARGO_TARGET_DIR='/tmp/build cache' ", True),
            ("CARGO_BUILD_JOBS=2 RUST_BACKTRACE=1 ", True),
            ("CFLAGS=-g0 CFLAGS=-O0 ", False),
            ("'CFLAGS=-g0' ", False),
            ("LD_PRELOAD=/tmp/other.so ", False),
            ("VOLICORD_HOME=/tmp/different ", False),
            ("CFLAGS=\"$FLAGS\" ", False),
            ("CFLAGS=-g0; ", False),
        ):
            with self.subTest(prefix=prefix):
                changed = deepcopy(events)
                changed[2]["payload"]["item"]["command"][2] = prefix + scoped
                self.assertEqual(inspect(changed)[1], sources if expected else ())
        interrupted = TurnLifecycle("terminal_incomplete", (WorkTurn("turn", 0, 3, "interrupted"),), ())
        self.assertEqual(native_execution_receipts(events, "thread", Path("/repo"), interrupted, route),
                         ((), sources))
        for options, expected in (
            (f"--project {project} --json", True),
            (f"--json --project {project}", True),
            (f"--json --project={project.upper()}", True),
            ("--json --project " + "4" * 32, False),
            (f"--project {project} --project {project} --json", False),
            (f"--project {project} --runtime /other --json", False),
            ("--project --json", False),
        ):
            with self.subTest(options=options):
                changed = deepcopy(events)
                changed[2]["payload"]["item"]["command"][2] = (
                    scoped.replace(" work", " " + options + " work", 1).replace(" --json -- cargo", " -- cargo")
                )
                self.assertEqual(inspect(changed)[1], sources if expected else ())
        self.assertEqual(inspect(authority=None), (commands, ()))
        for key, value in (("cwd", "file:///repo/%2E%2E/other"), ("cwd", "https://repo"),
                           ("source", "raw_output"), ("exit_code", True), ("status", "failed")):
            with self.subTest(key=key, value=value):
                changed = deepcopy(events)
                changed[2]["payload"]["item"][key] = value
                self.assertEqual(inspect(changed), ((), ()))
        for value in ("echo " + scoped, scoped + "; echo fabricated", scoped.replace("/runtime", "/other"),
                      scoped.replace(" --json -- cargo", " --runtime=/other --json -- cargo"),
                      scoped.replace(" --json -- cargo", " --repository /other --json -- cargo")):
            changed = deepcopy(events)
            changed[2]["payload"]["item"]["command"][2] = value
            self.assertEqual(inspect(changed)[1], ())
        changed = deepcopy(events)
        changed[2]["payload"]["item"]["command"][2] = scoped + " --project example"
        _, forwarded = inspect(changed)
        self.assertEqual(forwarded[0].invocation_fingerprint,
                         "sha256:" + hashlib.sha256(b'["cargo",["test","--project","example"]]').hexdigest())
        changed = deepcopy(events)
        changed[2]["payload"]["item"]["aggregated_output"] = json.dumps({**body, "source_id": project})
        self.assertEqual(inspect(changed), (commands, ()))
        changed[2]["payload"]["thread_id"] = "another-thread"
        self.assertEqual(inspect(changed), ((), ()))

    def test_supported_surface_metadata_is_verbatim_not_ui_authority(self):
        for fixture in ("current-codex-execution-evidence.jsonl", "current-codex-cli-evidence.jsonl"):
            events = [json.loads(line) for line in (HERE / "fixtures" / fixture).read_text().splitlines()]
            for source, originator in (("cli", "codex_cli_rs"), ("vscode", "codex_vscode"),
                                       ("terminal", "codex_cli_rs/alternate")):
                with self.subTest(fixture=fixture, source=source):
                    meta = events[0]["payload"]
                    meta.update(source=source, originator=originator, client_version="0.153.0+observed",
                                source_metadata={"client": "observed"}, model="fixture-model")
                    capture = self.load(events)
                    self.assertTrue(capture.fresh_user_thread)
                    self.assertEqual(capture.capture_format, "codex_rollout_jsonl")
                    self.assertEqual(capture.provenance_evidence()["ui_surface"], "unknown")
                    self.assertEqual(capture.observed_metadata["session_meta"], meta)

    def test_non_codex_and_malformed_capture_rejected(self):
        events = [json.loads(line) for line in (HERE / "fixtures/current-codex-execution-evidence.jsonl").read_text().splitlines()]
        invalid = [[], [{"type": "assistant", "message": "other host"}],
                   [events[0]], [events[0], {"type": "message", "role": "user", "text": "native other host"}],
                   [events[0], events[0], *events[1:]]]
        for key, value in (("source", {}), ("originator", None), ("cli_version", 1),
                           ("thread_source", []), ("session_id", "conflict"), ("cwd", "relative")):
            changed = deepcopy(events)
            changed[0]["payload"][key] = value
            invalid.append(changed)
        for value in ([], "not-git", {"commit_hash": 123}, {"commit_hash": "broken"}):
            changed = deepcopy(events)
            changed[0]["payload"]["git"] = value
            invalid.append(changed)
        for value in invalid:
            with self.subTest(value=value[:1]), self.assertRaises(EvidenceError):
                self.load(value)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "codex.jsonl"
            for raw in (b"{broken\n", b"\xff"):
                path.write_bytes(raw)
                with self.assertRaises(EvidenceError):
                    load_codex_capture(path)

    def test_scoped_check_observation_requires_native_receipt_and_same_work(self):
        project, work, source, checkpoint = (value * 32 for value in ("1", "2", "3", "4"))
        events = [
            {"type": "event_msg", "timestamp": f"2026-01-01T00:00:0{i}Z", "payload": {}}
            for i in range(3)
        ]
        item = {
            "type": "McpToolCall", "server": "volicord", "tool": "work_source",
            "id": "scoped-check", "status": "completed",
            "arguments": {"action": "record_check", "project_id": project, "work_item_id": work,
                "recording": {"work_item_id": work, "source_id": source}},
            "result": {"isError": False, "content": [], "structuredContent": {"receipt": {
                "checkpoint_id": checkpoint, "checkpoint_revision": 1,
                "source_id": source, "work_item_id": work,
            }}},
        }
        events[1]["payload"] = {
            "type": "item_completed", "thread_id": "thread", "turn_id": "turn", "item": item,
        }
        lifecycle = TurnLifecycle("completed", (WorkTurn("turn", 0, 2, "completed"),), ())
        observed = scoped_check_receipts(events, "thread", lifecycle)
        self.assertEqual(len(observed), 1)
        self.assertEqual(observed[0].source_id, source)
        self.assertEqual(observed[0].capture_window_micros[1] - observed[0].capture_window_micros[0], 1_000_000)
        for key, value in (("status", "failed"), ("server", "untrusted"), ("tool", "other")):
            with self.subTest(key=key):
                modified = deepcopy(events)
                modified[1]["payload"]["item"][key] = value
                self.assertEqual(scoped_check_receipts(modified, "thread", lifecycle), ())
        modified = deepcopy(events)
        modified[1]["payload"]["item"]["arguments"]["recording"]["work_item_id"] = project
        self.assertEqual(scoped_check_receipts(modified, "thread", lifecycle), ())
        self.assertEqual(scoped_check_receipts(events, "other", lifecycle), ())


class FailedTurnCompletionTests(unittest.TestCase):
    """A terminal host event may report failure rather than successful work."""

    load = CaptureProvenanceTests.load

    def completed_events(self, kind="task_complete"):
        events = [json.loads(line) for line in
                  (HERE / "fixtures/current-codex-execution-evidence.jsonl").read_text().splitlines()]
        events.append({"type": "event_msg", "payload": {
            "type": kind, "turn_id": "sanitized-execution-turn", "error": None}})
        return events

    def test_recovered_turn_requires_a_matching_fresh_successful_scoped_receipt(self):
        import harness

        original = self.load(self.completed_events())
        project, work, source, checkpoint = (value * 32 for value in ("1", "2", "3", "4"))
        lifecycle = TurnLifecycle("completed_after_interruption",
                                  (WorkTurn("interrupted", 0, 2, "interrupted"),
                                   WorkTurn("recovered", 3, 8, "completed")), ())
        claim = {"state": "passed", "captured_source_id": source, "exit_code": 0, "termination": "exited"}
        terminal = ToolCall(6, 7, "recovered", "terminal", "volicord", "checkpoint_record",
                            {"project_id": project, "verification": [claim]}, {"goal_context_id": work},
                            "succeeded", None, ())
        receipt = ScopedCheckReceipt(5, "raw", project, work, checkpoint, 1, source, (0, 1),
                                     process_succeeded=True)
        capture = replace(original, turn_lifecycle=lifecycle, commands=(), tool_calls=(terminal,),
                          scoped_check_receipts=(receipt,))
        harness.require_completed_work(capture)
        for change in ({"sequence": 1}, {"sequence": 7}, {"work_item_id": project},
                       {"project_id": work}, {"source_id": checkpoint}, {"process_succeeded": False}):
            with self.subTest(change=change), self.assertRaisesRegex(
                    harness.WorkCaptureContractError, "recovery_verification_missing"):
                harness.require_completed_work(replace(capture, scoped_check_receipts=(replace(receipt, **change),)))

    def test_error_completion_cannot_qualify_even_after_successful_commands(self):
        import harness
        for kind in ("task_complete", "task_completed"):
            events = self.completed_events(kind)
            baseline = self.load(events)
            harness.require_completed_work(baseline)
            self.assertTrue(any(c.exit_code == 0 for c in baseline.commands))
            for error in ({"message": "Usage limit reached", "codex_error_info": "usage_limit_exceeded"},
                          {}, "unavailable", False):
                with self.subTest(kind=kind, error=error):
                    changed = deepcopy(events)
                    changed[-1]["payload"].update(error=error, last_agent_message=None)
                    capture = self.load(changed)
                    self.assertEqual(capture.turn_lifecycle.state, "terminal_incomplete")
                    self.assertEqual(capture.turn_lifecycle.turns[-1].state, "interrupted")
                    self.assertNotIn(len(changed) - 1, capture.completed_task_sequences)
                    with self.assertRaises(harness.WorkCaptureContractError) as caught:
                        harness.require_completed_work(capture)
                    self.assertEqual(caught.exception.basis, "terminal_incomplete")

    def test_recovery_preserves_error_and_requires_fresh_terminal_work(self):
        import harness
        events = self.completed_events()
        events.extend([
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "limited"}},
            {"type": "event_msg", "payload": {"type": "task_complete", "turn_id": "limited",
                "last_agent_message": None, "error": {"codex_error_info": "usage_limit_exceeded"}}},
        ])
        failed_sequence = len(events) - 1
        failed = self.load(events)
        self.assertEqual(failed.turn_lifecycle.state, "terminal_incomplete")
        with self.assertRaises(harness.WorkCaptureContractError):
            harness.require_completed_work(failed)
        events.extend([
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "recovered"}},
            {"type": "event_msg", "payload": {"type": "task_complete", "turn_id": "recovered", "error": None}},
        ])
        capture = self.load(events)
        self.assertEqual(capture.turn_lifecycle.state, "completed_after_interruption")
        self.assertEqual(capture.turn_lifecycle.last_interruption, failed_sequence)
        self.assertNotIn(failed_sequence, capture.completed_task_sequences)
        self.assertIn(len(events) - 1, capture.completed_task_sequences)
        with self.assertRaises(harness.WorkCaptureContractError) as caught:
            harness.require_completed_work(capture)
        self.assertEqual(caught.exception.basis, "recovery_terminal_checkpoint_missing")


class ActivationBookkeepingTests(unittest.TestCase):
    """Sanitized host schemas retain conservative activation timing controls."""

    load = CaptureProvenanceTests.load

    def events(self):
        from codex_events import activation_identity
        original = [json.loads(line) for line in
                    (HERE / "fixtures/current-codex-cli-evidence.jsonl").read_text().splitlines()]
        meta = original[0]["payload"]
        catalog = {"type": "response_item", "payload": {
            "type": "additional_tools", "id": "sanitized-tool-catalog", "role": "developer",
            "tools": [{"type": "namespace", "name": "tools", "description": "Definitions.",
                "tools": [{"type": "function", "name": "read", "description": "Read.",
                    "parameters": {"type": "object"}, "strict": True},
                    {"type": "custom", "name": "patch", "description": "Patch.",
                        "format": {"type": "text"}}]}]}}
        settings = {"type": "event_msg", "payload": {
            "type": "thread_settings_applied", "thread_id": meta["id"], "thread_settings": {
                "model": "fixture-model", "model_provider_id": "fixture-provider",
                "service_tier": "fixture-tier", "approval_policy": "on-request",
                "approvals_reviewer": "user", "reasoning_effort": "medium",
                "reasoning_summary": "auto", "personality": "default",
                "cwd": meta["cwd"], "runtime_workspace_roots": [meta["cwd"]],
                "permission_profile": {}, "collaboration_mode": {}, "disabled_plugin_ids": []}}}
        marker = {"type": "response_item", "payload": {"type": "message", "role": "developer",
            "content": [{"type": "input_text", "text": activation_identity(Path(meta["cwd"]), meta["id"])}]}}
        return original[:2] + [catalog, settings, marker] + original[2:]

    def state(self, events):
        return self.load(events).activation_evidence_state

    def test_same_thread_catalog_and_settings_preserve_pre_work_activation(self):
        self.assertEqual(self.state(self.events()), "valid")

    def instruction_setup(self, *segments):
        cwd = self.events()[0]["payload"]["cwd"]
        return {"type": "response_item", "payload": {"type": "message", "role": "user",
            "content": [{"type": "input_text", "text": text} for text in (
                *segments, f"<environment_context>\n<cwd>{cwd}</cwd>\n</environment_context>")]}}

    def test_global_and_scoped_instruction_headers_are_setup(self):
        for heading in ("# AGENTS.md instructions", "# AGENTS.md instructions for /fixture/repository"):
            with self.subTest(heading=heading):
                events = self.events()
                events.insert(4, self.instruction_setup(
                    heading + "\n\n<INSTRUCTIONS>\nFollow project conventions.\n</INSTRUCTIONS>"))
                self.assertEqual(self.state(events), "valid")
                missing = deepcopy(events)
                del missing[5]
                self.assertEqual(self.state(missing), "absent")
                late = deepcopy(events)
                late.insert(6, late.pop(5))
                self.assertEqual(self.state(late), "late")

    def test_global_instruction_header_does_not_hide_other_pre_work_text(self):
        instruction = "# AGENTS.md instructions\n\n<INSTRUCTIONS>\nFollow conventions.\n</INSTRUCTIONS>"
        for setup in (self.instruction_setup(instruction + "\nActual user request."),
                      self.instruction_setup(instruction, "Actual user request."),
                      self.instruction_setup(instruction.removesuffix("</INSTRUCTIONS>"))):
            events = self.events()
            events.insert(4, setup)
            self.assertEqual(self.state(events), "indeterminate")

    def test_omitted_host_preferences_preserve_pre_work_activation(self):
        for omitted in ((), ("reasoning_summary",), ("personality",),
                        ("reasoning_summary", "personality"),
                        ("reasoning_summary", "personality", "service_tier")):
            with self.subTest(omitted=omitted):
                events = self.events()
                for field in omitted:
                    del events[3]["payload"]["thread_settings"][field]
                self.assertEqual(self.state(events), "valid")

    def test_present_host_preferences_remain_typed_and_nonempty(self):
        for field in ("reasoning_summary", "personality", "service_tier"):
            for value in (None, "", " ", 1, False, [], {}):
                with self.subTest(field=field, value=value):
                    events = self.events()
                    events[3]["payload"]["thread_settings"][field] = value
                    self.assertEqual(self.state(events), "indeterminate")

    def test_requested_reviewer_is_optional_setup_not_effective_authority(self):
        for requested in ("user", "auto_review"):
            events = self.events()
            settings = events[3]["payload"]["thread_settings"]
            settings["requested_approvals_reviewer"] = requested
            for field in ("reasoning_summary", "personality"):
                del settings[field]
            self.assertEqual(self.state(events), "valid")

    def test_requested_reviewer_remains_typed_and_nonempty(self):
        for value in (None, "", " ", 1, False, [], {}):
            with self.subTest(value=value):
                events = self.events()
                events[3]["payload"]["thread_settings"]["requested_approvals_reviewer"] = value
                self.assertEqual(self.state(events), "indeterminate")

    def test_requested_reviewer_cannot_supply_activation_or_hide_foreign_setup(self):
        baseline = self.events()
        baseline[3]["payload"]["thread_settings"]["requested_approvals_reviewer"] = "auto_review"
        missing = deepcopy(baseline)
        del missing[4]
        self.assertEqual(self.state(missing), "absent")
        late = deepcopy(baseline)
        late.insert(5, late.pop(4))
        self.assertEqual(self.state(late), "late")
        for change in (lambda p: p.update(thread_id="foreign-thread"),
                lambda p: p["thread_settings"].update(cwd="/other/repository"),
                lambda p: p["thread_settings"].update(runtime_workspace_roots=[]),
                lambda p: p["thread_settings"].pop("approvals_reviewer"),
                lambda p: p["thread_settings"].update(unrecognized_setting="value")):
            events = deepcopy(baseline)
            change(events[3]["payload"])
            self.assertEqual(self.state(events), "indeterminate")

    def test_host_preference_omission_cannot_hide_missing_core_settings(self):
        preferences = ("reasoning_summary", "personality", "service_tier")
        for field in self.events()[3]["payload"]["thread_settings"]:
            if field in preferences:
                continue
            with self.subTest(field=field):
                events = self.events()
                for removed in (*preferences, field):
                    del events[3]["payload"]["thread_settings"][removed]
                self.assertEqual(self.state(events), "indeterminate")

    def test_omitted_preferences_keep_binding_marker_and_timing_checks(self):
        baseline = self.events()
        for field in ("reasoning_summary", "personality", "service_tier"):
            del baseline[3]["payload"]["thread_settings"][field]
        for change in (lambda p: p.update(thread_id="foreign-thread"),
                lambda p: p["thread_settings"].update(cwd="/other/workspace"),
                lambda p: p["thread_settings"].update(runtime_workspace_roots=[]),
                lambda p: p["thread_settings"].update(runtime_workspace_roots=["relative"]),
                lambda p: p["thread_settings"].update(permission_profile=None),
                lambda p: p["thread_settings"].update(unknown_setting="unknown")):
            events = deepcopy(baseline)
            change(events[3]["payload"])
            self.assertEqual(self.state(events), "indeterminate")
        events = deepcopy(baseline)
        del events[4]
        self.assertEqual(self.state(events), "absent")
        events = deepcopy(baseline)
        marker = events.pop(4)
        events.insert(5, marker)
        self.assertEqual(self.state(events), "late")

    def test_catalog_definitions_cannot_hide_calls_or_unknown_shapes(self):
        for change in (lambda p: p.update(role="assistant"),
                lambda p: p.update(call_id="invocation"),
                lambda p: p["tools"][0]["tools"][0].update(type="function_call"),
                lambda p: p["tools"][0]["tools"][0].update(arguments="{}"),
                lambda p: p["tools"][0]["tools"][0].update(strict="true"),
                lambda p: p["tools"][0]["tools"][1].update(format=None),
                lambda p: p.update(tools=[]),
                lambda p: p.update(tools=p["tools"] * 257)):
            events = self.events()
            change(events[2]["payload"])
            self.assertEqual(self.state(events), "indeterminate")

    def test_foreign_or_malformed_settings_do_not_establish_timing(self):
        for change in (lambda p: p.update(thread_id="different-thread"),
                lambda p: p["thread_settings"].update(cwd="/different/repository"),
                lambda p: p["thread_settings"].update(runtime_workspace_roots=["relative"]),
                lambda p: p["thread_settings"].update(disabled_plugin_ids="plugin"),
                lambda p: p["thread_settings"].update(permission_profile="profile"),
                lambda p: p["thread_settings"].update(unknown_event=True)):
            events = self.events()
            change(events[3]["payload"])
            self.assertEqual(self.state(events), "indeterminate")
        events = self.events()
        events[0]["payload"]["runtime_workspace_roots"] = ["/different/repository"]
        self.assertEqual(self.state(events), "indeterminate")

    def test_catalog_and_settings_never_supply_missing_activation(self):
        events = self.events()
        del events[4]
        self.assertEqual(self.state(events), "absent")

    def test_actual_work_before_activation_remains_late(self):
        events = self.events()
        marker = events.pop(4)
        events.insert(5, marker)
        self.assertEqual(self.state(events), "late")

    def test_unknown_pre_activation_activity_remains_indeterminate(self):
        events = self.events()
        events.insert(4, {"type": "event_msg", "payload": {"type": "unrecognized_activity"}})
        self.assertEqual(self.state(events), "indeterminate")

    def test_conflicting_or_malformed_activation_remains_invalid(self):
        for text, expected in (("invalid", "malformed"), ("0" * 64, "binding_mismatch")):
            from codex_events import ACTIVATION_PREFIX, ACTIVATION_SUFFIX
            events = self.events()
            events[4]["payload"]["content"][0]["text"] = ACTIVATION_PREFIX + text + ACTIVATION_SUFFIX
            self.assertEqual(self.state(events), expected)


class McpCompletionTests(unittest.TestCase):
    def setUp(self):
        self.payloads = [json.loads(line)["payload"] for line in
                         (HERE / "fixtures/legacy-content-wrapped-mcp.jsonl").read_text().splitlines()
                         if json.loads(line).get("payload", {}).get("type") == "mcp_tool_call_end"]

    def test_supported_representations_are_equivalent(self):
        for payload in self.payloads:
            wrapped = normalize_mcp_completion(payload)
            self.assertEqual(wrapped[3:], ("succeeded", None))
            envelope = json.loads(payload["result"]["Ok"]["content"][0]["text"])
            direct = deepcopy(payload)
            direct["result"]["Ok"] = envelope
            self.assertEqual(normalize_mcp_completion(direct), wrapped)
            both = deepcopy(payload)
            both["result"]["Ok"].update(isError=False, structuredContent=envelope["structuredContent"])
            self.assertEqual(normalize_mcp_completion(both), wrapped)
            current = {"type": "item_completed", "thread_id": "fixture-session", "turn_id": "fixture-turn",
                       "item": {"type": "McpToolCall", "id": payload["call_id"],
                                **payload["invocation"], "status": "completed", "result": both["result"]["Ok"]}}
            self.assertEqual(normalize_current_mcp_completion(current, "fixture-session")[1:], wrapped)

    def test_native_mcp_time_boundary_is_conservative_at_equal_milliseconds(self):
        timestamps = [0, 1100, 2000, 2250, 5001, 6000]
        turn = WorkTurn("native", 0, 5, "completed")
        timing = {"started_at_ms": 2, "completed_at_ms": 5}
        self.assertEqual(native_invocation_boundary(timestamps, turn, 4, timing), 2)
        for change in ({"started_at_ms": 0}, {"started_at_ms": True},
                       {"completed_at_ms": 6}, {"completed_at_ms": 1}):
            self.assertIsNone(native_invocation_boundary(timestamps, turn, 4, timing | change))
        self.assertIsNone(native_invocation_boundary(None, turn, 4, timing))
        self.assertIsNone(native_invocation_boundary(timestamps, turn, 5, timing))

    def test_conflicting_direct_nested_and_inner_results_fail(self):
        for field, value in (("isError", True), ("structuredContent", {"conflict": True})):
            payload = deepcopy(self.payloads[0])
            payload["result"]["Ok"][field] = value
            with self.assertRaises(EvidenceError):
                normalize_mcp_completion(payload)
        payload = deepcopy(self.payloads[0])
        envelope = json.loads(payload["result"]["Ok"]["content"][0]["text"])
        envelope["content"][0]["text"] = '{"conflict":true}'
        payload["result"]["Ok"]["content"][0]["text"] = json.dumps(envelope)
        with self.assertRaises(EvidenceError):
            normalize_mcp_completion(payload)

    def test_current_transport_error_is_bound_but_never_a_success_result(self):
        base = self.payloads[0]
        message = "Requested publication changed during reading"
        failure = {"type": "item_completed", "thread_id": "fixture-session", "turn_id": "fixture-turn",
            "item": {"type": "McpToolCall", "id": base["call_id"], **base["invocation"],
                "status": "failed", "error": {"message": message}}}
        self.assertEqual(normalize_current_mcp_completion(failure, "fixture-session")[3:],
            ({}, "failed", message))
        failure["item"]["status"] = "completed"
        self.assertEqual(normalize_current_mcp_completion(failure, "fixture-session")[3:],
            ({}, "failed", "malformed_mcp_completion"))

    def test_serialized_structured_result_with_display_text(self):
        for payload in self.payloads:
            expected = normalize_mcp_completion(payload)
            envelope = json.loads(payload["result"]["Ok"]["content"][0]["text"])
            envelope["content"] = [{"type": "text", "text": "Exact Product result is in structuredContent."}]
            direct = deepcopy(payload)
            direct["result"]["Ok"] = envelope
            self.assertEqual(normalize_mcp_completion(direct), expected)
            wrapped = deepcopy(payload)
            wrapped["result"]["Ok"]["content"][0]["text"] = json.dumps(envelope)
            self.assertEqual(normalize_mcp_completion(wrapped), expected)
            current = {"type": "item_completed", "thread_id": "fixture-session", "turn_id": "fixture-turn",
                       "item": {"type": "McpToolCall", "id": payload["call_id"],
                                **payload["invocation"], "status": "completed", "result": wrapped["result"]["Ok"]}}
            self.assertEqual(normalize_current_mcp_completion(current, "fixture-session")[1:], expected)

    def test_display_text_never_repairs_missing_or_truncated_structured_results(self):
        for text in ("Exact Product result is in structuredContent.", '{"project_id":"truncated',
                     '["truncated', '"truncated', "null", "false", "[]", '"display"'):
            for complete_structured in (False, True):
                envelope = {"isError": False, "content": [{"type": "text", "text": text}]}
                if complete_structured:
                    envelope["structuredContent"] = {"project_id": "fixture-project"}
                if complete_structured and text == "Exact Product result is in structuredContent.":
                    continue
                payload = deepcopy(self.payloads[0])
                payload["result"]["Ok"]["content"][0]["text"] = json.dumps(envelope)
                self.assertEqual(normalize_mcp_completion(payload)[4], "malformed_mcp_completion")

    def test_direct_product_json_copy_must_agree_even_with_envelope_named_domain_fields(self):
        payload = deepcopy(self.payloads[0])
        product = {"project_id": "fixture-project", "content": "domain body", "isError": "domain state"}
        payload["result"]["Ok"] = {"isError": False, "structuredContent": product,
                                  "content": [{"type": "text", "text": json.dumps(product)}]}
        self.assertEqual(normalize_mcp_completion(payload)[2], product)
        payload["result"]["Ok"]["content"][0]["text"] = '{"project_id":"other"}'
        with self.assertRaises(EvidenceError):
            normalize_mcp_completion(payload)

    def test_malformed_and_arbitrary_text_fail_closed(self):
        for text in ("success", "{}", "[]", '{"isError":false',
                     json.dumps({"isError": "false", "structuredContent": {}}),
                     json.dumps({"isError": False, "structuredContent": {}, "content": [{"type": "text", "text": "{"}]}),
                     "x" * (MAX_MCP_CONTENT_RESULT_CHARS + 1)):
            payload = deepcopy(self.payloads[0])
            payload["result"]["Ok"]["content"][0]["text"] = text
            self.assertEqual(normalize_mcp_completion(payload)[4], "malformed_mcp_completion")
        for content in ([{"type": "image", "data": "ignored"}], [{"type": "text", "text": "{}"}] * 2):
            payload = deepcopy(self.payloads[0])
            payload["result"]["Ok"]["content"] = content
            self.assertEqual(normalize_mcp_completion(payload)[4], "malformed_mcp_completion")

    def test_errors_and_minimal_envelope(self):
        for error in (False, True):
            payload = deepcopy(self.payloads[0])
            payload["result"]["Ok"] = {"content": [{"type": "text", "text": json.dumps({
                "isError": error, "structuredContent": {"error": "fixture_error"},
            })}]}
            self.assertEqual(normalize_mcp_completion(payload)[3:],
                             ("failed", "fixture_error") if error else ("succeeded", None))
        payload["result"] = {"Err": "transport_error"}
        self.assertEqual(normalize_mcp_completion(payload)[3:], ("failed", "transport_error"))

    def test_capture_normalization(self):
        capture = load_codex_capture(HERE / "fixtures/legacy-content-wrapped-mcp.jsonl")
        self.assertEqual(capture.evidence_transport_issues, ())
        self.assertEqual([call.operation for call in capture.tool_calls], ["recall", "materiality_review"])
        self.assertTrue(all(call.outcome == "succeeded" for call in capture.tool_calls))

    def test_direct_static_mcp_wrapper_matches_assigned_invocation(self):
        from codex_events import parse_mcp_wrapper
        arguments = '{project_id:"fixture-project"}'
        direct = f'text(await tools.mcp__volicord__recall({arguments}));'
        assigned = f'const r=await tools.mcp__volicord__recall({arguments});text(r);'
        self.assertEqual(parse_mcp_wrapper(direct), parse_mcp_wrapper(assigned))
        self.assertIsNotNone(parse_mcp_wrapper(direct))

    def test_direct_mcp_requires_one_literal_call(self):
        from codex_events import parse_mcp_wrapper
        for source in ('text(await tools.mcp__volicord__recall(load("arguments")));',
                'text(await tools.mcp__volicord__recall({project_id:dynamic}));',
                'text(await tools.mcp__other__recall({}));',
                'text(await tools.mcp__volicord__recall({}));text(await tools.mcp__volicord__recall({}));',
                'if(enabled)text(await tools.mcp__volicord__recall({}));',
                'text(await tools.mcp__volicord__recall({}));unknown();'):
            self.assertIsNone(parse_mcp_wrapper(source), source)

    def test_direct_mcp_completion_retains_invocation_order_and_argument_binding(self):
        original = [json.loads(line) for line in
                    (HERE / "fixtures/legacy-content-wrapped-mcp.jsonl").read_text().splitlines()]
        for mismatch in (False, True):
            events, expected_sequences = [], []
            for event in original:
                payload = event["payload"]
                if payload.get("type") == "mcp_tool_call_end":
                    invocation = payload["invocation"]
                    arguments = {} if mismatch else invocation["arguments"]
                    expected_sequences.append(len(events))
                    events.append({"type": "response_item", "payload": {
                        "type": "custom_tool_call", "name": "exec", "status": "completed",
                        "call_id": "wrapper-" + payload["call_id"],
                        "internal_chat_message_metadata_passthrough": {"turn_id": "fixture-turn"},
                        "input": 'text(await tools.mcp__volicord__' + invocation["tool"]
                            + '(' + json.dumps(arguments) + '));'}})
                events.append(event)
            capture = CaptureProvenanceTests.load(self, events)
            if mismatch:
                self.assertTrue(all(call.outcome == "failed" for call in capture.tool_calls))
                self.assertTrue(all(call.error == "mcp_wrapper_completion_mismatch"
                                    for call in capture.tool_calls))
                self.assertEqual(capture.observed_metadata["mcp_invocations"], {})
            else:
                self.assertEqual([capture.observed_metadata["mcp_invocations"][call.call_id]
                                  for call in capture.tool_calls], expected_sequences)
                self.assertTrue(all(call.outcome == "succeeded" for call in capture.tool_calls))


class CurrentExecutionTests(unittest.TestCase):
    def capture(self, body):
        events = [json.loads(line) for line in
                  (HERE / "fixtures/current-codex-execution-evidence.jsonl").read_text().splitlines()]
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "capture.jsonl"
            path.write_text("".join(json.dumps(e) + "\n" for e in [*events[:3], *body]))
            return load_codex_capture(path)

    def command(self, source, parts, *, raw_output=None, call_id='test'):
        metadata = {"turn_id": "sanitized-execution-turn"}
        return self.capture([
            {"type": "response_item", "payload": {"type": "custom_tool_call", "name": "exec",
             "status": "completed", "call_id": call_id, "input": source,
             "internal_chat_message_metadata_passthrough": metadata}},
            {"type": "response_item", "payload": {"type": "custom_tool_call_output", "call_id": call_id,
             "output": raw_output if raw_output is not None else [{"type": "input_text", "text": p} for p in
                        ["Script completed\nWall time 0.1 seconds\nOutput:\n", *parts]],
             "internal_chat_message_metadata_passthrough": metadata}},
        ])

    def test_optional_file_change_streams(self):
        item = {"type": "FileChange", "id": "file", "status": "completed",
                "changes": {"src/lib.rs": {"type": "update", "unified_diff": "@@\n-old\n+new\n", "move_path": None}}}
        for streams in ({}, {"stdout": ""}, {"stderr": ""}, {"stdout": "", "stderr": ""}):
            with self.subTest(streams=streams):
                capture = self.capture([{"type": "event_msg", "payload": {"type": "item_completed",
                    "thread_id": "sanitized-execution-session", "turn_id": "sanitized-execution-turn",
                    "item": {**item, **streams}}}])
                self.assertEqual([p.paths for p in capture.path_observations], [("src/lib.rs",)])
                self.assertFalse(capture.evidence_transport_issues)
        for mutation in ({"stdout": None}, {"stderr": 0}, {"changes": {}}, {"changes": {"src/lib.rs": {"type": "update"}}}):
            capture = self.capture([{"type": "event_msg", "payload": {"type": "item_completed",
                "thread_id": "sanitized-execution-session", "turn_id": "sanitized-execution-turn",
                "item": {**item, **mutation}}}])
            self.assertFalse(capture.path_observations)
            self.assertEqual(capture.evidence_transport_issues[0].reason, "malformed_file_change")

    def test_exec_progress_notifications_do_not_replace_terminal_output(self):
        metadata = {"turn_id": "sanitized-execution-turn"}
        call = {"type": "response_item", "payload": {"type": "custom_tool_call",
            "call_id": "cell", "name": "exec", "status": "completed",
            "input": 'notify({step: 1}); text(await tools.exec_command({cmd:"cargo test"}));',
            "internal_chat_message_metadata_passthrough": metadata}}
        terminal = {"type": "response_item", "payload": {"type": "custom_tool_call_output",
            "call_id": "cell", "id": "ctco_terminal", "output": [
                {"type": "input_text", "text": "Script completed\nWall time 0.1 seconds\nOutput:\n"},
                {"type": "input_text", "text": '{"output":"tests passed","exit_code":0}'},
            ], "internal_chat_message_metadata_passthrough": metadata}}
        progress = {"type": "response_item", "payload": {"type": "custom_tool_call_output",
            "call_id": "cell", "id": "ctco_progress", "name": "exec",
            "output": '{"output":"progress","exit_code":0}',
            "internal_chat_message_metadata_passthrough": metadata}}
        another_progress = deepcopy(progress)
        another_progress["payload"].update(id="ctco_next", output="after six pages")
        capture = self.capture([call, terminal, progress, another_progress])
        self.assertFalse(capture.commands)
        self.assertEqual(len(capture.execution_wrappers), 1)
        wrapper = capture.execution_wrappers[0]
        self.assertEqual(wrapper.state, "unsupported")
        self.assertEqual(wrapper.completion_sequence, wrapper.sequence + 1)

        yielded = deepcopy(terminal)
        yielded["payload"]["output"] = "Script running with cell ID 47\nWall time 1.0 seconds\nOutput:\n"
        capture = self.capture([call, yielded, progress, another_progress])
        self.assertFalse(capture.commands)
        self.assertEqual(len(capture.execution_wrappers), 1)
        wrapper = capture.execution_wrappers[0]
        self.assertEqual(wrapper.state, "unsupported")
        self.assertEqual(wrapper.completion_sequence, wrapper.sequence + 1)
        for change in ({"name": "exec"}, {"output": "still running"}):
            with self.subTest(change=change), self.assertRaisesRegex(EvidenceError, "reuses a custom call output identity"):
                malformed = yielded | {"payload": yielded["payload"] | change}
                self.capture([call, malformed, progress])

        for change in ({"id": "ctco_terminal"}, {"id": None}, {"name": None},
                       {"output": terminal["payload"]["output"]},
                       {"internal_chat_message_metadata_passthrough": {"turn_id": "other-turn"}}):
            with self.subTest(change=change), self.assertRaisesRegex(EvidenceError, "reuses a custom call output identity"):
                malformed = progress | {"payload": progress["payload"] | change}
                self.capture([call, terminal, malformed])
        for source in ('text("notify(1)");', '// notify(1)\ntext("done");', 'elsewhere.notify(1);'):
            with self.subTest(source=source), self.assertRaisesRegex(EvidenceError, "reuses a custom call output identity"):
                unsupported = call | {"payload": call["payload"] | {"input": source}}
                self.capture([unsupported, terminal, progress])
        with self.assertRaisesRegex(EvidenceError, "reuses a custom call output identity"):
            self.capture([call, terminal, progress, progress])

    def test_current_exit_templates_and_literal_workdir(self):
        for marker in ("exit=", "exit_code=", "EXIT:", "EXIT ", "exit:", "\\nEXIT:", "EXIT_CODE="):
            with self.subTest(marker=marker):
                capture = self.command('const wd="/phase8/repository"; const r=await tools.exec_command({cmd:"rg --files",workdir:wd});'
                    + 'text(r.output); text(`' + marker + '${r.exit_code}`);', ["src/lib.rs", marker.replace("\\n", "\n") + "0"])
                self.assertEqual(len(capture.commands), 1)
                self.assertEqual(capture.commands[0].exit_code, 0)
                self.assertEqual(capture.commands[0].parsed_command["workdir"], "/phase8/repository")

    def test_historical_entries_preserve_order_and_completion(self):
        calls = 'tools.exec_command({cmd:"sed -n \'1,40p\' src/a.py"}),tools.exec_command({cmd:"python3 /tmp/x.py"})'
        prefix = 'const rs=await Promise.all([' + calls + ']);'
        for label in ("", "FILE"):
            forward = 'for (const [i,r] of rs.entries()){text(`---' + label + '${i} exit=${r.exit_code}\\n${r.output}`)}'
            outputs = ["source\nexit_code=99\n", "experiment\n"]
            capture = self.command(prefix + forward, [f"---{label}{i} exit={code}\n{output}"
                for i, (code, output) in enumerate(zip((0, 3), outputs))])
            self.assertEqual([c.parsed_command["cmd"] for c in capture.commands],
                             ["sed -n '1,40p' src/a.py", "python3 /tmp/x.py"])
            self.assertEqual([c.output for c in capture.commands], outputs)
            self.assertEqual([c.exit_code for c in capture.commands], [0, 3])
            self.assertEqual([c.group_index for c in capture.commands], [0, 1])
            self.assertTrue(all(c.termination == "exited" and c.evidence_state == "completed"
                                and c.sequence < c.completion_sequence and c.execution_identity
                                for c in capture.commands))
            for parts in (["---0 exit=0\nsource"], ["---1 exit=0\na", "---0 exit=0\nb"],
                          ["---0 exit=0\na", "---0 exit=0\nb"],
                          ["---0 exit=undefined\na", "---1 exit=0\nb"],
                          ["---0 exit=true\na", "---1 exit=0\nb"],
                          ["---0 exit=0\na", "---1 exit=0\nb", "extra"]):
                rejected = self.command(prefix + forward, parts)
                self.assertTrue(all(c.exit_code is None for c in rejected.commands))
        forward = 'for (const [i,r] of rs.entries()){text(`---${i} exit=${r.exit_code}\\n${r.output}`)}'
        for source in (prefix + forward.replace('r.exit_code', 'rs[0].exit_code'),
                       prefix + forward.replace('r.output', 'rs[1].output'),
                       prefix + forward.replace('rs.entries()', 'rs.reverse().entries()'),
                       prefix + forward.replace('[i,r]', '[i,i]'),
                       prefix + forward.replace('r.exit_code', 'r.exit_code || 0'),
                       prefix + forward + 'arbitrary();',
                       prefix.replace('"python3 /tmp/x.py"', 'makeCommand()') + forward,
                       prefix.replace('),tools', '),,tools') + forward,
                       prefix.replace('[tools', '[,tools') + forward):
            self.assertIsNone(parse_custom_call(source), source)
        output_only = self.command('const r=await tools.exec_command({cmd:"python3 /tmp/x.py"});text(r.output);',
                                   ["exit_code=0"])
        self.assertIsNone(output_only.commands[0].exit_code)
        self.assertEqual(output_only.commands[0].evidence_state, "indeterminate")

    def test_direct_and_split_numeric_projections(self):
        prefix = 'const r=await tools.exec_command({cmd:"pytest"});'
        for fields in ("exit_code:r.exit_code", "exit_code:r.exit_code,session_id:r.session_id",
                       "output:r.output,exit_code:r.exit_code,session_id:r.session_id"):
            for split in (False, True):
                for code in (0, 1, None):
                    with self.subTest(fields=fields, split=split, code=code):
                        status = {"exit_code": code}
                        if "output:" in fields:
                            status["output"] = "tests passed"
                        capture = self.command(prefix + ('text(r.output);' if split else '')
                            + 'text(JSON.stringify({' + fields + '}));',
                            (["tests passed"] if split else []) + [json.dumps(status)])
                        self.assertEqual(len(capture.commands), 1)
                        self.assertEqual(capture.commands[0].exit_code, code)
                        self.assertEqual(capture.commands[0].evidence_state,
                                         "completed" if code is not None else "indeterminate")

    def test_projection_rejects_invented_or_unbounded_members(self):
        prefix = 'const r=await tools.exec_command({cmd:"pytest"});'
        for fields in ("exit_code:0", "exit_code:other.exit_code", "exit_code:r.output",
                       "exit_code:r.exit_code,secret:r.secret", "exit_code:r.exit_code||0"):
            self.assertIsNone(parse_custom_call(prefix + 'text(JSON.stringify({' + fields + '}));'))

    def test_projection_continuation_needs_exact_session(self):
        metadata = {"turn_id": "sanitized-execution-turn"}
        for split in (False, True):
            for session in (73, 74):
                events = []
                calls = [
                    ('const r=await tools.exec_command({cmd:"pytest"});'
                     + ('text(r.output);' if split else '')
                     + 'text(JSON.stringify({exit_code:r.exit_code,session_id:r.session_id}));',
                     (["pending"] if split else []) + ['{"exit_code":null,"session_id":73}']),
                    (f'const r=await tools.write_stdin({{session_id:{session}}});text(r);',
                     ['{"exit_code":0,"output":"done"}'])]
                for index, (source, parts) in enumerate(calls):
                    events.extend([
                        {"type": "response_item", "payload": {"type": "custom_tool_call", "name": "exec",
                         "status": "completed", "call_id": str(index), "input": source, "internal_chat_message_metadata_passthrough": metadata}},
                        {"type": "response_item", "payload": {"type": "custom_tool_call_output", "call_id": str(index),
                         "output": [{"type": "input_text", "text": p} for p in
                                    ["Script completed\nWall time 0.1 seconds\nOutput:\n", *parts]],
                         "internal_chat_message_metadata_passthrough": metadata}}])
                capture = self.capture(events)
                self.assertEqual(len(capture.commands), 1)
                self.assertEqual(capture.commands[0].exit_code, 0 if session == 73 else None)

    def test_exact_status_and_numeric_types(self):
        source = 'const r=await tools.exec_command({cmd:"pytest"});text(`EXIT_CODE=${r.exit_code}`);'
        self.assertEqual(self.command(source, ["EXIT_CODE=0"]).commands[0].exit_code, 0)
        for status in ("EXIT_CODE=undefined", "EXIT_CODE=0 tests passed", "prefix EXIT_CODE=0"):
            self.assertIsNone(self.command(source, [status]).commands[0].exit_code)
        source = 'const r=await tools.exec_command({cmd:"pytest"});text(JSON.stringify({exit_code:r.exit_code}));'
        for status in ({}, {"exit_code": True}, {"exit_code": "0"}, {"exit_code": 2**31}):
            self.assertIsNone(self.command(source, [json.dumps(status)]).commands[0].exit_code)
        signaled = self.command(source, [json.dumps({'exit_code': -9})]).commands[0]
        self.assertEqual((signaled.exit_code, signaled.termination, signaled.signal_number), (-9, 'signaled', 9))
        self.assertEqual(signaled.output_state, 'missing')

    def test_supported_forwarding_preserves_signal_and_available_stream_scope(self):
        prefix = 'const r=await tools.exec_command({cmd:"pytest"});'
        for suffix, parts, state in (
            ('text(r.output);text(`exit=${r.exit_code}`);', ['interrupted\n', 'exit=-9'], 'retained'),
            ('text(`exit=${r.exit_code}`);', ['exit=-9'], 'missing'),
            ('text(r.output);text(JSON.stringify({exit_code:r.exit_code}));',
                ['interrupted\n', json.dumps({'exit_code': -9})], 'retained'),
            ('text(JSON.stringify({output:r.output,exit_code:r.exit_code}));',
                [json.dumps({'output': 'interrupted\n', 'exit_code': -9})], 'retained')):
            with self.subTest(suffix=suffix):
                command = self.command(prefix + suffix, parts).commands[0]
                self.assertEqual((command.exit_code, command.termination, command.signal_number), (-9, 'signaled', 9))
                self.assertEqual(command.output_state, state)
        source = ('const [a,b]=await Promise.all([tools.exec_command({cmd:"pytest"}),'
            'tools.exec_command({cmd:"pytest"})]);text(JSON.stringify({a,b}));')
        commands = self.command(source, [json.dumps({'a': {'output': 'interrupted', 'exit_code': -9},
            'b': {'output': 'retry passed', 'exit_code': 0}})]).commands
        self.assertEqual([c.exit_code for c in commands], [-9, 0])
        self.assertEqual([c.output_state for c in commands], ['retained', 'retained'])
        commands = self.command(source, [json.dumps({'a': {'output': 'actual failure text', 'exit_code': True},
            'b': {'output': 'actual retry text', 'exit_code': 0}})]).commands
        self.assertEqual([c.exit_code for c in commands], [None, 0])
        self.assertEqual(commands[0].output, 'actual failure text')
        self.assertEqual(commands[0].evidence_state, 'indeterminate')

    def test_current_validation_programs(self):
        from codex_events import command_role
        for cmd in ("MODE=test PYTHONPATH=src python3 -m pytest", "/tmp/venv/bin/ruff check .",
                    "python -m sphinx -b html docs out", "python3 -m ruff check .",
                    "sphinx-build -b html docs out", "ruff format --check ."):
            self.assertEqual(command_role({"cmd": cmd}), "validation", cmd)
        for cmd in ("MODE=$(true) pytest", "MODE=`true` pytest", "MODE=${VALUE} pytest",
                    "ruff rule ALL", "ruff format .", "python3 -m ruff rule ALL"):
            self.assertEqual(command_role({"cmd": cmd}), "unknown", cmd)
        for cmd in ("ruff check --help", "sphinx-build --version", "python -m sphinx --help"):
            self.assertEqual(command_role({"cmd": cmd}), "report", cmd)

    def test_destructured_promise_and_uncorrelated_completion(self):
        prefix = 'const [a,b]=await Promise.all([tools.exec_command({cmd:"rg --files"}),tools.exec_command({cmd:"git diff --check"})]);'
        capture = self.command(prefix + 'text(JSON.stringify({a,b}));',
            [json.dumps({"a": {"output": "src/lib.rs", "exit_code": 0}, "b": {"output": "", "exit_code": 2}})])
        self.assertEqual([c.exit_code for c in capture.commands], [0, 2])
        capture = self.command(prefix + 'text("files:"+a.output+"diff:"+b.output);', ["files:src/lib.rsdiff:"])
        self.assertEqual([c.evidence_state for c in capture.commands], ["indeterminate"] * 2)
        capture = self.command('const r=await tools.exec_command({cmd:"rg --files"});text(r.output);text(`exit=${r.exit_code}`);', ["src/lib.rs", "exit=undefined"])
        self.assertEqual(len(capture.commands), 1)
        self.assertIsNone(capture.commands[0].exit_code)

    def test_codex_issue_passes_blocker_validator(self):
        import harness as h
        from codex_events import EvidenceTransportIssue
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            head = h.git_head(h.ROOT)
            descriptor = real_session_fixture("volicord", 1, head, root, materiality_obligations="research_or_no_question")
            capture = load_codex_capture(root / descriptor["evidence"]["captures"]["work"]["file"])
            capture = replace(capture, path_observations=(), evidence_transport_issues=(
                EvidenceTransportIssue(10, capture.user_turns[0].turn_id, "file", "codex", None, "malformed_file_change"),))
            result = h.build_work_observation(head, descriptor, "0" * 64, capture)
            self.assertEqual(result["classification"], "evidence_transport_failure")
            h.validate_work_observation(result)

    def test_labeled_results_and_malformed_completion(self):
        prefix = 'const [a,b]=await Promise.all([tools.exec_command({cmd:"rg --files"}),tools.exec_command({cmd:"git diff --check"})]);'
        capture = self.command(prefix + 'text("files:"+JSON.stringify(a));text("diff:"+JSON.stringify(b));',
            ['files:{"output":"src/lib.rs","exit_code":0}', 'diff:{"output":"","exit_code":1}'])
        self.assertEqual([c.exit_code for c in capture.commands], [0, 1])
        for value in ('{"output":0,"exit_code":0}', '{"output":"","exit_code":true}', 'broken'):
            capture = self.command('const r=await tools.exec_command({cmd:"rg --files"});text(r);', [value])
            self.assertIsNone(capture.commands[0].exit_code)
            self.assertEqual(capture.evidence_transport_issues[0].reason, "malformed_exec_completion")

    def test_yielded_and_failed_cells_are_not_malformed_command_results(self):
        source = 'const r=await tools.exec_command({cmd:"rg --files"});text(r);'
        for status in ("running with cell ID 40", "failed"):
            for as_parts in (False, True):
                output = f"Script {status}\nWall time 31.0 seconds\nOutput:\nexit=0"
                if as_parts:
                    output = [{"type": "input_text", "text": output}]
                capture = self.command(source, [], raw_output=output)
                self.assertEqual(len(capture.commands), 1)
                self.assertIsNone(capture.commands[0].exit_code)
                self.assertEqual(capture.commands[0].evidence_state, "indeterminate")
                self.assertEqual(capture.evidence_transport_issues[0].reason, "command_completion_indeterminate")

    def test_observed_repository_output_does_not_invent_numeric_exit(self):
        import harness as h
        from codex_events import bounded_repository_observation, command_role
        output = "src/main.rs:12:struct Tags { output_json: bool }\nsrc/tags.rs:32:fn generate_tags(source: &str) -> Tags {"
        command = "rg -n 'Tags|generate_tags' src/main.rs src/tags.rs | head -120"
        capture = self.command('const r=await tools.exec_command(' + json.dumps({"cmd": command}) + ');text(r.output);', [output])
        observed = capture.commands[0]
        self.assertIsNone(observed.exit_code)
        self.assertEqual(observed.evidence_state, "indeterminate")
        self.assertTrue(bounded_repository_observation(observed, capture.cwd))
        evidence = h.repository_investigation_evidence(capture, after_sequence=0, before_sequence=1000)
        self.assertEqual(evidence["state"], "complete")
        validation = replace(observed, parsed_command={"cmd": "cargo test"}, output="test result: ok. 100 passed")
        self.assertFalse(h.meaningful_resume_validation(replace(capture, commands=(validation,)), 0)["qualified"])
        for cmd in ("echo '" + output + "'", "cat /tmp/report", "cat ../report", "cat .local/report",
            "rg -n Tags /tmp/report", "rg -n Tags src --pre script", "rg -n Tags src | python3 script.py"):
            self.assertFalse(bounded_repository_observation(replace(observed, parsed_command={"cmd": cmd}), capture.cwd), cmd)
        for text in ("", "I inspected the repository.", "other/file.rs:12:struct Tags { output_json: bool }\nother/file.rs:32:fn generate_tags(source: &str) -> Tags {"):
            self.assertFalse(bounded_repository_observation(replace(observed, output=text), capture.cwd))
        for cmd in ("cat src/main.rs", "sed -n '1,20p' src/main.rs", "nl -ba src/main.rs"):
            self.assertTrue(bounded_repository_observation(replace(observed, parsed_command={"cmd": cmd},
                output="struct Tags { output_json: bool, errors: Vec<String> }\nfn generate_tags(source: &str) -> Tags {"), capture.cwd))
        for cmd in ("cargo test || true", "cargo test; true", "cargo test | cat", "cargo test\necho success",
            "sed -n '1,20p' src/a.rs -e 'w changed'", "find . -delete", "fd -x touch output", "sort -o output input"):
            self.assertEqual(command_role({"cmd": cmd}), "unknown", cmd)
        for cmd in ("cargo test", "env XDG_CACHE_HOME=/tmp/cache cargo test --lib", "python3 -m unittest",
            "scripts/validate focused checks -- cargo clippy", "bash -lc 'cargo test && cargo clippy'"):
            self.assertEqual(command_role({"cmd": cmd}), "validation", cmd)
        for cmd in ("nl -ba src/main.rs | sed -n '1,20p;40,50p'", "nl -ba src/a.rs | sed -n '1,20p'\nnl -ba src/b.rs | sed -n '1,20p'\n"):
            self.assertEqual(command_role({"cmd": cmd}), "inspection", cmd)

    def test_dynamic_calls_remain_unsupported(self):
        for source in ('const wd=load("wd");const r=await tools.exec_command({cmd:"rg --files",workdir:wd});text(r);',
                       'const r=await tools.exec_command({cmd:makeCommand()});text(r);',
                       'const [a,b]=await Promise.all(commands.map(c=>tools.exec_command(c)));text(JSON.stringify({a,b}));'):
            self.assertIsNone(parse_custom_call(source))

    def test_direct_calls_and_ordered_results_keep_distinct_execution_identities(self):
        source = ('text(await tools.exec_command({cmd:"cargo test"}));\n'
            'text(await tools.exec_command({cmd:"python3 -m pytest -q"}));')
        capture = self.command(source, [json.dumps({'output': 'first', 'exit_code': 143}),
            json.dumps({'output': 'second', 'exit_code': 0})])
        self.assertEqual([c.exit_code for c in capture.commands], [143, 0])
        self.assertEqual([c.output for c in capture.commands], ['first', 'second'])
        self.assertEqual([c.execution_identity for c in capture.commands], ['custom_call:test:0', 'custom_call:test:1'])
        self.assertEqual([c.group_index for c in capture.commands], [0, 1])
        for parts in ([json.dumps({'output': 'only one', 'exit_code': 0})],
                [json.dumps({'output': 'a', 'exit_code': 0})] * 3):
            ambiguous = self.command(source, parts)
            self.assertEqual(len(ambiguous.commands), 2)
            self.assertTrue(all(c.exit_code is None for c in ambiguous.commands))

    def test_direct_continuation_is_joined_to_its_launch(self):
        source = ('text(await tools.exec_command({cmd:"cargo test",yield_time_ms:1000}));'
            'text(await tools.write_stdin({session_id:73,chars:"",yield_time_ms:1000}));'
            'text(await tools.exec_command({cmd:"git diff --stat"}));')
        capture = self.command(source, [json.dumps({'output': 'start\n', 'session_id': 73}),
            json.dumps({'output': 'done\n', 'exit_code': 0}), json.dumps({'output': 'diff', 'exit_code': 1})])
        self.assertEqual([c.exit_code for c in capture.commands], [0, 1])
        self.assertEqual(capture.commands[0].output, 'start\ndone\n')
        self.assertEqual(capture.commands[0].execution_identity, 'custom_call:test:0')
        self.assertEqual(capture.commands[0].continuation_coordinates[0][-1], 1)
        wrong = source.replace('session_id:73', 'session_id:74')
        self.assertIsNone(self.command(wrong, [json.dumps({'output': 'start', 'session_id': 73}),
            json.dumps({'output': 'unrelated', 'exit_code': 0}), json.dumps({'output': '', 'exit_code': 0})]).commands[0].exit_code)

    def test_patch_output_slot_cannot_supply_a_validation_result(self):
        source = ('text(await tools.apply_patch("*** Begin Patch\\n*** End Patch"));'
            'text(await tools.exec_command({cmd:"cargo test"}));')
        capture = self.command(source, ['{"output":"not a command","exit_code":0}',
            '{"output":"test failed","exit_code":101}'])
        self.assertEqual([(c.exit_code, c.group_index) for c in capture.commands], [(101, 1)])
        missing = self.command(source, ['{"output":"ambiguous","exit_code":0}'])
        self.assertEqual([(c.exit_code, c.group_index) for c in missing.commands], [(None, 1)])

    def test_wrapper_completion_cannot_supply_inner_success(self):
        source = 'text(await tools.exec_command({cmd:"cargo test"}));'
        for part in ('tests passed', '{"output":"passed"}',
                '{"output":"passed","exit_code":0,"exit_code":143}', '{"output":',
                '{"output":"passed","exit_code":true}'):
            capture = self.command(source, [part])
            self.assertIsNone(capture.commands[0].exit_code)
        signaled = self.command(source, ['{"output":"terminated","exit_code":-15}']).commands[0]
        self.assertEqual((signaled.exit_code, signaled.signal_number, signaled.termination), (-15, 15, 'signaled'))

    def test_duplicate_status_keys_cannot_overwrite_failure_in_existing_grammars(self):
        prefix = 'const r=await tools.exec_command({cmd:"cargo test"});'
        ambiguous = '{"output":"failed","exit_code":143,"exit_code":0}'
        for source, parts in ((prefix + 'text(r);', [ambiguous]),
                (prefix + 'text(r.output);text(JSON.stringify({exit_code:r.exit_code}));',
                    ['failed', '{"exit_code":143,"exit_code":0}']),
                ('const [a,b]=await Promise.all([tools.exec_command({cmd:"cargo test"}),tools.exec_command({cmd:"git diff --check"})]);'
                    + 'text("first:"+JSON.stringify(a));text("second:"+JSON.stringify(b));',
                    ['first:' + ambiguous, 'second:{"output":"","exit_code":0}'])):
            with self.subTest(source=source):
                capture = self.command(source, parts)
                self.assertIsNone(capture.commands[0].exit_code)
                self.assertEqual(capture.execution_wrappers[0].state, 'indeterminate')

    def test_malformed_process_ids_and_private_wrapper_ids_cannot_bind_success(self):
        source = 'text(await tools.exec_command({cmd:"cargo test"}));'
        for process in (True, '73', 73.0):
            with self.subTest(process=process):
                capture = self.command(source, [json.dumps({'output': 'done', 'exit_code': 0, 'session_id': process})])
                self.assertIsNone(capture.commands[0].exit_code)
                self.assertEqual(capture.execution_wrappers[0].state, 'indeterminate')
        continuation = source + 'text(await tools.write_stdin({session_id:1,chars:""}));'
        capture = self.command(continuation, ['{"output":"pending","session_id":1}',
            '{"output":"done","exit_code":0,"session_id":true}'])
        self.assertIsNone(capture.commands[0].exit_code)
        self.assertIn('continuation_result_unresolvable', capture.execution_wrappers[0].reasons)
        capture = self.command(source, ['{"output":"done","exit_code":0}'], call_id='private subject in identity')
        self.assertEqual(capture.commands, ())
        self.assertIsNone(capture.execution_wrappers[0].call_id)
        self.assertIn('wrapper_identity_unresolvable', capture.execution_wrappers[0].reasons)
        self.assertNotIn('private subject', json.dumps(capture.execution_evidence()))

    def test_tool_like_text_and_dynamic_direct_calls_are_not_normalized(self):
        for source in ('text("tools.exec_command({cmd: \\\"cargo test\\\"})");',
                '// tools.exec_command({cmd:"cargo test"})',
                '/* tools.exec_command({cmd:"cargo test"}) */ text("done");',
                'text(await tools.exec_command({cmd:load("cmd")}));',
                'text(await tools.exec_command({cmd:`cargo ${name}`}));'):
            self.assertIsNone(parse_custom_call(source))

    def test_unsupported_execution_reaches_final_consumers_without_private_bodies(self):
        import explanation_evidence
        import harness
        import interaction_diagnostics
        source = ('const r=await tools.exec_command({cmd:"volicord --json work explain prepare --work private-subject"});'
            'const p=JSON.parse(r.output);store("private-plan",p);text(p.plan);')
        capture = self.command(source, ['{"output":"private-output","exit_code":0}'])
        self.assertEqual(capture.commands, ())
        self.assertEqual(capture.execution_wrappers[0].state, 'unsupported')
        self.assertEqual(capture.execution_evidence()['state'], 'limited')
        self.assertIsNone(capture.execution_wrappers[0].observed_call_count)
        values = explanation_evidence.measured_cli_operations(capture)
        self.assertEqual(values[0]['operation'], 'execution_observation')
        self.assertIsNone(values[0]['result'])
        self.assertIsNone(values[0]['exit_code'])
        self.assertNotIn('private-plan', json.dumps(values))
        self.assertNotIn('private-output', json.dumps(values))
        summary = interaction_diagnostics.work_summary({}, capture, None, None)
        self.assertEqual(summary['sessions'][0]['execution_coverage']['unsupported_wrapper_count'], 1)
        validation = harness.meaningful_resume_validation(capture, 0)
        self.assertFalse(validation['qualified'])
        self.assertEqual(validation['unsupported_execution_count'], 1)
        self.assertEqual(harness.required_validation_machine_status(validation, {'state': 'unavailable'}), 'indeterminate')

    def test_tool_like_literals_comments_and_regex_are_not_execution_coverage(self):
        for source in ('text("tools.exec_command({cmd: \\\"cargo test\\\"})");',
                "text('tools.write_stdin({session_id:73})');",
                '// tools.exec_command({cmd:"cargo test"})',
                '/* tools.write_stdin({session_id:73}) */ text("done");',
                'text(`tools.exec_command({cmd:"cargo test"})`);',
                'text(/tools.exec_command\\(x\\)/.test("x"));'):
            with self.subTest(source=source):
                capture = self.command(source, ['unrelated'])
                self.assertEqual(capture.execution_wrappers, ())
                self.assertEqual(capture.execution_evidence()['state'], 'not_observed')
        dynamic_template = self.command('text(`${await tools.exec_command({cmd:load("cmd")})}`);', ['unknown'])
        self.assertEqual(dynamic_template.execution_wrappers[0].state, 'unsupported')

    def test_orphan_continuation_and_missing_or_truncated_result_are_explicit(self):
        orphan = self.command('text(await tools.write_stdin({session_id:73,chars:""}));',
            ['{"output":"done","exit_code":0}'])
        self.assertEqual(orphan.commands, ())
        self.assertIn('continuation_launch_unobserved', orphan.execution_wrappers[0].reasons)
        missing = self.command('text(await tools.exec_command({cmd:"cargo test"}));', ['{"output":'])
        self.assertEqual(missing.execution_wrappers[0].state, 'indeterminate')
        self.assertEqual(missing.commands[0].output_state, 'missing')
        truncated = self.command('text(await tools.exec_command({cmd:"cargo test",max_output_tokens:1000}));',
            ['{"output":"bounded output","exit_code":0,"original_token_count":5000}'])
        self.assertEqual(truncated.commands[0].output_state, 'truncated')
        self.assertEqual(truncated.commands[0].exit_code, 0)

    def test_unsupported_later_wrapper_cannot_certify_validation_success(self):
        import harness
        metadata = {'turn_id': 'sanitized-execution-turn'}
        body = []
        for identity, source in [('test', 'text(await tools.exec_command({cmd:"cargo test"}));'),
                ('unknown', 'text(await tools.exec_command({cmd:load("private-command")}));')]:
            body += [{'type': 'response_item', 'payload': {'type': 'custom_tool_call', 'name': 'exec',
                'status': 'completed', 'call_id': identity, 'input': source,
                'internal_chat_message_metadata_passthrough': metadata}},
                {'type': 'response_item', 'payload': {'type': 'custom_tool_call_output', 'call_id': identity,
                'output': [{'type': 'input_text', 'text': 'Script completed\nWall time 0.1 seconds\nOutput:\n'},
                    {'type': 'input_text', 'text': '{"output":"passed","exit_code":0}'}],
                'internal_chat_message_metadata_passthrough': metadata}}]
        result = harness.meaningful_resume_validation(self.capture(body), 0)
        self.assertEqual(result['terminal_exit_code'], 0)
        self.assertFalse(result['qualified'])
        self.assertTrue(result['incomplete_evidence'])


def check_capture_regressions():
    suite = unittest.TestSuite(unittest.defaultTestLoader.loadTestsFromTestCase(cls)
                               for cls in (CaptureProvenanceTests, FailedTurnCompletionTests, ActivationBookkeepingTests,
                                           McpCompletionTests, CurrentExecutionTests))
    result = unittest.TextTestRunner().run(suite)
    if not result.wasSuccessful():
        raise AssertionError("MCP completion transport regressions failed")


if __name__ == "__main__":
    check_capture_regressions()
