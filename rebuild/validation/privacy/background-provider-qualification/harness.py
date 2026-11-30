#!/usr/bin/env python3
"""Admission-gated qualification for the production background provider."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
from typing import Callable, Sequence


ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "rebuild/validation/shared"))
import candidate_repository
from gate_evidence import (PROVIDER_AUTHORIZATION_ASSERTION as AUTHORIZATION_ASSERTION,
                           PROVIDER_MAX_SOURCE_BYTES as MAX_SOURCE_BYTES, PROVIDER_SOURCE_LOCATOR,
                           PROVIDER_SOURCE_PATH, bounded_artifact_bytes, decode_json_object,
                           encoded as encode_evidence, provider_qualification_passed, qualification_input_identity)

FIXTURE = Path(__file__).resolve().parent / "fixtures" / "bounded-rust"
V11_AUTHORIZATION_ASSERTION = "v11-openai-codex-project-health-three-targets"
AUTHORIZATION_ENV = "VOLICORD_PROVIDER_QUALIFICATION_AUTHORIZATION"
MODEL_ENV = "VOLICORD_PROVIDER_QUALIFICATION_MODEL"
HEAD_ENV = "VOLICORD_PROVIDER_QUALIFICATION_PRODUCTION_HEAD"
EVIDENCE_PREFIX = "VOLICORD_PROVIDER_QUALIFICATION_EVIDENCE="


class AuthorizationBlocked(RuntimeError):
    pass


def admit(authorization: str | None) -> None:
    if authorization != AUTHORIZATION_ASSERTION:
        raise AuthorizationBlocked(
            "authorization_blocked: pass --authorize-source-transmission with the exact "
            "background-provider assertion"
        )


def fixture_source() -> bytes:
    files = sorted(path for path in FIXTURE.rglob("*") if path.is_file())
    if [path.relative_to(FIXTURE).as_posix() for path in files] != [PROVIDER_SOURCE_LOCATOR]:
        raise RuntimeError("fixture must contain exactly the maintained src/lib.rs Source")
    return bounded_artifact_bytes(files[0], MAX_SOURCE_BYTES)


def cargo_command() -> list[str]:
    return [
        "cargo",
        "test",
        "--manifest-path",
        str(ROOT / "rebuild" / "Cargo.toml"),
        "-p",
        "volicord-operations",
        "--test",
        "provider_live_qualification",
        "live_provider_qualification",
        "--",
        "--ignored",
        "--exact",
        "--nocapture",
        "--test-threads=1",
    ]


def extract_evidence(output: str) -> dict[str, object]:
    evidence_lines = [
        line.split(EVIDENCE_PREFIX, maxsplit=1)[1]
        for line in output.splitlines()
        if EVIDENCE_PREFIX in line
    ]
    if len(evidence_lines) != 1:
        raise RuntimeError("live qualification produced no unique sanitized evidence projection")
    try:
        return decode_json_object(evidence_lines[0].encode("utf-8"))
    except ValueError as error:
        raise RuntimeError("live qualification produced invalid sanitized evidence") from error


def audit_evidence(evidence: dict[str, object]) -> None:
    expected = {
        "": {
            "schema_version",
            "qualification_id",
            "production_head",
            "authorization",
            "provider",
            "fixture",
            "success",
            "degradation",
            "retained_evidence",
        },
        "authorization": {"assertion_id", "distinct_from_v11", "supplied_by"},
        "provider": {"identity", "model", "transport", "provider_side_deletion"},
        "fixture": {
            "id",
            "source_count",
            "source_locator",
            "original_bytes",
            "transmitted_bytes",
            "content_sha256",
            "maintained_bytes",
        },
        "success": {
            "guarded_outcome",
            "provider_request_outcome",
            "transmission_outcome",
            "repository_snapshot",
            "analysis_snapshot",
            "semantic_annotation_count",
            "annotation_provenance_complete",
        },
        "degradation": {
            "trigger",
            "guarded_confirmation_consumed",
            "provider_request_outcome",
            "transmission_outcome",
            "local_canonical_continuity",
        },
        "retained_evidence": {"source_body", "provider_response_body", "credential"},
    }
    if set(evidence) != expected[""]:
        raise RuntimeError("sanitized evidence has an unexpected top-level shape")
    for section in expected.keys() - {""}:
        value = evidence.get(section)
        if not isinstance(value, dict) or set(value) != expected[section]:
            raise RuntimeError(f"sanitized evidence section {section} has an unexpected shape")
    retained = evidence["retained_evidence"]
    if not isinstance(retained, dict) or any(value is not False for value in retained.values()):
        raise RuntimeError("sanitized evidence claims retention of forbidden raw material")
    fixture = evidence["fixture"]
    authorization = evidence["authorization"]
    provider = evidence["provider"]
    if (
        not isinstance(fixture, dict)
        or fixture.get("source_locator") != "src/lib.rs"
        or not isinstance(authorization, dict)
        or authorization.get("assertion_id") != AUTHORIZATION_ASSERTION
        or not isinstance(provider, dict)
        or provider.get("identity") != "openai-codex"
    ):
        raise RuntimeError("sanitized evidence does not match the bounded qualification identity")


def execute_live(
    authorization: str | None,
    model: str,
    runner: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run,
) -> dict[str, object]:
    admit(authorization)
    if not model.strip():
        raise RuntimeError("--model must name the exact provider model")
    production_head = subprocess.run(
        ["git", "rev-parse", "HEAD"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    fixture_bytes = candidate_repository.read_blob(ROOT, production_head, PROVIDER_SOURCE_PATH, MAX_SOURCE_BYTES)
    if not fixture_bytes or fixture_bytes != fixture_source():
        raise RuntimeError("local qualification fixture differs from the bounded candidate Source")
    source_identity = qualification_input_identity(PROVIDER_SOURCE_PATH, fixture_bytes)
    environment = os.environ.copy()
    environment[AUTHORIZATION_ENV] = AUTHORIZATION_ASSERTION
    environment[MODEL_ENV] = model
    environment[HEAD_ENV] = production_head
    completed = runner(
        cargo_command(),
        cwd=ROOT,
        env=environment,
        check=False,
        capture_output=True,
        text=True,
    )
    combined = f"{completed.stdout}\n{completed.stderr}"
    if completed.returncode != 0:
        diagnostic_lines = [
            line.strip()
            for line in combined.splitlines()
            if line.strip().startswith("Error:")
            or line.strip().endswith("... FAILED")
            or line.strip().startswith("test result:")
        ]
        diagnostic = " | ".join(diagnostic_lines[-4:]) or "no sanitized test diagnostic"
        raise RuntimeError(
            "live qualification failed; inspect the focused validation runner artifact "
            f"(cargo exit {completed.returncode}; {diagnostic})"
        )
    evidence = extract_evidence(combined)
    fixture = evidence.get("fixture")
    if not isinstance(fixture, dict):
        raise RuntimeError("live qualification produced no fixture evidence")
    if fixture.keys() & {"content_sha256", "maintained_bytes"}:
        raise RuntimeError("live qualification reported candidate fixture fields reserved for the harness")
    fixture.update(content_sha256=source_identity["content_sha256"], maintained_bytes=source_identity["bytes"])
    audit_evidence(evidence)
    if not provider_qualification_passed(evidence, production_head, model, source_identity):
        raise RuntimeError("live provider result does not satisfy bounded qualification evidence")
    return evidence


def self_test() -> None:
    source_size = len(fixture_source())
    projected = extract_evidence(
        f"test live_provider_qualification ... {EVIDENCE_PREFIX}"
        '{"schema_version":1,"fixture":{}}\nok'
    )
    if projected["schema_version"] != 1:
        raise AssertionError("sanitized evidence projection was not parsed")
    maintained_evaluation = Path(__file__).resolve().parent / "evaluation.json"
    if maintained_evaluation.is_file():
        audit_evidence(json.loads(maintained_evaluation.read_text(encoding="utf-8")))
    calls: list[Sequence[str]] = []

    def forbidden_runner(command: Sequence[str], **_: object) -> subprocess.CompletedProcess[str]:
        calls.append(command)
        return subprocess.CompletedProcess(command, 99, "", "must not run")

    for assertion in (None, "", V11_AUTHORIZATION_ASSERTION, "operator-approved"):
        try:
            execute_live(assertion, "self-test-model", forbidden_runner)
        except AuthorizationBlocked:
            pass
        else:
            raise AssertionError(f"non-exact assertion was admitted: {assertion!r}")
    if calls:
        raise AssertionError("authorization refusal invoked the live runner")

    def cargo_receipt(command: Sequence[str], *, env: dict[str, str], **_: object) -> subprocess.CompletedProcess[str]:
        evidence = json.loads(maintained_evaluation.read_text(encoding="utf-8"))
        evidence["production_head"] = env[HEAD_ENV]
        evidence["provider"]["model"] = env[MODEL_ENV]
        del evidence["fixture"]["content_sha256"], evidence["fixture"]["maintained_bytes"]
        evidence["fixture"].update(fixture_changes)
        return subprocess.CompletedProcess(command, 0, EVIDENCE_PREFIX + json.dumps(evidence), "")

    fixture_changes = {}
    execute_live(AUTHORIZATION_ASSERTION, "self-test-model", cargo_receipt)
    for fixture_changes in ({"transmitted_bytes": MAX_SOURCE_BYTES + 1}, {"transmitted_bytes": 0},
                            {"transmitted_bytes": source_size + 1}, {"original_bytes": None},
                            {"transmitted_bytes": True}, {"source_count": 2}, {"source_count": None}):
        try:
            execute_live(AUTHORIZATION_ASSERTION, "self-test-model", cargo_receipt)
        except RuntimeError as error:
            if "does not satisfy bounded qualification evidence" not in str(error):
                raise
        else:
            raise AssertionError(f"invalid Cargo receipt was accepted: {fixture_changes!r}")
    for body in ('{"fixture":{"transmitted_bytes":4097,"transmitted_bytes":632}}', "[]"):
        try:
            extract_evidence(EVIDENCE_PREFIX + body)
        except RuntimeError:
            pass
        else:
            raise AssertionError("ambiguous Cargo receipt was accepted")
    from unittest.mock import patch
    with patch.dict(globals(), {"fixture_source": lambda: b"changed local source"}):
        try:
            execute_live(AUTHORIZATION_ASSERTION, "self-test-model", forbidden_runner)
        except RuntimeError as error:
            if "differs from the bounded candidate Source" not in str(error):
                raise
        else:
            raise AssertionError("different worktree Source was admitted")
    if calls:
        raise AssertionError("candidate Source mismatch invoked the live runner")
    print("background-provider qualification self-test passed (authorization and bounded Cargo receipts)")


def parse_args(arguments: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--self-test", action="store_true")
    mode.add_argument("--live", action="store_true")
    parser.add_argument("--authorize-source-transmission")
    parser.add_argument("--model")
    parser.add_argument("--evidence-output", type=Path)
    return parser.parse_args(arguments)


def main(arguments: list[str]) -> int:
    args = parse_args(arguments)
    if args.self_test:
        self_test()
        return 0
    if args.model is None:
        raise RuntimeError("--live requires --model")
    evidence = execute_live(args.authorize_source_transmission, args.model)
    encoded = encode_evidence(evidence)
    if args.evidence_output is not None:
        args.evidence_output.parent.mkdir(parents=True, exist_ok=True)
        args.evidence_output.write_bytes(encoded)
    sys.stdout.write(encoded.decode("utf-8"))
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main(sys.argv[1:]))
    except AuthorizationBlocked as error:
        print(str(error), file=sys.stderr)
        raise SystemExit(3)
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        print(f"qualification_failed: {error}", file=sys.stderr)
        raise SystemExit(1)
