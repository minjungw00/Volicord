#!/usr/bin/env python3
"""Positive and negative checks for sanitized validation evidence archives."""

from __future__ import annotations

import copy
import importlib.util
import io
import json
import runpy
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
from typing import Any, Callable
from functools import lru_cache
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "rebuild/validation/shared"))
import gate_evidence

BUILDER = HERE / "evidence_archive.py"
VERIFIER = ROOT / "rebuild/scripts/verify-validation-archive"
PROVIDER_EVALUATION = (
    ROOT
    / "rebuild/validation/privacy/background-provider-qualification/evaluation.json"
)
PERFORMANCE = runpy.run_path(str(HERE / "performance.py"))
HEAD = "a" * 40
PROMPT_SENTINEL = "PROMPT_SENTINEL_MUST_NOT_SURVIVE_7f91"
SENSITIVE_OPERANDS = (
    "SECRETWORD",
    "internal_name",
    "foo-bar",
    "abc123",
    "x",
    "-looks-like-a-flag",
    "multi word private content",
    "550e8400-e29b-41d4-a716-446655440000",
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
    "/home/private-user/source/repository.rs",
)
sys.dont_write_bytecode = True


def load_builder() -> Any:
    specification = importlib.util.spec_from_file_location(
        "volicord_evidence_archive_self_test_target", BUILDER
    )
    if specification is None or specification.loader is None:
        raise RuntimeError("could not load evidence archive builder")
    module = importlib.util.module_from_spec(specification)
    specification.loader.exec_module(module)
    return module


REHEARSAL_TEST = runpy.run_path(str(ROOT / "rebuild/validation/dogfood/rehearsal_test_support.py"))
REHEARSAL = runpy.run_path(str(ROOT / "rebuild/validation/dogfood/rehearsal_contract.py"))
GATE = runpy.run_path(str(HERE / "gate.py"))
builder = load_builder()
contract_spec = importlib.util.spec_from_file_location(
    "archive_v11_contract", HERE / "result_contract.py")
assert contract_spec is not None and contract_spec.loader is not None
contract = importlib.util.module_from_spec(contract_spec)
contract_spec.loader.exec_module(contract)
fixture_spec = importlib.util.spec_from_file_location(
    "archive_multi_work_fixture", HERE / "multi_work_self_test.py")
assert fixture_spec is not None and fixture_spec.loader is not None
multi_work_fixture = importlib.util.module_from_spec(fixture_spec)
fixture_spec.loader.exec_module(multi_work_fixture)



# The following owners describe current bytes in explicit synthetic archives.
# They cannot establish a clean production candidate; the actual gate owns that proof.
def synthetic_tracked_files(repository_root, candidate):
    files = []
    for relative in dict.fromkeys((*builder.TRACKED_EVIDENCE_PATHS, *gate_evidence.QUALIFICATION_INPUTS)):
        path = repository_root / relative
        mode = '100755' if path.stat().st_mode & 0o111 else '100644'
        body = path.read_bytes()
        extra = {'qualification_input': gate_evidence.qualification_input_identity(relative, body)} \
            if relative in gate_evidence.QUALIFICATION_INPUTS else {}
        files.append({'path': relative, 'tracked': True, 'git_mode': mode,
            'executable': mode == '100755', 'git_object_id': 'b' * 40,
            'sha256': builder.sha256_bytes(body), **extra})
    return {'kind': 'candidate_tracked_file_modes', 'candidate_head': candidate, 'files': files}

builder.tracked_file_evidence = synthetic_tracked_files


def write_fixture_archive(path, *, candidate_head, payloads, source_final_summary_sha256):
    return builder.write_archive(path, candidate_head=candidate_head, payloads=payloads,
        source_final_summary_sha256=source_final_summary_sha256
            if source_final_summary_sha256 is not None else payloads['capsule.json']['final_summary_sha256'])


def fixture_admission(candidate):
    return {"candidate_head": candidate, "status": "eligible", "eligible": True,
            "blocking_classification": None, "checks": [
                {"name": name, "status": "passed"} for name in (
                    "candidate_identity_and_clean_worktree", "operator_external_transmission_authorization",
                    "operator_provider_source_transmission_authorization")]}


def fixture_pending(capsule, admission, blocker):
    capsule.update(admission_status=admission["status"],
        admission_checks=gate_evidence.admission_checks_view(admission["checks"]),
        blocking_classification=blocker,
        evidence_archive={"status": "pending", "candidate_head": admission["candidate_head"],
            "prerequisites_passed": False, "verification_status": "not_run",
            **dict.fromkeys(("filename", "sha256", "size_bytes", "member_count"))})


def payloads() -> dict[str, object]:
    admission = fixture_admission(HEAD)
    value = {
        "admission.json": builder.sanitized_admission(admission),
        "capsule.json": {
            "kind": "validation_handoff_capsule",
            "validated_candidate_head": HEAD,
            "final_summary_sha256": None,
            "phase_8_ready": False,
            "authenticated_codex_outcomes": [
                {"target": target, "project_id": "p" * 32,
                 "status": "passed", "classification": "passed"}
                for target in contract.TARGETS
            ],
            "official_v11": {
                "status": "passed",
                "schema_version": contract.SCHEMA_VERSION,
                "technical_contract": contract.TECHNICAL_CONTRACT,
                "workload_identity": contract.WORKLOAD_IDENTITY,
                "required_by_target": contract.required_counts(),
                "required_step_count": contract.required_total(),
                "status_counts": {"passed": contract.required_total(),
                                  "partial": 0, "unsupported": 0, "failed": 0,
                                  "environment_blocked": 0, "skipped": 0},
                "multi_work_continuity": multi_work_fixture.contract_fixture(contract)[2],
                "phase_8_ready": True,
                "performance": {
                    "status": "passed", "measurement_complete": True, "exceeded": [],
                    "limits": PERFORMANCE["maintained_limits"](),
                    "observed": {"mcp_peak_rss_bytes": 100, "max_snapshot_bytes": 100,
                        "v11_duration_ms": 100, "max_mcp_call_ms": 100,
                        "analysis_storage_logical_bytes": 100,
                        "analysis_storage_physical_bytes": 100,
                        "post_warmup_analysis_growth_bytes": 100,
                        "analysis_storage_bytes_per_graph_item": 100,
                        "analysis_snapshot_count": 1, "analysis_graph_item_count": 1,
                        "mcp_sample_count": 1, "mcp_call_count": 1, "sampling_error_count": 0},
                },
            },
            "credential_retention_audit": {"status": "failed", "scan_error_count": 1},
        },
        "processes.json": {
            "kind": "sanitized_gate_processes",
            "argv_policy": builder.argv_policy(),
            "processes": [],
        },
        "tracked-files.json": synthetic_tracked_files(ROOT, HEAD),
    }
    fixture_pending(value['capsule.json'], admission, 'credential_retention_audit_failed')
    with tempfile.TemporaryDirectory(prefix='explicit-fake-archive-') as directory:
        gate = Path(directory)
        final = prepare_rehearsal_fixture(value['capsule.json'], gate, HEAD, None)
        value['final-summary.json'] = builder.sanitized_final_summary(final, ROOT, gate, gate / 'final/summary.json')
        value['dogfood-rehearsal.json'] = value['capsule.json']['dogfood_rehearsal']['result']
        value['processes.json'] = builder.collected_processes(gate, ROOT)
    value['gate-result.json'] = gate_evidence.gate_result_projection(value['capsule.json'])
    return value


@lru_cache(maxsize=1)
def capsule_metadata_fixture():
    return runpy.run_path(str(ROOT / 'rebuild/scripts/check-validation-report'))['self_test_capsule']()


def prepare_rehearsal_fixture(capsule, gate, candidate, final):
    """Coherent explicit fake lifecycle for sanitizer tests; no real validation claim."""
    metadata = copy.deepcopy(capsule_metadata_fixture())
    capsule.setdefault('execution_environment', metadata['execution_environment'])
    capsule.setdefault('required_identities', metadata['required_identities'])['candidate_head'] = candidate
    for name, identity in metadata['dependency_snapshot'].items():
        if name not in ('qualification_inputs', 'dogfood_rehearsal', 'candidate_head'):
            capsule.setdefault('dependency_snapshot', {}).setdefault(name, identity)
    capsule['dependency_snapshot']['candidate_head'] = candidate
    for name, value in metadata['gate_configuration'].items():
        capsule.setdefault('gate_configuration', {}).setdefault(name, value)
    official = capsule.setdefault('official_v11', {'status': 'not_run'})
    official.setdefault('required_step_count', 0)
    official.setdefault('status_counts', {})
    official.setdefault('phase_8_ready', False)
    if official.get('status') in ('passed', 'failed') and official.get('result_error') is None:
        official.setdefault('result_sha256', '1' * 64)
    audit = capsule.setdefault('credential_retention_audit', {'status': 'not_run'})
    for name in gate_evidence.AUDIT_COUNTS:
        audit.setdefault(name, 0)
    capsule.setdefault('authenticated_codex_outcomes', [])
    capsule.setdefault('live_provider_qualification', {'status': 'not_run'})
    capsule.setdefault('final_aggregate', GATE['final_summary_view']({}))
    capsule['gate_invocation'] = gate.name
    dependency = REHEARSAL['dependencies'](ROOT)
    capsule.setdefault('dependency_snapshot', {})['dogfood_rehearsal'] = dependency
    inputs = {path: gate_evidence.qualification_input_identity(path, (ROOT / path).read_bytes())
              for path in gate_evidence.QUALIFICATION_INPUTS}
    capsule['dependency_snapshot']['qualification_inputs'] = inputs
    capsule.setdefault('decision_revisit_trigger_assessment', 'not_run')
    capsule.setdefault('active_decision_revisit_triggers', None)
    capsule.setdefault('decision_revisit_trigger_source', None)
    capsule['preflight'] = {'status': 'not_run'}
    configuration = capsule.setdefault('gate_configuration', {})
    configuration['same_session_artifact_flow'] = gate_evidence.same_session_artifact_flow(capsule)
    later = (capsule.get('official_v11', {}).get('status', 'not_run') != 'not_run'
        or capsule.get('live_provider_qualification', {}).get('status', 'not_run') != 'not_run')
    if not later:
        capsule['dogfood_rehearsal'] = REHEARSAL['not_run_stage']()
        if capsule.get('admission_status') == 'eligible':
            capsule.setdefault('pre_final_candidate_check', GATE['candidate_continuity_check'](candidate, None, None, None))
        return final
    capsule['pre_final_candidate_check'] = GATE['candidate_continuity_check'](candidate, candidate, 0, [])
    if final is None:
        commands = runpy.run_path(str(ROOT / 'rebuild/scripts/check-validation-report'))['FINAL_COMMANDS']
        final = {'working_directory': str(ROOT), 'started_at': '2026-08-21T00:00:00.000000+00:00',
            'ended_at': '2026-08-21T00:00:01.000000+00:00', 'duration_ms': 1000.0,
            'command_count': len(commands), 'failure_count': 0, 'outcome': 'succeeded',
            'commands': [execution(list(argv), ROOT) for argv in commands]}
    final.update(REHEARSAL_TEST['fake_final_interval']())
    for index, command in enumerate(final['commands']):
        command.update(REHEARSAL_TEST['fake_final_interval'](index))
        command['streams'] = {name: gate_evidence.bytes_identity(b'') for name in gate_evidence.STREAM_NAMES}
    REHEARSAL_TEST['attach_fake_test_targets'](final['commands'], inputs[gate_evidence.COVERAGE_MAPPING_PATH])
    capsule['final_summary_sha256'] = builder.sha256_bytes(builder.json_bytes(final))
    REHEARSAL_TEST['attach_stage'](capsule, gate, candidate, capsule['final_summary_sha256'])
    capsule["final_aggregate"] = GATE["final_summary_view"](final)
    capsule['contract_coverage_execution'] = REHEARSAL_TEST['fake_contract_evidence'](
        final['commands'], inputs[gate_evidence.COVERAGE_MAPPING_PATH])
    if capsule.get('official_v11', {}).get('status') in ('passed', 'failed'):
        evidence = successful_provider_evidence(candidate)
        capsule['live_provider_qualification'] = {
            'status': 'passed', 'evidence': evidence, 'evidence_sha256': gate_evidence.evidence_sha256(evidence),
        }
        final_use = gate_evidence.final_use_view(gate.name, capsule['final_summary_sha256'])
        capsule['preflight'] = {'status': 'passed', 'final_use': final_use}
        capsule['official_v11']['final_use'] = final_use
        capsule['official_v11']['qualification'] = REHEARSAL_TEST['fake_v11_qualification'](
            candidate, gate.name, capsule['final_summary_sha256'])
        decision_input = inputs[gate_evidence.DECISION_REGISTER_PATH]
        ids = decision_input['decision_register']['assessed_decision_ids']
        capsule.update(decision_revisit_trigger_assessment=gate_evidence.REVISIT_ASSESSMENT,
            active_decision_revisit_triggers=[], decision_revisit_trigger_source={
                'kind': 'accepted_decision_register', 'path': gate_evidence.DECISION_REGISTER_PATH,
                'content_sha256': decision_input['sha256'],
                'assessed_decision_ids': ids, 'assessed_decision_count': len(ids),
            })
    if capsule.get('live_provider_qualification', {}).get('status') == 'passed':
        configuration['provider_model'] = capsule['live_provider_qualification']['evidence']['provider']['model']
        configuration['provider_authorization_assertion_id'] = gate_evidence.PROVIDER_AUTHORIZATION_ASSERTION
        configuration['provider_external_transmission'] = GATE['PROVIDER_EXTERNAL_TRANSMISSION']
    for stage in gate_evidence.STAGE_INVOCATIONS:
        if capsule.get(stage, {}).get("status") in ("passed", "failed"):
            artifact, receipt = stage_fixture(capsule, stage, gate, candidate)
            artifact.parent.mkdir(parents=True, exist_ok=True)
            artifact.write_text(json.dumps(receipt))
    configuration['same_session_artifact_flow'] = gate_evidence.same_session_artifact_flow(capsule)
    return final


def stage_fixture(capsule, name, gate, candidate):
    directory, subcommand = gate_evidence.STAGE_INVOCATIONS[name]
    final_path = str(gate / "final/summary.json")
    output = str(gate / "official-v11")
    argv = {
        "--live": [str(GATE["ROOT"] / "rebuild/validation/privacy/background-provider-qualification/harness.py"),
                   "--live", "--authorize-source-transmission", GATE["PROVIDER_AUTHORIZATION_ASSERTION"],
                   "--model", "fixture-model", "--evidence-output", str(gate / directory / "evidence.json")],
        "preflight": [str(HERE / "harness.py"), "preflight", "--validated-head", candidate,
                      "--final-artifact", final_path],
        "run": [str(HERE / "harness.py"), "run", "--validated-head", candidate, "--final-artifact", final_path,
                "--output-dir", output, "--model", "fixture-model"],
        "credential-audit": [str(HERE / "harness.py"), "credential-audit", "--artifact-dir", output],
    }[subcommand]
    receipt = execution(argv, ROOT)
    minute = list(gate_evidence.STAGE_INVOCATIONS).index(name) + 1
    receipt.update(started_at=f"2026-08-21T00:0{minute}:00.000000+00:00", ended_at=f"2026-08-21T00:0{minute}:00.001000+00:00",
                   started_monotonic_ns=minute * 60_000_000_000, ended_monotonic_ns=minute * 60_000_000_000 + 1_000_000,
                   cleanup={"complete": True, "signals_sent": [], "error_kinds": []})
    passed = capsule[name]["status"] == "passed"
    if not passed:
        receipt.update(outcome="failed", exit_code=1, wrapper_exit_code=1)
    if name == "preflight":
        receipt["streams"] = {"stdout": gate_evidence.bytes_identity(b"fixture preflight response"),
                              "stderr": gate_evidence.bytes_identity(b"")}
        capsule[name]["stdout_identity"] = receipt["streams"]["stdout"]
    capsule[name].update(gate_evidence.stage_view(passed, "passed" if passed else "failed", receipt))
    return gate / directory / "result.json", receipt


def successful_provider_evidence(candidate_head: str) -> dict[str, object]:
    evidence = json.loads(PROVIDER_EVALUATION.read_text(encoding="utf-8"))
    evidence["production_head"] = candidate_head
    retained = evidence.get("retained_evidence")
    assert retained == {
        "source_body": False,
        "provider_response_body": False,
        "credential": False,
    }
    assert evidence.get("success", {}).get("provider_request_outcome") == "completed"
    assert evidence.get("success", {}).get("transmission_outcome") == "transmitted"
    return evidence


def add_successful_provider_evidence(
    archive_payloads: dict[str, object], candidate_head: str
) -> dict[str, object]:
    capsule = archive_payloads["capsule.json"]
    assert isinstance(capsule, dict)
    evidence = successful_provider_evidence(candidate_head)
    capsule["live_provider_qualification"] = {
        "status": "passed",
        "evidence_sha256": gate_evidence.evidence_sha256(evidence),
        "evidence": evidence,
    }
    with tempfile.TemporaryDirectory(prefix="explicit-provider-archive-") as directory:
        gate = Path(directory)
        artifact, receipt = stage_fixture(capsule, "live_provider_qualification", gate, candidate_head)
        processes = archive_payloads["processes.json"]["processes"]
        role = artifact.relative_to(gate).as_posix()
        processes[:] = [process for process in processes if process.get("artifact") != role]
        processes.append({
            "artifact": artifact.relative_to(gate).as_posix(),
            **builder.sanitized_execution(receipt, ROOT, gate),
        })
    archive_payloads["gate-result.json"] = gate_evidence.gate_result_projection(capsule)
    return archive_payloads


def run_verifier(path: Path, expected: str = HEAD) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [str(VERIFIER), str(path), "--expected-candidate", expected],
        cwd=ROOT,
        text=True,
        capture_output=True,
        check=False,
    )


def execution(argv: list[str], cwd: Path) -> dict[str, object]:
    return {
        "argv": argv,
        "working_directory": str(cwd),
        "started_at": "2026-08-21T00:00:00.000000+00:00",
        "ended_at": "2026-08-21T00:00:00.001000+00:00",
        "duration_ms": 1.0,
        "outcome": "succeeded",
        "exit_code": 0,
        "wrapper_exit_code": 0,
        "termination": None,
        "spawn_error": None,
        "cleanup": {"complete": True, "signals_sent": [], "error_kinds": []},
        "streams": {name: gate_evidence.bytes_identity(b"") for name in gate_evidence.STREAM_NAMES},
    }


def codex_argv(repository: Path, prompt: str) -> list[str]:
    return [
        "/opt/codex/bin/codex",
        "--dangerously-bypass-hook-trust",
        "--ask-for-approval",
        "never",
        "--config",
        'mcp_servers.volicord.tools.project_health.approval_mode="approve"',
        "exec",
        "--model",
        "private-exact-model",
        "--ephemeral",
        "--json",
        "--sandbox",
        "read-only",
        "--skip-git-repo-check",
        "-C",
        str(repository),
        prompt,
    ]


def assert_semantic_policy(root: Path, gate: Path) -> None:
    for payload in SENSITIVE_OPERANDS:
        command = [
            "volicord",
            "--json",
            "--project",
            "project-identity",
            "advanced",
            "records",
            "source",
            "--host",
            "codex",
            "--session",
            "v11",
            "--text",
            payload,
        ]
        projected = builder.sanitized_argv(command, ROOT, gate)
        assert projected["argv"][:3] == ["volicord", "--json", "--project"]
        assert projected["argv"][-1] == "<redacted:sensitive-operand>"
        assert projected["non_structural_argument_roles"][-1] == [
            12,
            "redacted",
            "sensitive_operand",
        ]

        privacy = builder.sanitized_argv(
            [
                "volicord",
                "--json",
                "--project",
                "project-identity",
                "privacy",
                "enable",
                "provider",
                "model",
                "--source",
                "decision-identity",
                "--scope",
                payload,
            ],
            ROOT,
            gate,
        )
        assert privacy["argv"][-1] == "<redacted:sensitive-operand>"

    current_codex = builder.sanitized_argv(codex_argv(root, PROMPT_SENTINEL), ROOT, gate)
    assert current_codex["argv"][1:5] == [
        "--dangerously-bypass-hook-trust",
        "--ask-for-approval",
        "never",
        "--config",
    ]
    assert current_codex["argv"][5] == "<redacted:config-payload>"
    assert current_codex["argv"][7:9] == ["--model", "<redacted:provider-model>"]
    assert not any(role[2] == "unknown_operand" for role in current_codex["non_structural_argument_roles"])
    assert current_codex["argv"][-1] == "<redacted:private-prompt>"

    for command, sensitive_index in (
        (["python3", "-c", "SECRETWORD"], 2),
        (["sh", "-c", "internal_name"], 2),
        (["git", "-c", "user.name=foo-bar", "commit", "--quiet", "-m", "abc123"], 2),
        (["git", "-c", "user.name=foo-bar", "commit", "--quiet", "-m", "abc123"], 6),
    ):
        projected = builder.sanitized_argv(command, ROOT, gate)
        assert projected["argv"][sensitive_index].startswith("<redacted:")

    unknown = builder.sanitized_argv(
        ["unrecognized-command", "--flag", "SECRETWORD"], ROOT, gate
    )
    assert all(argument.startswith("<redacted:") for argument in unknown["argv"])

    exact_final = builder.sanitized_argv(
        [
            "cargo",
            "test",
            "--manifest-path",
            "rebuild/Cargo.toml",
            "--workspace",
            "--all-targets",
            "--all-features",
        ],
        ROOT,
        gate,
    )
    assert exact_final["argv"] == [
        "cargo",
        "test",
        "--manifest-path",
        "./rebuild/Cargo.toml",
        "--workspace",
        "--all-targets",
        "--all-features",
    ]
    assert exact_final["non_structural_argument_roles"] == [
        [3, "projected", "repository_path"]
    ]

    warning_clean_clippy = builder.sanitized_argv(
        [
            "cargo", "clippy", "--manifest-path", "rebuild/Cargo.toml",
            "--workspace", "--all-targets", "--all-features", "--", "-D", "warnings",
        ],
        ROOT,
        gate,
    )
    assert warning_clean_clippy["argv"][-3:] == ["--", "-D", "warnings"]

    provider_live = builder.sanitized_argv(
        [
            str(ROOT / "rebuild/validation/privacy/background-provider-qualification/harness.py"),
            "--live",
            "--authorize-source-transmission",
            "openai-codex-background-semantic-bounded-rust-v1",
            "--model",
            "private-exact-model",
            "--evidence-output",
            str(gate / "provider-live-qualification/evidence.json"),
        ],
        ROOT,
        gate,
    )
    assert provider_live["argv"][3] == "openai-codex-background-semantic-bounded-rust-v1"
    assert provider_live["argv"][5] == "<redacted:provider-model>"
    assert provider_live["argv"][7] == "<gate-artifact>/provider-live-qualification/evidence.json"

    current_commands = (
        (["volicord", "--json", "--repository", str(root), "codex", "enable"], ("codex", "enable")),
        (["volicord", "--json", "viewer", "export", "--output", str(root / "understanding.html"), "--language", "en"], ("viewer", "export")),
        (["volicord", "--json", "document", "export", "handoff-resume", "--format", "html", "--output", str(root / "handoff.html"), "--language", "en"], ("document", "export")),
    )
    for command, subcommands in current_commands:
        projected = builder.sanitized_argv(command, ROOT, gate)
        assert projected["argv"][0:2] == ["volicord", "--json"]
        assert all(value in projected["argv"] for value in subcommands)
        assert not any(role[2] == "unknown_operand" for role in projected["non_structural_argument_roles"])

    family_shapes = (
        ([str(ROOT / "rebuild/scripts/validate"), "self-test"], ["validate", "self-test"]),
        (
            [
                str(ROOT / "rebuild/validation/end-to-end/multi-repository/harness.py"),
                "run",
                "--validated-head",
                "a" * 40,
                "--final-artifact",
                str(gate / "final" / "summary.json"),
                "--output-dir",
                str(gate / "official-v11"),
                "--model", "private-exact-model",
            ],
            ["harness.py", "run", "--validated-head"],
        ),
        (
            [
                str(ROOT / "rebuild/scripts/check-fixture-manifest"),
                "rebuild/validation/shared/fixture-manifest.json",
            ],
            ["check-fixture-manifest", "./rebuild/validation/shared/fixture-manifest.json"],
        ),
        (
            [
                str(ROOT / "rebuild/scripts/check-architecture-contracts"),
                "--self-test",
            ],
            ["check-architecture-contracts", "--self-test"],
        ),
        (
            [
                str(ROOT / "rebuild/install.sh"),
                "--prefix",
                str(gate / "official-v11/work/small-python/prefix"),
                "--runtime-dir",
                str(gate / "official-v11/work/small-python/runtime"),
            ],
            ["install.sh", "--prefix"],
        ),
        (
            [
                str(VERIFIER),
                str(gate / "validation-evidence.tar.gz"),
                "--expected-candidate",
                "b" * 40,
            ],
            ["verify-validation-archive", "<gate-artifact>/validation-evidence.tar.gz"],
        ),
        (
            ["git", "clone", "--quiet", "--no-hardlinks", str(ROOT), str(root)],
            ["git", "clone", "--quiet", "--no-hardlinks", "."],
        ),
        (
            [
                "cargo",
                "test",
                "--manifest-path",
                "rebuild/Cargo.toml",
                "-p",
                "volicord-operations",
                "--test",
                "v11_fixture_control",
                "--all-features",
                "--",
                "--exact",
                "seed_and_inspect_v11_forgetting_control",
                "--nocapture",
            ],
            ["cargo", "test", "--manifest-path", "./rebuild/Cargo.toml"],
        ),
    )
    for command, expected_prefix in family_shapes:
        projected = builder.sanitized_argv(command, ROOT, gate)
        assert projected["argv"][: len(expected_prefix)] == expected_prefix
        if "--model" in command:
            index = command.index("--model") + 1
            assert projected["argv"][index] == "<redacted:provider-model>"
            assert [index, "redacted", "provider_model"] in projected["non_structural_argument_roles"]


def command_grammar_cases(root: Path, gate: Path) -> list[tuple[str, list[str], Path]]:
    path = str(gate / "artifact")
    manifest = "rebuild/Cargo.toml"
    source = "private-source-identity"
    volicord_prefix = [
        "volicord",
        "--json",
        "--runtime",
        str(gate / "runtime"),
        "--repository",
        str(ROOT),
        "--project",
        "private-project-identity",
        "--locale",
        "en",
    ]
    volicord_commands = [
        ("volicord_codex_enable", ["codex", "enable"]),
        ("volicord_init", ["init", "Private project title"]),
        ("volicord_bind", ["bind"]),
        ("volicord_status", ["status"]),
        ("volicord_analyze", ["analyze"]),
        ("volicord_analyze_summary", ["analyze", "--summary"]),
        (
            "volicord_advanced_records_source",
            [
                "advanced", "records", "source", "--host", "codex", "--session",
                "private-session", "--text", "private source body",
            ],
        ),
        (
            "volicord_privacy_enable",
            [
                "privacy", "enable", "private-provider", "private-model", "--source",
                source, "--scope", "private/source.rs",
            ],
        ),
        (
            "volicord_advanced_checkpoint",
            [
                "advanced", "checkpoint", "completed", "--source", source, "--goal",
                "private goal", "--next-step", "private next step", "--handoff-to",
                "private handoff",
            ],
        ),
        ("volicord_recall", ["recall"]),
        ("volicord_context_export", ["context", "export", "--output", path]),
        ("volicord_context_import", ["context", "import", "--input", path]),
        (
            "volicord_advanced_records_supersede_decision",
            [
                "advanced", "records", "supersede-decision", "private-decision", "--source",
                source, "--alternative", "private alternative", "--rationale",
                "private rationale",
            ],
        ),
        (
            "volicord_context_compare",
            ["context", "compare", "--input", path, "--base", str(gate / "base")],
        ),
        (
            "volicord_context_resolve",
            [
                "context", "resolve", "--input", path, "--conflict-set", "private-conflict",
                "--revision", "private-revision", "--source", source, "--mode",
                "private-mode", "--base", str(gate / "base"),
            ],
        ),
        (
            "volicord_advanced_records_correct_decision",
            [
                "advanced", "records", "correct-decision", "private-decision", "--revision",
                "private-revision", "--source", source, "--text", "private correction",
            ],
        ),
        (
            "volicord_advanced_records_forget",
            [
                "advanced", "records", "forget", "source", "private-record", "--source",
                source,
            ],
        ),
        ("volicord_advanced_records_list", ["advanced", "records", "list"]),
        (
            "volicord_document_export",
            [
                "document", "export", "handoff-resume", "--format", "markdown", "--output",
                path, "--language", "en",
            ],
        ),
        ("volicord_privacy_status", ["privacy", "status"]),
        ("volicord_doctor_check", ["doctor", "check"]),
        ("volicord_doctor_repair", ["doctor", "repair"]),
        ("volicord_advanced_candidates", ["advanced", "candidates"]),
        (
            "volicord_viewer_export",
            [
                "viewer", "export", "--output", path, "--language",
                "ko",
            ],
        ),
    ]
    cases: list[tuple[str, list[str], Path]] = [
        ("python_inline", ["python", "-c", "private program", "private argument"], ROOT),
        ("python_module", ["python3", "-m", "private.module", "private argument"], ROOT),
        ("bash_inline", ["bash", "-c", "private program"], ROOT),
        ("sh_inline", ["sh", "-c", "private program"], ROOT),
        ("zsh_inline", ["zsh", "-c", "private program"], ROOT),
        ("codex_exec", codex_argv(gate, PROMPT_SENTINEL), ROOT),
        (
            "cargo_metadata",
            ["cargo", "metadata", "--manifest-path", manifest, "--no-deps", "--format-version", "1"],
            ROOT,
        ),
        (
            "cargo_fmt",
            ["cargo", "fmt", "--manifest-path", manifest, "--all", "--", "--check"],
            ROOT,
        ),
        (
            "cargo_clippy",
            [
                "cargo", "clippy", "--manifest-path", manifest, "--workspace", "--all-targets",
                "--all-features", "--", "-D", "warnings",
            ],
            ROOT,
        ),
        (
            "cargo_test",
            [
                "cargo", "test", "--manifest-path", manifest, "--workspace", "--all-targets",
                "--all-features",
            ],
            ROOT,
        ),
        (
            "cargo_v11_fixture_control",
            [
                "cargo", "test", "--manifest-path", manifest, "-p", "volicord-operations",
                "--test", "v11_fixture_control", "--all-features", "--", "--exact",
                "seed_and_inspect_v11_forgetting_control", "--nocapture",
            ],
            ROOT,
        ),
        ("git_add", ["git", "add", manifest], ROOT),
        ("git_clone", ["git", "clone", "--quiet", "--no-hardlinks", str(ROOT), str(gate / "clone")], ROOT),
        (
            "git_commit_with_config",
            [
                "git", "-c", "user.name=private", "-c", "user.email=private@example.invalid",
                "commit", "--quiet", "-m", "private message",
            ],
            ROOT,
        ),
        ("git_init", ["git", "init"], ROOT),
        ("git_init_quiet", ["git", "init", "--quiet"], ROOT),
        ("git_rev_parse", ["git", "rev-parse", "HEAD"], ROOT),
    ]
    cases.extend(
        (name, [*volicord_prefix, *arguments], ROOT)
        for name, arguments in volicord_commands
    )
    cases.extend(
        [
            (
                "volicord_locale_ko_closed_value",
                ["volicord", "--locale", "ko", "status"],
                ROOT,
            ),
            (
                "provider_live_harness",
                [
                    str(ROOT / "rebuild/validation/privacy/background-provider-qualification/harness.py"),
                    "--live", "--authorize-source-transmission",
                    "openai-codex-background-semantic-bounded-rust-v1", "--model",
                    "private-model", "--evidence-output", path,
                ],
                ROOT,
            ),
            ("v11_harness_self_check", [str(HERE / "harness.py"), "self-check"], ROOT),
            ("v11_harness_self_test", [str(HERE / "harness.py"), "self-test"], ROOT),
            (
                "v11_harness_credential_audit",
                [str(HERE / "harness.py"), "credential-audit", "--artifact-dir", path],
                ROOT,
            ),
            (
                "v11_harness_preflight",
                [
                    str(HERE / "harness.py"), "preflight", "--validated-head", HEAD,
                    "--final-artifact", path,
                ],
                ROOT,
            ),
            (
                "v11_harness_run",
                [
                    str(HERE / "harness.py"), "run", "--validated-head", HEAD,
                    "--final-artifact", path, "--output-dir", str(gate / "output"),
                    "--model", "private-exact-model",
                ],
                ROOT,
            ),
            (
                "archive_verifier",
                [str(VERIFIER), path, "--expected-candidate", HEAD],
                ROOT,
            ),
            (
                "fixture_checker",
                [str(ROOT / "rebuild/scripts/check-fixture-manifest"), manifest],
                ROOT,
            ),
            (
                "architecture_checker",
                [str(ROOT / "rebuild/scripts/check-architecture-contracts")],
                ROOT,
            ),
            (
                "architecture_checker_self_test",
                [str(ROOT / "rebuild/scripts/check-architecture-contracts"), "--self-test"],
                ROOT,
            ),
            (
                "realistic_qualification_assertions",
                [str(ROOT / "rebuild/validation/repository-intelligence/realistic-qualification/assertions.py")],
                ROOT,
            ),
            (
                "dogfood_contract_assertions",
                [str(ROOT / "rebuild/validation/dogfood/assertions.py")],
                ROOT,
            ),
            (
                "dogfood_campaign_self_test",
                [str(ROOT / "rebuild/validation/dogfood/campaign_self_test.py")],
                ROOT,
            ),
            (
                "dogfood_remediation_integration",
                [str(ROOT / "rebuild/validation/dogfood/remediation_integration.py")],
                ROOT,
            ),
            (
                "installer",
                [str(ROOT / "rebuild/install.sh"), "--prefix", path, "--runtime-dir", str(gate / "runtime")],
                ROOT,
            ),
            ("validate_self_test", [str(ROOT / "rebuild/scripts/validate"), "self-test"], ROOT),
            (
                "validate_gate_self_test",
                [str(ROOT / "rebuild/scripts/validate"), "gate-self-test"],
                ROOT,
            ),
            (
                "validate_gate_entrypoint_self_test",
                [str(ROOT / "rebuild/scripts/validate"), "gate-entrypoint-self-test"],
                ROOT,
            ),
            (
                "validate_evidence_archive_self_test",
                [str(ROOT / "rebuild/scripts/validate"), "evidence-archive-self-test"],
                ROOT,
            ),
        ]
    )
    return cases


def grammar_completeness_archives(root: Path) -> dict[str, object]:
    head = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True, capture_output=True, check=True
    ).stdout.strip()
    base = root / "grammar-completeness"
    cases = command_grammar_cases(root, base)
    cases.extend(('owned-python-' + str(index), ['python3', '-B', str(ROOT / script)], ROOT)
        for index, script in enumerate(builder.OWNED_PYTHON_SCRIPTS))
    names: list[str] = []
    for index, (name, argv, cwd) in enumerate(cases):
        gate = base
        result = gate / "collector" / f"{index:03d}-{name}" / "result.json"
        result.parent.mkdir(parents=True)
        result.write_text(json.dumps(execution(argv, cwd)), encoding="utf-8")
        archive_payloads = payloads()
        admission = archive_payloads["admission.json"]
        capsule = archive_payloads["capsule.json"]
        tracked = archive_payloads["tracked-files.json"]
        assert isinstance(admission, dict)
        assert isinstance(capsule, dict)
        assert isinstance(tracked, dict)
        admission["candidate_head"] = head
        capsule["validated_candidate_head"] = head
        capsule["evidence_archive"]["candidate_head"] = head
        tracked["candidate_head"] = head
        final_fixture = prepare_rehearsal_fixture(capsule, gate, head, None)
        identity = builder.create_review_archive(
            repository_root=ROOT,
            gate_directory=gate,
            candidate_head=head,
            admission=admission,
            capsule=capsule,
            final_summary=final_fixture,
            final_path=gate / 'final/summary.json',
        )
        verified = run_verifier(Path(identity["path"]), head)
        if verified.returncode != 0:
            raise AssertionError(
                f"current command grammar family {name} failed independent verification: "
                f"{verified.stderr.strip()}"
            )
        with tarfile.open(Path(identity["path"]), "r:gz") as retained:
            processes = json.loads(
                retained.extractfile("validation-evidence/processes.json").read()
            )
        artifact = f"collector/{index:03d}-{name}/result.json"
        process = next(
            item for item in processes["processes"] if item["artifact"] == artifact
        )
        unknown_roles = [
            role
            for role in process["non_structural_argument_roles"]
            if role[2] in {"unknown_executable", "unknown_operand"}
        ]
        if unknown_roles:
            raise AssertionError(
                f"current command grammar family {name} fell back to unknown argv roles: "
                f"{unknown_roles}"
            )
        names.append(name)
    return {"family_count": len(names), "families": names}


def integration_archive(root: Path) -> tuple[Path, str]:
    head = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True, capture_output=True, check=True
    ).stdout.strip()
    gate = root / "synthetic-gate"
    repository_result = gate / "admission-checks" / "runner" / "result.json"
    target = gate / "official-v11" / "work" / "small-python" / "repository"
    operations = gate / "official-v11" / "operations"
    target.mkdir(parents=True)
    repository_result.parent.mkdir(parents=True)
    operations.mkdir(parents=True)
    assert_semantic_policy(root, gate)
    repository_result.write_text(
        json.dumps(
            execution(
                [
                    "cargo",
                    "test",
                    "--manifest-path",
                    "rebuild/Cargo.toml",
                    "--workspace",
                    "--all-targets",
                    "--all-features",
                ],
                ROOT,
            )
        ),
        encoding="utf-8",
    )
    architecture_result = (
        gate
        / "admission-checks"
        / "architecture-contracts-self-test"
        / "result.json"
    )
    architecture_result.parent.mkdir(parents=True)
    architecture_result.write_text(
        json.dumps(
            execution(
                [
                    str(ROOT / "rebuild/scripts/check-architecture-contracts"),
                    "--self-test",
                ],
                ROOT,
            )
        ),
        encoding="utf-8",
    )
    codex_result = operations / "001-authenticated-codex" / "result.json"
    codex_result.parent.mkdir()
    codex_result.write_text(
        json.dumps(
            execution(codex_argv(target, PROMPT_SENTINEL), target)
        ),
        encoding="utf-8",
    )
    for index, payload in enumerate(SENSITIVE_OPERANDS, start=2):
        (operations / f"{index:03d}-user-source" / "result.json").parent.mkdir()
        (operations / f"{index:03d}-user-source" / "result.json").write_text(
            json.dumps(
                execution(
                    [
                        "volicord",
                        "--json",
                        "--project",
                        "project-identity",
                        "advanced",
                        "records",
                        "source",
                        "--host",
                        "codex",
                        "--session",
                        "v11",
                        "--text",
                        payload,
                    ],
                    target,
                )
            ),
            encoding="utf-8",
        )
    config_result = operations / "020-git-config" / "result.json"
    config_result.parent.mkdir()
    config_result.write_text(
        json.dumps(
            execution(
                [
                    "git",
                    "-c",
                    "user.name=SECRETWORD",
                    "-c",
                    "user.email=internal_name",
                    "commit",
                    "--quiet",
                    "-m",
                    "foo-bar",
                ],
                target,
            )
        ),
        encoding="utf-8",
    )
    final = {
        "working_directory": str(ROOT),
        "started_at": "2026-08-21T00:00:00.000000+00:00",
        "ended_at": "2026-08-21T00:00:00.001000+00:00",
        "duration_ms": 1.0,
        "command_count": 1,
        "failure_count": 0,
        "outcome": "succeeded",
        "commands": [
            execution(
                [
                    "cargo",
                    "test",
                    "--manifest-path",
                    "rebuild/Cargo.toml",
                    "--workspace",
                    "--all-targets",
                    "--all-features",
                ],
                ROOT,
            )
        ],
    }
    final_hash = "1" * 64
    admission = fixture_admission(head)
    capsule = {
        "kind": "validation_handoff_capsule",
        "validated_candidate_head": head,
        "final_summary_sha256": final_hash,
        "phase_8_ready": False,
        "official_v11": {"status": "not_run", "required_by_target": {}},
        "live_provider_qualification": {
            "status": "passed",
            "evidence_sha256": gate_evidence.evidence_sha256(successful_provider_evidence(head)),
            "evidence": successful_provider_evidence(head),
        },
    }
    fixture_pending(capsule, admission, 'candidate_changed_during_qualification')
    capsule['candidate_continuity_checks'] = [{'boundary': 'before_v11', 'status': 'environment_blocked'}]
    final['commands'] = [execution(list(argv), ROOT) for argv in
        runpy.run_path(str(ROOT / 'rebuild/scripts/check-validation-report'))['FINAL_COMMANDS']]
    final['command_count'] = 4
    final = prepare_rehearsal_fixture(capsule, gate, head, final)
    private_inner = gate / 'dogfood-rehearsal/private/result.json'
    private_inner.parent.mkdir(parents=True)
    private_inner.write_text(json.dumps({'argv': ['tool', PROMPT_SENTINEL],
        'working_directory': '/home/private/source', 'raw_source_body': PROMPT_SENTINEL}))
    identity = builder.create_review_archive(
        repository_root=ROOT,
        gate_directory=gate,
        candidate_head=head,
        admission=admission,
        capsule=capsule,
        final_summary=final,
        final_path=gate / 'final/summary.json',
    )
    archive = Path(identity["path"])
    verified = run_verifier(archive, head)
    assert verified.returncode == 0, verified.stderr
    with tarfile.open(archive, "r:gz") as retained:
        bodies = b"".join(
            retained.extractfile(member).read()
            for member in retained.getmembers()
            if member.isfile()
        )
        processes = json.loads(
            retained.extractfile("validation-evidence/processes.json").read()
        )
    assert PROMPT_SENTINEL.encode() not in bodies
    assert b'private-exact-model' not in bodies
    for payload in SENSITIVE_OPERANDS:
        if len(payload) > 1:
            assert payload.encode() not in bodies
    assert b'"x"' not in bodies
    assert str(ROOT).encode() not in bodies
    assert str(root).encode() not in bodies
    target_process = next(
        process
        for process in processes["processes"]
        if process["working_directory"]["kind"] == "official_v11_target"
    )
    assert target_process["working_directory"] == {
        "kind": "official_v11_target",
        "target": "small-python",
        "execution_root": "repository",
        "path": ".",
    }
    assert target_process["argv"][-1] == "<redacted:private-prompt>"
    assert processes["argv_policy"] == builder.argv_policy()
    assert target_process["non_structural_argument_roles"][-1] == [
        16,
        "redacted",
        "private_prompt",
    ]
    architecture_process = next(
        process
        for process in processes["processes"]
        if process["argv"] == ["check-architecture-contracts", "--self-test"]
    )
    assert architecture_process["non_structural_argument_roles"] == [
        [0, "projected", "executable_path"]
    ]
    assert PROMPT_SENTINEL in codex_result.read_text(encoding="utf-8")
    for index, payload in enumerate(SENSITIVE_OPERANDS, start=2):
        assert payload in (
            operations / f"{index:03d}-user-source" / "result.json"
        ).read_text(encoding="utf-8")

    unknown = gate / "unknown" / "result.json"
    unknown.parent.mkdir()
    unknown.write_text(
        json.dumps(execution(["tool"], root / "arbitrary-external-cwd")), encoding="utf-8"
    )
    try:
        builder.create_review_archive(
            repository_root=ROOT,
            gate_directory=gate,
            candidate_head=head,
            admission=admission,
            capsule=capsule,
            final_summary=final,
        )
    except ValueError as error:
        assert "unrecognized external working directory" in str(error)
    else:
        raise AssertionError("unknown external working directory was accepted")
    return archive, head


def production_scale_archive(root: Path) -> dict[str, int]:
    head = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True, capture_output=True, check=True
    ).stdout.strip()
    gate = root / "production-scale-gate"
    target = gate / "official-v11" / "work" / "polyglot-medium" / "repository"
    target.mkdir(parents=True)
    commands: list[list[str]] = []
    for index in range(196):
        commands.append(
            [
                "volicord",
                "--json",
                "--project",
                "project-identity",
                "advanced",
                "records",
                "source",
                "--host",
                "codex",
                "--session",
                "v11",
                "--text",
                SENSITIVE_OPERANDS[index % len(SENSITIVE_OPERANDS)],
            ]
        )
    commands.extend(
        [
            codex_argv(target, PROMPT_SENTINEL),
            ["python3", "-c", "repository body"],
            [
                "git",
                "-c",
                "user.name=SECRETWORD",
                "-c",
                "user.email=internal_name",
                "commit",
                "--quiet",
                "-m",
                "foo-bar",
            ],
            [
                "unrecognized-command",
                "--flag",
                "SECRETWORD",
                "internal_name",
                "foo-bar",
                "abc123",
                "x",
            ],
        ]
    )
    assert len(commands) == 200
    for index, command in enumerate(commands):
        result = gate / "official-v11" / "operations" / f"{index:03d}" / "result.json"
        result.parent.mkdir(parents=True)
        result.write_text(json.dumps(execution(command, target)), encoding="utf-8")

    admission = fixture_admission(head)
    capsule = {
        "kind": "validation_handoff_capsule",
        "validated_candidate_head": head,
        "final_summary_sha256": None,
        "phase_8_ready": False,
        "official_v11": {"status": "not_run", "required_by_target": {}},
    }
    fixture_pending(capsule, admission, 'candidate_state_unavailable')
    prepare_rehearsal_fixture(capsule, gate, head, None)
    identity = builder.create_review_archive(
        repository_root=ROOT,
        gate_directory=gate,
        candidate_head=head,
        admission=admission,
        capsule=capsule,
        final_summary=None,
    )
    archive = Path(identity["path"])
    verified = run_verifier(archive, head)
    assert verified.returncode == 0, verified.stderr
    with tarfile.open(archive, "r:gz") as retained:
        file_members = [member for member in retained.getmembers() if member.isfile()]
        assert all(member.size <= builder.MEMBER_MAX_BYTES for member in file_members)
        bodies = b"".join(retained.extractfile(member).read() for member in file_members)
        processes = json.loads(
            retained.extractfile("validation-evidence/processes.json").read()
        )
        process_member_bytes = retained.getmember("validation-evidence/processes.json").size
    process_count = len(processes["processes"])
    argv_entries = sum(len(process["argv"]) for process in processes["processes"])
    role_records = sum(
        len(process["non_structural_argument_roles"])
        for process in processes["processes"]
    )
    assert process_count >= 200
    assert argv_entries >= 1_116
    assert role_records >= 659
    assert PROMPT_SENTINEL.encode() not in bodies
    for payload in SENSITIVE_OPERANDS:
        if len(payload) > 1:
            assert payload.encode() not in bodies
    assert b'"x"' not in bodies
    assert b"repository body" not in bodies
    assert str(ROOT).encode() not in bodies
    assert str(root).encode() not in bodies
    return {
        "process_records": process_count,
        "argv_entries": argv_entries,
        "non_structural_argument_role_records": role_records,
        "processes_member_bytes": process_member_bytes,
    }


def rewrite_archive(
    source: Path,
    destination: Path,
    transform: Callable[[tarfile.TarInfo, bytes | None], tuple[tarfile.TarInfo, bytes | None] | None],
) -> None:
    members: list[tuple[tarfile.TarInfo, bytes | None]] = []
    with tarfile.open(source, "r:*") as archive:
        for original in archive.getmembers():
            member = tarfile.TarInfo(original.name)
            member.type = original.type
            member.mode = original.mode
            member.uid = original.uid
            member.gid = original.gid
            member.mtime = original.mtime
            body = archive.extractfile(original).read() if original.isfile() else None
            changed = transform(member, body)
            if changed is not None:
                members.append(changed)
    with tarfile.open(destination, "w:gz", format=tarfile.PAX_FORMAT) as archive:
        for member, body in members:
            member.size = len(body) if body is not None else 0
            archive.addfile(member, io.BytesIO(body) if body is not None else None)


def rehearsal_archive_controls(root):
    names = ('missing', 'execution', 'order', 'nonzero', 'candidate', 'binary', 'fixture',
        'producer', 'inner', 'summary', 'parent_digest_missing', 'binding_digest',
        'streams', 'duplicate', 'teardown', 'dependency', 'private',
        'forced_cleanup', 'stop', 'outcome', 'inner_missing_cleanup', 'inner_forced_cleanup', 'inner_timeout')
    for name in names:
        value = payloads()
        capsule = value['capsule.json']
        stage = capsule['dogfood_rehearsal']
        result = stage['result']
        process = next(receipt for receipt in value['processes.json']['processes']
                   if receipt['artifact'] == 'dogfood-rehearsal-invocation/result.json')
        if name == 'missing': del capsule['dogfood_rehearsal']
        elif name == 'execution': stage['execution'] = None
        elif name == 'order':
            process['started_monotonic_ns'] = stage['execution']['started_monotonic_ns'] = 0
        elif name == 'nonzero':
            process['exit_code'] = stage['execution']['process']['exit_code'] = 1
            process['wrapper_exit_code'] = stage['execution']['process']['wrapper_exit_code'] = 1
        elif name == 'candidate': result['candidate_head'] = '0' * 40
        elif name == 'binary': result['executables']['volicord-mcp'] = '0' * 64
        elif name == 'fixture': result['fixture_sha256'] = '0' * 64
        elif name == 'producer': result['producer_sha256']['rehearsal.py'] = '0' * 64
        elif name == 'inner': result['pipeline']['expected_inner_verdict'] = 'qualified'
        elif name == 'summary': stage['result_sha256'] = '0' * 64
        elif name == 'parent_digest_missing': stage['parent_binding_sha256'] = None
        elif name == 'binding_digest': result['gate_binding']['binding_sha256'] = '0' * 64
        elif name == 'streams': process['streams']['stdout']['sha256'] = '0' * 64
        elif name == 'forced_cleanup': process['cleanup']['signals_sent'] = [15]
        elif name == 'stop': process['stop_cause'] = {'kind': 'wait_failure'}
        elif name == 'outcome': process['outcome'] = 'failed'
        elif name == 'inner_missing_cleanup': del result['processes'][0]['cleanup']
        elif name == 'inner_forced_cleanup': result['processes'][0]['cleanup']['signals_sent'] = [15]
        elif name == 'inner_timeout': result['processes'][0]['termination'] = 'timeout'
        elif name == 'duplicate': value['processes.json']['processes'].append(copy.deepcopy(process))
        elif name == 'teardown': result['teardown'] = 'failed'
        elif name == 'dependency': capsule['dependency_snapshot']['dogfood_rehearsal']['inputs']['rehearsal.py']['sha256'] = '0' * 64
        elif name == 'private': result['raw_source_body'] = PROMPT_SENTINEL
        result['result_id'] = REHEARSAL['digest']({k: v for k, v in result.items() if k != 'result_id'})
        if name != 'summary': stage['result_sha256'] = builder.sha256_bytes(builder.json_bytes(result))
        archive = root / ('rehearsal-' + name + '.tar.gz')
        write_fixture_archive(archive, candidate_head=HEAD, payloads=value, source_final_summary_sha256=None)
        verified = run_verifier(archive)
        assert verified.returncode == 1, ('rehash contradiction accepted', name, verified.stdout)
        if name in ('parent_digest_missing', 'binding_digest'):
            assert 'gate-issued' in verified.stderr, verified.stderr
        if name in ('forced_cleanup', 'stop', 'outcome'):
            assert 'rehearsal execution is inconsistent' in verified.stderr, verified.stderr
        if name.startswith('inner_'):
            assert 'rehearsal process' in verified.stderr, verified.stderr
    # A bounded failed stage remains a verifiable blocked archive, never ready.
    value = payloads()
    capsule = value['capsule.json']
    capsule.update(blocking_classification='dogfood_rehearsal_failed', authenticated_codex_outcomes=[],
        preflight={'status': 'not_run'}, live_provider_qualification={'status': 'not_run'},
        official_v11={'status': 'not_run', 'required_by_target': {}, 'required_step_count': 0,
                      'status_counts': {}, 'phase_8_ready': False},
        credential_retention_audit={'status': 'not_run', **dict.fromkeys(gate_evidence.AUDIT_COUNTS, 0)},
        decision_revisit_trigger_assessment='not_run', active_decision_revisit_triggers=None,
        decision_revisit_trigger_source=None)
    capsule['gate_configuration']['same_session_artifact_flow'] = gate_evidence.same_session_artifact_flow(capsule)
    value['gate-result.json'] = gate_evidence.gate_result_projection(capsule)
    value["processes.json"]["processes"] = [p for p in value["processes.json"]["processes"]
        if p["artifact"] not in {"official-v11-invocation/result.json", "v11-preflight/result.json",
                                 "live-provider-qualification/result.json", "credential-retention-audit/result.json"}]
    stage = capsule['dogfood_rehearsal']
    stage.update(status='failed', result=None, result_sha256=None)
    del value['dogfood-rehearsal.json']
    process = next(receipt for receipt in value['processes.json']['processes']
                   if receipt['artifact'] == 'dogfood-rehearsal-invocation/result.json')
    process['exit_code'] = stage['execution']['process']['exit_code'] = 1
    process['wrapper_exit_code'] = stage['execution']['process']['wrapper_exit_code'] = 1
    process['outcome'] = stage['execution']['process']['outcome'] = 'failed'
    archive = root / 'rehearsal-failed-bounded.tar.gz'
    write_fixture_archive(archive, candidate_head=HEAD, payloads=value, source_final_summary_sha256=None)
    verified = run_verifier(archive)
    assert verified.returncode == 0, verified.stderr
    return list(names)


def check_decision_input_inventory(root):
    repository = root / "decision-source"
    repository.mkdir()
    relative = gate_evidence.DECISION_REGISTER_PATH
    register = repository / relative
    register.parent.mkdir(parents=True)
    subprocess.run(["git", "init", "--quiet"], cwd=repository, check=True)
    owner = load_builder()
    with patch.object(owner, "TRACKED_EVIDENCE_PATHS", ()):
        for body in (b"malformed register", b"", None):
            if body is None:
                register.unlink()
            else:
                register.write_bytes(body)
            subprocess.run(["git", "add", "--all"], cwd=repository, check=True)
            subprocess.run(["git", "-c", "user.name=Archive", "-c", "user.email=archive@example.invalid",
                            "commit", "--quiet", "-m", "Decision archive input"], cwd=repository, check=True)
            head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=repository, text=True).strip()
            files = owner.tracked_file_evidence(repository, head)["files"]
            if body is None:
                assert not files
            else:
                entry, = files
                identity = gate_evidence.qualification_input_identity(relative, body)
                assert entry["path"] == relative and entry["qualification_input"] == identity
                assert gate_evidence.valid_qualification_input(relative, identity)


def main() -> int:
    assert "rebuild/validation/dogfood/assertions.py" in builder.TRACKED_EVIDENCE_PATHS
    with tempfile.TemporaryDirectory(prefix="volicord-evidence-archive-self-test-") as directory:
        root = Path(directory)
        check_decision_input_inventory(root)
        rehearsal_controls = rehearsal_archive_controls(root)
        grammar = grammar_completeness_archives(root)
        integration_archive(root)
        scale = production_scale_archive(root)
        archive = root / "positive.tar.gz"
        write_fixture_archive(
            archive,
            candidate_head=HEAD,
            payloads=payloads(),
            source_final_summary_sha256=None,
        )
        positive = run_verifier(archive)
        assert positive.returncode == 0, positive.stderr
        assert json.loads(positive.stdout)["candidate_head"] == HEAD

        json_bytes = builder.json_bytes
        for name, invalid_bytes in (
            ("duplicate-status", lambda body: b'{"status":"passed",' + body[1:]),
            ("non-finite-number", lambda body: b'{"annotation":NaN,' + body[1:]),
            ("out-of-range-number", lambda body: b'{"annotation":1e999,' + body[1:]),
            ("non-object", lambda _body: b'[]'),
        ):
            bad_payloads = payloads()
            gate_result = bad_payloads["gate-result.json"]
            invalid_archive = root / f"gate-result-{name}.tar.gz"

            def encode(value):
                body = json_bytes(value)
                return invalid_bytes(body) if value is gate_result else body

            with patch.object(builder, "json_bytes", side_effect=encode):
                write_fixture_archive(invalid_archive, candidate_head=HEAD, payloads=bad_payloads,
                    source_final_summary_sha256=None)
            invalid = run_verifier(invalid_archive)
            assert invalid.returncode == 1, (name, invalid.stdout)
            assert "invalid JSON in validation-evidence/gate-result.json" in invalid.stderr, invalid.stderr

        non_object_entry = payloads()
        non_object_entry["tracked-files.json"]["files"].append(None)
        invalid_archive = root / "invalid-tracked-entry.tar.gz"
        write_fixture_archive(invalid_archive, candidate_head=HEAD, payloads=non_object_entry,
            source_final_summary_sha256=None)
        invalid = run_verifier(invalid_archive)
        assert invalid.returncode == 1 and "invalid tracked/executable file-mode evidence" in invalid.stderr

        for label, expected in (("missing", "required evidence inventory"),
                                ("duplicate", "invalid tracked/executable file-mode evidence")):
            malformed = payloads()
            tracked = malformed["tracked-files.json"]["files"]
            runner = next(item for item in tracked if item["path"] == "rebuild/scripts/validate")
            if label == "missing":
                tracked.remove(runner)
            else:
                tracked.append(runner.copy())
            path = root / f"tracked-tool-{label}.tar.gz"
            write_fixture_archive(path, candidate_head=HEAD, payloads=malformed, source_final_summary_sha256=None)
            rejected = run_verifier(path)
            assert rejected.returncode == 1 and expected in rejected.stderr, rejected.stderr

        invalid_candidate = payloads()
        invalid_candidate["gate-result.json"]["candidate_head"] = []
        invalid_archive = root / "invalid-candidate-identity.tar.gz"
        write_fixture_archive(invalid_archive, candidate_head=HEAD, payloads=invalid_candidate,
            source_final_summary_sha256=None)
        invalid = run_verifier(invalid_archive)
        assert invalid.returncode == 1 and "candidate identities disagree" in invalid.stderr

        for record, field, value in (
            ("gate-result.json", "kind", "unrecognized"),
            ("gate-result.json", "capsule_sha256", "a" * 64),
            ("gate-result.json", "lifecycle_failure", {"reason": "local_io_failed"}),
            ("gate-result.json", "publication_status", "archive_changed_or_unavailable"),
            ("gate-result.json", "invocation_counts", {}),
            ("gate-result.json", "blocking_classification", "candidate_changed"),
            ("capsule.json", "lifecycle_failure", {"reason": "local_io_failed"}),
        ):
            invalid_payloads = payloads()
            invalid_payloads[record][field] = value
            invalid_archive = root / f"pending-{record}-{field}.tar.gz"
            write_fixture_archive(invalid_archive, candidate_head=HEAD, payloads=invalid_payloads,
                source_final_summary_sha256=None)
            invalid = run_verifier(invalid_archive)
            assert invalid.returncode == 1, (record, field, invalid.stdout)
            assert "truthful pre-verification gate snapshot" in invalid.stderr, invalid.stderr

        missing_receipt = payloads()
        processes = missing_receipt["processes.json"]["processes"]
        processes[:] = [process for process in processes if process["artifact"] != "v11-preflight/result.json"]
        path = root / "missing-preflight-receipt.tar.gz"
        write_fixture_archive(path, candidate_head=HEAD, payloads=missing_receipt, source_final_summary_sha256=None)
        rejected = run_verifier(path)
        assert rejected.returncode == 1 and "preflight invocation count" in rejected.stderr, rejected.stderr

        capsule = missing_receipt["capsule.json"]
        capsule["preflight"] = {"status": "not_run"}
        capsule["gate_configuration"]["same_session_artifact_flow"] = gate_evidence.same_session_artifact_flow(capsule)
        missing_receipt["gate-result.json"] = gate_evidence.gate_result_projection(capsule)
        path = root / "v11-with-no-preflight.tar.gz"
        write_fixture_archive(path, candidate_head=HEAD, payloads=missing_receipt, source_final_summary_sha256=None)
        rejected = run_verifier(path)
        assert rejected.returncode == 1 and "official V11 requires a passed preflight" in rejected.stderr, rejected.stderr

        failed_receipt = payloads()
        preflight = next(process for process in failed_receipt["processes.json"]["processes"]
                         if process["artifact"] == "v11-preflight/result.json")
        preflight.update(exit_code=1, wrapper_exit_code=1, outcome="failed")
        path = root / "v11-with-failed-preflight.tar.gz"
        write_fixture_archive(path, candidate_head=HEAD, payloads=failed_receipt, source_final_summary_sha256=None)
        rejected = run_verifier(path)
        assert rejected.returncode == 1 and "preflight disagrees with its retained wrapper" in rejected.stderr, rejected.stderr

        for mutation, diagnostic in (
            ("reversed-preflight-order", "successful preflight must complete"),
            ("different-final-path", "must identify the retained Final artifact"),
            ("both-use-a-different-final", "must identify the retained Final artifact"),
            ("different-preflight-stdout", "preflight disagrees with its retained wrapper streams"),
            ("missing-final-stream", "captured streams"),
            ("different-final-stream", "Final capsule command disagrees"),
        ):
            values = payloads()
            executions = {p["artifact"]: p for p in values["processes.json"]["processes"]}
            preflight = executions["v11-preflight/result.json"]
            official = executions["official-v11-invocation/result.json"]
            streams = values["final-summary.json"]["commands"][0]["streams"]
            if mutation == "reversed-preflight-order":
                preflight["ended_monotonic_ns"] = official["ended_monotonic_ns"]
            elif mutation == "different-final-path":
                official["argv"][5] = "<gate-artifact>/alternate/summary.json"
            elif mutation == "both-use-a-different-final":
                preflight["argv"][5] = official["argv"][5] = "<gate-artifact>/alternate/summary.json"
            elif mutation == "different-preflight-stdout":
                preflight["streams"]["stdout"]["sha256"] = "0" * 64
            elif mutation == "missing-final-stream":
                del streams["stdout"]
            else:
                streams["stderr"]["sha256"] = "0" * 64
            path = root / f"{mutation}.tar.gz"
            write_fixture_archive(path, candidate_head=HEAD, payloads=values, source_final_summary_sha256=None)
            rejected = run_verifier(path)
            assert rejected.returncode == 1 and diagnostic in rejected.stderr, (mutation, rejected.stderr)

        invalid_payloads = payloads()
        invalid_payloads["capsule.json"]["evidence_archive"]["publication_status"] = "archive_changed_or_unavailable"
        invalid_archive = root / "pending-with-publication-status.tar.gz"
        write_fixture_archive(invalid_archive, candidate_head=HEAD, payloads=invalid_payloads,
            source_final_summary_sha256=None)
        invalid = run_verifier(invalid_archive)
        assert invalid.returncode == 1 and "truthful pre-verification gate snapshot" in invalid.stderr

        successful_provider_archive = root / "successful-provider-attestation.tar.gz"
        write_fixture_archive(
            successful_provider_archive,
            candidate_head=HEAD,
            payloads=add_successful_provider_evidence(payloads(), HEAD),
            source_final_summary_sha256=None,
        )
        successful_provider_result = run_verifier(successful_provider_archive)
        assert successful_provider_result.returncode == 0, successful_provider_result.stderr

        def rejected_attestation(
            name: str,
            mutate: Callable[[dict[str, Any]], None],
        ) -> subprocess.CompletedProcess[str]:
            invalid_payloads = add_successful_provider_evidence(payloads(), HEAD)
            mutate(invalid_payloads)
            invalid_archive = root / f"{name}.tar.gz"
            write_fixture_archive(
                invalid_archive,
                candidate_head=HEAD,
                payloads=invalid_payloads,
                source_final_summary_sha256=None,
            )
            result = run_verifier(invalid_archive)
            assert result.returncode == 1
            return result

        def retained_attestation(archive_payloads: dict[str, Any]) -> dict[str, Any]:
            return archive_payloads["capsule.json"]["live_provider_qualification"][
                "evidence"
            ]["retained_evidence"]

        mismatched_provider = rejected_attestation("provider-hash-mismatch", lambda values:
            values["capsule.json"]["live_provider_qualification"]["evidence"]["success"].update(
                semantic_annotation_count=999))
        assert "provider evidence digest" in mismatched_provider.stderr
        contradictory_audit = rejected_attestation("audit-count-mismatch", lambda values:
            values["capsule.json"].update(credential_retention_audit={"status": "passed",
                "auth_named_file_count": 1, "credential_content_match_count": 0, "scan_error_count": 0}))
        assert "explicit zero counts" in contradictory_audit.stderr

        for metric in PERFORMANCE["METRICS"]:
            rejected_attestation(
                f"falsified-performance-{metric}",
                lambda values, metric=metric: values["capsule.json"]["official_v11"]["performance"]["observed"].__setitem__(
                    metric, PERFORMANCE["maintained_limits"]()[metric] + 1),
            )
        for metric in ("v11_duration_ms", "post_warmup_analysis_growth_bytes"):
            rejected_attestation(
                f"relaxed-limit-{metric}",
                lambda values, metric=metric: values["capsule.json"]["official_v11"]["performance"]["limits"].__setitem__(
                    metric, PERFORMANCE["maintained_limits"]()[metric] + 1),
            )
        rejected_attestation("missing-performance", lambda values:
            values["capsule.json"]["official_v11"].pop("performance"))
        rejected_attestation("unmeasured-performance", lambda values:
            values["capsule.json"]["official_v11"]["performance"]["observed"].__setitem__("mcp_sample_count", 0))

        for label, mutate in (
            ("old-schema", lambda value: value.update(schema_version=1)),
            ("missing-proof", lambda value: value.update(multi_work_continuity=None)),
            ("wrong-restart-goal", lambda value: value["multi_work_continuity"]["restart"]["mcp"].update(goal_id="wrong")),
            ("duplicate-work", lambda value: value["multi_work_continuity"]["work"]["C"].update(
                goal_id=value["multi_work_continuity"]["work"]["B"]["goal_id"])),
            ("lost-prior-history", lambda value: value["multi_work_continuity"]["retention"].update(after=[])),
            ("purpose-drift", lambda value: value["multi_work_continuity"]["views"]["portable"].update(
                purpose_sha256="0" * 64)),
            ("wrong-current-work", lambda value: value["multi_work_continuity"]["views"]["cli"].update(
                current_work_ids=["wrong"])),
            ("cross-work-mutated", lambda value: value["multi_work_continuity"]["authority"].update(
                canonical_after_sha256="0" * 64)),
        ):
            result = rejected_attestation(
                f"rehashed-lifecycle-{label}",
                lambda values, mutate=mutate: mutate(
                    values["capsule.json"]["official_v11"]))
            assert "V11 current technical contract" in result.stderr, label

        source_content = rejected_attestation(
            "negative-attestation-source-content",
            lambda values: retained_attestation(values).__setitem__(
                "source_body", "fn retained_source_body() {}"
            ),
        )
        assert "negative-retention attestation" in source_content.stderr

        retained_true = rejected_attestation(
            "negative-attestation-true",
            lambda values: retained_attestation(values).__setitem__("source_body", True),
        )
        assert "negative-retention attestation" in retained_true.stderr

        provider_response_content = rejected_attestation(
            "negative-attestation-provider-response-content",
            lambda values: retained_attestation(values).__setitem__(
                "provider_response_body", '{"retained":"provider response"}'
            ),
        )
        assert "negative-retention attestation" in provider_response_content.stderr

        credential_content = rejected_attestation(
            "negative-attestation-credential-content",
            lambda values: retained_attestation(values).__setitem__(
                "credential", "Bearer retained-credential-value-123456"
            ),
        )
        assert "credential-like prohibited content" in credential_content.stderr

        wrong_location = rejected_attestation(
            "negative-attestation-wrong-location",
            lambda values: values["processes.json"].__setitem__(
                "retained_evidence", copy.deepcopy(retained_attestation(values))
            ),
        )
        assert "prohibited content key" in wrong_location.stderr

        unexpected_sensitive_sibling = rejected_attestation(
            "negative-attestation-unexpected-sensitive-sibling",
            lambda values: retained_attestation(values).__setitem__(
                "prompt_body", False
            ),
        )
        assert "negative-retention attestation" in unexpected_sensitive_sibling.stderr

        malformed_attestation = rejected_attestation(
            "negative-attestation-missing-field",
            lambda values: retained_attestation(values).pop("credential"),
        )
        assert "negative-retention attestation" in malformed_attestation.stderr

        tampered = root / "tampered.tar.gz"
        rewrite_archive(
            archive,
            tampered,
            lambda member, body: (
                member,
                body + b" " if member.name.endswith("/capsule.json") and body is not None else body,
            ),
        )
        assert run_verifier(tampered).returncode == 1

        missing = root / "missing.tar.gz"
        rewrite_archive(
            archive,
            missing,
            lambda member, body: None
            if member.name.endswith("/processes.json")
            else (member, body),
        )
        assert run_verifier(missing).returncode == 1

        wrong_mode = root / "wrong-mode.tar.gz"

        def change_mode(
            member: tarfile.TarInfo, body: bytes | None
        ) -> tuple[tarfile.TarInfo, bytes | None]:
            if member.name.endswith("/tracked-files.json"):
                member.mode = 0o600
            return member, body

        rewrite_archive(archive, wrong_mode, change_mode)
        assert run_verifier(wrong_mode).returncode == 1
        assert run_verifier(archive, "d" * 40).returncode == 1

        oversized_payloads = payloads()
        oversized_payloads["processes.json"]["oversized_test_value"] = (
            "x" * builder.MEMBER_MAX_BYTES
        )
        oversized_archive = root / "oversized.tar.gz"
        try:
            write_fixture_archive(
                oversized_archive,
                candidate_head=HEAD,
                payloads=oversized_payloads,
                source_final_summary_sha256=None,
            )
        except ValueError as error:
            assert "archive member exceeds" in str(error)
        else:
            raise AssertionError("builder accepted an over-bound payload member")
        assert not oversized_archive.exists()

        non_current_payloads = payloads()
        non_current_execution = builder.sanitized_execution(
            execution(["cargo", "metadata"], ROOT), ROOT, root
        )
        non_current_execution.pop("non_structural_argument_roles")
        non_current_execution.update(
            {
                "argv_completeness": "sanitized_portable_projection",
                "argv_projection_policy": "explicit_semantic_argument_roles",
                "raw_argv_retained_locally": True,
                "sanitization_applied": False,
                "sanitized_argument_count": 0,
                "sanitizations": [],
                "argument_classifications": ["structural", "structural"],
            }
        )
        non_current_payloads["processes.json"]["processes"] = [non_current_execution]
        non_current_archive = root / "non-current-process-representation.tar.gz"
        write_fixture_archive(
            non_current_archive,
            candidate_head=HEAD,
            payloads=non_current_payloads,
            source_final_summary_sha256=None,
        )
        assert run_verifier(non_current_archive).returncode == 1

        unknown_structural_payloads = payloads()
        unknown_structural_execution = builder.sanitized_execution(
            execution(
                [
                    str(ROOT / "rebuild/scripts/check-architecture-contracts"),
                    "--self-test",
                ],
                ROOT,
            ),
            ROOT,
            root,
        )
        unknown_structural_execution["argv"][1] = "--unrecognized-structural-flag"
        unknown_structural_payloads["processes.json"]["processes"] = [
            unknown_structural_execution
        ]
        unknown_structural_archive = root / "unknown-structural-flag.tar.gz"
        write_fixture_archive(
            unknown_structural_archive,
            candidate_head=HEAD,
            payloads=unknown_structural_payloads,
            source_final_summary_sha256=None,
        )
        unknown_structural_result = run_verifier(unknown_structural_archive)
        assert unknown_structural_result.returncode == 1
        assert "command-family grammar" in unknown_structural_result.stderr

        unknown_executable_payloads = payloads()
        unknown_executable = builder.sanitized_execution(
            execution(["unrecognized-command", "private operand"], ROOT), ROOT, root
        )
        unknown_executable["argv"][0] = "unrecognized-command"
        unknown_executable["non_structural_argument_roles"] = [
            role
            for role in unknown_executable["non_structural_argument_roles"]
            if role[0] != 0
        ]
        unknown_executable_payloads["processes.json"]["processes"] = [unknown_executable]
        unknown_executable_archive = root / "unknown-executable-marked-structural.tar.gz"
        write_fixture_archive(
            unknown_executable_archive,
            candidate_head=HEAD,
            payloads=unknown_executable_payloads,
            source_final_summary_sha256=None,
        )
        unknown_executable_result = run_verifier(unknown_executable_archive)
        assert unknown_executable_result.returncode == 1
        assert "executable is not approved" in unknown_executable_result.stderr

        unknown_subcommand_payloads = payloads()
        unknown_subcommand = builder.sanitized_execution(
            execution(["volicord", "unknown-subcommand"], ROOT), ROOT, root
        )
        unknown_subcommand["argv"][1] = "unknown-subcommand"
        unknown_subcommand["non_structural_argument_roles"] = [
            role
            for role in unknown_subcommand["non_structural_argument_roles"]
            if role[0] != 1
        ]
        unknown_subcommand_payloads["processes.json"]["processes"] = [unknown_subcommand]
        unknown_subcommand_archive = root / "unknown-volicord-subcommand.tar.gz"
        write_fixture_archive(
            unknown_subcommand_archive,
            candidate_head=HEAD,
            payloads=unknown_subcommand_payloads,
            source_final_summary_sha256=None,
        )
        unknown_subcommand_result = run_verifier(unknown_subcommand_archive)
        assert unknown_subcommand_result.returncode == 1
        assert "volicord command-family grammar" in unknown_subcommand_result.stderr

        invalid_commands = (
            (["doctor", "check"], ["doctor", "context"]),
            (["status", "--summary"], ["status", "--summary"]),
            (["analyze", "--private-value"], ["analyze", "--private-value"]),
        )
        for index, (arguments, forged) in enumerate(invalid_commands):
            invalid_position_payloads = payloads()
            invalid_position = builder.sanitized_execution(
                execution(["volicord", *arguments], ROOT), ROOT, root
            )
            if arguments == forged:
                assert invalid_position["argv"][1:] == ["<redacted:unknown-operand>"] * 2
            invalid_position["argv"][1:] = forged
            invalid_position["non_structural_argument_roles"] = [
                role for role in invalid_position["non_structural_argument_roles"] if role[0] == 0
            ]
            invalid_position_payloads["processes.json"]["processes"] = [invalid_position]
            invalid_position_archive = root / f"invalid-volicord-command-{index}.tar.gz"
            write_fixture_archive(
                invalid_position_archive,
                candidate_head=HEAD,
                payloads=invalid_position_payloads,
                source_final_summary_sha256=None,
            )
            invalid_position_result = run_verifier(invalid_position_archive)
            assert invalid_position_result.returncode == 1
            assert "volicord command-family grammar" in invalid_position_result.stderr

        sensitive_structural_payloads = payloads()
        sensitive_structural = builder.sanitized_execution(
            execution(
                [
                    "volicord", "advanced", "records", "source", "--host", "codex",
                    "--session", "private-session", "--text", "private source body",
                ],
                ROOT,
            ),
            ROOT,
            root,
        )
        sensitive_index = len(sensitive_structural["argv"]) - 1
        sensitive_structural["argv"][sensitive_index] = "status"
        sensitive_structural["non_structural_argument_roles"] = [
            role
            for role in sensitive_structural["non_structural_argument_roles"]
            if role[0] != sensitive_index
        ]
        sensitive_structural_payloads["processes.json"]["processes"] = [
            sensitive_structural
        ]
        sensitive_structural_archive = root / "sensitive-operand-marked-structural.tar.gz"
        write_fixture_archive(
            sensitive_structural_archive,
            candidate_head=HEAD,
            payloads=sensitive_structural_payloads,
            source_final_summary_sha256=None,
        )
        sensitive_structural_result = run_verifier(sensitive_structural_archive)
        assert sensitive_structural_result.returncode == 1
        assert "volicord command-family grammar" in sensitive_structural_result.stderr

        malformed_roles_payloads = payloads()
        malformed_roles = builder.sanitized_execution(
            execution(["volicord", "status"], ROOT), ROOT, root
        )
        malformed_roles["non_structural_argument_roles"] = [
            [1, "structural", "structural_token"]
        ]
        malformed_roles_payloads["processes.json"]["processes"] = [malformed_roles]
        malformed_roles_archive = root / "malformed-structural-role-metadata.tar.gz"
        write_fixture_archive(
            malformed_roles_archive,
            candidate_head=HEAD,
            payloads=malformed_roles_payloads,
            source_final_summary_sha256=None,
        )
        malformed_roles_result = run_verifier(malformed_roles_archive)
        assert malformed_roles_result.returncode == 1
        assert "role record is invalid" in malformed_roles_result.stderr

        prohibited_payloads = payloads()
        prohibited_payloads["processes.json"] = {
            "kind": "sanitized_gate_processes",
            "argv_policy": builder.argv_policy(),
            "processes": [],
            "api_key": "sk-prohibited-credential-value",
        }
        prohibited = root / "prohibited.tar.gz"
        write_fixture_archive(
            prohibited,
            candidate_head=HEAD,
            payloads=prohibited_payloads,
            source_final_summary_sha256=None,
        )
        credential_failure = run_verifier(prohibited)
        assert credential_failure.returncode == 1
        assert "prohibited" in credential_failure.stderr

        generic_token_payloads = payloads()
        generic_token_payloads["processes.json"]["diagnostic"] = (
            "Bearer generic-token-leakage-value-1234567890"
        )
        generic_token_archive = root / "generic-token-retained.tar.gz"
        write_fixture_archive(
            generic_token_archive,
            candidate_head=HEAD,
            payloads=generic_token_payloads,
            source_final_summary_sha256=None,
        )
        generic_token_failure = run_verifier(generic_token_archive)
        assert generic_token_failure.returncode == 1
        assert "credential-like prohibited content" in generic_token_failure.stderr

        prompt_payloads = payloads()
        leaked_prompt = builder.sanitized_execution(
            execution(codex_argv(ROOT, PROMPT_SENTINEL), ROOT), ROOT, root
        )
        leaked_prompt["argv"][-1] = PROMPT_SENTINEL
        leaked_prompt["non_structural_argument_roles"] = [
            role
            for role in leaked_prompt["non_structural_argument_roles"]
            if role[0] != len(leaked_prompt["argv"]) - 1
        ]
        prompt_payloads["processes.json"] = {
            "kind": "sanitized_gate_processes",
            "argv_policy": builder.argv_policy(),
            "processes": [leaked_prompt],
        }
        prompt_archive = root / "prompt-retained.tar.gz"
        write_fixture_archive(
            prompt_archive,
            candidate_head=HEAD,
            payloads=prompt_payloads,
            source_final_summary_sha256=None,
        )
        assert run_verifier(prompt_archive).returncode == 1

        model_payloads = payloads()
        leaked_model = builder.sanitized_execution(
            execution(codex_argv(ROOT, PROMPT_SENTINEL), ROOT), ROOT, root
        )
        leaked_model["argv"][8] = "private-exact-model"
        leaked_model["non_structural_argument_roles"] = [
            role for role in leaked_model["non_structural_argument_roles"] if role[0] != 8
        ]
        model_payloads["processes.json"]["processes"] = [leaked_model]
        model_archive = root / "model-marked-structural.tar.gz"
        write_fixture_archive(
            model_archive, candidate_head=HEAD, payloads=model_payloads,
            source_final_summary_sha256=None,
        )
        model_failure = run_verifier(model_archive)
        assert model_failure.returncode == 1
        assert "codex command-family grammar" in model_failure.stderr

        absolute_payloads = payloads()
        absolute_payloads["admission.json"]["leaked_path"] = (
            "/home/private-user/repository"
        )
        absolute_archive = root / "absolute-path-retained.tar.gz"
        write_fixture_archive(
            absolute_archive,
            candidate_head=HEAD,
            payloads=absolute_payloads,
            source_final_summary_sha256=None,
        )
        assert run_verifier(absolute_archive).returncode == 1

        source_payloads = payloads()
        source_payloads["processes.json"]["source_body"] = "repository body"
        source_archive = root / "source-body-retained.tar.gz"
        write_fixture_archive(
            source_archive,
            candidate_head=HEAD,
            payloads=source_payloads,
            source_final_summary_sha256=None,
        )
        assert run_verifier(source_archive).returncode == 1

    print(json.dumps({
        "kind": "validation_evidence_archive_self_test",
        "status": "passed",
        "grammar_completeness": grammar,
        "rehearsal_controls": rehearsal_controls,
        "production_scale": scale,
        "scenarios": [
            "positive",
            "strict_archive_member_json",
            "invalid_tracked_file_entry",
            "invalid_candidate_identity_type",
            "required_tracked_tool_inventory",
            "count_requires_preflight_receipt",
            "pending_archive_cannot_claim_terminal_publication",
            "integration_shaped_gate_and_official_v11",
            "logical_official_v11_working_directory",
            "unknown_external_working_directory",
            "private_prompt_sanitization",
            "explicit_model_sanitization",
            "explicit_model_structural_rejection",
            "semantic_role_payload_regressions",
            "flag_shaped_content_operand",
            "shell_python_git_config_payloads",
            "exact_final_command_shape",
            "maintained_architecture_self_test_shape",
            "dogfood_contract_assertion_inventory",
            "unknown_structural_flag_rejection",
            "unknown_executable_marked_structural_rejection",
            "unknown_volicord_subcommand_rejection",
            "valid_structural_token_invalid_position_rejection",
            "sensitive_operand_marked_structural_rejection",
            "malformed_structural_role_metadata_rejection",
            "official_v11_harness_shape",
            "volicord_product_path_shapes",
            "verifier_execution_shape",
            "owned_path_projection",
            "unknown_command_conservative_redaction",
            "raw_local_argv_preservation",
            "absolute_path_rejection",
            "repository_source_body_rejection",
            "successful_provider_negative_retention_attestation",
            "negative_retention_source_content_rejection",
            "negative_retention_true_rejection",
            "negative_retention_provider_response_content_rejection",
            "negative_retention_credential_content_rejection",
            "negative_retention_wrong_location_rejection",
            "negative_retention_unexpected_sensitive_sibling_rejection",
            "negative_retention_malformed_rejection",
            "tampered_content",
            "missing_file",
            "wrong_posix_mode",
            "candidate_mismatch",
            "credential_like_prohibited_content",
            "generic_token_pattern_rejection",
            "production_scale_builder_and_verifier",
            "builder_member_bound_rejection",
            "non_current_process_representation_rejection",
        ],
        "real_final_invocations": 0,
        "official_v11_invocations": 0,
    }, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
