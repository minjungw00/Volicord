#!/usr/bin/env python3
"""Validate cross-owner contracts against real product-entrypoint tests."""

from __future__ import annotations

import argparse
import copy
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
import re
import sys
from typing import Any

from gate_evidence import libtest_records, mapped_test_coordinates, validate_workspace_targets


ROOT = Path(__file__).resolve().parents[3]
DEFAULT_MAPPING = Path(__file__).with_name("contract-coverage.json")
ENTRYPOINTS = {"local_operations", "cli", "mcp", "viewer"}


# Only direct integration-test declarations are mapped. This small lexical mask
# removes comments and literals, not Rust semantics; Cargo remains the compiler.
def rust_code(source: str) -> str:
    token = re.compile(r"""//[^\n]*|/\*|(?:b?r)(#*)"|b?"|b?'(?:\\.|[^'\\\n])'""")
    chars = list(source)
    offset = 0
    while match := token.search(source, offset):
        start, end = match.span()
        value = match.group()
        if value == "/*":
            depth = 1
            while depth:
                nested = re.search(r"/\*|\*/", source[end:])
                if nested is None:
                    raise AssertionError("unterminated Rust block comment")
                end += nested.end()
                depth += 1 if nested.group() == "/*" else -1
        elif match.group(1) is not None:
            closing = '"' + match.group(1)
            stop = source.find(closing, end)
            if stop < 0:
                raise AssertionError("unterminated Rust raw string")
            end = stop + len(closing)
        elif value in {'"', 'b"'}:
            closing = re.compile(r'\\.|"').search(source, end)
            while closing is not None and closing.group() != '"':
                closing = re.compile(r'\\.|"').search(source, closing.end())
            if closing is None:
                raise AssertionError("unterminated Rust string")
            end = closing.end()
        chars[start:end] = ['\n' if c == '\n' else ' ' for c in source[start:end]]
        offset = end
    return ''.join(chars)


def executable_test(source: str, name: str) -> bool:
    code = rust_code(source)
    # Reject conditional crate admission. Mapped functions use the maintained
    # plain #[test] shape; cfg_attr, ignore, custom harness attributes and macro
    # declarations are deliberately unsupported rather than guessed executable.
    if re.search(r"#!\s*\[\s*(?:cfg|cfg_attr)\b", code):
        return False
    declarations = list(re.finditer(
        rf"(?P<attrs>(?:#\s*\[[^\[\]]*\]\s*)*)"
        rf"(?:pub(?:\([^)]*\))?\s+)?fn\s+{re.escape(name)}\s*\(\s*\)", code))
    if len(declarations) != 1:
        return False
    declaration = declarations[0]
    attributes = re.findall(r"#\s*\[\s*([^]]*?)\s*\]", declaration['attrs'])
    # Depth across all delimiters also excludes macro token trees and modules.
    prefix = code[:declaration.start()]
    depth = sum(prefix.count(c) for c in '({[') - sum(prefix.count(c) for c in ')}]')
    return depth == 0 and not prefix.rstrip().endswith(']') and attributes == ['test']


def validate_execution(mapping: dict[str, Any], metadata: dict[str, Any], receipts: dict[str, Any],
                       scope: str, context_hash: str, root: Path = ROOT) -> list[dict[str, Any]]:
    """Bind mapped outcomes to the actual binaries executed by the Final Cargo child."""
    from gate_evidence import valid_digest, valid_stream_identity, valid_test_receipt_scope

    if not valid_test_receipt_scope(scope):
        raise ValueError("Final test execution has no receipt scope")
    validate_mapping(mapping, root)
    targets = validate_workspace_targets(mapping, metadata, root)
    source_paths = {str((root / source).resolve()): source for source in targets}
    launches: dict[str, dict] = {}
    finishes: dict[str, dict] = {}
    for entry in receipts.values():
        if entry.get("final_test_scope") != scope:
            continue
        execution_id = entry.get("execution_id")
        kind = entry.get("kind")
        if (kind not in ("execution_started", "execution_finished")
                or not valid_test_receipt_scope(execution_id) or entry.get("context_sha256") != context_hash):
            raise ValueError("invalid scoped Final test receipt")
        observations = launches if kind == "execution_started" else finishes
        if execution_id in observations:
            raise ValueError("duplicate scoped Final test receipt")
        observations[execution_id] = entry
    if not launches or launches.keys() != finishes.keys():
        raise ValueError("Final test execution has missing or interrupted receipts")

    by_source: dict[str, dict[str, Any]] = {}
    for execution_id, launch in launches.items():
        end = finishes[execution_id]
        binary = launch["binary"]
        if (end["binary"] != binary or type(end["exit_code"]) is not int or end["exit_code"] != 0
                or not valid_digest(binary.get("sha256")) or not valid_stream_identity(end.get("test_stdout"))):
            raise ValueError("Final test runner did not complete the same binary successfully")
        compiled_sources = set()
        for reference in launch["compiler_receipts"]:
            compiled = receipts.get(reference)
            if (not compiled or compiled.get("kind") != "compiler"
                    or compiled.get("context_sha256") != context_hash
                    or type(compiled.get("exit_code")) is not int or compiled["exit_code"] != 0
                    or binary not in compiled["outputs"]):
                raise ValueError("Final test runner has unbound compiler evidence")
            if "--test" in compiled["argv"]:
                compiled_sources.update(item["path"] for item in compiled["inputs"] if item["path"] in source_paths)
        for source_path in compiled_sources:
            source = source_paths[source_path]
            if source in by_source or len(compiled_sources) != 1:
                raise ValueError(f"mapped source {source} has ambiguous Final executable evidence")
            by_source[source] = end

    executions = {}
    for source, name in mapped_test_coordinates(mapping):
        end = by_source.get(source)
        if not end or [outcome for observed, outcome in end["test_results"] if observed == name] != ["ok"]:
            raise ValueError(f"mapped test {source}:{name} lacks one successful Final target execution")
        package, target = targets[source]
        execution = executions.setdefault(source, {
            "source": source, "package": package, "target": target, "execution_id": end["execution_id"],
            "receipt_scope": scope, "binary_sha256": end["binary"]["sha256"], "exit_code": end["exit_code"],
            "test_stdout": end["test_stdout"], "test_results": [],
        })
        execution["test_results"].append([name, "ok"])
    return list(executions.values())


def validate_mapping(mapping: dict[str, Any], root: Path = ROOT) -> None:
    if mapping.get("execution_owner") != "exact_candidate_final_workspace_tests":
        raise AssertionError("contract coverage must name the exact-candidate Final workspace execution owner")
    if mapping.get("schema_version") != 1:
        raise AssertionError("contract coverage schema_version must be 1")
    contracts = mapping.get("contracts")
    if not isinstance(contracts, list) or not contracts:
        raise AssertionError("contract coverage must contain contracts")
    identifiers: set[str] = set()
    for contract in contracts:
        identifier = contract.get("id")
        if not isinstance(identifier, str) or not identifier or identifier in identifiers:
            raise AssertionError("contract coverage IDs must be unique non-empty strings")
        identifiers.add(identifier)
        owners = contract.get("owners")
        if not isinstance(owners, list) or len(set(owners)) < 2:
            raise AssertionError(f"cross-owner contract {identifier} must name at least two owners")
        if contract.get("requires_product_entrypoint") is not True:
            raise AssertionError(f"cross-owner contract {identifier} must require product entrypoints")
        required = contract.get("required_entrypoints")
        if (
            not isinstance(required, list)
            or not required
            or len(required) != len(set(required))
            or not set(required) <= ENTRYPOINTS
        ):
            raise AssertionError(f"contract {identifier} has invalid required product entrypoints")
        evidence = contract.get("evidence")
        if not isinstance(evidence, list) or not evidence:
            raise AssertionError(f"contract {identifier} has no evidence")
        covered: set[str] = set()
        for item in evidence:
            if (
                not isinstance(item, list)
                or len(item) != 3
                or not all(isinstance(value, str) and value for value in item)
            ):
                raise AssertionError(f"contract {identifier} has malformed evidence")
            entrypoint, relative, test_name = item
            if entrypoint not in ENTRYPOINTS:
                raise AssertionError(
                    f"contract {identifier} uses internal-only evidence instead of a product entrypoint"
                )
            path = root / relative
            if not path.is_file() or not path.resolve().is_relative_to((root / "rebuild/crates").resolve()):
                raise AssertionError(f"contract {identifier} references invalid Production test source")
            source = path.read_text(encoding="utf-8")
            if path.suffix != '.rs' or path.parent.name != 'tests':
                raise AssertionError("mapped evidence must be a direct Rust integration-test source")
            if not executable_test(source, test_name):
                raise AssertionError(f"contract {identifier} references non-executable or ignored test {test_name}")
            covered.add(entrypoint)
        missing = set(required) - covered
        if missing:
            raise AssertionError(
                f"contract {identifier} lacks required product entrypoint coverage: {sorted(missing)}"
            )


def validate_forgetting_observation(value: dict[str, Any]) -> None:
    if value.get("state") != "completed":
        raise AssertionError("forgetting did not reach completed")
    for field in (
        "canonical_absent",
        "related_candidate_absent",
        "related_derived_absent",
        "unrelated_candidate_present",
        "unrelated_derived_present",
        "candidate_cleanup_completed",
        "managed_derived_cleanup_completed",
        "residue_verified",
    ):
        if value.get(field) is not True:
            raise AssertionError(f"forgetting acceptance lacks {field}")


def validate_candidate_failure_observation(value: dict[str, Any]) -> None:
    if value.get("projection_health") not in {"degraded", "failed", "partial"}:
        raise AssertionError("Candidate dependency failure was coerced to healthy success")
    if value.get("candidate_dependency") not in {
        "unavailable",
        "unsupported",
        "corrupt",
        "repair_required",
        "failed",
    }:
        raise AssertionError("Candidate dependency root cause was not preserved")
    if value.get("issue_scope") != "candidate_inspection":
        raise AssertionError("Candidate dependency failure lacks affected scope")


def validate_provider_failure_observation(value: dict[str, Any]) -> None:
    if value.get("configured") is not True:
        raise AssertionError("provider failure observation lacks configured transport")
    if value.get("transport_available") is not False:
        raise AssertionError("provider failure observation did not exercise unavailable transport")
    if value.get("outcome") != "provider_unavailable":
        raise AssertionError("configured unavailable transport lost its truthful outcome")
    if value.get("transmitted") is not False:
        raise AssertionError("unavailable provider observation claimed transmission")
    if value.get("commercial_semantic_provider_success") is not False:
        raise AssertionError("unavailable configured transport was reported as provider success")


def expect_rejected(action, message: str) -> None:
    try:
        action()
    except (AssertionError, ValueError):
        return
    raise AssertionError(message)


def actual_cargo_execution_controls(mapping, root, mapped_source):
    import build_boundary
    import process_capture
    from execution_evidence import cooperative_cleanup
    from gate_evidence import read_artifact

    crate = mapped_source.parent.parent
    (crate / "src").mkdir()
    (crate / "src/lib.rs").write_text("")
    (mapped_source.parent / "other.rs").write_text('''#[test]
fn mapped_test() {
    if std::env::var_os("VOLICORD_COVERAGE_INTERRUPT_TEST").is_some() {
        println!("test-started-before-interruption");
        std::thread::sleep(std::time::Duration::from_secs(60));
    }
    if std::env::var_os("VOLICORD_COVERAGE_DESCENDANT_TEST").is_some() {
        assert!(std::process::Command::new("sh").args(["-c", "sleep 15 &"]).status().unwrap().success());
        println!("test-finished-with-inherited-stdout");
    }
}
''')
    (crate / "Cargo.toml").write_text('[package]\nname = "coverage-fixture"\nversion = "0.1.0"\nedition = "2021"\n')
    crate_path = crate.relative_to(root / "rebuild").as_posix()
    (root / "rebuild/Cargo.toml").write_text(f'[workspace]\nmembers = ["{crate_path}"]\nresolver = "2"\n')
    (root / ".gitignore").write_text("/rebuild/.local/\n")
    tools = root / "rebuild/validation/shared"
    tools.mkdir(parents=True)
    for name in ("build_boundary.py", "candidate_repository.py", "contract_coverage.py",
                 "gate_evidence.py", "process_capture.py", "execution_evidence.py", "final_commands.py"):
        shutil.copy2(Path(__file__).with_name(name), tools / name)
    (tools / "contract-coverage.json").write_text(json.dumps(mapping))
    runner = root / "rebuild/scripts/validate"
    runner.parent.mkdir()
    shutil.copy2(ROOT / "rebuild/scripts/validate", runner)
    env = build_boundary.inherited_environment(os.environ) | {"PYTHONDONTWRITEBYTECODE": "1"}
    cargo_args = ["--offline", "--manifest-path", "rebuild/Cargo.toml"]
    subprocess.run(["cargo", "generate-lockfile", *cargo_args], cwd=root, env=env, check=True, capture_output=True)
    subprocess.run(["cargo", "fmt", "--all", "--manifest-path", "rebuild/Cargo.toml"],
                   cwd=root, env=env, check=True, capture_output=True)
    subprocess.run(["git", "init", "--quiet"], cwd=root, check=True)
    subprocess.run(["git", "add", "--all"], cwd=root, check=True)
    subprocess.run(["git", "-c", "user.name=Validation", "-c", "user.email=validation@example.invalid",
                    "commit", "--quiet", "-m", "mapped test controls"], cwd=root, check=True)
    env = build_boundary.prepare(root, root / "rebuild/.local/build", env)
    context = build_boundary.read_context(env)
    context_hash = env[build_boundary.CONTEXT_HASH]
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", *cargo_args, "--no-deps", "--format-version", "1"], cwd=root, env=env))
    controls = [("evidence", "1" * 32), ("other", "2" * 32)]
    for name, scope in controls:
        cargo = subprocess.run(["cargo", "test", *cargo_args, "--test", name], cwd=root,
                               env=env | {build_boundary.FINAL_TEST_SCOPE: scope}, capture_output=True, text=True)
        assert cargo.returncode == 0, cargo.stderr
        assert ["mapped_test", "ok"] in libtest_records(cargo.stdout)
    aggregate = subprocess.run([sys.executable, "-B", "-c",
        "import runpy,sys; v=runpy.run_path(sys.argv[1]); "
        "s,d=v['run_aggregate']('final',v['FINAL_COMMANDS']); "
        "print(d/'summary.json')", str(runner)], cwd=root, env=env,
        capture_output=True, text=True)
    assert aggregate.returncode == 0, (aggregate.stdout, aggregate.stderr)
    summary = json.loads(Path(aggregate.stdout.strip()).read_bytes())
    assert summary["outcome"] == "succeeded", [(leaf["argv"], Path(leaf["stderr"]).read_text())
        for leaf in summary["commands"] if leaf["outcome"] != "succeeded"]
    interrupted_scope = "4" * 32
    with tempfile.TemporaryFile() as stdout, tempfile.TemporaryFile() as stderr:
        interrupted = process_capture.capture_command(
            ["cargo", "test", *cargo_args, "--test", "other", "--", "--nocapture"], cwd=root,
            env=env | {build_boundary.FINAL_TEST_SCOPE: interrupted_scope, "VOLICORD_COVERAGE_INTERRUPT_TEST": "1"},
            stdout=stdout, stderr=stderr, timeout=3, cleanup_grace_seconds=0.5,
            interruption=process_capture.Interruption())
        assert interrupted.timed_out and interrupted.cleanup["complete"]
        stdout.seek(0)
        assert b"test-started-before-interruption" in stdout.read()
    descendant_scope = "5" * 32
    with tempfile.TemporaryFile() as stdout, tempfile.TemporaryFile() as stderr:
        descendant = process_capture.capture_command(
            ["cargo", "test", *cargo_args, "--test", "other", "--", "--nocapture"], cwd=root,
            env=env | {build_boundary.FINAL_TEST_SCOPE: descendant_scope, "VOLICORD_COVERAGE_DESCENDANT_TEST": "1"},
            stdout=stdout, stderr=stderr, timeout=3, cleanup_grace_seconds=0.5,
            interruption=process_capture.Interruption())
        assert descendant.returncode == 0 and not descendant.timed_out
        assert descendant.cleanup["complete"] and descendant.cleanup["signals_sent"]
        assert not cooperative_cleanup(descendant.cleanup)
        stdout.seek(0)
        output = stdout.read()
        assert b"test-finished-with-inherited-stdout" in output and b"1 passed; 0 failed" in output
    receipts = {path.name: read_artifact(path).value for path in Path(context["receipts"]).glob("*.json")}
    assert sorted(record["kind"] for record in receipts.values() if record.get("final_test_scope") == descendant_scope) == [
        "execution_finished", "execution_started"]
    assert [record["kind"] for record in receipts.values()
            if record.get("final_test_scope") == interrupted_scope] == ["execution_started"]
    expect_rejected(lambda: validate_execution(mapping, metadata, receipts, interrupted_scope, context_hash, root),
                    "the interrupted Cargo test scope qualified")
    metadata_leaf, test_leaf = summary["commands"][0], summary["commands"][-1]
    assert metadata_leaf["test_receipt_scope"] == test_leaf["test_receipt_scope"]
    assert metadata_leaf["mapped_test_targets"] == validate_workspace_targets(mapping, metadata, root)
    assert validate_execution(mapping, metadata, receipts, test_leaf["test_receipt_scope"], context_hash, root)[0][
        "target"] == "evidence"
    scope, other = (row[1] for row in controls)
    rows = validate_execution(mapping, metadata, receipts, scope, context_hash, root)
    assert len(rows) == 1 and rows[0]["target"] == "evidence" and rows[0]["package"] == "coverage-fixture"
    expect_rejected(lambda: validate_execution(mapping, metadata, receipts, other, context_hash, root),
                    "same named test in another actual Cargo target was accepted")
    expect_rejected(lambda: validate_execution(mapping, metadata, receipts, "3" * 32, context_hash, root),
                    "unknown Final receipt scope was accepted")
    finished = next(path for path, record in receipts.items()
                    if record.get("final_test_scope") == scope and record["kind"] == "execution_finished")
    without_finish = {path: record for path, record in receipts.items() if path != finished}
    expect_rejected(lambda: validate_execution(mapping, metadata, without_finish, scope, context_hash, root),
                    "interrupted test execution without a finish receipt was accepted")
    for results in ([], [["mapped_test", "ignored"]], [["mapped_test", "FAILED"]], [["mapped_test", "ok"]] * 2):
        altered = receipts | {finished: receipts[finished] | {"test_results": results}}
        expect_rejected(lambda: validate_execution(mapping, metadata, altered, scope, context_hash, root),
                        "omitted, ignored, failed or ambiguous target execution was accepted")


def self_test(mapping: dict[str, Any]) -> None:
    validate_mapping(mapping)
    internal_only = copy.deepcopy(mapping)
    internal_only["contracts"][0]["required_entrypoints"] = ["cli"]
    internal_only["contracts"][0]["evidence"] = [
        ["internal_primitive", "rebuild/crates/volicord-privacy/tests/privacy_boundary.rs", "canonical_forgetting_cleans_only_related_candidate_and_derived_content"]
    ]
    expect_rejected(
        lambda: validate_mapping(internal_only),
        "internal primitive-only coverage was accepted",
    )
    missing_entrypoint = copy.deepcopy(mapping)
    missing_entrypoint["contracts"][0]["evidence"] = missing_entrypoint["contracts"][0]["evidence"][:-1]
    expect_rejected(
        lambda: validate_mapping(missing_entrypoint),
        "missing required product entrypoint was accepted",
    )

    with tempfile.TemporaryDirectory(prefix="contract-coverage-") as temporary:
        root = Path(temporary)
        relative = "rebuild/crates/example/nested/tests/evidence.rs"
        path = root / relative
        path.parent.mkdir(parents=True)
        probe = copy.deepcopy(mapping)
        probe['contracts'] = [copy.deepcopy(mapping['contracts'][0])]
        probe['contracts'][0]['required_entrypoints'] = ['cli']
        probe['contracts'][0]['evidence'] = [['cli', relative, 'mapped_test']]
        positive = '#[test]\nfn mapped_test() {}'
        for source in (
            '', 'fn mapped_test() {}', '// fn mapped_test() {}',
            '/* #[test] fn mapped_test() {} */',
            '/* nested /* comment */ #[test] fn mapped_test() {} */',
            'const S: &str = r###"#[test] fn mapped_test() {}"###;',
            '#[test] #[ignore] fn mapped_test() {}',
            '#[ignore] #[test] fn mapped_test() {}',
            '#[test] #[ignore = "reason"] fn mapped_test() {}',
            '#[cfg_attr(test, ignore)] #[test] fn mapped_test() {}',
            '#![cfg(any())]\n' + positive,
            'mod nested { ' + positive + ' }',
            'macro_rules! hidden { () => (' + positive + '); }',
        ):
            path.write_text(source)
            expect_rejected(lambda: validate_mapping(probe, root), f"non-executable evidence accepted: {source}")
        path.write_text('// ignored comment\n/* #[ignore] */\n' + positive)
        validate_mapping(probe, root)
        target = {"name": "evidence", "src_path": str(path), "kind": ["test"], "test": True}
        package = {"id": "example", "name": "example", "targets": [target]}
        metadata = {"workspace_members": ["example"], "packages": [package]}
        validate_workspace_targets(probe, metadata, root)
        expect_rejected(lambda: validate_workspace_targets(probe, metadata | {'workspace_members': []}, root),
                        'omitted workspace test target accepted')
        target["test"] = False
        expect_rejected(lambda: validate_workspace_targets(probe, metadata, root),
                        'disabled test target accepted')
        actual_cargo_execution_controls(probe, root, path)

    complete = {
        "state": "completed",
        "canonical_absent": True,
        "related_candidate_absent": True,
        "related_derived_absent": True,
        "unrelated_candidate_present": True,
        "unrelated_derived_present": True,
        "candidate_cleanup_completed": True,
        "managed_derived_cleanup_completed": True,
        "residue_verified": True,
    }
    validate_forgetting_observation(complete)
    for field, label in (
        ("related_candidate_absent", "canonical-only forgetting"),
        ("candidate_cleanup_completed", "ignored cleanup failure"),
        ("unrelated_candidate_present", "unrelated over-deletion"),
        ("residue_verified", "repair-required coercion"),
    ):
        broken = complete | {field: False}
        expect_rejected(
            lambda broken=broken: validate_forgetting_observation(broken),
            f"{label} was accepted",
        )
    repair_coercion = complete | {"state": "completed", "managed_derived_cleanup_completed": False}
    expect_rejected(
        lambda: validate_forgetting_observation(repair_coercion),
        "repair-required outcome was coerced to completed",
    )

    validate_candidate_failure_observation(
        {
            "projection_health": "degraded",
            "candidate_dependency": "corrupt",
            "issue_scope": "candidate_inspection",
        }
    )
    expect_rejected(
        lambda: validate_candidate_failure_observation(
            {
                "projection_health": "complete",
                "candidate_dependency": "available",
                "issue_scope": None,
                "candidates": [],
            }
        ),
        "Candidate error-to-empty conversion was accepted",
    )

    unavailable_provider = {
        "configured": True,
        "transport_available": False,
        "outcome": "provider_unavailable",
        "transmitted": False,
        "commercial_semantic_provider_success": False,
    }
    validate_provider_failure_observation(unavailable_provider)
    expect_rejected(
        lambda: validate_provider_failure_observation(
            unavailable_provider | {"commercial_semantic_provider_success": True}
        ),
        "configured unavailable provider was accepted as commercial success",
    )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("mapping", nargs="?", type=Path, default=DEFAULT_MAPPING)
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    mapping = json.loads(args.mapping.read_text(encoding="utf-8"))
    if args.self_test:
        self_test(mapping)
        print("contract coverage self-test passed")
    else:
        validate_mapping(mapping)
        print(f"contract coverage passed: {len(mapping['contracts'])} cross-owner contract(s)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
