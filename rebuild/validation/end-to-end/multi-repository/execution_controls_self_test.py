"""Short, local Linux process and fake-MCP regressions; no provider dispatch."""
from __future__ import annotations

import argparse
from contextlib import redirect_stdout
import io
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch


READINESS_TIMEOUT_SECONDS = 2
COMPOUND_ARMING_TIMEOUT_SECONDS = 6
READINESS_POLL_SECONDS = .01
NEVER_READY_TIMEOUT_SECONDS = .15
RPC_TIMEOUT_SECONDS = .15
COOPERATIVE_EXIT_GRACE_SECONDS = 1
FORCED_CLEANUP_GRACE_SECONDS = .04
RECORDER_TIMEOUT_SECONDS = .15
RECORDER_ARMED_COMMAND_TIMEOUT_SECONDS = .3
OUTER_WAIT_SECONDS = 5
INTERRUPTED_COMMAND_TIMEOUT_SECONDS = 30
FIXTURE_PROJECT_ID = "1" * 32

# Delays inject phase-mixing regressions; none is a scheduling workaround.
MCP_STARTUP_DELAY_SECONDS = 2 * RPC_TIMEOUT_SECONDS
MCP_EXIT_DELAY_SECONDS = 5 * FORCED_CLEANUP_GRACE_SECONDS
RECORDER_ARM_DELAY_SECONDS = 2 * RECORDER_ARMED_COMMAND_TIMEOUT_SECONDS
DESCENDANT_ARM_DELAY_SECONDS = READINESS_TIMEOUT_SECONDS + RECORDER_ARM_DELAY_SECONDS

# Readiness inventory: server() (including delayed/crashed/never-ready MCP) and
# single-process Recorder TERM/KILL/exit-zero fixtures use simple readiness.
# Descendant arming includes parent startup/delay, child startup/handler setup,
# pipe acknowledgement and atomic publication. Interruption readiness includes
# harness-parent imports, Recorder spawn and child publication. Those two trees
# use compound arming; neither extends operation or post-arming exit budgets.
# Readiness owns bounded interpreter/setup latency. RPC and armed-command clocks
# begin only after readiness. Cooperative grace owns EOF-triggered natural exit;
# Forced cleanup uses separate TERM, KILL/final-reap and stream-drain clocks
# with the same test-local grace value. MCP also waits for EOF exit first; the
# forced fixtures deliberately cannot exit cooperatively during that wait.
# Outer waits bound the test supervisor, including its ordinary interpreter exit.
assert READINESS_POLL_SECONDS < FORCED_CLEANUP_GRACE_SECONDS
assert FORCED_CLEANUP_GRACE_SECONDS < MCP_EXIT_DELAY_SECONDS < COOPERATIVE_EXIT_GRACE_SECONDS
assert RPC_TIMEOUT_SECONDS < MCP_STARTUP_DELAY_SECONDS < READINESS_TIMEOUT_SECONDS
assert RECORDER_TIMEOUT_SECONDS < RECORDER_ARMED_COMMAND_TIMEOUT_SECONDS < RECORDER_ARM_DELAY_SECONDS
assert RECORDER_ARM_DELAY_SECONDS < READINESS_TIMEOUT_SECONDS < OUTER_WAIT_SECONDS
assert READINESS_TIMEOUT_SECONDS < DESCENDANT_ARM_DELAY_SECONDS
assert RECORDER_ARM_DELAY_SECONDS + DESCENDANT_ARM_DELAY_SECONDS < COMPOUND_ARMING_TIMEOUT_SECONDS
assert INTERRUPTED_COMMAND_TIMEOUT_SECONDS > COMPOUND_ARMING_TIMEOUT_SECONDS + OUTER_WAIT_SECONDS


def await_file(path, *, process=None, timeout=READINESS_TIMEOUT_SECONDS):
    deadline = time.monotonic() + timeout
    while not path.exists():
        if process is not None and process.poll() is not None:
            raise AssertionError("synthetic process exited before readiness")
        if time.monotonic() >= deadline:
            raise AssertionError("synthetic process did not become ready")
        # Polling cadence observes state; it grants no startup/operation budget.
        time.sleep(READINESS_POLL_SECONDS)


def run_armed(h, recorder, label, argv, env, armed, *,
              arming_timeout_seconds=READINESS_TIMEOUT_SECONDS,
              cleanup_grace_seconds=FORCED_CLEANUP_GRACE_SECONDS):
    """Use Recorder's real child/sinks, separating setup from its wait timeout.

    Recorder starts its command wait after Popen returns. This test-only spawn
    wrapper returns the actual Popen object only after all semantic setup is
    acknowledged. No Recorder wait, signal, cleanup or evidence path is mocked.
    The independent timeout-only control below exercises ordinary spawn timing.
    """
    popen = subprocess.Popen
    armed_state = None

    def spawn_armed(*args, **kwargs):
        nonlocal armed_state
        process = popen(*args, **kwargs)
        try:
            await_file(armed, process=process, timeout=arming_timeout_seconds)
            armed_state = json.loads(armed.read_text())
            assert armed_state["pid"] == process.pid
            assert armed_state["setup_seconds"] >= RECORDER_ARM_DELAY_SECONDS
            assert process.poll() is None
        except BaseException:
            # Readiness failure cannot leak the group before Recorder gets the
            # process object. Final KILL/reap has a separate supervisor bound.
            cleanup = h.cleanup_process_group(
                process, FORCED_CLEANUP_GRACE_SECONDS, OUTER_WAIT_SECONDS)
            assert cleanup["complete"], cleanup
            raise
        return process

    with patch.object(h.subprocess, "Popen", side_effect=spawn_armed) as spawn:
        result = recorder.run(
            label, argv, env, timeout=RECORDER_ARMED_COMMAND_TIMEOUT_SECONDS,
            cleanup_grace_seconds=cleanup_grace_seconds)
        assert spawn.call_count == 1
    assert armed_state is not None, "Recorder timed the child before it was armed"
    return result, armed_state


def record_fixture_operation(h, run_root, label, argv, cwd, output="{}\n"):
    operations = run_root / "operations"
    operations.mkdir(exist_ok=True)
    index = len(list(operations.iterdir())) + 1
    directory = operations / f"{index:03d}-{label}"
    directory.mkdir()
    stdout, stderr = directory / "stdout.log", directory / "stderr.log"
    stdout.write_text(output)
    stderr.touch()
    receipt = {"outcome": "succeeded", "exit_code": 0, "termination": None, "argv": argv,
               "working_directory": str(cwd), "stdout": str(stdout), "stderr": str(stderr),
               "stop_cause": None, "spawn_error": None,
               "cleanup": {"complete": True, "signals_sent": [], "error_kinds": []},
               "stream_bindings": {"stdout": h.process_capture.stream_binding(stdout),
                                   "stderr": h.process_capture.stream_binding(stderr)},
               "stream_binding_error": None}
    h.write_json(directory / "result.json", receipt)
    return receipt


def record_successful_prerequisites(h, steps, run_root, target, project_id):
    commands = h.v11_evidence.required_cli_commands(target, run_root, project_id)
    analysis_dir = run_root / "work" / target / "runtime" / "derived" / "analysis" / project_id
    for step_name, fields in h.v11_evidence.REQUIRED_CLI_EVIDENCE.items():
        for field, label in fields.items():
            command = commands[label]
            evidence = steps[step_name]["evidence"]
            output = {}
            if label == "project-init":
                output = {"project_id": project_id, "binding": {"path": str(command.cwd)}}
            elif label == "clone-bind":
                output = {"operation": "project_bind", "project_id": project_id,
                          "path": str(run_root / "work" / target / "clone")}
                evidence.update(binding=output, binding_error=None)
            elif label in h.v11_evidence.ANALYSIS_RESULTS:
                snapshot = {"analyze": "1", "parser-degradation": "2", "derived-repair": "3"}[label] * 64
                degraded = label == "parser-degradation"
                output = {"state": "partial" if degraded else "succeeded",
                          "analysis_snapshot": snapshot, "stored_at": str(analysis_dir / f"{snapshot}.json"),
                          "capability_reports": [{"coverage": {}}],
                          "partial_scopes": ["Structural:fixture"] if degraded else [], "failed_scopes": []}
                evidence[h.v11_evidence.ANALYSIS_RESULTS[label][1]] = output
            evidence[field] = record_fixture_operation(
                h, run_root, label, command.argv, command.cwd, json.dumps(output))
    cases = []
    for fault in h.v11_evidence.CANDIDATE_FAULTS:
        cli, canonical = {"health": "degraded", "candidates": []}, {"records": [{"fixture": True}]}
        cli_label, canonical_label = f"candidate-{fault}-cli", f"candidate-{fault}-canonical"
        cli_command, canonical_command = commands[cli_label], commands[canonical_label]
        mcp = {"health": fault, "candidates": [], "issues": [{"scope": "candidate_inspection", "kind": fault}]}
        frame = {"jsonrpc": "2.0", "id": 3, "result": {"structuredContent": mcp, "isError": False}}
        cases.append({"fault": fault, "status": "passed", "cli": cli, "canonical_usable": True,
                      "cli_operation": record_fixture_operation(
                          h, run_root, cli_label, cli_command.argv, cli_command.cwd, json.dumps(cli)),
                      "canonical_operation": record_fixture_operation(
                          h, run_root, canonical_label, canonical_command.argv, canonical_command.cwd,
                          json.dumps(canonical)),
                      "mcp": mcp, "mcp_request_id": 3,
                      "cleanup": {"exit_code": 0, "termination": None, "stop_cause": None,
                                  "cleanup": {"complete": True, "signals_sent": [], "error_kinds": []},
                                  "stdout": json.dumps(frame) + "\n"}})
    steps["candidate_boundary"]["evidence"]["dependency_failure_qualification"] = cases


def record_fixture_authenticated(h, run_root, target, output):
    repository = run_root / "work" / target / "repository"
    argv = h.v11_evidence.authenticated_probe_argv("codex", "synthetic-model", repository, FIXTURE_PROJECT_ID)
    return record_fixture_operation(h, run_root, "authenticated-codex", argv, h.ROOT, output)


def fixture_direct_mcp_evidence(runtime):
    health = {"connection": "connected", "capability_state": "healthy",
              "canonical_available": True, "repository_available": True,
              "issues": [], "runtime_root": str(runtime)}
    return {"tool_names": ["project_health"], "health": health, "health_ok": True,
            "cleanup": {"exit_code": 0, "termination": None, "stop_cause": None,
                        "cleanup": {"complete": True, "signals_sent": [], "error_kinds": []}}}


def check_portable_binding(h, root):
    target = "small-python"
    clone = root / "work" / target / "clone"
    commands = h.v11_evidence.required_cli_commands(target, root, FIXTURE_PROJECT_ID)
    receipts = {
        label: record_fixture_operation(h, root, label, commands[label].argv, commands[label].cwd,
                                        json.dumps({"operation": label}))
        for label in ("bundle-export", "clone-target", "bundle-import")
    }
    response = {"operation": "project_bind", "project_id": FIXTURE_PROJECT_ID, "path": str(clone)}
    bind = commands["clone-bind"]
    for changed, error in (
        ({}, None),
        ({"operation": "other"}, "invalid_binding_response"),
        ({"project_id": "2" * 32}, "clone_binding_project_mismatch"),
        ({"path": str(clone.parent / "repository")}, "clone_binding_path_mismatch"),
    ):
        bound = response | changed
        receipts["clone-bind"] = record_fixture_operation(
            h, root, "clone-bind", bind.argv, bind.cwd, json.dumps(bound))
        status, evidence = h.evaluate_portable_clone(receipts.__getitem__, FIXTURE_PROJECT_ID, clone)
        assert status == ("passed" if error is None else "failed")
        assert evidence["binding"] == bound
        assert evidence["binding_error"] == error


def check_cli_output_attribution(h, root, env):
    project_id = "1" * 32
    responses = {
        "valid": ('{"title":"설치"}'.encode(), 0),
        "init": (b"\xff", 0),
        "nonzero": (b"\xff", 1),
        "broken": (b"{", 0),
        "duplicate": (b'{"state":"failed","state":"current"}', 0),
        "nonfinite": (b'{"state":"current","metric":NaN}', 0),
        "overflow": (b'{"state":"current","metric":1e999}', 0),
        "array": (b"[]", 0),
        "oversized": (json.dumps({"state": "partial", "diagnostics": "x" * 4096}).encode(), 0),
        "V11 volicord": (json.dumps({"project_id": project_id, "binding": []}).encode(), 0),
        "V11 small-python": (b"\xff", 0),
        "V11 polyglot-medium": (json.dumps({"project_id": project_id,
                                           "binding": {"path": "/different-clone"}}).encode(), 0),
    }
    cli = root / "fixture-cli"
    cli.write_text(f"#!{sys.executable}\nimport json, os, sys\nfrom pathlib import Path\n"
                   "if os.environ.get('VOLICORD_V11_PHASE_FIXTURE') == '1':\n"
                   "    if sys.argv[1:3] == ['--json', 'init']:\n"
                   f"        print(json.dumps(dict(project_id={project_id!r}, binding=dict(path=os.getcwd()))))\n"
                   "        raise SystemExit(0)\n"
                   "    if sys.argv[1:3] == ['--json', 'analyze']:\n"
                   "        state = [] if Path.cwd().parent.name == 'volicord' else 'succeeded'\n"
                   "        value = dict(state=state)\n"
                   "        if state == 'succeeded':\n"
                   "            value.update(analysis_snapshot='a'*64, stored_at='/fixture/analysis.json', capability_reports=[{'coverage':{}}], partial_scopes=[], failed_scopes=[])\n"
                   "        print(json.dumps(value))\n        raise SystemExit(0)\n"
                   "if sys.argv[1:] == ['malformed-stderr']:\n"
                   "    sys.stderr.buffer.write(bytes([255]))\n    raise SystemExit(1)\n"
                   "if sys.argv[1:] == ['unsupported']:\n"
                   "    sys.stderr.write('Unsupported capability')\n    raise SystemExit(1)\n"
                   "key = sys.argv[3] if sys.argv[2] == 'init' and len(sys.argv) > 3 else sys.argv[2]\n"
                   f"data, status = {responses!r}.get(key, (b'', 0))\n"
                   "sys.stdout.buffer.write(data)\nraise SystemExit(status)\n", encoding="utf-8")
    cli.chmod(0o700)
    recorder = h.Recorder(root / "cli-output-evidence")
    for command, expected_error in {
        "valid": None, "nonzero": None, "init": "invalid_utf8", "broken": "invalid_json",
        "array": "expected_json_object", "duplicate": "invalid_json",
        "nonfinite": "invalid_json", "overflow": "invalid_json",
    }.items():
        value, operation = h.cli_json(recorder, command, cli, env, command)
        assert value == ({"title": "설치"} if command == "valid" else None), command
        assert operation.get("output_error") == expected_error, operation
        assert h.v11_evidence.process_succeeded(operation) == (command != "nonzero"), operation
        stdout = Path(operation["stdout"])
        assert stdout.read_bytes() == responses[command][0]
        assert json.loads(stdout.with_name("result.json").read_text()) == {
            key: value for key, value in operation.items() if key != "output_error"
        }
    operation = recorder.run("changed-stdout", [str(cli), "--json", "valid"], env)
    stdout = Path(operation["stdout"])
    stdout.write_bytes(b'{"title":"changed after capture"}')
    value, changed = h.read_cli_output(operation)
    assert value is None and changed["output_error"] == "stdout_receipt_mismatch"
    stdout.unlink()
    value, operation = h.read_cli_output(operation)
    assert value is None and operation["output_error"] == "stdout_unavailable"
    assert h.v11_evidence.process_succeeded(operation)
    operation = recorder.run("bounded-analysis-output", [str(cli), "--json", "oversized"], env)
    with patch.object(h.gate_evidence, "MAX_RESULT_BYTES", 64):
        value, oversized = h.read_cli_output(operation, label="analyze")
        assert value is None and oversized["output_error"] == "stdout_size_limit"
    assert h.v11_evidence.process_succeeded(oversized)
    assert Path(operation["stdout"]).read_bytes() == responses["oversized"][0]
    with patch.object(h.json, "loads", side_effect=RecursionError):
        value, operation = h.cli_json(recorder, "parser-nesting-limit", cli, env, "valid")
    assert value is None and operation["output_error"] == "json_nesting_limit"
    assert h.v11_evidence.process_succeeded(operation)

    orphan = recorder.run("forced-cleanup", ["sh", "-c", "sleep 15 & printf '{}\\n'"], env)
    assert orphan["outcome"] == "failed" and orphan["exit_code"] == 0
    assert orphan["cleanup"]["complete"] and orphan["cleanup"]["signals_sent"]
    assert Path(orphan["stdout"]).read_bytes() == b"{}\n"
    assert h.read_cli_output(orphan)[0] is None
    assert not h.v11_evidence.command_evidence_usable(orphan | {"outcome": "succeeded"})

    timeout = recorder.run("interrupted-output", ["sh", "-c", "printf '{}\\n'; sleep 15"], env, timeout=1)
    assert timeout["outcome"] == "terminated" and timeout["stop_cause"]["kind"] == "timeout"
    assert Path(timeout["stdout"]).read_bytes() == b"{}\n"
    assert h.read_cli_output(timeout)[0] is None

    invalid_stderr = recorder.run("invalid-stderr", [str(cli), "malformed-stderr"], env)
    supported_classification = recorder.run("unsupported-stderr", [str(cli), "unsupported"], env)
    assert Path(invalid_stderr["stderr"]).read_bytes() == b"\xff"
    assert not h.unsupported_cli(invalid_stderr)
    assert not h.unsupported_cli({**invalid_stderr, "stderr": str(root / "missing-stderr")})
    assert h.unsupported_cli(invalid_stderr, supported_classification)

    installer = root / "fixture-installer"
    installer.write_text(f"#!{sys.executable}\nimport shutil, sys\nfrom pathlib import Path\n"
                         "bin_dir = Path(sys.argv[2]) / 'bin'\nbin_dir.mkdir(parents=True)\n"
                         "for name in ('volicord', 'volicord-mcp', 'volicord-viewer'):\n"
                         f"    shutil.copy2({str(cli)!r}, bin_dir / name)\n", encoding="utf-8")
    installer.chmod(0o700)

    def prepare_fixture(_kind, repository, _recorder, _env):
        repository.mkdir()
        return {"source": "authored fixture"}

    output = root / "fixture-report"
    candidate = "0" * 40
    final_path = str(root / "fixture-final")
    args = argparse.Namespace(validated_head=candidate, final_artifact=final_path,
                              output_dir=str(output), model="unused")
    binding = {"gate_invocation": "fixture", "final_artifact": final_path, "final_sha256": "0" * 64}
    preflight = ({**binding, "status": "passed", "head": candidate, "validated_head": candidate,
                  "worktree_clean": True, "same_gate_final_valid": True, "build_source_valid": True}, binding)
    with (patch.object(h, "INSTALLER", installer),
          patch.object(h, "prepare_repository", prepare_fixture),
          patch.object(h, "qualification_preflight", return_value=preflight),
          patch.object(h, "PERFORMANCE", h.performance_module.Collector()),
          patch.object(h, "Mcp", side_effect=AssertionError("attempted a dependent MCP operation")) as mcp,
          patch.object(h, "authenticated_codex", side_effect=AssertionError("attempted a dependent probe")) as probe,
          redirect_stdout(io.StringIO())):
        assert h.run(args) == 1
    mcp.assert_not_called()
    probe.assert_not_called()
    report = json.loads((output / "result.json").read_text())
    assert report["status"] == "failed" and report["phase_8_ready"] is False
    expected = {
        "volicord": ("invalid_clone_binding", None),
        "small-python": ("initialization_response_unavailable", "invalid_utf8"),
        "polyglot-medium": ("clone_binding_path_mismatch", None),
    }
    assert {item["class"] for item in report["repositories"]} == set(expected)
    for item in report["repositories"]:
        steps = item["steps"]
        assert steps["clean_install"]["status"] == "passed", steps
        assert steps["project_binding"]["status"] == "failed", steps
        evidence = steps["project_binding"]["evidence"]
        operation = evidence["operation"]
        assert h.v11_evidence.process_succeeded(operation), operation
        assert (evidence["binding_error"], operation.get("output_error")) == expected[item["class"]], evidence
        assert all(step["status"] == "skipped" for name, step in steps.items()
                   if name not in ("clean_install", "project_binding")), steps
    assert h.v11_evidence.project_binding({"project_id": project_id, "binding": {"path": str(root)}}, root) == (project_id, None)
    assert h.v11_evidence.project_binding({"project_id": ["invalid"], "binding": {"path": str(root)}}, root) == (None, "invalid_project_id")
    output = root / "phase-report"
    args.output_dir = str(output)
    with (patch.dict(os.environ, {"VOLICORD_V11_PHASE_FIXTURE": "1"}),
          patch.object(h, "INSTALLER", installer),
          patch.object(h, "prepare_repository", prepare_fixture),
          patch.object(h, "qualification_preflight", return_value=preflight),
          patch.object(h, "PERFORMANCE", h.performance_module.Collector()),
          patch.object(h, "Mcp", side_effect=RuntimeError("local fixture has no MCP responder")),
          patch.object(h, "authenticated_codex", return_value=h.step("environment_blocked", "local fixture")),
          patch.object(h, "viewer_project_understanding_evidence",
                       side_effect=ValueError("authored later step failure")),
          redirect_stdout(io.StringIO())):
        assert h.run(args) == 1
    report = json.loads((output / "result.json").read_text())
    assert report["status"] == "failed" and report["phase_8_ready"] is False
    assert [item["class"] for item in report["repositories"]] == list(h.result_contract.TARGETS)
    for item in report["repositories"]:
        steps = item["steps"]
        assert item["project_id"] == project_id and item["identity"] == {"source": "authored fixture"}
        assert steps["clean_install"]["status"] == steps["project_binding"]["status"] == "passed"
        analysis = steps["repository_analysis"]
        if item["class"] == "volicord":
            assert analysis["status"] == "failed"
            assert analysis["evidence"]["operation"]["output_error"] == "invalid_analysis_state"
            assert json.loads(Path(analysis["evidence"]["operation"]["stdout"]).read_bytes()) == {"state": []}
        else:
            assert analysis["status"] == "passed"
        assert steps["source_grounded_understanding"]["status"] == "failed"
        assert steps["source_grounded_understanding"]["evidence"]["validation_error"]["kind"] == "ValueError"
        assert steps["candidate_boundary"]["status"] == "skipped"
    check_target_cleanup(h, root, installer, args, preflight, prepare_fixture)
    print("V11 CLI output: decoding controls and step failure attribution across three repositories passed")


def check_target_cleanup(h, root, installer, args, preflight, prepare_fixture):
    mcp_binary = root / "invalid-plan-mcp"
    mcp_binary.write_text(f"#!{sys.executable}\n" + """import json, os, sys
for line in sys.stdin:
    request = json.loads(line)
    method = request["method"]
    if method == "tools/list":
        result = {"tools": [{"name": "project_health"}]}
    elif method == "tools/call":
        tool = request["params"]["name"]
        response = {"plan": []}
        if tool == "project_health":
            response = {"connection": "connected", "capability_state": "healthy",
                        "canonical_available": True, "repository_available": True,
                        "issues": [], "runtime_root": os.environ["VOLICORD_RUNTIME_DIR"]}
            if os.environ.get("V11_DIRECT_FAULT") == "failed-capability":
                response.update(capability_state="failed", canonical_available=False)
            elif os.environ.get("V11_DIRECT_FAULT") == "foreign-runtime":
                response.update(runtime_root="/different/runtime")
        result = {"structuredContent": response, "isError": False}
    else:
        result = {}
    print(json.dumps({"jsonrpc": "2.0", "id": request["id"], "result": result}), flush=True)
    if method == "tools/call" and tool == "project_health" and os.environ.get("V11_DIRECT_FAULT") == "nonzero-exit":
        sys.exit(7)
""")
    mcp_binary.chmod(0o700)
    installer.write_text(installer.read_text() + f"shutil.copy2({str(mcp_binary)!r}, bin_dir / 'volicord-mcp')\n")
    cleanup_process_group = h.cleanup_process_group
    for unconfirmed, fault in ((None, ""), (1, ""), (3, ""), (None, "failed-capability"),
                               (None, "foreign-runtime"), (None, "nonzero-exit")):
        output = root / f"target-cleanup-report-{unconfirmed}-{fault}"
        args.output_dir = str(output)
        prior_hosts = []
        cleanup_count = 0

        def prepare_with_lifetime_observation(*args):
            nonlocal cleanup_count
            cleanup_count = 0
            prior_hosts.append(len(h.Mcp.active))
            return prepare_fixture(*args)

        def observe_cleanup(*args):
            nonlocal cleanup_count
            cleanup_count += 1
            actual = cleanup_process_group(*args)
            return (actual | {"complete": False, "error_kinds": ["AuthoredObservationFailure"]}
                    if cleanup_count == unconfirmed else actual)

        try:
            with (patch.dict(os.environ, {"VOLICORD_V11_PHASE_FIXTURE": "1", "V11_DIRECT_FAULT": fault}),
                  patch.object(h, "INSTALLER", installer),
                  patch.object(h, "prepare_repository", prepare_with_lifetime_observation),
                  patch.object(h, "qualification_preflight", return_value=preflight),
                  patch.object(h, "PERFORMANCE", h.performance_module.Collector()),
                  patch.object(h, "cleanup_process_group", side_effect=observe_cleanup),
                  patch.object(h, "authenticated_codex", return_value=h.step("passed", "local fixture")),
                  redirect_stdout(io.StringIO())):
                assert h.run(args) == 1
            assert prior_hosts == [0, 0, 0] and not h.Mcp.active
            report = json.loads((output / "result.json").read_text())
            for item in report["repositories"]:
                direct = item["steps"]["codex_mcp_connection"]
                expected_status = "failed" if unconfirmed == 1 or fault else "passed"
                assert direct["status"] == expected_status, direct
                assert item["steps"]["source_grounded_understanding"]["status"] == "failed"
                scope = {receipt["step"]: receipt for receipt in item["mcp_target_cleanup"]}
                fallback = scope.pop("source_grounded_understanding")
                assert fallback["cleanup"]["complete"] is (unconfirmed != 3)
                assert fallback["exit_code"] == 0
                if unconfirmed == 1:
                    explicit = scope.pop("codex_mcp_connection")
                    assert explicit["cleanup"] == direct["evidence"]["direct"]["cleanup"]["cleanup"]
                    assert not explicit["cleanup"]["complete"] and explicit["exit_code"] == 0
                assert not scope
        finally:
            for host in list(h.Mcp.active):
                host.close()
    print("V11 MCP: bound health, cooperative exit and cleanup controls passed")


def check_mcp_interruption(h, root):
    driver = """import importlib.util, os, signal, sys, time
from pathlib import Path
from unittest.mock import patch

module, binary, phase = sys.argv[1:]
spec = importlib.util.spec_from_file_location('h', module)
h = importlib.util.module_from_spec(spec)
spec.loader.exec_module(h)
h.process_capture.install_cli_termination_handler()
marker = Path(binary).with_suffix('.spawn')
read = os.read

def delay_spawn(fd, length):
    if phase == 'startup' and sys._getframe(1).f_code.co_name == '_execute_child':
        marker.touch()
        while not marker.with_suffix('.release').exists():
            time.sleep(.005)
    return read(fd, length)

with patch.object(os, 'read', delay_spawn):
    try:
        host = h.Mcp(Path(binary), dict(os.environ), cleanup_grace_seconds=1)
        if phase == 'close':
            host.close()
    finally:
        for host in list(h.Mcp.active):
            host.close()
"""
    for phase in ("startup", "close"):
        binary = root / f"mcp-{phase}"
        ready = binary.with_suffix(".ready")
        binary.write_text(f"#!{sys.executable}\n"
            "import os, signal\nfrom pathlib import Path\n"
            "ready = Path(__file__).with_suffix('.ready')\n"
            + ("signal.signal(signal.SIGTERM, lambda *_: ready.with_suffix('.closing').touch())\n"
               if phase == "close" else "")
            + "staged = ready.with_suffix('.tmp')\n"
            "staged.write_text(str(os.getpid()))\nstaged.replace(ready)\n"
            "while True: signal.pause()\n")
        binary.chmod(0o700)
        with subprocess.Popen([sys.executable, "-B", "-c", driver, h.__file__, str(binary), phase],
                              start_new_session=True) as parent:
            try:
                await_file(ready, process=parent, timeout=COMPOUND_ARMING_TIMEOUT_SECONDS)
                await_file(ready.with_suffix(".spawn" if phase == "startup" else ".closing"),
                           process=parent, timeout=COMPOUND_ARMING_TIMEOUT_SECONDS)
                parent.terminate()
                if phase == "startup":
                    ready.with_suffix(".release").touch()
                else:
                    parent.terminate()
                assert parent.wait(timeout=OUTER_WAIT_SECONDS) == 128 + signal.SIGTERM
                stat = Path(f"/proc/{int(ready.read_text())}/stat")
                try:
                    state = stat.read_text().rsplit(")", 1)[1].split()[0]
                except FileNotFoundError:
                    pass
                else:
                    assert state in {"Z", "X"}
            except BaseException:
                if parent.poll() is None:
                    parent.kill()
                if ready.exists():
                    try:
                        os.kill(int(ready.read_text()), signal.SIGKILL)
                    except ProcessLookupError:
                        pass
                raise


def self_check(h):
    with tempfile.TemporaryDirectory(prefix="volicord-v11-execution-") as temporary:
        root = Path(temporary)
        env = dict(os.environ)
        check_portable_binding(h, root)
        check_cli_output_attribution(h, root, env)
        check_mcp_interruption(h, root)
        sequence = 0

        def server(body, *, startup="", readiness_timeout=READINESS_TIMEOUT_SECONDS,
                   cleanup_grace_seconds=COOPERATIVE_EXIT_GRACE_SECONDS):
            nonlocal sequence
            sequence += 1
            binary = root / f"server-{sequence}"
            ready = root / f"server-{sequence}.ready"
            # Signal after interpreter/import/startup work, immediately before the
            # request behavior. Keep readiness off the MCP stdout/stderr streams.
            binary.write_text("#!/usr/bin/env python3\nimport json,os,signal,sys,time\n"
                              "from pathlib import Path\n" + startup
                              + f"Path({str(ready)!r}).touch()\n" + body)
            binary.chmod(0o755)
            # Normal/protocol fixtures need time for cooperative interpreter exit.
            # Readiness-failure and timeout fixtures explicitly opt into fast cleanup.
            host = h.Mcp(binary, env, rpc_timeout_seconds=RPC_TIMEOUT_SECONDS,
                         cleanup_grace_seconds=cleanup_grace_seconds)
            try:
                await_file(ready, process=host.process, timeout=readiness_timeout)
            except BaseException as error:
                evidence = host.close()
                if isinstance(error, AssertionError):
                    raise AssertionError(
                        f"synthetic MCP readiness failed: {error}; "
                        f"exit_code={evidence['exit_code']}; "
                        f"cleanup_complete={evidence['cleanup']['complete']}; "
                        f"stderr={evidence['stderr']!r}") from error
                raise
            return host

        # EOF acknowledges close(), so the injected teardown starts after the
        # parent receives the response and closes stdin, regardless of scheduling.
        # The deliberate delay exceeds forced cleanup but fits cooperative grace.
        teardown = root / "cooperative-exit.json"
        host = server("request=json.loads(sys.stdin.readline())\n"
                      "print(json.dumps({'jsonrpc':'2.0','id':request['id'],'result':{}}),flush=True)\n"
                      "assert sys.stdin.read() == ''\n"
                      f"started=time.monotonic()\ntime.sleep({MCP_EXIT_DELAY_SECONDS!r})\n"
                      f"Path({str(teardown)!r}).write_text(json.dumps({{'duration_seconds':time.monotonic()-started}}))\n")
        try:
            assert host.rpc("initialize", {})["result"] == {}
            assert host.process.poll() is None
        finally:
            evidence = host.close()
        assert evidence["exit_code"] == 0, evidence
        assert evidence["termination"] is None and evidence["stop_cause"] is None
        assert evidence["cleanup"]["complete"] and evidence["cleanup"]["signals_sent"] == []
        # Natural exit and no sent signals prove the cooperative bound. The
        # fixture duration has no extra scheduling-sensitive upper threshold.
        assert json.loads(teardown.read_text())["duration_seconds"] >= MCP_EXIT_DELAY_SECONDS
        assert len(evidence["stdout"].splitlines()) == 1 and evidence["stderr"] == ""
        json.dumps(evidence)

        mcp_fault = {"health": "unsupported", "candidates": [],
                     "issues": [{"scope": "candidate_inspection", "kind": "candidateunsupported"}]}
        host = server("for line in sys.stdin:\n"
                      "    request=json.loads(line)\n"
                      "    if request['method']=='initialize': result={}\n"
                      "    elif request['method']=='tools/list': result={'tools':[]}\n"
                      "    else:\n"
                      "        assert request['params']['name']=='candidate_inspect'\n"
                      f"        result={{'structuredContent':{mcp_fault!r},'isError':False}}\n"
                      "    print(json.dumps({'jsonrpc':'2.0','id':request['id'],'result':result}),flush=True)\n")
        try:
            host.initialize()
            response, ok = host.tool("candidate_inspect", {"project_id": FIXTURE_PROJECT_ID})
            request_id = host.request_id
        finally:
            closed = host.close()
        assert ok and response == mcp_fault
        assert h.v11_evidence.candidate_failure_case_passed({
            "fault": "unsupported", "cli": {"health": "degraded", "candidates": []},
            "canonical_usable": True, "mcp": response, "mcp_request_id": request_id, "cleanup": closed,
        })

        # This delay is the injected regression condition, not a race workaround:
        # readiness takes longer than the unchanged short RPC budget.
        started = time.monotonic()
        host = server("request=json.loads(sys.stdin.readline())\n"
                      "print(json.dumps({'jsonrpc':'2.0','id':request['id'],'result':{}}),flush=True)\n",
                      startup=f"time.sleep({MCP_STARTUP_DELAY_SECONDS!r})\n")
        try:
            assert time.monotonic() - started >= MCP_STARTUP_DELAY_SECONDS > host.rpc_timeout_seconds
            assert host.rpc("initialize", {})["result"] == {}
        finally:
            evidence = host.close()
        assert evidence["exit_code"] == 0 and evidence["cleanup"]["complete"]
        assert evidence["stop_cause"] is None and evidence["termination"] is None
        assert evidence["cleanup"]["signals_sent"] == []

        # Crashed and never-ready fixtures fail at readiness and clean up even
        # though no RPC has been attempted.
        for startup, timeout, diagnostic in [
            ("print('startup-crash',file=sys.stderr,flush=True)\nsys.exit(23)\n",
             READINESS_TIMEOUT_SECONDS, "exited before readiness"),
            # Here startup IS the measured phase: nothing may become ready.
            ("signal.pause()\n", NEVER_READY_TIMEOUT_SECONDS, "did not become ready"),
        ]:
            active = set(h.Mcp.active)
            started = time.monotonic()
            try:
                server("", startup=startup, readiness_timeout=timeout,
                       cleanup_grace_seconds=FORCED_CLEANUP_GRACE_SECONDS)
            except AssertionError as error:
                assert "synthetic MCP readiness failed" in str(error)
                assert diagnostic in str(error) and "cleanup_complete=True" in str(error)
                if diagnostic == "exited before readiness":
                    assert "exit_code=23" in str(error) and "startup-crash" in str(error)
            else:
                raise AssertionError("unready MCP fixture was accepted")
            assert time.monotonic() - started < timeout + OUTER_WAIT_SECONDS
            assert h.Mcp.active == active

        identity_error = "MCP response identity or result/error framing is invalid"
        invalid = [
            ('{"jsonrpc":"2.0","id":999,"result":{}}', identity_error),
            ('{"jsonrpc":"2.0","result":{}}', identity_error),
            ('{"jsonrpc":"2.0","id":true,"result":{}}', identity_error),
            ('{"id":1,"result":{}}', identity_error),
            ('{"jsonrpc":"1.0","id":1,"result":{}}', identity_error),
            ('{"jsonrpc":"2.0","id":1}', identity_error),
            ('{"jsonrpc":"2.0","id":1,"result":{},"error":{"code":-1,"message":"test"}}', identity_error),
            ('{"jsonrpc":"2.0","id":1,"error":{"code":-1,"message":"test"}}',
             "MCP returned an explicit RPC error"),
            ('{"jsonrpc":"2.0","id":1,"error":"bad"}', "MCP RPC error framing is invalid"),
            ('{"jsonrpc":"2.0","id":1,"result":[]}', "MCP result shape is invalid"),
            ('{"jsonrpc":"2.0","id":1,"id":2,"result":{}}', "MCP response is malformed JSON"),
            ('[1,2]', identity_error),
            ('not-json', "MCP response is malformed JSON"),
            ('', "MCP response is malformed JSON"),
        ]
        for response, diagnostic in invalid:
            host = server(f"sys.stdin.readline()\nprint({response!r},flush=True)\n")
            try:
                host.rpc("initialize", {})
            except RuntimeError as error:
                assert str(error) == diagnostic
            else:
                raise AssertionError("invalid MCP response was accepted")
            finally:
                evidence = host.close()
            assert evidence["stop_cause"]["kind"] == "rpc_failure"
            assert evidence["exit_code"] == 0 and evidence["termination"] is None
            assert evidence["cleanup"]["signals_sent"] == []
            assert evidence["cleanup"]["complete"]
            json.dumps(evidence)

        for body, params in [
            ("sys.stdin.readline()\nsignal.pause()\n", {}),
            ("sys.stdin.readline()\nsys.stdout.write('{');sys.stdout.flush()\nsignal.pause()\n", {}),
            ("signal.pause()\n", {"large": "x" * (1024 * 1024)}),
        ]:
            host = server(body, cleanup_grace_seconds=FORCED_CLEANUP_GRACE_SECONDS)
            started = time.monotonic()
            try:
                host.rpc("initialize", params)
            except TimeoutError as error:
                assert str(error) == "MCP RPC deadline expired"
            else:
                raise AssertionError("silent, incomplete or blocked-write MCP did not time out")
            finally:
                evidence = host.close()
            assert host.rpc_timeout_seconds == RPC_TIMEOUT_SECONDS
            assert RPC_TIMEOUT_SECONDS <= time.monotonic() - started < OUTER_WAIT_SECONDS
            assert evidence["stdout"] == ("{" if "sys.stdout.write" in body else "")
            assert evidence["stop_cause"]["kind"] == "timeout"
            assert host.cleanup_grace_seconds == FORCED_CLEANUP_GRACE_SECONDS
            assert evidence["termination"] == {"kind": "signal", "number": 15}
            assert evidence["cleanup"]["signals_sent"] == [15]
            assert evidence["cleanup"]["complete"]

        host = server("for line in sys.stdin:\n request=json.loads(line)\n os.write(2,b'e'*1048576)\n print(json.dumps({'jsonrpc':'2.0','id':request['id'],'result':{'structuredContent':{'ok':True},'isError':False}}),flush=True)\n")
        assert host.tool("fake", {}) == ({"ok": True}, True)
        assert host.tool("fake", {}) == ({"ok": True}, True)
        evidence = host.close()
        assert evidence["stderr"] == "e" * 2097152
        assert evidence["termination"] is None and evidence["stop_cause"] is None
        assert evidence["cleanup"]["signals_sent"] == []
        json.dumps(evidence)
        assert len(evidence["stdout"].splitlines()) == 2
        assert evidence["exit_code"] == 0 and evidence["cleanup"]["complete"]
        for result in ({}, {"structuredContent": [], "isError": False},
                       {"structuredContent": {}, "isError": True},
                       {"structuredContent": {}, "isError": 0}):
            response = {"jsonrpc": "2.0", "id": 1, "result": result}
            host = server(f"sys.stdin.readline()\nprint({json.dumps(response)!r},flush=True)\n")
            try:
                assert host.tool("fake", {})[1] is False
            finally:
                evidence = host.close()
            assert evidence["exit_code"] == 0 and evidence["termination"] is None
            assert evidence["cleanup"]["complete"] and evidence["cleanup"]["signals_sent"] == []
            json.dumps(evidence)

        recorder = h.Recorder(root / "evidence")
        success = recorder.run("success", [sys.executable, "-B", "-c",
            "import sys; print('stdout'); print('stderr',file=sys.stderr)"], env,
            timeout=OUTER_WAIT_SECONDS)
        assert success["outcome"] == "succeeded" and success["exit_code"] == 0
        assert success["stop_cause"] is None and success["termination"] is None
        assert Path(success["stdout"]).read_text() == "stdout\n"
        assert Path(success["stderr"]).read_text() == "stderr\n"
        assert success["stream_bindings"] == {
            name: h.process_capture.stream_binding(Path(success[name])) for name in ("stdout", "stderr")
        }
        assert h.v11_evidence.process_succeeded(success)
        assert not h.v11_evidence.process_succeeded(success | {"cleanup": {"complete": False}})
        with patch.object(h.process_capture, "stream_binding", side_effect=OSError("authored binding failure")):
            unsealed = recorder.run("unsealed-output", [sys.executable, "-B", "-c", "print('retained')"], env)
        assert unsealed["exit_code"] == 0 and unsealed["cleanup"]["complete"]
        assert unsealed["stream_bindings"] is None and unsealed["stream_binding_error"]["kind"] == "OSError"
        assert not h.v11_evidence.process_succeeded(unsealed)
        assert Path(unsealed["stdout"]).read_text() == "retained\n"

        # This control measures the whole spawned command's bounded timeout.
        # It requires no interpreter setup, marker, output or handler to beat the
        # clock; TERM/KILL and evidence contents are tested after arming below.
        result = recorder.run("timeout", ["sleep", str(INTERRUPTED_COMMAND_TIMEOUT_SECONDS)], env,
                              timeout=RECORDER_TIMEOUT_SECONDS,
                              cleanup_grace_seconds=FORCED_CLEANUP_GRACE_SECONDS)
        assert result["stop_cause"] == {"kind": "timeout", "timeout_seconds": RECORDER_TIMEOUT_SECONDS}
        assert result["outcome"] == "terminated" and result["cleanup"]["complete"]
        assert result["exit_code"] is None and result["termination"]["kind"] == "signal"
        assert Path(result["stdout"]).read_text() == Path(result["stderr"]).read_text() == ""
        assert json.loads(Path(result["stdout"]).with_name("result.json").read_text()) == result

        denied = Path("/proc/999999999")
        iterdir, read_text = Path.iterdir, Path.read_text

        def include_denied_entry(path):
            return iter((denied, *iterdir(path))) if path == Path("/proc") else iterdir(path)

        def read_proc_entry(path, *args, **kwargs):
            if path == denied / "stat":
                raise PermissionError("fixture unrelated process is not readable")
            return read_text(path, *args, **kwargs)

        with patch.object(Path, "iterdir", include_denied_entry), patch.object(Path, "read_text", read_proc_entry):
            result = recorder.run("partial-proc-visibility", ["sleep", "5"], env,
                                  timeout=RECORDER_TIMEOUT_SECONDS,
                                  cleanup_grace_seconds=COOPERATIVE_EXIT_GRACE_SECONDS)
        assert result["stop_cause"]["kind"] == "timeout"
        assert result["cleanup"] == {"complete": True, "signals_sent": [signal.SIGTERM], "error_kinds": []}
        assert result["termination"]["number"] == signal.SIGTERM

        for mode in ("term", "kill", "term-exit-zero", "descendant"):
            armed = root / (mode + ".armed")
            source = ("import json,os,signal,subprocess,sys,time\nfrom pathlib import Path\n"
                      "started=time.monotonic()\n"
                      f"time.sleep({RECORDER_ARM_DELAY_SECONDS!r})\n"
                      "descendant_pid=None\n")
            if mode in {"kill", "descendant"}:
                source += "signal.signal(signal.SIGTERM,signal.SIG_IGN)\n"
            elif mode == "term-exit-zero":
                # This handler requests normal interpreter exit; its TERM grace
                # must allow cooperative teardown rather than use forced timing.
                source += "signal.signal(signal.SIGTERM,lambda *_: sys.exit(0))\n"
            if mode == "descendant":
                # Deterministic compound-arming regression: child setup alone
                # exceeds simple readiness before acknowledging its handler.
                # This is an injected setup condition, not a scheduling workaround.
                # Compound arming bounds child startup and the acknowledgement read.
                child = ("import os,signal,sys,time; signal.signal(signal.SIGTERM,signal.SIG_IGN); "
                         f"time.sleep({DESCENDANT_ARM_DELAY_SECONDS!r}); "
                         "fd=int(sys.argv[1]); os.write(fd,b'A'); os.close(fd); signal.pause()")
                source += ("read_fd,write_fd=os.pipe()\n"
                           f"child=subprocess.Popen([sys.executable,'-B','-c',{child!r},str(write_fd)],pass_fds=(write_fd,))\n"
                           "os.close(write_fd)\nassert os.read(read_fd,1)==b'A'\nos.close(read_fd)\n"
                           "descendant_pid=child.pid\n")
            # Publish an atomic acknowledgement only AFTER streams and the entire
            # process tree are armed, so file existence is a complete setup fact.
            stdout = '{"project_id":"fixture-project"}' if mode == "term-exit-zero" else "before-stop"
            source += (f"print({stdout!r},flush=True)\n"
                       "print('error-before-stop',file=sys.stderr,flush=True)\n"
                       f"armed=Path({str(armed)!r})\n"
                       "temporary=armed.with_suffix('.tmp')\n"
                       "temporary.write_text(json.dumps({'pid':os.getpid(),'descendant_pid':descendant_pid,"
                       "'setup_seconds':time.monotonic()-started}))\n"
                       "temporary.replace(armed)\nsignal.pause()\n")
            started = time.monotonic()
            arming_timeout = (COMPOUND_ARMING_TIMEOUT_SECONDS if mode == "descendant"
                              else READINESS_TIMEOUT_SECONDS)
            result, armed_state = run_armed(
                h, recorder, mode, [sys.executable, "-B", "-c", source], env, armed,
                arming_timeout_seconds=arming_timeout,
                cleanup_grace_seconds=(COOPERATIVE_EXIT_GRACE_SECONDS if mode == "term-exit-zero"
                                       else FORCED_CLEANUP_GRACE_SECONDS))
            # Only compound setup needs its own allowance in the total bound;
            # retain the existing whole-fixture bound for simple Recorder modes.
            completion_bound = (arming_timeout + OUTER_WAIT_SECONDS if mode == "descendant"
                                else OUTER_WAIT_SECONDS)
            assert RECORDER_ARM_DELAY_SECONDS < time.monotonic() - started < completion_bound
            assert result["stop_cause"] == {"kind": "timeout", "timeout_seconds": RECORDER_ARMED_COMMAND_TIMEOUT_SECONDS}
            assert result["outcome"] == "terminated" and result["cleanup"]["complete"]
            assert Path(result["stdout"]).read_text() == stdout + "\n"
            assert Path(result["stderr"]).read_text() == "error-before-stop\n"
            if mode == "term-exit-zero":
                assert result["exit_code"] == 0 and result["termination"] is None
                assert result["cleanup"]["signals_sent"] == [int(signal.SIGTERM)]
                with patch.object(recorder, "run", return_value=result):
                    value, receipt = h.cli_json(recorder, "project-init", Path(sys.executable), env, "init")
                assert value is None and receipt == result
                assert not h.unsupported_cli(result | {"exit_code": 2})
            else:
                assert result["termination"]["number"] == (15 if mode == "term" else 9)
                assert result["exit_code"] is None
                assert result["cleanup"]["signals_sent"] == (
                    [int(signal.SIGTERM)] if mode == "term" else [int(signal.SIGTERM), int(signal.SIGKILL)])
            if mode == "descendant":
                assert READINESS_TIMEOUT_SECONDS < armed_state["setup_seconds"] < COMPOUND_ARMING_TIMEOUT_SECONDS
                assert armed_state["setup_seconds"] >= RECORDER_ARM_DELAY_SECONDS + DESCENDANT_ARM_DELAY_SECONDS
                pid = armed_state["descendant_pid"]
                assert isinstance(pid, int)
                stat = Path(f"/proc/{pid}/stat")
                assert not stat.exists() or stat.read_text().rsplit(")", 1)[1].split()[0] == "Z"
            assert json.loads(Path(result["stdout"]).with_name("result.json").read_text()) == result

        # Interruption arrives after the command is demonstrably running. Both
        # SIGINT and SIGTERM preserve the operation result before parent exit.
        for number in (signal.SIGINT, signal.SIGTERM):
            ready = root / f"interrupt-{number}.ready"
            evidence_root = root / f"interruption-{number}"
            command = ("import os,signal; from pathlib import Path; "
                       "ready=Path(" + repr(str(ready)) + "); "
                       "temporary=ready.with_suffix('.tmp'); temporary.write_text(str(os.getpid())); "
                       "temporary.replace(ready); signal.pause()")
            source = ("import importlib.util,os,signal,sys; from pathlib import Path; "
                      "s=importlib.util.spec_from_file_location('h'," + repr(h.__file__) + "); "
                      "h=importlib.util.module_from_spec(s);s.loader.exec_module(h); "
                      "signal.signal(signal.SIGTERM,h.interrupted_by_signal); "
                      "h.Recorder(Path(" + repr(str(evidence_root)) + ")).run('interrupted',"
                      "[sys.executable,'-B','-c'," + repr(command)
                      + f"],dict(os.environ),timeout={INTERRUPTED_COMMAND_TIMEOUT_SECONDS!r},"
                      f"cleanup_grace_seconds={FORCED_CLEANUP_GRACE_SECONDS!r})")
            parent = subprocess.Popen([sys.executable, "-B", "-c", source],
                                      stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                      start_new_session=True)
            try:
                await_file(ready, process=parent, timeout=COMPOUND_ARMING_TIMEOUT_SECONDS)
                parent.send_signal(number)
                assert parent.wait(timeout=OUTER_WAIT_SECONDS) != 0
                result = json.loads(next(evidence_root.rglob("result.json")).read_text())
                assert result["stop_cause"]["kind"] == "interruption"
                assert result["cleanup"]["complete"]
                assert result["termination"]["number"] == 15
            finally:
                if parent.poll() is None:
                    # Let Recorder unwind and clean its separate child session,
                    # including a readiness failure before the child PID is known.
                    parent.send_signal(signal.SIGTERM)
                    try:
                        parent.wait(timeout=OUTER_WAIT_SECONDS)
                    except subprocess.TimeoutExpired:
                        os.killpg(parent.pid, signal.SIGKILL)
                        parent.wait(timeout=OUTER_WAIT_SECONDS)
                if ready.exists():
                    try:
                        os.kill(int(ready.read_text()), signal.SIGKILL)
                    except ProcessLookupError:
                        pass
