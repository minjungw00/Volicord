"""Admission and same-session final-to-V11 validation orchestration."""

from __future__ import annotations

import copy
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import runpy
import shutil
import socket
import subprocess
import sys
import tempfile
from typing import Any, Callable, Sequence


ROOT = Path(__file__).resolve().parents[4]
REBUILD_ROOT = ROOT / "rebuild"
HERE = Path(__file__).resolve().parent
HARNESS = HERE / "harness.py"
sys.path.insert(0, str(REBUILD_ROOT / "validation/shared"))
import candidate_repository
import gate_evidence
_evidence_spec = importlib.util.spec_from_file_location("gate_v11_evidence", HERE / "v11_evidence.py")
assert _evidence_spec is not None and _evidence_spec.loader is not None
v11_evidence = importlib.util.module_from_spec(_evidence_spec)
_evidence_spec.loader.exec_module(v11_evidence)
_final_spec = importlib.util.spec_from_file_location("gate_final_evidence", HERE / "final_evidence.py")
assert _final_spec is not None and _final_spec.loader is not None
final_evidence = importlib.util.module_from_spec(_final_spec)
_final_spec.loader.exec_module(final_evidence)
ARCHITECTURE_CHECKER = REBUILD_ROOT / "scripts/check-architecture-contracts"
CONTRACT_COVERAGE = REBUILD_ROOT / "validation/shared/contract_coverage.py"
REALISTIC_QUALIFICATION = REBUILD_ROOT / "validation/repository-intelligence/realistic-qualification/assertions.py"
DOGFOOD_CONTRACT_ASSERTIONS = REBUILD_ROOT / "validation/dogfood/assertions.py"
DOGFOOD_CAMPAIGN_SELF_TEST = REBUILD_ROOT / "validation/dogfood/campaign_self_test.py"
DOGFOOD_REMEDIATION_INTEGRATION = REBUILD_ROOT / "validation/dogfood/remediation_integration.py"
DOGFOOD_REHEARSAL = REBUILD_ROOT / "validation/dogfood/rehearsal.py"
DOGFOOD_REHEARSAL_SELF_TEST = DOGFOOD_REHEARSAL.with_name("rehearsal_self_test.py")
REHEARSAL = runpy.run_path(str(DOGFOOD_REHEARSAL.with_name("rehearsal_contract.py")))
PROVIDER_QUALIFICATION = REBUILD_ROOT / "validation/privacy/background-provider-qualification/harness.py"
FIXTURE_MANIFEST = REBUILD_ROOT / "validation/shared/fixture-manifest.json"
FIXTURE_CHECKER = REBUILD_ROOT / "scripts/check-fixture-manifest"
RESOURCE_ESTIMATE = HERE / "resource-estimate.json"
REQUIRED_FIXTURE_IDS = (
    "v01-python",
    "v11-polyglot-medium",
    "repository-intelligence-realistic-v1",
    "v12-current-codex-mcp-completion",
    "v07-background-provider-bounded-rust",
)
FINAL_COMMAND_LABELS = ("cargo_metadata", "cargo_fmt", "cargo_clippy", "cargo_test")
AUTHORIZATION_ASSERTION = "v11-openai-codex-project-health-three-targets"
PROVIDER_AUTHORIZATION_ASSERTION = "openai-codex-background-semantic-bounded-rust-v1"
VERSION_OUTPUT_LIMIT_BYTES = 4096
TOOL_VERSION_COMMANDS = {
    "python": ("python3", "--version"),
    "git": ("git", "--version"),
    "cargo": ("cargo", "--version"),
    "rustc": ("rustc", "--version"),
    "codex": ("codex", "--version"),
}
DEPENDENCY_INPUTS = {
    "cargo_lock": REBUILD_ROOT / "Cargo.lock",
    "workspace_manifest": REBUILD_ROOT / "Cargo.toml",
    "fixture_manifest": FIXTURE_MANIFEST,
}
EXTERNAL_TRANSMISSION = {
    "required": True,
    "destination": "OpenAI Codex service used by the installed Codex CLI",
    "purpose": "three authenticated turns that select each repository-scoped Volicord project_health MCP tool",
    "scope": ["volicord", "small-python", "polyglot-medium"],
    "source_scope": "bounded V11 prompt, Project identity, and project_health tool result; no intended repository source body",
    "authorization_assertion": AUTHORIZATION_ASSERTION,
}
PROVIDER_EXTERNAL_TRANSMISSION = {
    "required": True,
    "destination": "OpenAI Codex service used by the installed Codex CLI",
    "purpose": "qualify the production background semantic provider against one bounded maintained Rust source",
    "scope": [
        "rebuild/validation/privacy/background-provider-qualification/fixtures/bounded-rust/src/lib.rs"
    ],
    "source_scope": "the maintained bounded-rust fixture's src/lib.rs source body, at most 4096 bytes",
    "authorization_assertion": PROVIDER_AUTHORIZATION_ASSERTION,
}

Check = dict[str, Any]
CommandRunner = Callable[[Path, Sequence[str]], dict[str, Any]]


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def bounded_version_probe(argv: Sequence[str]) -> dict[str, Any]:
    result: dict[str, Any] = {"argv": list(argv), "status": "error", "version": None}
    try:
        completed = subprocess.run(
            list(argv),
            cwd=ROOT,
            stdin=subprocess.DEVNULL,
            text=True,
            capture_output=True,
            check=False,
            timeout=10,
        )
    except FileNotFoundError:
        return {**result, "status": "unavailable", "error": "executable_not_found"}
    except subprocess.TimeoutExpired:
        return {**result, "error": "probe_timeout"}
    except OSError as error:
        return {**result, "error": type(error).__name__}

    output = completed.stdout.strip() or completed.stderr.strip()
    if completed.returncode != 0:
        return {**result, "exit_code": completed.returncode, "error": "nonzero_exit"}
    if not output:
        return {**result, "exit_code": completed.returncode, "error": "empty_output"}
    if len(output.encode("utf-8")) > VERSION_OUTPUT_LIMIT_BYTES:
        return {**result, "exit_code": completed.returncode, "error": "output_exceeded_bound"}
    return {
        "argv": list(argv),
        "status": "available",
        "version": output,
        "exit_code": completed.returncode,
    }


def execution_environment() -> dict[str, Any]:
    return {
        "platform": {
            "operating_system": platform.system(),
            "release": platform.release(),
            "platform_version": platform.version(),
            "machine": platform.machine(),
            "architecture": platform.architecture()[0],
        },
        "python_runtime": {
            "implementation": platform.python_implementation(),
            "version": platform.python_version(),
            "executable_basename": Path(sys.executable).name,
        },
        "tools": {
            name: bounded_version_probe(argv)
            for name, argv in TOOL_VERSION_COMMANDS.items()
        },
    }


def hashed_identity(path: Path) -> dict[str, Any]:
    relative = path.relative_to(ROOT).as_posix()
    try:
        return {"path": relative, "status": "available", "sha256": sha256(path)}
    except FileNotFoundError:
        return {"path": relative, "status": "unavailable", "sha256": None}
    except OSError as error:
        return {
            "path": relative,
            "status": "error",
            "sha256": None,
            "error": type(error).__name__,
        }


def dependency_snapshot(candidate_head: str | None) -> dict[str, Any]:
    return {
        "candidate_head": candidate_head,
        "dogfood_rehearsal": REHEARSAL["dependencies"](ROOT),
        **{
            name: hashed_identity(path)
            for name, path in DEPENDENCY_INPUTS.items()
        },
    }


def gate_configuration(
    *,
    authorization_assertion: str | None,
    provider_authorization_assertion: str | None,
    provider_model: str | None,
    external_network: str,
) -> dict[str, Any]:
    argv = [
        "rebuild/scripts/validate",
        "gate",
        "--external-network",
        external_network,
    ]
    argv_status = "complete"
    if authorization_assertion == AUTHORIZATION_ASSERTION:
        argv.extend(("--authorize-external-transmission", AUTHORIZATION_ASSERTION))
    elif authorization_assertion is not None:
        argv_status = "unrecognized_authorization_assertion_not_retained"
    if provider_authorization_assertion == PROVIDER_AUTHORIZATION_ASSERTION:
        argv.extend(("--authorize-provider-source-transmission", PROVIDER_AUTHORIZATION_ASSERTION))
    elif provider_authorization_assertion is not None:
        argv_status = "unrecognized_authorization_assertion_not_retained"
    if provider_model:
        argv.extend(("--provider-model", provider_model))
    return {
        "argv": argv,
        "argv_status": argv_status,
        "technical_external_network_assertion": external_network,
        "authorization_assertion_id": (
            AUTHORIZATION_ASSERTION
            if authorization_assertion == AUTHORIZATION_ASSERTION
            else None
        ),
        "provider_authorization_assertion_id": (
            PROVIDER_AUTHORIZATION_ASSERTION
            if provider_authorization_assertion == PROVIDER_AUTHORIZATION_ASSERTION
            else None
        ),
        "provider_model": provider_model,
        "external_transmission": EXTERNAL_TRANSMISSION,
        "provider_external_transmission": PROVIDER_EXTERNAL_TRANSMISSION,
    }


def directory_bytes(directory: Path) -> int:
    total = 0
    if not directory.exists():
        return total
    for root, directories, files in os.walk(directory):
        directories[:] = [name for name in directories if name not in {".git", ".local"}]
        for name in files:
            try:
                total += (Path(root) / name).stat().st_size
            except OSError:
                continue
    return total


def check(name: str, status: str, summary: str, **details: Any) -> Check:
    return {"name": name, "status": status, "summary": summary, "details": details}


def command_check(name: str, result: dict[str, Any], summary: str) -> Check:
    passed = command_completed(result)
    return check(
        name,
        "passed" if passed else "failed",
        summary if passed else f"{summary} failed",
        outcome=result.get("outcome"),
        exit_code=result.get("wrapper_exit_code", result.get("exit_code")),
    )


def command_completed(result: dict[str, Any]) -> bool:
    wrapper = result.get("wrapper_exit_code", result.get("exit_code"))
    child = result.get("exit_code", 0)
    return type(wrapper) is int and wrapper == 0 and type(child) is int and child == 0


def git_output(*arguments: str) -> subprocess.CompletedProcess[str]:
    try:
        return subprocess.run(
            ["git", *arguments], cwd=ROOT, text=True, capture_output=True, check=False
        )
    except OSError as error:
        return subprocess.CompletedProcess(["git", *arguments], 127, "", type(error).__name__)


def repository_check() -> tuple[Check, str | None]:
    head, dirty_entries = candidate_repository.observe(ROOT)
    dirty_count = len(dirty_entries) if dirty_entries is not None else None
    passed = head is not None and dirty_count == 0
    return (
        check(
            "candidate_identity_and_clean_worktree",
            "passed" if passed else "environment_blocked",
            "candidate HEAD is recorded and the worktree is clean"
            if passed
            else "candidate identity is unavailable or the worktree is not clean",
            candidate_head=head,
            dirty_entry_count=dirty_count,
            dirty_entries=dirty_entries,
        ),
        head,
    )


def pre_final_repository_check(candidate_head: str) -> Check:
    current, observed_head = repository_check()
    details = current["details"]
    return candidate_continuity_check(
        candidate_head, observed_head, details.get("dirty_entry_count"), details.get("dirty_entries")
    )


def candidate_continuity_check(
    candidate_head: str, observed_head: str | None, dirty_entry_count: int | None,
    dirty_entries: list[str] | None,
) -> Check:
    """Pure form of the maintained exact-candidate, clean-worktree observation."""
    head_matches = None if observed_head is None else observed_head == candidate_head
    worktree_clean = dirty_entry_count == 0
    passed = head_matches is True and worktree_clean
    return check(
        gate_evidence.CANDIDATE_CHECK,
        "passed" if passed else "environment_blocked",
        "candidate HEAD matches and the worktree is clean"
        if passed
        else "exact candidate HEAD and a clean worktree could not be confirmed",
        expected_candidate_head=candidate_head,
        observed_candidate_head=observed_head,
        head_unchanged=head_matches,
        dirty_entry_count=dirty_entry_count,
        dirty_entries=dirty_entries,
    )


def fixture_identities() -> tuple[list[dict[str, str]], Check]:
    try:
        manifest = json.loads(FIXTURE_MANIFEST.read_text(encoding="utf-8"))
        by_id = {value["id"]: value for value in manifest["fixtures"]}
        identities = [
            {
                "id": identifier,
                "validation_id": by_id[identifier]["validation_id"],
                "content_sha256": by_id[identifier]["content_sha256"],
            }
            for identifier in REQUIRED_FIXTURE_IDS
        ]
    except (OSError, KeyError, TypeError, ValueError, json.JSONDecodeError) as error:
        return [], check(
            "required_fixture_identities",
            "failed",
            "required fixture identities could not be read",
            error_type=type(error).__name__,
        )
    return identities, check(
        "required_fixture_identities",
        "passed",
        "required fixture identities are present in the maintained manifest",
        fixtures=identities,
    )


def executable_check() -> Check:
    tools = {name: shutil.which(name) is not None for name in ("cargo", "rustc", "rustfmt", "cargo-clippy", "git", "python3", "codex")}
    files = {
        "installer": (REBUILD_ROOT / "install.sh").is_file()
        and os.access(REBUILD_ROOT / "install.sh", os.X_OK),
        "v11_harness": HARNESS.is_file() and os.access(HARNESS, os.X_OK),
    }
    for name, argv in support_commands(REBUILD_ROOT / "scripts/validate"):
        target = Path(next(argument for argument in argv[1:] if not argument.startswith("-"))
            if argv[0] == sys.executable else argv[0])
        files[name] = target.is_file() and os.access(target, os.R_OK if argv[0] == sys.executable else os.X_OK)
    for name in ('gate_self_test.py', 'gate_entrypoint_self_test.py', 'evidence_archive_self_test.py'):
        target = HERE / name
        files[name] = target.is_file() and os.access(target, os.X_OK)
    passed = all(tools.values()) and all(files.values())
    return check(
        "required_local_executables",
        "passed" if passed else "environment_blocked",
        "all required local executables are available"
        if passed
        else "one or more required local executables are unavailable",
        executables=tools | files,
    )


def filesystem_check(artifact_root: Path) -> Check:
    try:
        artifact_root.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="admission-filesystem-", dir=artifact_root) as directory:
            probe = Path(directory) / "runtime-home-probe"
            probe.mkdir()
            (probe / "write-probe").write_text("bounded\n", encoding="utf-8")
        passed = True
        error_type = None
    except OSError as error:
        passed = False
        error_type = type(error).__name__
    return check(
        "filesystem_and_runtime_home",
        "passed" if passed else "environment_blocked",
        "validation artifacts and disposable runtime homes can be created and removed"
        if passed
        else "validation artifacts or disposable runtime homes are unavailable",
        error_type=error_type,
    )


def resource_check(artifact_root: Path) -> Check:
    try:
        estimate = json.loads(RESOURCE_ESTIMATE.read_text(encoding="utf-8"))
        tracked = git_output("ls-files", "-z")
        if tracked.returncode != 0:
            raise OSError("git ls-files failed")
        tracked_bytes = sum(
            (ROOT / path).stat().st_size
            for path in tracked.stdout.split("\0")
            if path and (ROOT / path).is_file()
        )
        fixture_bytes = sum(directory_bytes(path) for path in (
            REBUILD_ROOT / "validation/repository-intelligence/polyglot-structural/fixtures/python",
            HERE / "fixtures/polyglot-medium",
        ))
        target_bytes = directory_bytes(REBUILD_ROOT / "target")
        base = (
            tracked_bytes * int(estimate["candidate_copy_count"])
            + fixture_bytes * int(estimate["fixture_copy_count"])
            + max(target_bytes, int(estimate["minimum_build_and_evidence_bytes"]))
        )
        required = base * (100 + int(estimate["free_space_headroom_percent"])) // 100
        free = shutil.disk_usage(artifact_root).free
        passed = free >= required
        return check(
            "bounded_local_resource_estimate",
            "passed" if passed else "environment_blocked",
            "free space satisfies the maintained V11 estimate"
            if passed
            else "free space is below the maintained V11 estimate",
            available_bytes=free,
            required_bytes=required,
            estimate_basis=estimate["basis"],
            tracked_candidate_bytes=tracked_bytes,
            fixture_bytes=fixture_bytes,
            current_build_tree_bytes=target_bytes,
        )
    except (OSError, KeyError, TypeError, ValueError, json.JSONDecodeError) as error:
        return check(
            "bounded_local_resource_estimate",
            "environment_blocked",
            "the maintained V11 resource estimate could not be evaluated",
            error_type=type(error).__name__,
        )


def loopback_check() -> Check:
    listener: socket.socket | None = None
    client: socket.socket | None = None
    accepted: socket.socket | None = None
    try:
        listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        client = socket.create_connection(listener.getsockname(), timeout=2)
        accepted, _ = listener.accept()
        client.sendall(b"v11-loopback")
        passed = accepted.recv(32) == b"v11-loopback"
        error_type = None
    except OSError as error:
        passed = False
        error_type = type(error).__name__
    finally:
        for value in (accepted, client, listener):
            if value is not None:
                value.close()
    return check(
        "local_loopback",
        "passed" if passed else "environment_blocked",
        "local loopback bind and connection succeeded"
        if passed
        else "local loopback is unavailable; qualified execution requires environment escalation",
        requires_escalation=not passed,
        error_type=error_type,
    )


def authentication_check() -> Check:
    auth = Path(os.environ.get("CODEX_HOME", str(Path.home() / ".codex"))) / "auth.json"
    try:
        available = auth.is_file() and os.access(auth, os.R_OK) and auth.stat().st_size > 0
    except OSError:
        available = False
    return check(
        "codex_authentication_material",
        "passed" if available else "environment_blocked",
        "Codex authentication material is available and readable"
        if available
        else "Codex authentication material is unavailable",
        available=available,
    )


def support_commands(runner_path: Path) -> tuple[tuple[str, tuple[str, ...]], ...]:
    """The gate owns this deterministic suite once, after cheap eligibility."""
    return (
        ("dogfood_rehearsal_self_test", (sys.executable, "-B", str(DOGFOOD_REHEARSAL_SELF_TEST))),
        ("validation_runner_self_check", (str(runner_path), "self-test")),
        ("v11_harness_self_check", (str(HARNESS), "self-check")),
        ("gate_self_test", (str(runner_path), "gate-self-test")),
        ("gate_entrypoint_self_test", (str(runner_path), "gate-entrypoint-self-test")),
        ("evidence_archive_self_test", (str(runner_path), "evidence-archive-self-test")),
        ("validation_report_self_test", (str(REBUILD_ROOT / "scripts/check-validation-report"), "--self-test")),
        ("contract_coverage", (sys.executable, str(CONTRACT_COVERAGE))),
        ("contract_coverage_self_test", (sys.executable, str(CONTRACT_COVERAGE), "--self-test")),
        ("architecture_contracts", (str(ARCHITECTURE_CHECKER),)),
        ("architecture_contracts_self_test", (str(ARCHITECTURE_CHECKER), "--self-test")),
        ("repository_intelligence_realistic_qualification", (sys.executable, str(REALISTIC_QUALIFICATION))),
        # Assertions run the harness; campaign owns its nested regression classes.
        ("dogfood_contract_assertions", (sys.executable, str(DOGFOOD_CONTRACT_ASSERTIONS))),
        ("dogfood_campaign_self_test", (sys.executable, str(DOGFOOD_CAMPAIGN_SELF_TEST))),
        ("dogfood_remediation_integration", (sys.executable, str(DOGFOOD_REMEDIATION_INTEGRATION))),
        ("provider_qualification_self_test", (sys.executable, str(PROVIDER_QUALIFICATION), "--self-test")),
        ("fixture_manifest_integrity", (str(FIXTURE_CHECKER), str(FIXTURE_MANIFEST))),
    )


def evaluate_admission(
    *,
    authorization_assertion: str | None,
    provider_authorization_assertion: str | None = None,
    provider_model: str | None = None,
    external_network: str,
    artifact_root: Path,
    command_runner: CommandRunner,
    runner_path: Path,
    overrides: dict[str, Check] | None = None,
    environment_evidence: dict[str, Any] | None = None,
    dependency_evidence: dict[str, Any] | None = None,
    run_support: bool = True,
) -> dict[str, Any]:
    overrides = overrides or {}
    checks: list[Check] = []

    repository = overrides.get("candidate_identity_and_clean_worktree")
    candidate_head = None
    if repository is None:
        repository, candidate_head = repository_check()
    checks.append(repository)
    if checks[-1]["details"].get("candidate_head"):
        candidate_head = checks[-1]["details"]["candidate_head"]

    identity_check = overrides.get("required_fixture_identities")
    identities: list[dict[str, str]] = []
    if identity_check is None:
        identities, identity_check = fixture_identities()
    checks.append(identity_check)
    if checks[-1]["details"].get("fixtures"):
        identities = checks[-1]["details"]["fixtures"]

    for name, factory in (
        ("required_local_executables", executable_check),
        ("filesystem_and_runtime_home", lambda: filesystem_check(artifact_root)),
        ("bounded_local_resource_estimate", lambda: resource_check(artifact_root)),
        ("local_loopback", loopback_check),
        ("codex_authentication_material", authentication_check),
    ):
        checks.append(overrides[name] if name in overrides else factory())

    network = check(
        "external_network_capability",
        "passed" if external_network == "available" else "environment_blocked",
        "the current invocation asserts technical external-network availability"
        if external_network == "available"
        else "technical external-network availability is absent or requires escalation",
        assertion=external_network,
        requires_escalation=external_network == "requires-escalation",
    )
    checks.append(overrides.get(network["name"], network))

    transmission = check(
        "authenticated_v11_external_transmission",
        "passed",
        "the maintained authenticated V11 journey requires external transmission",
        transmission=EXTERNAL_TRANSMISSION,
    )
    checks.append(overrides.get(transmission["name"], transmission))
    provider_transmission = check(
        "production_provider_external_transmission",
        "passed",
        "the maintained production-provider qualification requires one bounded source transmission",
        transmission=PROVIDER_EXTERNAL_TRANSMISSION,
    )
    checks.append(overrides.get(provider_transmission["name"], provider_transmission))

    authorized = authorization_assertion == AUTHORIZATION_ASSERTION
    authorization = check(
        "operator_external_transmission_authorization",
        "passed" if authorized else "authorization_blocked",
        "the current invocation carries the exact bounded V11 authorization assertion"
        if authorized
        else "the current invocation lacks the exact bounded V11 authorization assertion",
        authorized=authorized,
        required_assertion=AUTHORIZATION_ASSERTION,
    )
    checks.append(overrides.get(authorization["name"], authorization))

    provider_authorized = provider_authorization_assertion == PROVIDER_AUTHORIZATION_ASSERTION
    provider_authorization = check(
        "operator_provider_source_transmission_authorization",
        "passed" if provider_authorized else "authorization_blocked",
        "the current invocation carries the exact bounded provider-source authorization assertion"
        if provider_authorized
        else "the current invocation lacks the exact bounded provider-source authorization assertion",
        authorized=provider_authorized,
        required_assertion=PROVIDER_AUTHORIZATION_ASSERTION,
        distinct_from_v11=True,
    )
    checks.append(overrides.get(provider_authorization["name"], provider_authorization))
    model_available = isinstance(provider_model, str) and bool(provider_model.strip())
    provider_model_check = check(
        "provider_qualification_model",
        "passed" if model_available else "environment_blocked",
        "the exact provider qualification model is configured"
        if model_available
        else "the provider qualification requires an exact model name",
        model=provider_model,
    )
    checks.append(overrides.get(provider_model_check["name"], provider_model_check))

    preflight_blockers = [value['name'] for value in checks if value['status'] != 'passed']
    preflight_eligible = not preflight_blockers
    support_stopped = False
    for name, argv in support_commands(runner_path):
        if not preflight_eligible or not run_support or support_stopped:
            reason = ("prior_support_stopped" if support_stopped else
                      "cheap_preflight_blocked" if preflight_blockers else "diagnostic_preflight_only")
            support = check(name, "not_run", "support command intentionally not started",
                            reason=reason, blocking_checks=preflight_blockers, argv=list(argv))
        else:
            support = overrides.get(name)
            if support is None:
                directory = artifact_root / name.replace('_', '-')
                result = command_runner(directory, argv)
                support_stopped = gate_evidence.command_stopped(result)
                support = command_check(name, result, f"{name.replace('_', ' ')} completed")
                support['details']['artifact_directory'] = str(directory)
        checks.append(support)

    statuses = {value["status"] for value in checks}
    eligible = run_support and statuses == {"passed"}
    classification = None
    if not preflight_eligible or (run_support and not eligible):
        classification = (
            "authorization_blocked"
            if "authorization_blocked" in statuses
            else "environment_blocked"
            if "environment_blocked" in statuses
            else "validation_failed"
        )
    return {
        "kind": "validation_admission_result",
        "status": "eligible" if eligible else "preflight_passed" if preflight_eligible and not run_support else "blocked",
        "purpose": "authoritative_gate_admission" if run_support else "diagnostic_preflight",
        "preflight_eligible": preflight_eligible,
        "support_command_count": sum(value["status"] != "not_run" for value in checks if value["name"] in {name for name, _ in support_commands(runner_path)}),
        "eligible": eligible,
        "blocking_classification": classification,
        "candidate_head": candidate_head,
        "checks": checks,
        "required_fixture_identities": identities,
        "execution_environment": environment_evidence or execution_environment(),
        "dependency_snapshot": dependency_evidence or dependency_snapshot(candidate_head),
        "gate_configuration": gate_configuration(
            authorization_assertion=authorization_assertion,
            provider_authorization_assertion=provider_authorization_assertion,
            provider_model=provider_model,
            external_network=external_network,
        ),
        "external_transmission": EXTERNAL_TRANSMISSION,
        "provider_external_transmission": PROVIDER_EXTERNAL_TRANSMISSION,
        "final_command_count": 0,
        "official_v11_command_count": 0,
        "provider_live_qualification_command_count": 0,
    }


def contract_execution_check(summary: dict[str, Any]) -> Check:
    """Consume only the freshly returned, gate-owned Final metadata/test leaves."""
    name = "contract_coverage_execution"
    try:
        spec = importlib.util.spec_from_file_location("gate_contract_coverage", CONTRACT_COVERAGE)
        assert spec is not None and spec.loader is not None
        coverage = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(coverage)
        mapping = json.loads(coverage.DEFAULT_MAPPING.read_text(encoding="utf-8"))
        metadata = gate_evidence.decode_json_object(gate_evidence.read_bound_stream(summary['commands'][0], "stdout"))
        coverage.validate_workspace_targets(mapping, metadata)
        output = gate_evidence.read_bound_stream(summary['commands'][3], "stdout").decode("utf-8")
        evidence = coverage.validate_execution(mapping, output)
    except (AssertionError, OSError, KeyError, IndexError, TypeError, ValueError) as error:
        return check(name, "failed", "mapped tests lack exact-candidate Final execution evidence",
                     error_type=type(error).__name__)
    return check(name, "passed", "mapped tests passed in the exact-candidate Final workspace suite", **evidence)


def final_summary_view(summary: dict[str, Any], result_error: str | None = None) -> dict[str, Any]:
    commands = summary.get("commands") if isinstance(summary.get("commands"), list) else []
    if not summary:
        return {
            "status": "failed" if result_error else "not_run",
            **({"result_error": result_error} if result_error else {}),
            "command_count": 0,
            "failure_count": 0,
            "commands": [],
        }
    return {
        "status": "failed" if result_error and summary.get("outcome") != "interrupted" else summary["outcome"],
        **({"result_error": result_error} if result_error else {}),
        "command_count": summary.get("command_count", 0),
        "failure_count": summary.get("failure_count"),
        **{key: summary[key] for key in ("stop_cause", "unstarted_commands") if key in summary},
        "commands": [
            {
                "name": FINAL_COMMAND_LABELS[index] if index < len(FINAL_COMMAND_LABELS) else f"command_{index + 1}",
                "argv": value.get("argv") if isinstance(value.get("argv"), list) else None,
                "outcome": value.get("outcome"),
                "exit_code": value.get("exit_code"),
                **({"wrapper_exit_code": value["wrapper_exit_code"]} if "wrapper_exit_code" in value else {}),
                "termination": value.get("termination"),
                **({"stop_cause": value["stop_cause"]} if value.get("stop_cause") is not None else {}),
                **({"cleanup": value["cleanup"]} if value.get("cleanup") is not None else {}),
                "spawn_error": value.get("spawn_error") is not None,
                "duration_ms": value.get("duration_ms"),
                "streams": value.get("streams"),
            }
            for index, value in enumerate(commands)
        ],
    }


exact_final_passed = final_evidence.exact_final_passed


def valid_v11_result(result: Any, run_root: Path, expected_model: str | None) -> bool:
    if not isinstance(result, dict):
        return False
    try:
        v11_evidence.validate_result(result, run_root=run_root, expected_model=expected_model)
    except (AssertionError, KeyError, TypeError, ValueError, AttributeError, OverflowError, RecursionError):
        return False
    return True


def v11_passed(result: Any, run_root: Path, expected_model: str | None) -> bool:
    return valid_v11_result(result, run_root, expected_model) and result["phase_8_ready"] is True


def read_v11_result(run_root: Path, expected_model: str | None) -> tuple[dict | None, str | None, str | None]:
    """Read, hash and validate the same saved bytes before projecting a capsule."""
    # Official full results retain raw lifecycle and graph observations.
    artifact = gate_evidence.read_artifact(run_root / "result.json", 512 * 1024 * 1024)
    if artifact.error is None and (artifact.value.get("qualification") is None
            or not valid_v11_result(artifact.value, run_root, expected_model)):
        return gate_evidence.ArtifactResult(None, artifact.sha256, "invalid_result")
    return artifact


def provider_qualification_passed(
    evidence: dict[str, Any] | None,
    candidate_head: str,
    expected_model: str | None,
) -> bool:
    if not isinstance(evidence, dict):
        return False
    authorization = evidence.get("authorization")
    provider = evidence.get("provider")
    fixture = evidence.get("fixture")
    success = evidence.get("success")
    degradation = evidence.get("degradation")
    retained = evidence.get("retained_evidence")
    return bool(
        evidence.get("schema_version") == 1
        and evidence.get("qualification_id") == "background-provider-openai-codex-v1"
        and evidence.get("production_head") == candidate_head
        and isinstance(authorization, dict)
        and authorization.get("assertion_id") == PROVIDER_AUTHORIZATION_ASSERTION
        and authorization.get("distinct_from_v11") is True
        and isinstance(provider, dict)
        and provider.get("identity") == "openai-codex"
        and isinstance(expected_model, str)
        and bool(expected_model.strip())
        and provider.get("model") == expected_model
        and isinstance(fixture, dict)
        and fixture.get("id") == "background-provider-bounded-rust-v1"
        and fixture.get("source_locator") == "src/lib.rs"
        and fixture.get("source_count") == 1
        and isinstance(fixture.get("transmitted_bytes"), int)
        and 0 < fixture["transmitted_bytes"] <= 4096
        and isinstance(success, dict)
        and success.get("guarded_outcome") == "dispatched_and_completed"
        and success.get("provider_request_outcome") == "completed"
        and success.get("transmission_outcome") == "transmitted"
        and isinstance(success.get("semantic_annotation_count"), int)
        and success["semantic_annotation_count"] > 0
        and success.get("annotation_provenance_complete") is True
        and isinstance(degradation, dict)
        and degradation.get("guarded_confirmation_consumed") is True
        and degradation.get("provider_request_outcome") == "provider_unavailable"
        and degradation.get("transmission_outcome") == "not_transmitted"
        and degradation.get("local_canonical_continuity") is True
        and isinstance(retained, dict)
        and set(retained) == {"source_body", "provider_response_body", "credential"}
        and all(value is False for value in retained.values())
    )


def authenticated_outcomes(result: dict[str, Any] | None) -> list[dict[str, Any]]:
    if not result:
        return []
    outcomes = []
    for repository in result.get("repositories", []):
        target = repository.get("class")
        if target not in EXTERNAL_TRANSMISSION["scope"]:
            continue
        authenticated = (
            repository.get("steps", {})
            .get("codex_mcp_connection", {})
            .get("evidence", {})
            .get("authenticated", {})
        )
        outcomes.append({
            "target": target,
            "project_id": repository.get("project_id"),
            "status": authenticated.get("status", "unavailable"),
            "classification": authenticated.get("status", "unavailable"),
        })
    return outcomes


def revisit_evidence_view(
    result: dict[str, Any] | None,
) -> tuple[str, list[str] | None, dict[str, Any] | None, bool]:
    if not result:
        return "not_run", None, None, False
    assessment = result.get("decision_revisit_trigger_assessment")
    triggers = result.get("active_decision_revisit_triggers")
    raw_source = result.get("decision_revisit_trigger_source")
    if not isinstance(raw_source, dict):
        return assessment if isinstance(assessment, str) else "invalid", None, None, False
    source = {
        "kind": raw_source.get("kind"),
        "path": raw_source.get("path"),
        "content_sha256": raw_source.get("content_sha256"),
        "assessed_decision_ids": raw_source.get("assessed_decision_ids"),
        "assessed_decision_count": raw_source.get("assessed_decision_count"),
    }
    assessed_ids = source["assessed_decision_ids"]
    source_valid = (
        source["kind"] == "accepted_decision_register"
        and source["path"] == "rebuild/docs/design/open-decisions.md"
        and isinstance(source["content_sha256"], str)
        and re.fullmatch(r"[0-9a-f]{64}", source["content_sha256"]) is not None
        and isinstance(assessed_ids, list)
        and bool(assessed_ids)
        and all(isinstance(value, str) and re.fullmatch(r"Q[0-9]+(?:-[A-Z])?", value) for value in assessed_ids)
        and len(assessed_ids) == len(set(assessed_ids))
        and source["assessed_decision_count"] == len(assessed_ids)
    )
    triggers_valid = (
        isinstance(triggers, list)
        and all(isinstance(value, str) and value in assessed_ids for value in triggers)
        and len(triggers) == len(set(triggers))
    ) if isinstance(assessed_ids, list) else False
    completed = (
        assessment == "reported_by_official_v11" and source_valid and triggers_valid
    )
    if completed:
        return assessment, list(triggers), source, True
    if assessment == "official_v11_assessment_failed" and triggers is None:
        return assessment, None, source, False
    return assessment if isinstance(assessment, str) else "invalid", None, source, False


def make_capsule(
    *,
    admission: dict[str, Any],
    candidate_head: str | None,
    blocking_classification: str | None,
    final_summary: dict[str, Any] | None = None,
    final_summary_hash: str | None = None,
    final_result_error: str | None = None,
    gate_invocation: str | None = None,
    dogfood_rehearsal: dict[str, Any] | None = None,
    provider_stage: dict[str, Any] | None = None,
    preflight_stage: dict[str, Any] | None = None,
    v11_result: dict[str, Any] | None = None,
    v11_result_hash: str | None = None,
    v11_result_error: str | None = None,
    v11_stage: dict[str, Any] | None = None,
    credential_audit: dict[str, Any] | None = None,
    pre_final_check: Check | None = None,
    contract_execution: Check | None = None,
) -> dict[str, Any]:
    final_view = final_summary_view(final_summary or {}, final_result_error)
    v11_stage = v11_stage or {"status": "not_run"}
    provider_stage = provider_stage or {"status": "not_run", "evidence": None, "evidence_sha256": None}
    counts = v11_result.get("counts", {}) if v11_result else {}
    revisit_assessment, revisit_triggers, revisit_source, revisit_completed = (
        revisit_evidence_view(v11_result)
    )
    capsule = {
        "kind": "validation_handoff_capsule",
        "gate_invocation": gate_invocation,
        "validated_candidate_head": candidate_head,
        "admission_status": admission.get("status"),
        "blocking_classification": blocking_classification,
        "admission_checks": [
            {
                "name": value.get("name"),
                "status": value.get("status"),
                **({"not_run_reason": value.get("details", {}).get("reason"),
                    "blocking_checks": value.get("details", {}).get("blocking_checks", [])}
                   if value.get("status") == "not_run" else {}),
            }
            for value in admission.get("checks", [])
            if isinstance(value, dict)
        ],
        "pre_final_candidate_check": pre_final_check,
        "execution_environment": admission.get("execution_environment", {}),
        "dependency_snapshot": admission.get("dependency_snapshot", {}),
        "gate_configuration": dict(admission.get("gate_configuration", {})),
        "final_aggregate": final_view,
        "contract_coverage_execution": contract_execution or check(
            "contract_coverage_execution", "not_run", "Final workspace test execution has not qualified"),
        "final_summary_sha256": final_summary_hash,
        "dogfood_rehearsal": dogfood_rehearsal or REHEARSAL["not_run_stage"](),
        "live_provider_qualification": provider_stage,
        "preflight": preflight_stage or {"status": "not_run"},
        "official_v11": {
            **v11_stage,
            **({"result_error": v11_result_error} if v11_result_error else {}),
            "result_sha256": v11_result_hash,
            "qualification": gate_evidence.v11_qualification_view(v11_result.get("qualification"),
                candidate_head, v11_result.get("final_gate_artifact")) if v11_result else None,
            "schema_version": v11_result.get("schema_version") if v11_result else None,
            "technical_contract": v11_result.get("technical_contract") if v11_result else None,
            "workload_identity": v11_result.get("workload_identity") if v11_result else None,
            "required_by_target": v11_result.get("required_by_target", {}) if v11_result else {},
            "required_step_count": sum(counts.values()) if counts else 0,
            "status_counts": counts,
            "multi_work_continuity": (
                v11_result["repositories"][0]["steps"]["multi_work_continuity"]
                .get("evidence", {}).get("proof")
                if v11_result and v11_result.get("repositories")
                and v11_result["repositories"][0].get("class") == "volicord"
                and "multi_work_continuity" in v11_result["repositories"][0].get("steps", {})
                else None
            ),
            "phase_8_ready": v11_stage["status"] == "passed",
            "performance": v11_result.get("performance") if v11_result else None,
        },
        "required_identities": {
            "candidate_head": candidate_head,
            "fixtures": admission.get("required_fixture_identities", []),
        },
        "credential_retention_audit": credential_audit or gate_evidence.audit_view(None),
        "authenticated_codex_outcomes": authenticated_outcomes(v11_result),
        "active_decision_revisit_triggers": revisit_triggers,
        "decision_revisit_trigger_assessment": revisit_assessment,
        "decision_revisit_trigger_source": revisit_source,
        "evidence_archive": {
            "status": "not_run",
            "prerequisites_passed": False,
            "candidate_head": candidate_head,
            "filename": None,
            "sha256": None,
            "size_bytes": None,
            "member_count": None,
            "verification_status": "not_run",
        },
        "phase_8_ready": bool(
            v11_stage["status"] == "passed"
            and revisit_completed
            and revisit_triggers == []
            and credential_audit
            and credential_audit.get("status") == "passed"
            and dogfood_rehearsal is not None
            and dogfood_rehearsal.get("status") == "passed"
            and provider_stage["status"] == "passed"
            and blocking_classification is None
        ),
    }
    capsule["gate_configuration"]["same_session_artifact_flow"] = gate_evidence.same_session_artifact_flow(capsule)
    if capsule['phase_8_ready']:
        try:
            REHEARSAL['validate_stage'](capsule)
        except (ValueError, TypeError, KeyError, AttributeError):
            capsule['phase_8_ready'] = False
            capsule['blocking_classification'] = 'dogfood_rehearsal_failed'
    return capsule


def stage_evidence_archive(capsule: dict[str, Any]) -> dict[str, Any]:
    staged = copy.deepcopy(capsule)
    prerequisites_passed = staged.get("phase_8_ready") is True and REHEARSAL["validate_stage"](staged)
    staged["evidence_archive"] = {
        "status": "pending",
        "prerequisites_passed": prerequisites_passed,
        "candidate_head": staged.get("validated_candidate_head"),
        "filename": None,
        "sha256": None,
        "size_bytes": None,
        "member_count": None,
        "verification_status": "not_run",
    }
    if prerequisites_passed:
        staged["blocking_classification"] = "evidence_archive_pending"
    staged["phase_8_ready"] = False
    return staged


def complete_evidence_archive(
    capsule: dict[str, Any],
    archive_identity: dict[str, Any],
    verification: dict[str, Any],
) -> dict[str, Any]:
    completed = copy.deepcopy(capsule)
    evidence = completed.get("evidence_archive", {})
    candidate_head = completed.get("validated_candidate_head")
    if (
        evidence.get("status") != "pending"
        or archive_identity.get("candidate_head") != candidate_head
        or verification.get("candidate_head") != candidate_head
        or verification.get("status") != "passed"
        or archive_identity.get("sha256") != verification.get("archive_sha256")
    ):
        raise ValueError("evidence archive completion identities are inconsistent")
    prerequisites_passed = evidence.get("prerequisites_passed") is True
    if prerequisites_passed and not REHEARSAL["validate_stage"](completed):
        raise ValueError("archive readiness requires passed rehearsal")
    completed["evidence_archive"] = {
        "status": "verified",
        "prerequisites_passed": prerequisites_passed,
        "candidate_head": candidate_head,
        "filename": Path(str(archive_identity["path"])).name,
        "sha256": archive_identity.get("sha256"),
        "size_bytes": archive_identity.get("size_bytes"),
        "member_count": archive_identity.get("member_count"),
        "verification_status": "passed",
    }
    if prerequisites_passed:
        completed["blocking_classification"] = None
        completed["phase_8_ready"] = True
    return completed


def fail_evidence_archive(capsule: dict[str, Any], stage: str) -> dict[str, Any]:
    if stage not in {"creation", "verification"}:
        raise ValueError("unknown evidence archive failure stage")
    failed = copy.deepcopy(capsule)
    evidence = failed.get("evidence_archive", {})
    prerequisites_passed = evidence.get("prerequisites_passed") is True
    failed["evidence_archive"] = {
        **evidence,
        "status": f"{stage}_failed",
        "verification_status": "failed" if stage == "verification" else "not_run",
    }
    if prerequisites_passed:
        failed["blocking_classification"] = f"evidence_archive_{stage}_failed"
    failed["phase_8_ready"] = False
    return failed


def run_json_command(
    command_runner: CommandRunner,
    directory: Path,
    argv: Sequence[str],
) -> tuple[dict[str, Any] | None, dict[str, Any]]:
    execution = command_runner(directory, argv)
    return read_execution_json(execution), execution


def read_execution_json(execution: dict[str, Any]) -> dict[str, Any] | None:
    try:
        return gate_evidence.decode_json_object(gate_evidence.read_bound_stream(execution, "stdout"))
    except (OSError, ValueError):
        return None


def orchestrate(
    *,
    gate_directory: Path,
    admission: dict[str, Any],
    final_commands: Sequence[Sequence[str]],
    final_owner: Callable[[], tuple[dict[str, Any], Path]],
    verify_final_owner: Callable[[Path, str], None],
    final_binding_owner: Callable[[str, Path, str], None] | None = None,
    rehearsal_owner: Callable[[str, Path], tuple[dict[str, Any], Path]],
    provider_owner: Callable[[str], tuple[dict[str, Any] | None, dict[str, Any], Path]],
    preflight_owner: Callable[[str, Path], tuple[dict[str, Any] | None, dict[str, Any]]],
    v11_owner: Callable[[str, Path, Path], dict[str, Any]],
    audit_owner: Callable[[Path], tuple[dict[str, Any] | None, dict[str, Any]]],
    pre_final_check_owner: Callable[[str], Check] = pre_final_repository_check,
    candidate_check_owner: Callable[[str], Check] = pre_final_repository_check,
    contract_execution_owner: Callable[[dict[str, Any]], Check] = contract_execution_check,
    progress: Callable[[str, dict[str, int]], None] | None = None,
) -> tuple[dict[str, Any], dict[str, int]]:
    rehearsal = REHEARSAL["not_run_stage"]()
    provider_stage = None
    continuity_checks = []

    def capsule_with_rehearsal(**evidence):
        capsule = make_capsule(gate_invocation=gate_directory.name, dogfood_rehearsal=rehearsal,
                               provider_stage=provider_stage, **evidence)
        capsule["candidate_continuity_checks"] = list(continuity_checks)
        return capsule

    def continuity(boundary):
        observed = candidate_check_owner(admission["candidate_head"])
        continuity_checks.append({"boundary": boundary, **observed})
        return observed.get("status") == "passed"

    def candidate_failure(**evidence):
        capsule = capsule_with_rehearsal(
            admission=admission, candidate_head=admission["candidate_head"],
            blocking_classification="candidate_changed_during_qualification", **evidence)
        return capsule, counts

    def observed_final_use(state):
        return gate_evidence.qualification_final_use(
            state, candidate_head, str(final_path.resolve()), gate_directory.name, final_hash)

    counts = {"final": 0, "dogfood_rehearsal": 0, "provider_live_qualification": 0, "preflight": 0, "official_v11": 0, "credential_audit": 0}
    def enter(phase):
        if progress is not None:
            progress(phase, counts)

    enter("pre_final")
    candidate_head = admission.get("candidate_head")
    if not admission.get("eligible"):
        capsule = capsule_with_rehearsal(
            admission=admission,
            candidate_head=candidate_head,
            blocking_classification=admission.get("blocking_classification"),
        )
        return capsule, counts

    if not isinstance(candidate_head, str) or not candidate_head:
        return capsule_with_rehearsal(
            admission=admission,
            candidate_head=None,
            blocking_classification="candidate_state_unavailable",
        ), counts

    pre_final = pre_final_check_owner(candidate_head)
    if pre_final.get("status") != "passed":
        details = pre_final.get("details", {})
        blocking = (
            "candidate_changed"
            if details.get("head_unchanged") is False
            else "candidate_worktree_dirty"
            if details.get("dirty_entry_count")
            else "candidate_state_unavailable"
        )
        return capsule_with_rehearsal(
            admission=admission,
            candidate_head=candidate_head,
            blocking_classification=blocking,
            pre_final_check=pre_final,
        ), counts

    counts["final"] += 1
    try:
        reported_final, final_path = final_owner()
    except gate_evidence.SummaryWriteError as error:
        return capsule_with_rehearsal(
            admission=admission, candidate_head=candidate_head, blocking_classification="final_failed",
            final_summary=error.summary, final_result_error=error.result_error,
            pre_final_check=pre_final,
        ), counts
    enter("final_assessment")
    final_summary, final_hash, final_error = gate_evidence.read_artifact(final_path)
    if final_error is None and final_summary != reported_final:
        final_error = "result_mismatch"
    elif final_error is None and not final_evidence.valid_final_progress(final_summary, final_commands):
        final_error = "invalid_result"
    if final_error is not None:
        return capsule_with_rehearsal(
            admission=admission, candidate_head=candidate_head, blocking_classification="final_failed",
            final_summary_hash=final_hash, final_result_error=final_error,
            pre_final_check=pre_final,
        ), counts
    if not exact_final_passed(final_summary, final_commands):
        return capsule_with_rehearsal(
            admission=admission,
            candidate_head=candidate_head,
            blocking_classification="final_failed",
            final_summary=final_summary,
            final_summary_hash=final_hash,
            pre_final_check=pre_final,
        ), counts

    if not continuity("after_final"):
        return candidate_failure(final_summary=final_summary, final_summary_hash=final_hash,
                                 pre_final_check=pre_final)

    contract_execution = contract_execution_owner(final_summary)
    if contract_execution.get("status") != "passed":
        return capsule_with_rehearsal(
            admission=admission, candidate_head=candidate_head,
            blocking_classification="contract_coverage_execution_failed",
            final_summary=final_summary, final_summary_hash=final_hash,
            pre_final_check=pre_final,
            contract_execution=contract_execution,
        ), counts

    try:
        verify_final_owner(final_path, final_hash)
        if final_binding_owner is not None:
            final_binding_owner(candidate_head, final_path, final_hash)
    except (OSError, ValueError):
        return capsule_with_rehearsal(
            admission=admission, candidate_head=candidate_head, blocking_classification="final_failed",
            final_summary_hash=final_hash, final_result_error="binding_failed",
            pre_final_check=pre_final,
        ), counts

    counts["dogfood_rehearsal"] += 1
    execution, result_path = rehearsal_owner(candidate_head, final_path)
    enter("rehearsal_assessment")
    rehearsal = REHEARSAL["stage_evidence"](execution, result_path, candidate_head,
        final_hash, gate_directory.name, admission["dependency_snapshot"]["dogfood_rehearsal"])
    if rehearsal["status"] != "passed":
        return capsule_with_rehearsal(admission=admission, candidate_head=candidate_head,
            blocking_classification="dogfood_rehearsal_" + rehearsal["status"],
            final_summary=final_summary, final_summary_hash=final_hash,
            pre_final_check=pre_final,
            contract_execution=contract_execution), counts

    if not continuity("after_rehearsal"):
        return candidate_failure(final_summary=final_summary, final_summary_hash=final_hash,
            pre_final_check=pre_final, contract_execution=contract_execution)

    counts["provider_live_qualification"] += 1
    provider_report, provider_execution, provider_path = provider_owner(candidate_head)
    enter("provider_assessment")
    retained = gate_evidence.read_artifact(provider_path)
    expected_provider_model = admission.get("gate_configuration", {}).get("provider_model")
    reported_passed = provider_qualification_passed(provider_report, candidate_head, expected_provider_model)
    evidence_error = retained.error
    if evidence_error is None:
        try:
            if gate_evidence.evidence_sha256(retained.value) != retained.sha256:
                evidence_error = "invalid_result"
            elif gate_evidence.encoded(provider_report) != gate_evidence.encoded(retained.value):
                evidence_error = "result_mismatch"
        except (ValueError, TypeError, RecursionError):
            evidence_error = "invalid_result"
    provider_accepted = (gate_evidence.command_passed(provider_execution) and evidence_error is None
                         and provider_qualification_passed(retained.value, candidate_head, expected_provider_model))
    provider_stage = {
        **gate_evidence.stage_view(provider_accepted, "passed" if reported_passed else None, provider_execution),
        "evidence_sha256": retained.sha256,
        "evidence": retained.value if provider_accepted else None,
        **({"result_error": evidence_error} if evidence_error else {}),
    }
    if not provider_accepted:
        return capsule_with_rehearsal(
            admission=admission,
            candidate_head=candidate_head,
            blocking_classification="provider_live_qualification_failed",
            final_summary=final_summary,
            final_summary_hash=final_hash,
            contract_execution=contract_execution,
            pre_final_check=pre_final,
        ), counts

    if not continuity("before_v11"):
        return candidate_failure(final_summary=final_summary, final_summary_hash=final_hash,
            pre_final_check=pre_final, contract_execution=contract_execution)

    counts["preflight"] += 1
    preflight, preflight_execution = preflight_owner(candidate_head, final_path)
    enter("preflight_assessment")
    preflight_status = preflight.get("status") if preflight else None
    preflight_status = preflight_status if preflight_status in ("passed", "failed") else None
    streams = preflight_execution.get("streams")
    stdout_identity = streams.get("stdout") if isinstance(streams, dict) else None
    response_retained = preflight_status is not None and gate_evidence.valid_stream_identity(stdout_identity)
    preflight_use = observed_final_use(preflight) if response_retained else None
    preflight_accepted = (gate_evidence.command_passed(preflight_execution) and preflight_use is not None
                          and preflight_status == "passed" and preflight.get("build_source_valid") is True
                          and preflight.get("head") == candidate_head and preflight.get("worktree_clean") is True)
    preflight_stage = {
        **gate_evidence.stage_view(preflight_accepted, preflight_status if response_retained else None, preflight_execution),
        "final_use": preflight_use,
        "stdout_identity": stdout_identity if response_retained else None,
    }
    if not preflight_accepted:
        return capsule_with_rehearsal(
            admission=admission,
            candidate_head=candidate_head,
            blocking_classification="v11_preflight_failed",
            final_summary=final_summary,
            final_summary_hash=final_hash,
            contract_execution=contract_execution,
            preflight_stage=preflight_stage,
            pre_final_check=pre_final,
        ), counts

    output_directory = gate_directory / gate_evidence.OFFICIAL_V11_OUTPUT
    counts["official_v11"] += 1
    v11_execution = v11_owner(candidate_head, final_path, output_directory)
    v11_stopped = gate_evidence.command_stopped(v11_execution)
    if v11_stopped:
        audit_stage = gate_evidence.audit_view(None)
    else:
        counts["credential_audit"] += 1
        audit, audit_execution = audit_owner(output_directory)
        audit_stage = gate_evidence.audit_view(audit, audit_execution)
    enter("v11_assessment")
    v11_result, v11_hash, v11_result_error = read_v11_result(output_directory, expected_provider_model)
    if v11_result is not None:
        qualification = v11_result["qualification"]
        if (v11_result["validated_production_head"] != candidate_head
                or v11_result["final_gate_artifact"] != str(final_path.resolve())
                or qualification["final_sha256"] != final_hash
                or qualification["gate_invocation"] != gate_directory.name):
            v11_result, v11_result_error = None, "invalid_result"
    qualification = v11_result["qualification"] if v11_result is not None else {}
    v11_use = observed_final_use(qualification.get("start")) or observed_final_use(read_execution_json(v11_execution))
    v11_accepted = (
        gate_evidence.command_passed(v11_execution)
        and v11_result is not None and v11_result["phase_8_ready"] is True
        and v11_use is not None
    )
    v11_stage = gate_evidence.stage_view(
        v11_accepted, v11_result["status"] if v11_result is not None else None, v11_execution)
    v11_stage["final_use"] = v11_use
    audit_passed = audit_stage["status"] == "passed"
    blocking = None if v11_accepted and audit_passed else (
        "credential_retention_audit_failed" if not audit_passed and not v11_stopped else "v11_failed"
    )
    candidate_continues = continuity("after_v11_and_audit")
    try:
        verify_final_owner(final_path, final_hash)
        final_unchanged = True
    except (OSError, ValueError):
        final_unchanged = False
        continuity_checks.append({"boundary": "final_artifact_publication",
            **check("final_artifact_continuity", "environment_blocked", "bound Final summary or command evidence changed or disappeared")})
    if not candidate_continues or not final_unchanged:
        blocking = "candidate_changed_during_qualification"
    capsule = capsule_with_rehearsal(
        admission=admission,
        candidate_head=candidate_head,
        blocking_classification=blocking,
        final_summary=final_summary,
        final_summary_hash=final_hash,
        contract_execution=contract_execution,
        v11_result=v11_result,
        v11_result_hash=v11_hash,
        v11_result_error=v11_result_error,
        credential_audit=audit_stage,
        preflight_stage=preflight_stage,
        v11_stage=v11_stage,
        pre_final_check=pre_final,
    )
    return capsule, counts
