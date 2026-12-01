#!/usr/bin/env python3
"""Focused regression checks for validation admission and gate orchestration."""

from __future__ import annotations

import importlib.util
import json
import os
from pathlib import Path
import copy
import shutil
import sys
import tempfile
from types import SimpleNamespace
from unittest.mock import patch
from typing import Any, Sequence

from execution_controls_self_test import (
    FIXTURE_PROJECT_ID, fixture_direct_mcp_evidence, record_fixture_authenticated,
    record_fixture_operation, record_successful_prerequisites,
)

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
GATE_PATH = HERE / "gate.py"
HARNESS_PATH = HERE / "harness.py"
sys.dont_write_bytecode = True


def load_module(name: str, path: Path) -> Any:
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"could not load {path}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


REHEARSAL_TEST = load_module("gate_rehearsal_test_owner", ROOT / "rebuild/validation/dogfood/rehearsal_test_support.py")

gate = load_module("volicord_gate_self_test_target", GATE_PATH)
gate_evidence = gate.gate_evidence
harness = load_module("volicord_harness_self_test_target", HARNESS_PATH)
multi_work_self_test = load_module("gate_multi_work_fixture", HERE / "multi_work_self_test.py")
HEAD = gate.git_output("rev-parse", "HEAD").stdout.strip()
FINAL_COMMANDS = (("synthetic-final-command", "--exact"),)
SECRET_SENTINELS = (
    "auth.json contents must not be projected",
    "credential-value-must-not-be-projected",
    "reusable-credential-fingerprint-must-not-be-projected",
    "raw-repository-source-body-must-not-be-projected",
    "full-command-log-must-not-be-projected",
    "raw-provider-payload-must-not-be-projected",
)


def passed(name: str, **details: Any) -> dict[str, Any]:
    return gate.check(name, "passed", f"{name} passed", **details)


def admission_overrides() -> dict[str, dict[str, Any]]:
    return {
        "candidate_identity_and_clean_worktree": passed(
            "candidate_identity_and_clean_worktree", candidate_head=HEAD, dirty_entry_count=0
        ),
        **{name: passed(name) for name, _ in gate.support_commands(ROOT / "rebuild/scripts/validate")},
        "required_fixture_identities": passed(
            "required_fixture_identities",
            fixtures=[
                {"id": "v01-python", "validation_id": "V01", "content_sha256": "a" * 64},
                {"id": "v11-polyglot-medium", "validation_id": "V11", "content_sha256": "b" * 64},
                {"id": "repository-intelligence-realistic-v1", "validation_id": "RI-REALISTIC", "content_sha256": "f" * 64},
                {"id": "v12-current-codex-mcp-completion", "validation_id": "V12", "content_sha256": "1" * 64},
                {"id": "v07-background-provider-bounded-rust", "validation_id": "V07", "content_sha256": "2" * 64},
            ],
        ),
        "fixture_manifest_integrity": passed("fixture_manifest_integrity"),
        "required_local_executables": passed("required_local_executables"),
        "filesystem_and_runtime_home": passed("filesystem_and_runtime_home"),
        "bounded_local_resource_estimate": passed("bounded_local_resource_estimate"),
        "local_loopback": passed("local_loopback", requires_escalation=False),
        "codex_authentication_material": passed(
            "codex_authentication_material",
            available=True,
            auth_json_contents=SECRET_SENTINELS[0],
            credential_value=SECRET_SENTINELS[1],
            credential_fingerprint=SECRET_SENTINELS[2],
        ),
    }


def unused_command_runner(_directory: Path, _argv: Sequence[str]) -> dict[str, Any]:
    raise AssertionError("overridden admission unexpectedly invoked a command")


def synthetic_environment_evidence() -> dict[str, Any]:
    return {
        "platform": {
            "operating_system": "Linux",
            "release": "6.12.0-fixture",
            "platform_version": "#1 fixture kernel",
            "machine": "x86_64",
            "architecture": "64bit",
        },
        "python_runtime": {
            "implementation": "CPython",
            "version": "3.13.0",
            "executable_basename": "python3",
        },
        "tools": {
            name: {
                "argv": [name if name != "python" else "python3", "--version"],
                "status": "available",
                "version": f"{name} synthetic-version",
                "exit_code": 0,
            }
            for name in ("python", "git", "cargo", "rustc", "codex")
        },
    }


def synthetic_dependency_evidence() -> dict[str, Any]:
    return {
        "candidate_head": HEAD,
        "qualification_inputs": gate.dependency_snapshot(HEAD)["qualification_inputs"],
        "dogfood_rehearsal": gate.REHEARSAL["dependencies"](ROOT),
        "cargo_lock": {
            "path": "rebuild/Cargo.lock", "status": "available", "sha256": "c" * 64,
        },
        "workspace_manifest": {
            "path": "rebuild/Cargo.toml", "status": "available", "sha256": "d" * 64,
        },
        "fixture_manifest": {
            "path": "rebuild/validation/shared/fixture-manifest.json",
            "status": "available", "sha256": "e" * 64,
        },
    }


def admission(
    root: Path,
    *,
    authorization: str | None = None,
    provider_authorization: str | None = None,
    provider_model: str | None = None,
    loopback_failed: bool = False,
) -> dict[str, Any]:
    overrides = admission_overrides()
    if loopback_failed:
        overrides["local_loopback"] = gate.check(
            "local_loopback",
            "environment_blocked",
            "synthetic loopback restriction requires escalation",
            requires_escalation=True,
        )
    return gate.evaluate_admission(
        authorization_assertion=authorization,
        provider_authorization_assertion=provider_authorization,
        provider_model=provider_model,
        external_network="available",
        artifact_root=root,
        command_runner=unused_command_runner,
        runner_path=ROOT / "rebuild/scripts/validate",
        overrides=overrides,
        environment_evidence=synthetic_environment_evidence(),
        dependency_evidence=synthetic_dependency_evidence(),
    )


def successful_cleanup():
    return {"complete": True, "signals_sent": [], "error_kinds": []}


def stage_execution(passed):
    code = 0 if passed else 1
    return {"exit_code": code, "wrapper_exit_code": code,
            "termination": None, "outcome": "succeeded" if passed else "failed", "cleanup": successful_cleanup(),
            "streams": {name: gate_evidence.bytes_identity(b"") for name in gate_evidence.STREAM_NAMES}}


class Owners:
    def __init__(
        self,
        root: Path,
        *,
        final_passes: bool = True,
        preflight_passes: bool = True,
        v11_passes: bool = True,
        provider_passes: bool = True,
        revisit_assessment: dict[str, Any] | None = None,
    ):
        self.root = root
        self.final_passes = final_passes
        self.preflight_passes = preflight_passes
        self.v11_passes = v11_passes
        self.provider_passes = provider_passes
        self.revisit_assessment = revisit_assessment
        self.counts = {"rehearsal": 0, "final": 0, "provider": 0, "preflight": 0, "v11": 0, "audit": 0}
        self.final_path: Path | None = None
        self.preflight_path: Path | None = None
        self.v11_result: dict[str, Any] | None = None
        self.v11_root: Path | None = None

    def final(self) -> tuple[dict[str, Any], Path]:
        self.counts["final"] += 1
        directory = self.root / f"new-final-{self.counts['final']}"
        directory.mkdir(parents=True)
        failed = not self.final_passes
        summary = {
            "schema_version": gate_evidence.FINAL_SUMMARY_SCHEMA,
            **REHEARSAL_TEST.fake_final_interval(),
            "outcome": "failed" if failed else "succeeded",
            "command_count": len(FINAL_COMMANDS),
            "failure_count": len(FINAL_COMMANDS) if failed else 0,
            "commands": [
                {
                    **REHEARSAL_TEST.fake_final_interval(index),
                    "argv": list(command),
                    "outcome": "failed" if failed else "succeeded",
                    "exit_code": 9 if failed else 0,
                    "wrapper_exit_code": 9 if failed else 0,
                    "termination": None,
                    "spawn_error": None,
                    "cleanup": successful_cleanup(),
                    "duration_ms": 1.0,
                    "stdout": SECRET_SENTINELS[4],
                    "streams": {name: gate_evidence.bytes_identity(b"") for name in gate_evidence.STREAM_NAMES},
                }
                for index, command in enumerate(FINAL_COMMANDS)
            ],
        }
        REHEARSAL_TEST.attach_fake_test_targets(summary["commands"],
            gate.dependency_snapshot(HEAD)["qualification_inputs"][gate_evidence.COVERAGE_MAPPING_PATH])
        self.final_path = directory / "summary.json"
        self.final_path.write_text(json.dumps(summary), encoding="utf-8")
        return summary, self.final_path

    def rehearsal(self, candidate_head, final_path, invocation):
        self.counts['rehearsal'] += 1
        _, execution, path = REHEARSAL_TEST.fake_owner(self.root / 'dogfood-rehearsal', candidate_head,
            gate.sha256(final_path), invocation, REHEARSAL_TEST.FIXTURE_PARENT_BINDING_SHA256)
        return execution, path

    def preflight(self, candidate_head: str, final_path: Path, invocation: str) -> tuple[dict[str, Any], dict[str, Any]]:
        self.counts["preflight"] += 1
        if candidate_head != HEAD:
            raise AssertionError("preflight received the wrong candidate HEAD")
        self.preflight_path = final_path
        state = (self.qualification_state(candidate_head, final_path, invocation) if self.preflight_passes
                 else {"status": "failed"})
        execution = stage_execution(self.preflight_passes)
        execution["streams"] = {"stdout": gate_evidence.bytes_identity(gate_evidence.encoded(state)),
                                "stderr": gate_evidence.bytes_identity(b"")}
        return state, execution

    @staticmethod
    def qualification_state(candidate_head, final_path, invocation):
        return {"status": "passed", "head": candidate_head, "validated_head": candidate_head,
                "worktree_clean": True, "same_gate_final_valid": True, "build_source_valid": True,
                "binding_matches_start": True,
                "final_artifact": str(final_path.resolve()), "gate_invocation": invocation,
                "final_sha256": gate.sha256(final_path)}

    def provider(self, candidate_head: str) -> tuple[dict[str, Any] | None, dict[str, Any], Path]:
        self.counts["provider"] += 1
        path = self.root / "provider-evidence.json"
        source_path = gate_evidence.PROVIDER_SOURCE_PATH
        source = gate_evidence.qualification_input_identity(source_path, (ROOT / source_path).read_bytes())
        evidence = {
            "schema_version": 1,
            "qualification_id": "background-provider-openai-codex-v1",
            "production_head": candidate_head,
            "authorization": {
                "assertion_id": gate.PROVIDER_AUTHORIZATION_ASSERTION,
                "distinct_from_v11": True,
                "supplied_by": "current_invocation",
            },
            "provider": {
                "identity": "openai-codex",
                "model": "synthetic-model",
                "transport": "authenticated installed Codex CLI",
                "provider_side_deletion": "unsupported_by_adapter",
            },
            "fixture": {
                "id": "background-provider-bounded-rust-v1",
                "source_count": 1,
                "source_locator": "src/lib.rs",
                "original_bytes": source["bytes"],
                "transmitted_bytes": source["bytes"],
                "content_sha256": source["content_sha256"],
                "maintained_bytes": source["bytes"],
            },
            "success": {
                "guarded_outcome": "dispatched_and_completed",
                "provider_request_outcome": "completed",
                "transmission_outcome": "transmitted",
                "repository_snapshot": "4" * 64,
                "analysis_snapshot": "5" * 64,
                "semantic_annotation_count": 3,
                "annotation_provenance_complete": True,
            },
            "degradation": {
                "trigger": "configured executable unavailable",
                "guarded_confirmation_consumed": True,
                "provider_request_outcome": "provider_unavailable",
                "transmission_outcome": "not_transmitted",
                "local_canonical_continuity": True,
            },
            "retained_evidence": {
                "source_body": False,
                "provider_response_body": False,
                "credential": False,
            },
        }
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(gate.gate_evidence.encoded(evidence))
        return (evidence if self.provider_passes else None), stage_execution(self.provider_passes), path

    def v11(
        self,
        candidate_head: str,
        final_path: Path,
        output_directory: Path,
    ) -> tuple[dict[str, Any], dict[str, Any]]:
        self.counts["v11"] += 1
        if candidate_head != HEAD or final_path != self.final_path:
            raise AssertionError("V11 did not receive the same-session final artifact")
        output_directory.mkdir()
        self.v11_root = output_directory
        status = "passed" if self.v11_passes else "failed"
        repositories = []
        for target in ("volicord", "small-python", "polyglot-medium"):
            steps = {
                name: harness.step(status, "synthetic gate fixture")
                for name in harness.result_contract.required_steps_for_target(target)
            }
            lifecycle_raw = None
            if target == "volicord" and self.v11_passes:
                lifecycle_raw, restart, proof = multi_work_self_test.contract_fixture(
                    harness.result_contract, FIXTURE_PROJECT_ID)
                steps["restart_recall"]["evidence"] = restart
                steps["multi_work_continuity"] = harness.step(
                    status, "synthetic installed lifecycle", proof=proof,
                    checks=harness.result_contract.verify_rehearsal(
                        lifecycle_raw, restart["expected_state"], lifecycle_raw["portable_status"]))
            probe_stdout = (HERE / "fixtures/authenticated-project-health.jsonl").read_text().replace(
                "synthetic-project", FIXTURE_PROJECT_ID)
            runtime = output_directory / "work" / target / "runtime"
            probe_stdout = probe_stdout.replace("/synthetic/runtime", str(runtime))
            operation = record_fixture_authenticated(harness, output_directory, target, probe_stdout)
            authenticated = harness.step(status, "synthetic-secret-must-not-be-copied",
                operation=operation,
                probe=harness.v11_evidence.validate_codex_probe(probe_stdout, FIXTURE_PROJECT_ID, runtime))
            steps["codex_mcp_connection"]["evidence"] = {
                "authenticated": authenticated, "direct": fixture_direct_mcp_evidence(runtime),
            }
            steps["project_binding"]["evidence"] = {"project_id": FIXTURE_PROJECT_ID}
            record_successful_prerequisites(harness, steps, output_directory, target, FIXTURE_PROJECT_ID)
            repositories.append({
                "class": target, "project_id": FIXTURE_PROJECT_ID, "steps": steps,
                **({"multi_work_rehearsal": lifecycle_raw} if lifecycle_raw is not None else {}),
            })
        result = harness.v11_evidence.make_v11_result(
            run_root=output_directory,
            expected_model="synthetic-model",
            validated_production_head=candidate_head,
            final_gate_artifact=str(final_path),
            duration_ms=1.0,
            repositories=repositories,
            revisit_assessment=self.revisit_assessment or harness.read_decision_revisit_assessment(candidate_head),
            qualification={
                "status": "passed", "gate_invocation": output_directory.parent.name,
                "final_artifact": str(final_path.resolve()), "final_sha256": gate.sha256(final_path),
                **{boundary: self.qualification_state(candidate_head, final_path, output_directory.parent.name)
                   for boundary in ("start", "end", "publication")},
            },
            performance=harness.performance_module.qualify({
                **{key: 1 for key in harness.performance_module.METRICS},
                "mcp_call_count": 1, "mcp_sample_count": 1, "sampling_error_count": 0,
                "analysis_snapshot_count": 1, "analysis_graph_item_count": 1,
            }, harness.performance_module.maintained_limits()),
        )
        result["raw_repository_source_body"] = SECRET_SENTINELS[3]
        result["raw_provider_payload"] = SECRET_SENTINELS[5]
        self.v11_result = result
        (output_directory / "result.json").write_text(json.dumps(result), encoding="utf-8")
        return result, stage_execution(result["status"] == "passed")

    def audit(self, _output_directory: Path) -> tuple[dict[str, Any], dict[str, Any]]:
        self.counts["audit"] += 1
        return {
            "kind": "v11_credential_retention_audit",
            "status": "passed",
            "auth_named_file_count": 0,
            "credential_content_match_count": 0,
            "scan_error_count": 0,
            "credential_fingerprint": SECRET_SENTINELS[2],
        }, stage_execution(True)


def run_orchestration(root: Path, admitted: dict[str, Any], owners: Owners, candidate_checker=None, execution_checker=None) -> tuple[dict[str, Any], dict[str, int]]:
    root.mkdir(parents=True, exist_ok=True)

    def verify_fixture_final(path, expected_digest):
        if gate_evidence.read_artifact(path).sha256 != expected_digest:
            raise ValueError("synthetic Final artifact changed or disappeared")

    return gate.orchestrate(
        gate_directory=root,
        admission=admitted,
        final_commands=FINAL_COMMANDS,
        final_owner=owners.final,
        verify_final_owner=verify_fixture_final,
        final_binding_owner=lambda head, final, digest: REHEARSAL_TEST.FIXTURE_PARENT_BINDING_SHA256,
        rehearsal_owner=lambda head, final: owners.rehearsal(head, final, root.name),
        contract_execution_owner=execution_checker or (lambda summary: REHEARSAL_TEST.fake_contract_evidence(
            summary["commands"], gate_evidence.qualification_input(admitted, gate_evidence.COVERAGE_MAPPING_PATH))),
        provider_owner=owners.provider,
        preflight_owner=lambda head, final: owners.preflight(head, final, root.name),
        v11_owner=lambda *args: owners.v11(*args)[1],
        audit_owner=owners.audit,
        candidate_check_owner=candidate_checker or (lambda candidate_head: passed("candidate_continuity",
            head_unchanged=True, dirty_entry_count=0)),
        pre_final_check_owner=lambda candidate_head: gate.check(
            "pre_final_candidate_identity_and_clean_worktree",
            "passed",
            "synthetic candidate remained clean",
            expected_candidate_head=candidate_head,
            observed_candidate_head=candidate_head,
            head_unchanged=True,
            dirty_entry_count=0,
            dirty_entries=[],
        ),
    )


def gate_consumed_result_contract(result: dict[str, Any]) -> dict[str, Any]:
    return {
        "result_fields": sorted(
            key for key in result
            if key in {
                "status", "phase_8_ready", "counts", "repositories",
                "active_decision_revisit_triggers",
                "decision_revisit_trigger_assessment",
                "decision_revisit_trigger_source",
            }
        ),
        "assessment_source_fields": sorted(result["decision_revisit_trigger_source"]),
        "targets": [repository["class"] for repository in result["repositories"]],
        "authenticated_evidence_fields": [
            sorted(
                repository["steps"]["codex_mcp_connection"]["evidence"]["authenticated"]
            )
            for repository in result["repositories"]
        ],
    }


def assert_command_receipt_bindings(result: dict[str, Any], run_root: Path, scratch: Path) -> None:
    assert gate.v11_passed(result, run_root, "synthetic-model")
    scratch.mkdir()
    unrelated = harness.Recorder(scratch / "evidence").run(
        "foreign-command", [sys.executable, "-B", "-c", "print('fixture command')"],
        os.environ.copy(), cwd=scratch)
    assert harness.v11_evidence.process_succeeded(unrelated)
    for name, field in (("project_binding", "operation"), ("portable_clone", "bind_operation")):
        replaced = copy.deepcopy(result)
        replaced["repositories"][0]["steps"][name]["evidence"][field] = unrelated
        assert not gate.v11_passed(replaced, run_root, "synthetic-model"), name

    target, second_target = result["repositories"][:2]
    original = target["steps"]["project_binding"]["evidence"]["operation"]
    other_repository = second_target["steps"]["project_binding"]["evidence"]["operation"]
    replaced = copy.deepcopy(result)
    evidence = replaced["repositories"][0]["steps"]["project_binding"]["evidence"]
    evidence["operation"] = other_repository
    assert not gate.v11_passed(replaced, run_root, "synthetic-model")
    replaced = copy.deepcopy(result)
    replaced["repositories"][0]["steps"]["codex_mcp_connection"]["evidence"]["authenticated"] = (
        second_target["steps"]["codex_mcp_connection"]["evidence"]["authenticated"])
    assert not gate.v11_passed(replaced, run_root, "synthetic-model"), "authenticated probe belongs to another checkout"
    replaced = copy.deepcopy(result)
    evidence = replaced["repositories"][0]["steps"]["project_binding"]["evidence"]

    # Change the invocation and the underlying file together. A matching file
    # still cannot supply the wrong command or repository to the expected step.
    directory = run_root / "operations" / "1000-project-init"
    directory.mkdir()
    stdout, stderr = directory / "stdout.log", directory / "stderr.log"
    stdout.write_bytes(Path(original["stdout"]).read_bytes())
    stderr.write_bytes(Path(original["stderr"]).read_bytes())
    for altered in ({"argv": unrelated["argv"]}, {"working_directory": str(scratch)}):
        operation = original | {"stdout": str(stdout), "stderr": str(stderr)} | altered
        harness.write_json(directory / "result.json", operation)
        evidence["operation"] = operation
        assert not gate.v11_passed(replaced, run_root, "synthetic-model"), altered

    operation = original | {"stdout": str(stdout), "stderr": str(stderr)}
    evidence["operation"] = operation
    assert not gate.v11_passed(replaced, run_root, "synthetic-model"), "embedded and retained receipts differ"
    assert not gate.v11_passed(result, scratch, "synthetic-model"), "wrong run root"

    for name in ("stdout", "stderr"):
        stream = Path(original[name])
        saved = stream.read_bytes()
        try:
            stream.write_bytes(b"altered captured bytes")
            assert not gate.v11_passed(result, run_root, "synthetic-model"), name
        finally:
            stream.write_bytes(saved)
    assert gate.v11_passed(result, run_root, "synthetic-model")

    initialized = json.loads(Path(original["stdout"]).read_text())
    valid_bytes = json.dumps(initialized).encode()
    for invalid in (b"{", json.dumps(initialized | {"project_id": "f" * 32}).encode(),
                    json.dumps(initialized | {"binding": {"path": str(scratch)}}).encode(),
                    b'{"project_id":"different",' + valid_bytes[1:],
                    b'{"observation":NaN,' + valid_bytes[1:]):
        stdout.write_bytes(invalid)
        resealed = operation | {"stream_bindings": {
            "stdout": harness.process_capture.stream_binding(stdout), "stderr": original["stream_bindings"]["stderr"],
        }}
        harness.write_json(directory / "result.json", resealed)
        evidence["operation"] = resealed
        assert harness.v11_evidence.retained_command_matches(resealed, "project-init", run_root)
        assert not gate.v11_passed(replaced, run_root, "synthetic-model"), invalid

    for label, step, field in (("recall", "restart_recall", "cli_operation"),
                               ("bundle-export", "portable_clone", "export_operation")):
        replaced = copy.deepcopy(result)
        step_evidence = replaced["repositories"][0]["steps"][step]["evidence"]
        original_operation = step_evidence[field]
        recorded = record_fixture_operation(harness, run_root, label, original_operation["argv"],
            Path(original_operation["working_directory"]), '{"state":"failed","state":"current"}')
        step_evidence[field] = recorded
        assert harness.v11_evidence.retained_command_matches(recorded, label, run_root)
        assert not gate.v11_passed(replaced, run_root, "synthetic-model"), label

    portable_result = copy.deepcopy(result)
    portable = portable_result["repositories"][0]["steps"]["portable_clone"]["evidence"]
    binding = portable["binding"]
    bind_operation = portable["bind_operation"]
    for changed in ({"project_id": "f" * 32}, {"path": str(scratch)}, {"operation": "other"}):
        portable["binding"] = binding | changed
        portable["bind_operation"] = bind_operation
        assert not gate.v11_passed(portable_result, run_root, "synthetic-model"), changed

        recorded = record_fixture_operation(
            harness, run_root, "clone-bind", bind_operation["argv"],
            Path(bind_operation["working_directory"]), json.dumps(portable["binding"]))
        assert harness.v11_evidence.retained_command_matches(recorded, "clone-bind", run_root)
        portable["bind_operation"] = recorded
        assert not gate.v11_passed(portable_result, run_root, "synthetic-model"), changed


def assert_mcp_cleanup_evidence(result: dict[str, Any], run_root: Path) -> None:
    result = copy.deepcopy(result)
    repository = result["repositories"][0]
    evidence = repository["steps"]["codex_mcp_connection"]["evidence"]
    direct = evidence["direct"]
    recorded = copy.deepcopy(direct["cleanup"])
    repository["mcp_target_cleanup"] = [{"step": "source_grounded_understanding", **recorded}]
    assert gate.v11_passed(result, run_root, "synthetic-model")
    for correction in (
        {"cleanup": None},
        {"cleanup": {**recorded, "cleanup": {"complete": False}}},
        {"cleanup": {**recorded, "exit_code": 7}},
        {"health_ok": False},
        {"health": direct["health"] | {"capability_state": "failed"}},
        {"health": direct["health"] | {"runtime_root": "/foreign/runtime"}},
    ):
        evidence["direct"] = direct | correction
        assert not gate.v11_passed(result, run_root, "synthetic-model"), correction
    evidence["direct"] = direct
    repository["mcp_target_cleanup"][0]["cleanup"]["complete"] = False
    assert not gate.v11_passed(result, run_root, "synthetic-model"), "unconfirmed target-boundary cleanup"
    repository["mcp_target_cleanup"][0]["cleanup"]["complete"] = True

    evidence = evidence["authenticated"]["evidence"]
    operation = evidence["operation"]
    argv = operation["argv"]
    transcript = Path(operation["stdout"]).read_text()
    runtime = direct["health"]["runtime_root"]
    for changed_argv, observed_runtime in (
        (argv[:8] + ["foreign-model"] + argv[9:], runtime),
        (argv, "/foreign/runtime"),
    ):
        changed_transcript = transcript.replace(runtime, observed_runtime)
        replacement = record_fixture_operation(harness, run_root, "authenticated-codex",
            changed_argv, Path(operation["working_directory"]), changed_transcript)
        assert harness.v11_evidence.retained_command_matches(replacement, "authenticated-codex", run_root)
        evidence["operation"] = replacement
        evidence["probe"] = harness.v11_evidence.validate_codex_probe(
            changed_transcript, FIXTURE_PROJECT_ID, Path(observed_runtime))
        assert not gate.v11_passed(result, run_root, "synthetic-model")
    evidence["probe"] = harness.v11_evidence.validate_codex_probe(transcript, FIXTURE_PROJECT_ID, Path(runtime))
    ambiguous = transcript.replace('{"type":', '{"type":"ignored", "type":', 1)
    assert ambiguous != transcript
    evidence["operation"] = record_fixture_operation(harness, run_root, "authenticated-codex", argv,
        Path(operation["working_directory"]), ambiguous)
    assert not gate.v11_passed(result, run_root, "synthetic-model"), "ambiguous authenticated event"


def assert_persisted_stage_evidence(root: Path, admitted: dict[str, Any]) -> None:
    for variant in ("provider_missing", "provider_mismatch", "audit_missing_count",
                    "audit_positive_counts", "audit_failed_wrapper", "v11_failed_wrapper"):
        class ChangedOwner(Owners):
            def provider(self, candidate):
                reported, execution, path = super().provider(candidate)
                if variant == "provider_missing":
                    path.unlink()
                elif variant == "provider_mismatch":
                    persisted = copy.deepcopy(reported)
                    persisted["success"]["semantic_annotation_count"] += 1
                    path.write_bytes(gate.gate_evidence.encoded(persisted))
                return reported, execution, path

            def audit(self, path):
                reported, execution = super().audit(path)
                if variant == "audit_missing_count":
                    del reported["scan_error_count"]
                elif variant == "audit_positive_counts":
                    reported.update(auth_named_file_count=1, credential_content_match_count=2, scan_error_count=1)
                elif variant == "audit_failed_wrapper":
                    execution["wrapper_exit_code"] = 1
                return reported, execution

            def v11(self, *args):
                result, execution = super().v11(*args)
                if variant == "v11_failed_wrapper":
                    execution["wrapper_exit_code"] = 1
                return result, execution

        owner = ChangedOwner(root / variant / "owner")
        capsule, counts = run_orchestration(root / variant / "gate", admitted, owner)
        assert capsule["phase_8_ready"] is False
        if variant.startswith("provider_"):
            assert counts["official_v11"] == 0
            stage = capsule["live_provider_qualification"]
            assert stage["evidence"] is None
            assert stage["result_error"] == ("missing_result" if variant == "provider_missing" else "result_mismatch")
        elif variant.startswith("audit_"):
            stage = capsule["credential_retention_audit"]
            observed = {"audit_missing_count": None, "audit_positive_counts": 1, "audit_failed_wrapper": 0}
            assert stage["scan_error_count"] == observed[variant]
        else:
            stage = capsule["official_v11"]
            assert stage["phase_8_ready"] is False
        assert stage["status"] == "failed" and stage["reported_status"] == "passed"
        assert stage["execution"]["wrapper_exit_code"] == (1 if variant.endswith("wrapper") else 0)
        assert not gate.gate_evidence.capsule_stage_errors(capsule)

    wrong_source = harness.read_decision_revisit_assessment(HEAD)
    wrong_source["decision_revisit_trigger_source"]["content_sha256"] = "b" * 64
    owner = Owners(root / "other-register", revisit_assessment=wrong_source)
    capsule, counts = run_orchestration(root / "other-register-gate", admitted, owner)
    assert counts["official_v11"] == counts["credential_audit"] == 1
    assert capsule["official_v11"]["result_error"] == "invalid_result"
    assert capsule["decision_revisit_trigger_assessment"] == "not_run"
    assert capsule["blocking_classification"] == "v11_failed" and capsule["phase_8_ready"] is False

    class InvalidProviderSource(Owners):
        def provider(self, candidate):
            reported, execution, path = super().provider(candidate)
            reported["fixture"]["transmitted_bytes"] = reported["fixture"]["original_bytes"] + 1
            path.write_bytes(gate_evidence.encoded(reported))
            return reported, execution, path

    capsule, counts = run_orchestration(root / "invalid-provider-gate", admitted,
                                        InvalidProviderSource(root / "invalid-provider-owner"))
    assert counts["preflight"] == counts["official_v11"] == 0
    assert capsule["live_provider_qualification"]["result_error"] == "invalid_result"
    assert capsule["blocking_classification"] == "provider_live_qualification_failed"


def assert_unusable_v11_results(root: Path, admitted: dict[str, Any]) -> None:
    for variant in ("missing_result", "unreadable_result", "invalid_json",
                    "array_result", "null_repository", "malformed_probe"):
        class DamagedResultOwner(Owners):
            def v11(self, *args):
                result, execution = super().v11(*args)
                path = self.v11_root / "result.json"
                if variant in ("missing_result", "unreadable_result"):
                    path.unlink()
                    if variant == "unreadable_result":
                        path.mkdir()
                elif variant == "invalid_json":
                    path.write_bytes(b'{"truncated":')
                elif variant == "array_result":
                    path.write_bytes(b'["no-result-object"]')
                elif variant == "null_repository":
                    result["repositories"][0] = None
                    harness.write_json(path, result)
                else:
                    steps = result["repositories"][0]["steps"]
                    steps["codex_mcp_connection"]["evidence"]["authenticated"] = None
                    harness.write_json(path, result)
                return result, execution

        owner = DamagedResultOwner(root / variant / "owner")
        capsule, counts = run_orchestration(root / variant / "gate", admitted, owner)
        official = capsule["official_v11"]
        expected_error = variant if variant in ("missing_result", "unreadable_result") else "invalid_result"
        assert counts["credential_audit"] == 1 and capsule["credential_retention_audit"]["status"] == "passed"
        assert capsule["phase_8_ready"] is False and capsule["blocking_classification"] == "v11_failed"
        assert official["status"] == "failed" and official["result_error"] == expected_error
        path = owner.v11_root / "result.json"
        assert official["result_sha256"] == (gate.sha256(path) if path.is_file() else None)
        assert capsule["authenticated_codex_outcomes"] == []
        assert not harness.result_contract.capsule_technical_errors(official, [])


def assert_maintained_contract_admission(root: Path) -> None:
    commands = {
        "contract_coverage": (sys.executable, str(ROOT / "rebuild/validation/shared/contract_coverage.py")),
        "contract_coverage_self_test": (
            sys.executable, str(ROOT / "rebuild/validation/shared/contract_coverage.py"), "--self-test",
        ),
        "dogfood_contract_assertions": (
            sys.executable, str(ROOT / "rebuild/validation/dogfood/assertions.py"),
        ),
    }
    # Exercise the maintained command dispatch and result classification, with
    # all operator/environment prerequisites satisfied in this synthetic case.
    for failed_check in commands:
        overrides = admission_overrides()
        for name in commands:
            del overrides[name]
        invoked = []

        def runner(directory: Path, argv: Sequence[str]) -> dict[str, Any]:
            name = next(name for name, expected in commands.items() if tuple(argv) == expected)
            invoked.append(name)
            assert directory.name == name.replace("_", "-")
            return {
                "exit_code": 1 if name == failed_check else 0,
                "wrapper_exit_code": 1 if name == failed_check else 0,
                "outcome": "failed" if name == failed_check else "succeeded",
                "termination": None,
                "cleanup": {"complete": True, "signals_sent": [], "error_kinds": []},
                "streams": {name: gate_evidence.bytes_identity(b"") for name in gate_evidence.STREAM_NAMES},
            }

        rejected = gate.evaluate_admission(
            authorization_assertion=gate.AUTHORIZATION_ASSERTION,
            provider_authorization_assertion=gate.PROVIDER_AUTHORIZATION_ASSERTION,
            provider_model="synthetic-model",
            external_network="available",
            artifact_root=root / failed_check,
            command_runner=runner,
            runner_path=ROOT / "rebuild/scripts/validate",
            overrides=overrides,
            environment_evidence=synthetic_environment_evidence(),
            dependency_evidence=synthetic_dependency_evidence(),
        )
        assert invoked == list(commands), invoked
        assert rejected["eligible"] is False
        assert rejected["blocking_classification"] == "validation_failed"
        assert [value["name"] for value in rejected["checks"] if value["status"] != "passed"] == [failed_check]
        failure = next(value for value in rejected["checks"] if value["name"] == failed_check)
        assert failure["status"] == "failed" and failure["details"]["exit_code"] == 1
        assert rejected["final_command_count"] == 0
        assert rejected["provider_live_qualification_command_count"] == 0
        assert rejected["official_v11_command_count"] == 0
        owners = Owners(root / f"{failed_check}-owners")
        capsule, counts = run_orchestration(root / f"{failed_check}-gate", rejected, owners)
        assert capsule["blocking_classification"] == "validation_failed"
        assert capsule["phase_8_ready"] is False
        assert all(count == 0 for count in counts.values())
        assert owners.counts == {"rehearsal": 0, "final": 0, "provider": 0, "preflight": 0, "v11": 0, "audit": 0}


def assert_dirty_candidate_admission(root: Path) -> None:
    from unittest.mock import patch
    import subprocess
    def dirty_git(arguments, **_options):
        assert arguments[-4:] == ("status", "--porcelain=v2", "--branch", "--untracked-files=all")
        objects = f"{'b' * 40} {'b' * 40}"
        output = (f"# branch.oid {HEAD}\n# branch.head (detached)\n"
                  f"1 .M N... 100644 100644 100644 {objects} tracked\n? untracked\n")
        return subprocess.CompletedProcess(arguments, 0, output, "")
    with patch.object(gate.candidate_repository.subprocess, "run", side_effect=dirty_git) as git:
        candidate_check, head = gate.repository_check()
        assert git.call_count == 1
    assert head == HEAD
    assert candidate_check["status"] == "environment_blocked"
    assert candidate_check["details"]["dirty_entry_count"] == 2
    assert candidate_check["details"]["dirty_entries"] == [" M tracked", "?? untracked"]
    assert gate.candidate_repository.dirty_entry_summary("2 R. N... 100644 100644 100644 h h R100 new\told") == "R  old -> new"
    for header in ("", "# branch.oid (initial)\n", f"# branch.oid {HEAD}\n# branch.oid {HEAD}\n"):
        with patch.object(gate.candidate_repository.subprocess, "run", return_value=subprocess.CompletedProcess([], 0, header)):
            unbound, head = gate.repository_check()
            assert head is None and unbound["status"] == "environment_blocked"
    other_head = "e" * 40 if HEAD != "e" * 40 else "d" * 40
    clean_other = subprocess.CompletedProcess([], 0, f"# branch.oid {other_head}\n# branch.head (detached)\n")
    with patch.object(gate.candidate_repository.subprocess, "run", return_value=clean_other) as git:
        changed = gate.pre_final_repository_check(HEAD)
        assert git.call_count == 1 and changed["status"] == "environment_blocked"
        assert changed["details"]["observed_candidate_head"] == other_head
    overrides = admission_overrides()
    overrides["candidate_identity_and_clean_worktree"] = candidate_check
    rejected = gate.evaluate_admission(
        authorization_assertion=gate.AUTHORIZATION_ASSERTION,
        provider_authorization_assertion=gate.PROVIDER_AUTHORIZATION_ASSERTION,
        provider_model="synthetic-model", external_network="available", artifact_root=root,
        command_runner=unused_command_runner, runner_path=ROOT / "rebuild/scripts/validate",
        overrides=overrides, environment_evidence=synthetic_environment_evidence(),
        dependency_evidence=synthetic_dependency_evidence())
    assert rejected["eligible"] is False
    owners = Owners(root / "owners")
    capsule, counts = run_orchestration(root / "gate", rejected, owners)
    assert capsule["phase_8_ready"] is False
    assert all(count == 0 for count in counts.values())
    assert all(count == 0 for count in owners.counts.values())


def assert_contract_execution(root: Path) -> None:
    root.mkdir(parents=True)
    mapping = json.loads(gate.CONTRACT_COVERAGE.with_name('contract-coverage.json').read_text())
    tests = gate_evidence.mapped_test_coordinates(mapping)
    sources = sorted({source for source, _ in tests})
    context_hash = "f" * 64
    scope = REHEARSAL_TEST.FAKE_TEST_RECEIPT_SCOPE
    receipt_dir = root / "receipts"
    receipt_dir.mkdir()
    for index, source in enumerate(sources):
        binary = {"path": str(root / f"binary-{index}"), "sha256": "e" * 64}
        compiler = f"compiler-{index}.json"
        observation = {"binary": binary, "execution_id": f"{index:032x}", "context_sha256": context_hash,
                       "final_test_scope": scope}
        entries = {
            compiler: {"kind": "compiler", "context_sha256": context_hash, "argv": ["rustc", "--test"],
                       "exit_code": 0, "outputs": [binary], "inputs": [{"path": str(ROOT / source)}]},
            f"started-{index}.json": {"kind": "execution_started", **observation, "compiler_receipts": [compiler]},
            f"finished-{index}.json": {"kind": "execution_finished", **observation, "exit_code": 0,
                                      "test_stdout": gate_evidence.bytes_identity(b"test stdout"),
                                      "test_results": [[name, "ok"] for relative, name in tests if relative == source]},
        }
        for name, entry in entries.items():
            (receipt_dir / name).write_bytes(gate_evidence.encoded(entry))
    metadata_path, output_path = root / "metadata.json", root / "tests.log"
    metadata = {"workspace_members": ["fixture"], "packages": [
        {"id": "fixture", "name": "fixture", "targets": [
            {"src_path": str(ROOT / source), "name": Path(source).stem, "kind": ["test"], "test": True}
            for source in sources]}]}
    metadata_path.write_text(json.dumps(metadata))
    output_path.write_text("fixture test output\n")
    def captured(path):
        return {"stdout": str(path), "build_context_sha256": context_hash,
                "streams": {"stdout": gate_evidence.bytes_identity(path.read_bytes())}}
    summary = {"commands": [captured(metadata_path) | {"test_receipt_scope": scope,
        "mapped_test_targets": {source: ["fixture", Path(source).stem] for source in sources}},
        {}, {}, captured(output_path) | {"test_receipt_scope": scope}]}
    with patch.object(gate.build_boundary, "read_context", return_value={"candidate_head": HEAD, "receipts": str(receipt_dir)}), \
         patch.dict(os.environ, {gate.build_boundary.CONTEXT_HASH: context_hash}):
        assert gate.contract_execution_check(summary)["status"] == "passed"
        finish = receipt_dir / "finished-0.json"
        saved = finish.read_bytes()
        finish.unlink()
        assert gate.contract_execution_check(summary)["status"] == "failed"
        finish.write_bytes(saved)
        output_path.write_text("changed artifact")
        assert gate.contract_execution_check(summary)["status"] == "failed"
        output_path.write_text("fixture test output\n")
        metadata_path.write_text(json.dumps(metadata | {"workspace_members": []}))
        assert gate.contract_execution_check(summary)["status"] == "failed"
    admitted = admission(root / 'admission', authorization=gate.AUTHORIZATION_ASSERTION,
        provider_authorization=gate.PROVIDER_AUTHORIZATION_ASSERTION, provider_model='synthetic-model')
    owners = Owners(root / 'owners')
    capsule, counts = run_orchestration(root / 'gate', admitted, owners,
        execution_checker=lambda final: gate.check('contract_coverage_execution', 'failed', 'omitted mapped test'))
    assert capsule['blocking_classification'] == 'contract_coverage_execution_failed'
    assert capsule['contract_coverage_execution']['status'] == 'failed'
    assert counts == {'dogfood_rehearsal': 0, 'final': 1, 'provider_live_qualification': 0, 'preflight': 0,
                      'official_v11': 0, 'credential_audit': 0}
    assert owners.counts == {'rehearsal': 0, 'final': 1, 'provider': 0, 'preflight': 0, 'v11': 0, 'audit': 0}


def assert_support_scheduling(root: Path) -> None:
    runner_path = ROOT / "rebuild/scripts/validate"
    commands = gate.support_commands(runner_path)
    names = [name for name, _ in commands]
    assert len(names) == len(set(names))
    assert len(commands) == len({argv for _, argv in commands})
    for required in ('validation_runner_self_check', 'v11_harness_self_check', 'gate_self_test',
                     'gate_entrypoint_self_test', 'evidence_archive_self_test', 'validation_report_self_test'):
        assert names.count(required) == 1
    assert 'dogfood_harness_self_test' not in names  # assertions invoke it once
    overrides = admission_overrides()
    for name in names:
        overrides.pop(name)
    options = dict(authorization_assertion=gate.AUTHORIZATION_ASSERTION,
        provider_authorization_assertion=gate.PROVIDER_AUTHORIZATION_ASSERTION,
        provider_model='synthetic-model', external_network='available', artifact_root=root,
        runner_path=runner_path, overrides=overrides,
        environment_evidence=synthetic_environment_evidence(), dependency_evidence=synthetic_dependency_evidence())
    blockers = ('candidate_identity_and_clean_worktree', 'required_local_executables',
                'filesystem_and_runtime_home', 'bounded_local_resource_estimate', 'local_loopback',
                'codex_authentication_material', 'external_network_capability',
                'operator_external_transmission_authorization',
                'operator_provider_source_transmission_authorization', 'provider_qualification_model')
    for name in blockers:
        broken = dict(overrides)
        details = {'candidate_head': HEAD, 'dirty_entry_count': 1} if name.startswith('candidate_') else {}
        broken[name] = gate.check(name, 'environment_blocked', 'synthetic cheap blocker', **details)
        result = gate.evaluate_admission(**(options | {'overrides': broken}), command_runner=unused_command_runner)
        assert result['eligible'] is False and result['support_command_count'] == 0
        skipped = [value for value in result['checks'] if value['name'] in names]
        assert len(skipped) == len(commands) and all(value['status'] == 'not_run' for value in skipped)
        assert all(value['details']['reason'] == 'cheap_preflight_blocked' and name in value['details']['blocking_checks']
                   for value in skipped)
    for missing in ({'authorization_assertion': None}, {'provider_authorization_assertion': None},
                    {'provider_model': None}, {'external_network': 'unavailable'}):
        result = gate.evaluate_admission(**(options | missing), command_runner=unused_command_runner)
        assert result['eligible'] is False and result['support_command_count'] == 0
    preflight = gate.evaluate_admission(**options, command_runner=unused_command_runner, run_support=False)
    assert preflight['status'] == 'preflight_passed' and preflight['preflight_eligible'] is True
    assert preflight['eligible'] is False and preflight['support_command_count'] == 0
    invoked = []
    def runner(directory, argv):
        index = len(invoked)
        invoked.append(tuple(argv))
        assert directory.name == names[index].replace('_', '-')
        execution = stage_execution(index not in (0, 2))
        if index in (0, 2):
            execution.update(exit_code=37, wrapper_exit_code=37)
        return execution
    rejected = gate.evaluate_admission(**options, command_runner=runner)
    assert invoked == [argv for _, argv in commands]  # non-fail-fast, each owner once
    assert rejected['support_command_count'] == len(commands)
    assert rejected['blocking_classification'] == 'validation_failed'
    failures = [value for value in rejected['checks'] if value['status'] == 'failed']
    assert [value['name'] for value in failures] == [names[0], names[2]]
    assert all(value['details']['exit_code'] == 37 and value['details']['artifact_directory'] for value in failures)
    for cleanup in (None, {'complete': True, 'signals_sent': [15], 'error_kinds': []}):
        assert gate.command_check('support', {'exit_code': 0, 'wrapper_exit_code': 0,
            'outcome': 'succeeded', 'cleanup': cleanup}, 'support command')['status'] == 'failed'
    interrupted = []

    def interrupted_runner(directory, argv):
        interrupted.append(directory.name)
        return {'exit_code': None, 'wrapper_exit_code': 143, 'outcome': 'terminated',
                'stop_cause': {'kind': 'interruption', 'signal': 15}}

    stopped = gate.evaluate_admission(**options, command_runner=interrupted_runner)
    assert interrupted == [names[0].replace('_', '-')]
    assert not stopped['eligible'] and stopped['support_command_count'] == 1
    skipped = [value for value in stopped['checks'] if value['name'] in names[1:]]
    assert all(value['status'] == 'not_run' and value['details']['reason'] == 'prior_support_stopped'
               for value in skipped)


def assert_rehearsal_controls(root):
    admitted = admission(root / 'admission', authorization=gate.AUTHORIZATION_ASSERTION,
        provider_authorization=gate.PROVIDER_AUTHORIZATION_ASSERTION, provider_model='synthetic-model')
    mutations = ('failure', 'tooling', 'timeout', 'signal', 'missing', 'candidate', 'binary',
        'fixture', 'producer', 'binding', 'binding_digest', 'duplicate_process', 'teardown', 'inner', 'zero_samples',
        'missing_stream', 'bool_exit', 'forced_cleanup', 'stop', 'outcome')
    for mutation in mutations:
        case = root / mutation
        owners = Owners(case / 'owners')
        original = owners.rehearsal
        def rehearsal(head, final, invocation):
            execution, path = original(head, final, invocation)
            value = json.loads(path.read_bytes())
            if mutation == 'missing_stream':
                execution['streams']['stdout'] = None
                execution.update(outcome='failed', wrapper_exit_code=1)
            elif mutation == 'bool_exit': execution['exit_code'] = False
            elif mutation == 'forced_cleanup': execution['cleanup']['signals_sent'] = [15]
            elif mutation == 'stop': execution['stop_cause'] = {'kind': 'wait_failure'}
            elif mutation == 'outcome': execution['outcome'] = 'failed'
            elif mutation == 'failure': execution.update(exit_code=1, wrapper_exit_code=1)
            elif mutation == 'tooling': execution.update(exit_code=None, wrapper_exit_code=127, spawn_error='FileNotFoundError: fixture executable')
            elif mutation == 'timeout': execution.update(exit_code=1, wrapper_exit_code=1, termination={'kind': 'timeout'})
            elif mutation == 'signal': execution.update(exit_code=None, wrapper_exit_code=143, termination={'kind': 'signal', 'number': 15, 'name': 'SIGTERM'})
            elif mutation == 'missing': path.unlink()
            elif mutation == 'candidate': value['candidate_head'] = '0' * 40
            elif mutation == 'binary': value['executables']['volicord-mcp'] = '0' * 64
            elif mutation == 'fixture': value['fixture_sha256'] = '0' * 64
            elif mutation == 'producer': value['producer_sha256']['rehearsal.py'] = '0' * 64
            elif mutation == 'binding': value['gate_binding']['final_sha256'] = '0' * 64
            elif mutation == 'binding_digest': value['gate_binding']['binding_sha256'] = '0' * 64
            elif mutation == 'duplicate_process': value['processes'].append(value['processes'][0])
            elif mutation == 'teardown': value['teardown'] = 'failed'
            elif mutation == 'inner': value['pipeline']['expected_inner_verdict'] = 'qualified'
            elif mutation == 'zero_samples': value['pipeline']['resource_sample_count'] = 0
            value['result_id'] = gate.REHEARSAL['digest']({k: v for k, v in value.items() if k != 'result_id'})
            if mutation != 'missing': path.write_text(json.dumps(value, indent=2, sort_keys=True) + '\n')
            return execution, path
        owners.rehearsal = rehearsal
        capsule, counts = run_orchestration(case / 'gate', admitted, owners)
        assert counts['dogfood_rehearsal'] == 1 and counts['final'] == 1
        assert owners.counts['rehearsal'] == 1
        assert all(counts[key] == 0 for key in ('provider_live_qualification', 'preflight', 'official_v11', 'credential_audit'))
        assert capsule['phase_8_ready'] is False
        assert capsule['live_provider_qualification']['status'] == capsule['official_v11']['status'] == 'not_run'
        assert capsule['blocking_classification'] == ('dogfood_rehearsal_environment_blocked' if mutation == 'tooling' else 'dogfood_rehearsal_failed')
        if mutation == 'missing_stream':
            assert capsule['dogfood_rehearsal']['execution']['stdout'] is None
        if mutation in ('tooling', 'missing', 'binding', 'binding_digest'):
            assert capsule['dogfood_rehearsal']['result'] is None
            assert capsule['dogfood_rehearsal']['result_sha256'] is None
        assert gate.REHEARSAL['validate_stage'](capsule) is False
    passed_owners = Owners(root / 'passed-owners')
    capsule, counts = run_orchestration(root / 'passed-gate', admitted, passed_owners)
    assert gate.REHEARSAL['validate_stage'](capsule) is True and counts['dogfood_rehearsal'] == 1
    capsule['dogfood_rehearsal']['invocation_count'] = 2
    try:
        gate.REHEARSAL['validate_stage'](capsule)
    except ValueError:
        pass
    else:
        raise AssertionError('duplicate rehearsal invocation accepted')


def assert_cold_build_resource_admission(root: Path) -> None:
    """A cleaned diagnostic cache must not admit an underfunded fresh build."""
    workspace = root / "rebuild"
    workspace.mkdir(parents=True)
    source = workspace / "Cargo.toml"
    source.write_bytes(b"[workspace]\n")
    here = workspace / "validation/end-to-end/multi-repository"
    fixtures = (
        workspace / "validation/repository-intelligence/polyglot-structural/fixtures/python/main.py",
        here / "fixtures/polyglot-medium/main.ts",
    )
    for fixture in fixtures:
        fixture.parent.mkdir(parents=True, exist_ok=True)
        fixture.write_bytes(b"bounded fixture\n")
    estimate = json.loads(gate.RESOURCE_ESTIMATE.read_text())
    floor = int(estimate["minimum_build_and_evidence_bytes"])
    # Actual preserved full-workspace targets already exceed the former 8 GiB.
    assert floor >= 32 * 1024**3
    base = (source.stat().st_size * int(estimate["candidate_copy_count"])
            + sum(p.stat().st_size for p in fixtures) * int(estimate["fixture_copy_count"]) + floor)
    required = base * (100 + int(estimate["free_space_headroom_percent"])) // 100
    tracked = gate.subprocess.CompletedProcess([], 0, "rebuild/Cargo.toml\0", "")
    with patch.object(gate, "ROOT", root), patch.object(gate, "REBUILD_ROOT", workspace), \
            patch.object(gate, "HERE", here), \
            patch.object(gate, "git_output", return_value=tracked), \
            patch.object(gate.shutil, "disk_usage") as usage:
        # No target, a freshly created empty target, and a tiny diagnostic cache
        # must all require the same independently maintained cold-build budget.
        for target_state in ("absent", "empty", "small"):
            target = workspace / "target"
            if target_state != "absent":
                target.mkdir(exist_ok=True)
            if target_state == "small":
                (target / "cache-marker").write_bytes(b"diagnostic cache\n")
            usage.return_value = SimpleNamespace(free=required - 1)
            refused = gate.resource_check(root)
            assert refused["status"] == "environment_blocked", refused
            assert refused["details"]["required_bytes"] == required, refused
            usage.return_value = SimpleNamespace(free=required)
            admitted = gate.resource_check(root)
            assert admitted["status"] == "passed", admitted
            assert admitted["details"]["required_bytes"] == required, admitted
        # A larger diagnostic target remains a conservative upper input, never
        # a cache reused or removed by admission. No large file is allocated.
        with patch.object(gate, "directory_bytes", side_effect=lambda p: floor * 2 if p == target else 0):
            refused = gate.resource_check(root)
            assert refused["status"] == "environment_blocked", refused
            assert refused["details"]["required_bytes"] > required
        assert (target / "cache-marker").read_bytes() == b"diagnostic cache\n"


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="volicord-gate-self-test-") as directory:
        root = Path(directory)
        assert_cold_build_resource_admission(root / "cold-build-resources")
        assert_rehearsal_controls(root / "rehearsal-controls")
        assert_support_scheduling(root / "support-scheduling")
        assert_contract_execution(root / "contract-execution")
        assert_maintained_contract_admission(root / "maintained-contracts")
        assert_dirty_candidate_admission(root / "dirty-candidate")

        loopback_blocked = admission(
            root / "loopback",
            authorization=gate.AUTHORIZATION_ASSERTION,
            provider_authorization=gate.PROVIDER_AUTHORIZATION_ASSERTION,
            provider_model="synthetic-model",
            loopback_failed=True,
        )
        owners = Owners(root / "loopback-owners")
        capsule, counts = run_orchestration(root / "loopback-gate", loopback_blocked, owners)
        assert capsule["blocking_classification"] == "environment_blocked"
        assert counts["final"] == 0 and counts["official_v11"] == 0
        assert owners.counts == {"rehearsal": 0, "final": 0, "provider": 0, "preflight": 0, "v11": 0, "audit": 0}

        authorization_blocked = admission(root / "authorization")
        owners = Owners(root / "authorization-owners")
        capsule, counts = run_orchestration(root / "authorization-gate", authorization_blocked, owners)
        assert authorization_blocked["blocking_classification"] == "authorization_blocked"
        assert capsule["blocking_classification"] == "authorization_blocked"
        assert counts["final"] == 0 and counts["official_v11"] == 0
        assert capsule["final_aggregate"] == {
            "status": "not_run", "command_count": 0, "failure_count": 0, "commands": [],
        }
        assert set(capsule["gate_configuration"]["same_session_artifact_flow"].values()) == {False}
        assert any(
            value["status"] == "authorization_blocked"
            for value in capsule["admission_checks"]
        )

        v11_only = admission(
            root / "v11-only",
            authorization=gate.AUTHORIZATION_ASSERTION,
            provider_model="synthetic-model",
        )
        assert v11_only["blocking_classification"] == "authorization_blocked"
        assert any(
            check["name"] == "operator_provider_source_transmission_authorization"
            and check["status"] == "authorization_blocked"
            for check in v11_only["checks"]
        )

        admitted = admission(
            root / "admitted",
            authorization=gate.AUTHORIZATION_ASSERTION,
            provider_authorization=gate.PROVIDER_AUTHORIZATION_ASSERTION,
            provider_model="synthetic-model",
        )
        assert admitted["eligible"] is True
        assert_persisted_stage_evidence(root / "persisted-stage-evidence", admitted)
        assert_unusable_v11_results(root / "unusable-v11-results", admitted)
        owners = Owners(root / "success-owners")
        old = root / "older-unrelated-final.json"
        old.write_text('{"outcome":"succeeded","failure_count":0}\n', encoding="utf-8")
        capsule, counts = run_orchestration(root / "success-gate", admitted, owners)
        assert counts == {"dogfood_rehearsal": 1, "final": 1, "provider_live_qualification": 1, "preflight": 1, "official_v11": 1, "credential_audit": 1}
        assert owners.counts == {"rehearsal": 1, "final": 1, "provider": 1, "preflight": 1, "v11": 1, "audit": 1}
        assert owners.preflight_path == owners.final_path and owners.preflight_path != old
        assert capsule["phase_8_ready"] is True
        assert capsule["official_v11"]["performance"] == owners.v11_result["performance"]
        # Mutation controls preserve aggregate success while corrupting leaves.
        accepted_mutations = []
        original_final = json.loads(owners.final_path.read_text())
        for label, mutation in (
            ("failed-final-leaf", {"outcome": "failed", "exit_code": 9}),
            ("nonzero-final-exit", {"exit_code": 9}),
            ("nonzero-final-wrapper", {"wrapper_exit_code": 1}),
            ("forced-final-cleanup", {"cleanup": {"complete": True, "signals_sent": [15], "error_kinds": []}}),
            ("terminated-final", {"termination": {"kind": "signal"}}),
            ("spawn-failed-final", {"spawn_error": "synthetic failure"}),
        ):
            mutated = copy.deepcopy(original_final)
            mutated["commands"][0].update(mutation)
            if gate.exact_final_passed(mutated, FINAL_COMMANDS):
                accepted_mutations.append(label)
        for label, mutate in (
            ("wrong-final-count", lambda value: value.update(command_count=2)),
            ("wrong-final-failures", lambda value: value.update(failure_count=1)),
            ("wrong-final-argv", lambda value: value["commands"][0].update(argv=["other"])),
            ("missing-leaf-cleanup", lambda value: value["commands"][0].pop("cleanup")),
            ("missing-final", lambda value: value.update(commands=[])),
            ("duplicate-final", lambda value: value["commands"].append(value["commands"][0])),
        ):
            mutated = copy.deepcopy(original_final)
            mutate(mutated)
            assert not gate.exact_final_passed(mutated, FINAL_COMMANDS), label
        ordered = copy.deepcopy(original_final)
        ordered["commands"].append(copy.deepcopy(ordered["commands"][0]))
        ordered["commands"][1].update(argv=["second"], **REHEARSAL_TEST.fake_final_interval(1))
        ordered["command_count"] = 2
        assert gate.exact_final_passed(ordered, (*FINAL_COMMANDS, ("second",)))
        ordered["commands"].reverse()
        assert not gate.exact_final_passed(ordered, (*FINAL_COMMANDS, ("second",)))
        for target_index in range(3):
            for name in harness.result_contract.required_steps_for_target(
                harness.result_contract.TARGETS[target_index]
            ):
                for status in harness.v11_evidence.ALLOWED_STATUS - {"passed"}:
                    mutated = copy.deepcopy(owners.v11_result)
                    mutated["repositories"][target_index]["steps"][name]["status"] = status
                    mutated["counts"]["passed"] -= 1
                    mutated["counts"][status] += 1
                    try:
                        harness.v11_evidence.validate_result(mutated, run_root=owners.v11_root, expected_model="synthetic-model")
                    except AssertionError:
                        pass
                    else:
                        accepted_mutations.append(f"{target_index}/{name}/{status}")
                    assert not gate.v11_passed(mutated, owners.v11_root, "synthetic-model")
        for label, mutate in (
            ("missing-performance", lambda value: value.pop("performance")),
            ("wrong-counts", lambda value: value["counts"].update(passed=53)),
            ("false-readiness", lambda value: value.update(phase_8_ready=False)),
            ("missing-repository", lambda value: value["repositories"].pop()),
            ("missing-authenticated", lambda value: value["repositories"][0]["steps"]
                ["codex_mcp_connection"]["evidence"].pop("authenticated")),
            ("wrong-authenticated-project", lambda value: value["repositories"][0]
                .update(project_id="another-project")),
            ("falsified-probe", lambda value: value["repositories"][0]["steps"]
                ["codex_mcp_connection"]["evidence"]["authenticated"]["evidence"]
                ["probe"].update(status="failed")),
        ):
            mutated = copy.deepcopy(owners.v11_result)
            mutate(mutated)
            assert not gate.v11_passed(mutated, owners.v11_root, "synthetic-model"), label
        no_performance = harness.v11_evidence.make_v11_result(
            validated_production_head=HEAD, final_gate_artifact=str(owners.final_path),
            duration_ms=1, repositories=copy.deepcopy(owners.v11_result["repositories"]),
            revisit_assessment=harness.read_decision_revisit_assessment(HEAD))
        assert no_performance["status"] == "failed" and no_performance["phase_8_ready"] is False
        class FailedLeafOwners(Owners):
            def v11(self, *args):
                result, execution = super().v11(*args)
                result["repositories"][0]["steps"]["ordinary_work"]["status"] = "failed"
                result["counts"]["passed"] -= 1
                result["counts"]["failed"] += 1
                harness.write_json(self.v11_root / "result.json", result)
                return result, execution
        rejected, _ = run_orchestration(root / "failed-leaf-gate", admitted,
                                        FailedLeafOwners(root / "failed-leaf-owners"))
        if rejected["phase_8_ready"]:
            accepted_mutations.append("failed-v11-leaf-gate")
        class FailedWrapperOwner(Owners):
            def v11(self, *args):
                result, execution = super().v11(*args)
                return result, execution | {"wrapper_exit_code": 1}

        rejected, _ = run_orchestration(root / "failed-wrapper-gate", admitted,
                                        FailedWrapperOwner(root / "failed-wrapper-owner"))
        assert rejected["phase_8_ready"] is False and rejected["blocking_classification"] == "v11_failed"
        if accepted_mutations:
            raise AssertionError(f"contradictory aggregates accepted: {accepted_mutations}")
        for metric in harness.performance_module.METRICS:
            class FalsifiedPerformanceOwners(Owners):
                def v11(self, *args):
                    result, execution = super().v11(*args)
                    report = result["performance"]
                    report["observed"][metric] = report["limits"][metric] + 1
                    harness.write_json(self.v11_root / "result.json", result)
                    return result, execution
            rejected, _ = run_orchestration(
                root / f"performance-{metric}-gate", admitted,
                FalsifiedPerformanceOwners(root / f"performance-{metric}-owners"),
            )
            assert rejected["phase_8_ready"] is False
            assert rejected["blocking_classification"] == "v11_failed"
        for field, value in (
            ("validated_production_head", "f" * 40),
            ("final_gate_artifact", "/synthetic/prior-final.json"),
            ("gate_invocation", "prior-gate"),
            ("final_sha256", "f" * 64),
        ):
            class StaleBindingOwners(Owners):
                def v11(self, *args):
                    result, execution = super().v11(*args)
                    if field in result:
                        result[field] = value
                    else:
                        result["qualification"][field] = value
                    harness.write_json(self.v11_root / "result.json", result)
                    return result, execution
            rejected, _ = run_orchestration(root / f"stale-{field}-gate", admitted,
                                            StaleBindingOwners(root / f"stale-{field}-owners"))
            assert rejected["phase_8_ready"] is False
            assert rejected["blocking_classification"] == "v11_failed"
        for fail_at in (1, 2, 3, 4):
            check_count = 0
            def changed_candidate(_head):
                nonlocal check_count
                check_count += 1
                return gate.check("candidate_continuity", "environment_blocked" if check_count == fail_at else "passed",
                                  "synthetic candidate mutation", head_unchanged=check_count != fail_at,
                                  dirty_entry_count=0)
            rejected, counts = run_orchestration(root / f"mutation-{fail_at}-gate", admitted,
                Owners(root / f"mutation-{fail_at}-owners"), candidate_checker=changed_candidate)
            assert rejected["phase_8_ready"] is False
            assert rejected["blocking_classification"] == "candidate_changed_during_qualification"
            assert any(check["status"] != "passed" for check in rejected["candidate_continuity_checks"])
            assert counts["official_v11"] == (1 if fail_at == 4 else 0)
        class ChangedFinalOwners(Owners):
            def v11(self, *args):
                result, execution = super().v11(*args)
                self.final_path.write_text(self.final_path.read_text() + "\n")
                return result, execution
        rejected, _ = run_orchestration(root / "changed-final-gate", admitted,
                                        ChangedFinalOwners(root / "changed-final-owners"))
        assert rejected["phase_8_ready"] is False
        assert rejected["blocking_classification"] == "candidate_changed_during_qualification"
        assert rejected["candidate_continuity_checks"][-1]["name"] == "final_artifact_continuity"
        pending_capsule = gate.stage_evidence_archive(capsule)
        assert pending_capsule["phase_8_ready"] is False
        assert pending_capsule["blocking_classification"] == "evidence_archive_pending"
        assert pending_capsule["evidence_archive"]["status"] == "pending"
        archive_failed = gate.fail_evidence_archive(pending_capsule, "verification")
        assert archive_failed["phase_8_ready"] is False
        assert archive_failed["blocking_classification"] == (
            "evidence_archive_verification_failed"
        )
        assert archive_failed["evidence_archive"]["status"] == "verification_failed"
        archive_identity = {
            "candidate_head": HEAD,
            "path": str(root / "synthetic-evidence.tar.gz"),
            "sha256": "9" * 64,
            "size_bytes": 512,
            "member_count": 8,
        }
        archive_verified = gate.complete_evidence_archive(
            pending_capsule,
            archive_identity,
            {
                "status": "passed",
                "candidate_head": HEAD,
                "archive_sha256": "9" * 64,
                "archive_size_bytes": 512,
                "member_count": 8,
            },
        )
        assert archive_verified["phase_8_ready"] is True
        assert archive_verified["blocking_classification"] is None
        assert archive_verified["evidence_archive"]["status"] == "verified"
        assert capsule["decision_revisit_trigger_assessment"] == "reported_by_official_v11"
        assert capsule["active_decision_revisit_triggers"] == []
        assert capsule["decision_revisit_trigger_source"]["path"] == (
            "rebuild/docs/design/open-decisions.md"
        )
        assert owners.v11_result is not None
        real_builder_result = harness.v11_evidence.make_v11_result(
            run_root=owners.v11_root,
            expected_model="synthetic-model",
            validated_production_head=HEAD,
            final_gate_artifact=str(owners.final_path),
            duration_ms=2.0,
            repositories=copy.deepcopy(owners.v11_result["repositories"]),
            performance=copy.deepcopy(owners.v11_result["performance"]),
            qualification=copy.deepcopy(owners.v11_result["qualification"]),
            revisit_assessment=harness.read_decision_revisit_assessment(HEAD),
        )
        assert gate_consumed_result_contract(owners.v11_result) == (
            gate_consumed_result_contract(real_builder_result)
        )
        assert_command_receipt_bindings(real_builder_result, owners.v11_root, root / "foreign-receipts")
        assert_mcp_cleanup_evidence(real_builder_result, owners.v11_root)
        timed_out = copy.deepcopy(real_builder_result)
        timed_out["repositories"][0]["steps"]["project_binding"]["evidence"]["operation"].update(
            exit_code=0, outcome="terminated", stop_cause={"kind": "timeout"})
        assert not gate.v11_passed(timed_out, owners.v11_root, "synthetic-model")
        for alteration in ("missing_cleanup", "incomplete_cleanup", "missing_stop_cause",
                           "output_error", "binding_error", "authenticated_probe_cleanup",
                           "missing_analysis_receipt", "replaced_parser_snapshot", "different_repair",
                           "missing_candidate_receipt", "interrupted_candidate_close",
                           "forced_candidate_cleanup", "different_candidate_response"):
            contradictory = copy.deepcopy(real_builder_result)
            steps = contradictory["repositories"][0]["steps"]
            binding = steps["project_binding"]["evidence"]
            operation = binding["operation"]
            dependency = steps["candidate_boundary"]["evidence"]["dependency_failure_qualification"][0]
            if alteration == "missing_cleanup":
                del operation["cleanup"]
            elif alteration == "incomplete_cleanup":
                operation["cleanup"]["complete"] = False
            elif alteration == "missing_stop_cause":
                del operation["stop_cause"]
            elif alteration == "output_error":
                operation["output_error"] = "invalid_utf8"
            elif alteration == "binding_error":
                binding["binding_error"] = "invalid_clone_binding"
            elif alteration == "authenticated_probe_cleanup":
                del steps["codex_mcp_connection"]["evidence"]["authenticated"]["evidence"]["operation"]["cleanup"]
            elif alteration == "missing_analysis_receipt":
                del steps["repository_analysis"]["evidence"]["operation"]
            elif alteration == "replaced_parser_snapshot":
                steps["parser_failure"]["evidence"]["result"]["analysis_snapshot"] = "e" * 64
            elif alteration == "different_repair":
                steps["derived_index_recovery"]["evidence"]["repair"]["stored_at"] = "/foreign/runtime/snapshot.json"
            elif alteration == "missing_candidate_receipt":
                del dependency["canonical_operation"]
            elif alteration == "interrupted_candidate_close":
                dependency["cleanup"]["stop_cause"] = {"kind": "interruption"}
            elif alteration == "forced_candidate_cleanup":
                dependency["cleanup"]["cleanup"]["signals_sent"] = [15]
            else:
                dependency["mcp_request_id"] += 1
            assert not gate.v11_passed(contradictory, owners.v11_root, "synthetic-model"), alteration
        assert gate_consumed_result_contract(owners.v11_result)["result_fields"] == sorted({
            "status", "phase_8_ready", "counts", "repositories",
            "active_decision_revisit_triggers",
            "decision_revisit_trigger_assessment",
            "decision_revisit_trigger_source",
        })
        encoded = json.dumps(capsule, sort_keys=True)
        assert "synthetic-secret-must-not-be-copied" not in encoded
        assert capsule["credential_retention_audit"]["status"] == "passed"
        required_capsule_keys = {
            "validated_candidate_head", "final_aggregate", "final_summary_sha256",
            "official_v11", "required_identities", "credential_retention_audit",
            "authenticated_codex_outcomes", "active_decision_revisit_triggers",
            "decision_revisit_trigger_assessment", "decision_revisit_trigger_source",
            "admission_checks", "pre_final_candidate_check", "execution_environment", "dependency_snapshot",
            "gate_configuration", "phase_8_ready",
            "live_provider_qualification",
            "evidence_archive",
        }
        assert required_capsule_keys <= capsule.keys()
        assert capsule["pre_final_candidate_check"]["status"] == "passed"
        assert capsule["execution_environment"]["platform"]["operating_system"] == "Linux"
        assert set(capsule["execution_environment"]["tools"]) == {
            "python", "git", "cargo", "rustc", "codex",
        }
        assert all(
            value["status"] == "available" and value["version"]
            for value in capsule["execution_environment"]["tools"].values()
        )
        assert capsule["dependency_snapshot"] == synthetic_dependency_evidence()
        assert capsule["final_aggregate"]["commands"][0]["argv"] == list(FINAL_COMMANDS[0])
        configuration = capsule["gate_configuration"]
        assert configuration["argv"] == [
            "rebuild/scripts/validate", "gate", "--external-network", "available",
            "--authorize-external-transmission", gate.AUTHORIZATION_ASSERTION,
            "--authorize-provider-source-transmission", gate.PROVIDER_AUTHORIZATION_ASSERTION,
            "--provider-model", "synthetic-model",
        ]
        assert configuration["technical_external_network_assertion"] == "available"
        assert configuration["authorization_assertion_id"] == gate.AUTHORIZATION_ASSERTION
        assert configuration["provider_authorization_assertion_id"] == gate.PROVIDER_AUTHORIZATION_ASSERTION
        assert configuration["external_transmission"] == gate.EXTERNAL_TRANSMISSION
        assert configuration["provider_external_transmission"] == gate.PROVIDER_EXTERNAL_TRANSMISSION
        assert set(configuration["same_session_artifact_flow"].values()) == {True}
        for sentinel in SECRET_SENTINELS:
            assert sentinel not in encoded
        assert len(encoded.encode("utf-8")) < 256 * 1024
        shutil.rmtree(owners.final_path.parent)
        shutil.rmtree(root / "success-gate" / "official-v11")
        assert required_capsule_keys <= capsule.keys() and capsule["phase_8_ready"] is True

        owners = Owners(root / "final-failure-owners", final_passes=False)
        capsule, counts = run_orchestration(root / "final-failure-gate", admitted, owners)
        assert capsule["blocking_classification"] == "final_failed"
        assert counts["final"] == 1 and counts["official_v11"] == 0
        assert owners.counts["final"] == 1 and owners.counts["v11"] == 0
        assert capsule["final_aggregate"]["status"] == "failed"
        assert capsule["final_summary_sha256"]
        assert capsule["official_v11"]["status"] == "not_run"
        assert capsule["authenticated_codex_outcomes"] == []
        assert capsule["phase_8_ready"] is False

        owners = Owners(root / "provider-failure-owners", provider_passes=False)
        capsule, counts = run_orchestration(root / "provider-failure-gate", admitted, owners)
        assert capsule["blocking_classification"] == "provider_live_qualification_failed"
        assert counts == {
            "dogfood_rehearsal": 1,
            "final": 1,
            "provider_live_qualification": 1,
            "preflight": 0,
            "official_v11": 0,
            "credential_audit": 0,
        }
        assert owners.counts == {
            "rehearsal": 1, "final": 1, "provider": 1, "preflight": 0, "v11": 0, "audit": 0,
        }
        assert capsule["live_provider_qualification"]["status"] == "failed"
        assert capsule["official_v11"]["status"] == "not_run"
        assert capsule["phase_8_ready"] is False

        active_assessment = copy.deepcopy(harness.read_decision_revisit_assessment(HEAD))
        active_assessment["active_decision_revisit_triggers"] = ["Q3"]
        owners = Owners(root / "active-trigger-owners", revisit_assessment=active_assessment)
        active_admission = copy.deepcopy(admitted)
        active_identity = active_admission["dependency_snapshot"]["qualification_inputs"][gate_evidence.DECISION_REGISTER_PATH]
        active_identity["decision_register"]["active_decision_revisit_triggers"] = ["Q3"]
        capsule, counts = run_orchestration(root / "active-trigger-gate", active_admission, owners)
        assert counts["official_v11"] == 1
        assert capsule["blocking_classification"] == "v11_failed"
        assert capsule["active_decision_revisit_triggers"] == ["Q3"]
        assert capsule["decision_revisit_trigger_assessment"] == "reported_by_official_v11"
        assert capsule["phase_8_ready"] is False

        unreadable = harness.read_decision_revisit_assessment("0" * 40)
        decision_path = gate_evidence.DECISION_REGISTER_PATH
        malformed_identity = gate_evidence.qualification_input_identity(decision_path, b"incomplete register")
        for label, identity, digest, valid in (
            ("absent", None, None, True),
            ("malformed", malformed_identity, malformed_identity["sha256"], True),
            ("different-source", malformed_identity, "0" * 64, False),
            ("missing-source", malformed_identity, None, False),
            ("unexpected-failure", gate_evidence.qualification_input(admitted, decision_path),
             gate_evidence.qualification_input(admitted, decision_path)["sha256"], False),
        ):
            assessment = copy.deepcopy(unreadable)
            assessment["decision_revisit_trigger_source"]["content_sha256"] = digest
            decision_admission = copy.deepcopy(admitted)
            inputs = decision_admission["dependency_snapshot"]["qualification_inputs"]
            if identity is None:
                del inputs[decision_path]
            else:
                inputs[decision_path] = identity
            owners = Owners(root / (label + "-decision-owners"), revisit_assessment=assessment)
            capsule, counts = run_orchestration(root / (label + "-decision-gate"), decision_admission, owners)
            assert counts["official_v11"] == 1
            assert capsule["blocking_classification"] == "v11_failed" and not capsule["phase_8_ready"]
            assert capsule["active_decision_revisit_triggers"] is None
            assert capsule["decision_revisit_trigger_assessment"] == (
                gate_evidence.FAILED_REVISIT_ASSESSMENT if valid else "not_run")
            assert capsule["official_v11"].get("result_error") == (None if valid else "invalid_result")
            assert not gate_evidence.capsule_stage_errors(capsule)

        owners = Owners(root / "preflight-failure-owners", preflight_passes=False)
        capsule, counts = run_orchestration(root / "preflight-failure-gate", admitted, owners)
        assert capsule["blocking_classification"] == "v11_preflight_failed"
        assert counts["final"] == 1 and counts["preflight"] == 1
        assert counts["official_v11"] == 0
        assert capsule["final_aggregate"]["status"] == "succeeded"
        flow = capsule["gate_configuration"]["same_session_artifact_flow"]
        assert flow["final_artifact_produced_by_gate"] is True
        assert flow["v11_preflight_consumed_same_gate_final_artifact"] is False
        assert gate_evidence.gate_invocation_counts(capsule)["preflight"] == 1
        assert flow["official_v11_consumed_same_gate_final_artifact"] is False
        assert capsule["official_v11"]["status"] == "not_run"
        assert capsule["phase_8_ready"] is False

        owners = Owners(root / "v11-failure-owners", v11_passes=False)
        capsule, counts = run_orchestration(root / "v11-failure-gate", admitted, owners)
        assert capsule["blocking_classification"] == "v11_failed"
        assert counts["final"] == 1 and counts["official_v11"] == 1
        assert owners.counts["final"] == 1 and owners.counts["v11"] == 1
        assert capsule["official_v11"]["status"] == "failed"
        assert capsule["official_v11"]["result_sha256"]
        assert len(capsule["authenticated_codex_outcomes"]) == 3
        assert capsule["phase_8_ready"] is False

        # Required-step and raw credential-audit regressions run in V11 self-check.
        unavailable = gate.bounded_version_probe(("volicord-version-probe-does-not-exist", "--version"))
        assert unavailable["status"] == "unavailable" and unavailable["version"] is None

    print(json.dumps({
        "status": "passed",
        "scenarios": 20,
        "real_synthetic_result_contract_parity": "passed",
        "real_final_invocations": 0,
        "official_v11_invocations": 0,
    }, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
