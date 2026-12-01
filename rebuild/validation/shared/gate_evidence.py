"""Retained stage evidence shared by the gate and its portable consumers."""

from copy import deepcopy
from datetime import datetime
import hashlib
import json
import math
import os
from pathlib import Path
import re
import stat
from typing import Any, NamedTuple

from execution_evidence import (PROCESS_OUTCOMES,
                                nonnegative_integer, portable_process_view, process_passed,
                                process_view, valid_cleanup, valid_process_view)


AUDIT_KIND = "v11_credential_retention_audit"
AUDIT_COUNTS = ("auth_named_file_count", "credential_content_match_count", "scan_error_count")
PROVIDER_AUTHORIZATION_ASSERTION = "openai-codex-background-semantic-bounded-rust-v1"
PROVIDER_MAX_SOURCE_BYTES = 4096
PROVIDER_SOURCE_LOCATOR = "src/lib.rs"
PROVIDER_SOURCE_PATH = ("rebuild/validation/privacy/background-provider-qualification/"
                        "fixtures/bounded-rust/" + PROVIDER_SOURCE_LOCATOR)
V11_TARGETS = ("volicord", "small-python", "polyglot-medium")
REVISIT_ASSESSMENT = "reported_by_official_v11"
FAILED_REVISIT_ASSESSMENT = "official_v11_assessment_failed"
DECISION_REGISTER_PATH = "rebuild/docs/design/open-decisions.md"
COVERAGE_MAPPING_PATH = "rebuild/validation/shared/contract-coverage.json"
COVERAGE_EXECUTION_OWNER = "exact_candidate_final_workspace_tests"
DECISION_ID = re.compile(r"Q[0-9]+(?:-[A-Z])?")
DECISION_HEADING = re.compile(r"## \d+\. (" + DECISION_ID.pattern + r") — \S.*")
REGISTER_HEADING = re.compile(r"^ {0,3}(#{1,6})(?!#)[ \t]*(\S.*)$", re.MULTILINE)
DECISION_TITLE_PREFIX = re.compile(r"(?:\d+\s*[.):\-]?\s*)?Q[0-9]")
REGISTER_FIELD = re.compile(r"^- (상태|재검토 조건|미해결 필수 제품 질문):([^\r\n]*)$", re.MULTILINE)
REGISTER_TRIGGER_BODY = re.compile(r"^ {2,}- [^\s].*$", re.MULTILINE)
FENCE_LINE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
REGISTER_INLINE_MARKUP = re.compile(r"(?<!\\)<!--|-->|`+")
DECISION_STATUSES = {"accepted", "delegated", "deferred", "out_of_scope", "superseded"}
QUALIFICATION_INPUTS = {DECISION_REGISTER_PATH: 256 * 1024, PROVIDER_SOURCE_PATH: PROVIDER_MAX_SOURCE_BYTES,
                        COVERAGE_MAPPING_PATH: 256 * 1024}
MAX_RESULT_BYTES = 32 * 1024 * 1024
SUMMARY_WRITE_FAILED = "summary_write_failed"
COMMAND_RECEIPT_WRITE_FAILED = "command_receipt_write_failed"
GATE_DIAGNOSTIC_KIND = "validation_gate_diagnostic_capsule"
ARCHIVE_VERDICT_DETAILS = ("creation_interruption", "verification_interruption", "publication_status")
PREFLIGHT_DIRECTORY = "v11-preflight"
REHEARSAL_OUTPUT = "dogfood-rehearsal"
OFFICIAL_V11_OUTPUT = "official-v11"
STREAM_NAMES = ("stdout", "stderr")
CANDIDATE_CHECK = "pre_final_candidate_identity_and_clean_worktree"
ARCHIVE_CONTINUITY_BOUNDARIES = ("after_final", "after_rehearsal", "before_v11",
                                 "after_v11_and_audit", "before_archive")
TERMINAL_CONTINUITY_BOUNDARY = "archive_publication"
ARCHIVE_PENDING_BLOCKER = "evidence_archive_pending"
WALL_CLOCK_TIMES = ("started_at", "ended_at")
MONOTONIC_TIMES = ("started_monotonic_ns", "ended_monotonic_ns")
EXECUTION_TIMES = (*WALL_CLOCK_TIMES, *MONOTONIC_TIMES)
FINAL_SUMMARY_SCHEMA = 2
ADMISSION_BLOCKERS = ("authorization_blocked", "environment_blocked")
ADMISSION_CHECK_STATUSES = ("passed", "failed", "not_run", *ADMISSION_BLOCKERS)
REQUIRED_ADMISSION_CHECKS = frozenset(("candidate_identity_and_clean_worktree",
    "operator_external_transmission_authorization", "operator_provider_source_transmission_authorization"))
V11_QUALIFICATION_BOUNDARIES = ("start", "end", "publication")
V11_OBSERVATION_FIELDS = ("status", "head", "validated_head", "worktree_clean",
                          "same_gate_final_valid", "build_source_valid", "binding_matches_start")
ARCHIVE_TOOL_PATHS = (
    "rebuild/scripts/validate",
    "rebuild/scripts/verify-validation-archive",
    "rebuild/scripts/check-validation-report",
    "rebuild/validation/end-to-end/multi-repository/evidence_archive.py",
    "rebuild/validation/end-to-end/multi-repository/gate.py",
    "rebuild/validation/end-to-end/multi-repository/gate_self_test.py",
    "rebuild/validation/end-to-end/multi-repository/gate_entrypoint_self_test.py",
    "rebuild/validation/end-to-end/multi-repository/build_boundary_self_test.py",
    "rebuild/validation/end-to-end/multi-repository/evidence_archive_self_test.py",
    "rebuild/validation/end-to-end/multi-repository/final_evidence.py",
    "rebuild/validation/end-to-end/multi-repository/harness.py",
    "rebuild/validation/end-to-end/multi-repository/restart_recall.py",
    "rebuild/validation/end-to-end/multi-repository/multi_work.py",
    "rebuild/validation/end-to-end/multi-repository/multi_work_self_test.py",
    "rebuild/validation/end-to-end/multi-repository/result_contract.py",
    "rebuild/validation/end-to-end/multi-repository/performance.py",
    "rebuild/validation/end-to-end/multi-repository/performance-budgets.json",
    "rebuild/scripts/check-fixture-manifest",
    "rebuild/scripts/check-architecture-contracts",
    "rebuild/validation/shared/contract-coverage.json",
    "rebuild/validation/shared/contract_coverage.py",
    "rebuild/validation/shared/capsule_contract.py",
    "rebuild/validation/shared/execution_evidence.py",
    "rebuild/validation/shared/final_commands.py",
    "rebuild/crates/volicord-host/tests/mcp.rs",
    "rebuild/validation/repository-intelligence/realistic-qualification/assertions.py",
    "rebuild/validation/dogfood/harness.py",
    "rebuild/validation/dogfood/qualification_policy.py",
    "rebuild/validation/dogfood/qualification_self_test.py",
    "rebuild/validation/dogfood/assertions.py",
    "rebuild/validation/dogfood/campaign_self_test.py",
    "rebuild/validation/dogfood/remediation_integration.py",
    "rebuild/validation/privacy/background-provider-qualification/harness.py",
)
STAGE_INVOCATIONS = {
    "live_provider_qualification": ("live-provider-qualification", "--live"),
    "preflight": (PREFLIGHT_DIRECTORY, "preflight"),
    "official_v11": ("official-v11-invocation", "run"),
    "credential_retention_audit": ("credential-retention-audit", "credential-audit"),
}
QUALIFICATION_WRAPPER_DIRECTORIES = {
    "dogfood_rehearsal": "dogfood-rehearsal-invocation",
    **{stage: directory for stage, (directory, _) in STAGE_INVOCATIONS.items()},
}
STAGE_ARTIFACT_ARGUMENTS = {
    "dogfood_rehearsal": ("--output", REHEARSAL_OUTPUT),
    "live_provider_qualification": ("--evidence-output",
        QUALIFICATION_WRAPPER_DIRECTORIES["live_provider_qualification"] + "/evidence.json"),
    "official_v11": ("--output-dir", OFFICIAL_V11_OUTPUT),
    "credential_retention_audit": ("--artifact-dir", OFFICIAL_V11_OUTPUT),
}
GATE_STAGE_ORDER = ("admission", "final", "dogfood_rehearsal", "live_provider_qualification",
                    "preflight", "official_v11", "credential_retention_audit", "archive_verification")


def stage_artifact_argument(stage, gate_directory):
    flag, relative_path = STAGE_ARTIFACT_ARGUMENTS[stage]
    return flag, str(gate_directory / relative_path)


def encoded(value) -> bytes:
    return (json.dumps(value, indent=2, sort_keys=True, allow_nan=False) + "\n").encode("utf-8")


def evidence_sha256(value) -> str:
    return hashlib.sha256(encoded(value)).hexdigest()


def decode_json_value(source: str):
    def unique_members(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise ValueError("duplicate JSON member")
            result[key] = value
        return result

    def reject_constant(_value):
        raise ValueError("non-JSON numeric constant")

    def finite_float(value):
        number = float(value)
        if not math.isfinite(number):
            raise ValueError("JSON number exceeds the finite range")
        return number

    return json.loads(source, object_pairs_hook=unique_members,
                      parse_constant=reject_constant, parse_float=finite_float)


def decode_json_object(body: bytes) -> dict:
    try:
        value = decode_json_value(body.decode("utf-8"))
    except RecursionError as error:
        raise ValueError("JSON exceeds the decoder's nesting limit") from error
    if not isinstance(value, dict):
        raise ValueError("expected a JSON object")
    return value


class ArtifactResult(NamedTuple):
    value: dict | None
    sha256: str | None
    error: str | None


class CommandSetupError(OSError):
    def __init__(self, directory: Path, artifact: str, signal_number: int | None):
        super().__init__("could not prepare command capture")
        self.directory = directory
        self.artifact = artifact
        self.signal_number = signal_number
        self.completed_commands = []


class CommandReceiptWriteError(OSError):
    def __init__(self, directory: Path, evidence: dict):
        super().__init__("could not persist the command receipt")
        self.directory = directory
        self.evidence = evidence


class SummaryWriteError(OSError):
    def __init__(self, directory: Path, summary: dict, *, failed_receipt=None):
        super().__init__("could not persist the Final summary")
        self.directory = directory
        self.summary = summary
        self.failed_receipt = failed_receipt
        self.result_error = COMMAND_RECEIPT_WRITE_FAILED if failed_receipt else SUMMARY_WRITE_FAILED


class EvidenceByteLimitExceeded(ValueError):
    """A regular evidence file exceeds the current reader's byte limit."""


def bounded_output_bytes(source, maximum: int = MAX_RESULT_BYTES) -> bytes:
    metadata = os.fstat(source.fileno())
    if not stat.S_ISREG(metadata.st_mode):
        raise ValueError("expected a regular evidence file")
    if metadata.st_size > maximum:
        raise EvidenceByteLimitExceeded("evidence file exceeds its byte bound")
    data = source.read(metadata.st_size + 1)
    if len(data) != metadata.st_size:
        raise ValueError("evidence file changed size while being read")
    return data


def bounded_artifact_bytes(path: Path, maximum: int = MAX_RESULT_BYTES) -> bytes:
    def open_artifact(name, flags):
        return os.open(name, flags | os.O_NOFOLLOW | os.O_NONBLOCK)

    with open(path, "rb", opener=open_artifact) as source:
        return bounded_output_bytes(source, maximum)


def bytes_identity(body):
    return {"bytes": len(body), "sha256": hashlib.sha256(body).hexdigest()}


def valid_digest(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value) is not None


def valid_stream_identity(value):
    return (isinstance(value, dict) and set(value) == {"bytes", "sha256"}
            and type(value["bytes"]) is int and 0 <= value["bytes"] <= MAX_RESULT_BYTES
            and valid_digest(value["sha256"]))


def valid_streams(value, *, complete):
    return (isinstance(value, dict) and set(value) == set(STREAM_NAMES)
            and all(valid_stream_identity(identity) or (identity is None and not complete)
                    for identity in value.values()))


def successful_execution(execution, *, spawn_failed):
    return ("termination" in execution
            and process_passed(process_view(execution, spawn_failed=spawn_failed))
            and valid_streams(execution.get("streams"), complete=True))


def command_passed(execution):
    return successful_execution(execution, spawn_failed=execution.get("spawn_error") is not None)


def read_bound_stream(execution, name):
    streams = execution.get("streams")
    expected = streams.get(name) if isinstance(streams, dict) else None
    path = execution.get(name)
    if not valid_stream_identity(expected) or not isinstance(path, str) or not path:
        raise ValueError(f"missing capture-time identity for {name}")
    body = bounded_artifact_bytes(Path(path))
    if bytes_identity(body) != expected:
        raise ValueError(f"retained {name} differs from captured bytes")
    return body


def stream_identity(path, maximum: int = MAX_RESULT_BYTES):
    if not isinstance(path, str) or not path:
        return None
    try:
        body = bounded_artifact_bytes(Path(path), maximum)
    except (OSError, ValueError):
        return None
    return bytes_identity(body)


def execution_streams(execution):
    if "streams" in execution:
        return deepcopy(execution["streams"])
    return {name: stream_identity(execution.get(name)) for name in STREAM_NAMES}


def captured_streams(execution):
    streams = execution.get("streams")
    return deepcopy(streams) if valid_streams(streams, complete=False) else dict.fromkeys(STREAM_NAMES)


def read_artifact(path: Path, maximum: int = MAX_RESULT_BYTES) -> ArtifactResult:
    try:
        body = bounded_artifact_bytes(path, maximum)
    except FileNotFoundError:
        return ArtifactResult(None, None, "missing_result")
    except (OSError, ValueError):
        return ArtifactResult(None, None, "unreadable_result")
    digest = hashlib.sha256(body).hexdigest()
    try:
        value = decode_json_object(body)
    except ValueError:
        return ArtifactResult(None, digest, "invalid_result")
    return ArtifactResult(value, digest, None)


def required_archive_paths(rehearsal_paths):
    return tuple(dict.fromkeys((*ARCHIVE_TOOL_PATHS, *rehearsal_paths)))


def qualification_input_identity(path, body):
    identity = bytes_identity(body)
    if path == PROVIDER_SOURCE_PATH:
        locator = PROVIDER_SOURCE_LOCATOR.encode("utf-8")
        framed = len(locator).to_bytes(8, "big") + locator + len(body).to_bytes(8, "big") + body
        identity["content_sha256"] = hashlib.sha256(framed).hexdigest()
    elif path == DECISION_REGISTER_PATH:
        try:
            identity["decision_register"] = decision_register_facts(body.decode("utf-8"))
        except ValueError:
            identity["decision_register"] = None
    elif path == COVERAGE_MAPPING_PATH:
        try:
            identity["mapped_tests"] = mapped_test_coordinates(decode_json_object(body))
        except (KeyError, TypeError, ValueError):
            identity["mapped_tests"] = None
    return identity


def valid_qualification_input(path, identity):
    keys = {"bytes", "sha256"}
    if path == PROVIDER_SOURCE_PATH:
        keys.add("content_sha256")
    elif path == DECISION_REGISTER_PATH:
        keys.add("decision_register")
    elif path == COVERAGE_MAPPING_PATH:
        keys.add("mapped_tests")
    return (isinstance(identity, dict) and identity.keys() == keys
            and type(identity["bytes"]) is int
            and (0 if path == DECISION_REGISTER_PATH else 1) <= identity["bytes"] <= QUALIFICATION_INPUTS[path]
            and valid_digest(identity["sha256"])
            and (path != PROVIDER_SOURCE_PATH or valid_digest(identity["content_sha256"]))
            and (path != DECISION_REGISTER_PATH or identity["decision_register"] is None
                 or valid_decision_register_facts(identity["decision_register"]))
            and (path != COVERAGE_MAPPING_PATH or identity["mapped_tests"] is None
                 or valid_mapped_test_coordinates(identity["mapped_tests"])))


def qualification_input(capsule, path):
    dependencies = capsule.get("dependency_snapshot")
    inputs = dependencies.get("qualification_inputs") if isinstance(dependencies, dict) else None
    value = inputs.get(path) if isinstance(inputs, dict) else None
    return value if isinstance(value, dict) else {}


def decision_source_matches(result, identity):
    source = result.get("decision_revisit_trigger_source")
    if not identity:
        return failed_revisit_assessment_valid(result) and source["content_sha256"] is None
    if (not valid_qualification_input(DECISION_REGISTER_PATH, identity) or not isinstance(source, dict)
            or source.get("content_sha256") != identity["sha256"]):
        return False
    if identity["decision_register"] is None:
        return failed_revisit_assessment_valid(result)
    return (revisit_assessment_complete(result) and identity["decision_register"] == {
                "assessed_decision_ids": source["assessed_decision_ids"],
                "active_decision_revisit_triggers": result["active_decision_revisit_triggers"],
            })


def qualification_input_errors(capsule, tracked):
    required = []
    if capsule.get("decision_revisit_trigger_assessment") in (REVISIT_ASSESSMENT, FAILED_REVISIT_ASSESSMENT):
        required.append(DECISION_REGISTER_PATH)
    provider = capsule.get("live_provider_qualification")
    if isinstance(provider, dict) and provider.get("status") == "passed":
        required.append(PROVIDER_SOURCE_PATH)
    coverage = capsule.get("contract_coverage_execution")
    if isinstance(coverage, dict) and coverage.get("status") == "passed":
        required.append(COVERAGE_MAPPING_PATH)
    return [f"qualification input differs from candidate tracked file: {path}" for path in required
            if tracked.get(path, {}).get("qualification_input", {}) != qualification_input(capsule, path)]


def valid_mapped_test_coordinates(rows):
    return (isinstance(rows, list) and bool(rows) and all(
        isinstance(row, list) and len(row) == 2 and isinstance(row[0], str)
        and re.fullmatch(r"rebuild/crates/(?:[a-zA-Z0-9_-]+/)+tests/[a-zA-Z0-9_-]+\.rs", row[0])
        and isinstance(row[1], str) and re.fullmatch(r"[A-Za-z_][A-Za-z_0-9]*", row[1])
        for row in rows) and rows == [list(row) for row in sorted({tuple(row) for row in rows})])


def mapped_test_coordinates(mapping):
    rows = [list(row) for row in sorted({(source, test) for contract in mapping["contracts"]
                                       for _, source, test in contract["evidence"]})]
    if not valid_mapped_test_coordinates(rows):
        raise ValueError("invalid mapped test coordinates")
    return rows


def validate_workspace_targets(mapping, metadata, root: Path) -> dict[str, list[str]]:
    members = set(metadata["workspace_members"])
    targets: dict[Path, list[tuple[str, str]]] = {}
    for package in metadata["packages"]:
        if package["id"] not in members:
            continue
        for target in package["targets"]:
            if target["kind"] == ["test"] and target["test"] is True:
                source = Path(target["src_path"]).resolve()
                targets.setdefault(source, []).append((package["name"], target["name"]))
    selected = {}
    for relative, _ in mapped_test_coordinates(mapping):
        matches = targets.get((root / relative).resolve(), [])
        if len(matches) != 1:
            raise AssertionError(f"mapped source {relative} lacks one exact Final workspace test target")
        selected[relative] = list(matches[0])
    return selected


def libtest_records(stdout: str) -> list[list[str]]:
    return [list(match) for match in re.findall(
        r'^test ([A-Za-z_][A-Za-z_0-9:]*) \.\.\. (ok|ignored|FAILED)(?: [^\n]*)?$', stdout, re.M)]


def valid_test_receipt_scope(value):
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{32}", value) is not None


def coverage_execution_details(executions, mapping_digest, metadata_leaf, test_leaf):
    rows = []
    for execution in executions:
        digest = evidence_sha256(execution)
        target = {key: execution[key] for key in ("source", "package", "target")}
        rows.extend({**target, "test": test, "execution_sha256": digest} for test, _ in execution["test_results"])
    return {"schema_version": 2, "execution_owner": COVERAGE_EXECUTION_OWNER, "mapping_sha256": mapping_digest,
            "mapped_test_count": len(rows), "mapped_tests": rows, "executions": executions,
            "receipt_scope": test_leaf["test_receipt_scope"],
            "metadata_stdout": metadata_leaf["streams"]["stdout"], "test_stdout": test_leaf["streams"]["stdout"]}


def valid_coverage_executions(executions, expected_tests, targets, scope):
    if not isinstance(executions, list) or len(executions) != len(expected_tests):
        return False
    expected_keys = {"source", "package", "target", "execution_id", "receipt_scope", "binary_sha256",
                     "test_stdout", "test_results", "exit_code"}
    ids = set()
    for execution, (source, tests) in zip(executions, expected_tests.items()):
        if (not isinstance(execution, dict) or execution.keys() != expected_keys or execution["source"] != source
                or [execution["package"], execution["target"]] != targets[source]
                or not all(isinstance(execution[key], str) and re.fullmatch(r"[A-Za-z0-9_-]+", execution[key])
                           for key in ("package", "target"))
                or not valid_test_receipt_scope(execution["execution_id"]) or execution["execution_id"] in ids
                or execution["receipt_scope"] != scope or not valid_digest(execution["binary_sha256"])
                or not valid_stream_identity(execution["test_stdout"])
                or type(execution["exit_code"]) is not int or execution["exit_code"] != 0
                or execution["test_results"] != tests):
            return False
        ids.add(execution["execution_id"])
    return True


def coverage_execution_matches(stage, final, mapping):
    if (not isinstance(stage, dict) or stage.get("status") != "passed"
            or not isinstance(final, dict) or final.get("status") != "succeeded"
            or not valid_qualification_input(COVERAGE_MAPPING_PATH, mapping)
            or mapping["mapped_tests"] is None):
        return False
    details = stage.get("details")
    commands = final.get("commands")
    if not isinstance(details, dict) or not isinstance(commands, list) or not commands:
        return False
    metadata, test = commands[0], commands[-1]
    if not isinstance(metadata, dict) or not isinstance(test, dict):
        return False
    scope = test.get("test_receipt_scope")
    targets = metadata.get("mapped_test_targets")
    expected_tests = {}
    for source, name in mapping["mapped_tests"]:
        expected_tests.setdefault(source, []).append([name, "ok"])
    executions = details.get("executions")
    if (not valid_test_receipt_scope(scope) or metadata.get("test_receipt_scope") != scope
            or not isinstance(targets, dict) or targets.keys() != expected_tests.keys()
            or not valid_coverage_executions(executions, expected_tests, targets, scope)):
        return False
    try:
        expected = coverage_execution_details(executions, mapping["sha256"], metadata, test)
    except (KeyError, TypeError):
        return False
    return (all(valid_stream_identity(expected[field]) for field in ("metadata_stdout", "test_stdout"))
            and encoded(details) == encoded(expected))


def admission_blocker(statuses):
    if statuses == {"passed"}:
        return None
    return next((status for status in ADMISSION_BLOCKERS if status in statuses), "validation_failed")


def admission_checks_view(checks):
    return [{"name": check["name"], "status": check["status"], **({
        "not_run_reason": check["details"]["reason"], "blocking_checks": check["details"]["blocking_checks"],
    } if check["status"] == "not_run" else {})} for check in checks]


def capsule_admission_errors(capsule):
    status = capsule.get("admission_status")
    checks = capsule.get("admission_checks")
    if (status not in ("eligible", "blocked") or not isinstance(checks, list) or not checks
            or any(not isinstance(check, dict) or not isinstance(check.get("name"), str) or not check["name"]
                   or check.get("status") not in ADMISSION_CHECK_STATUSES for check in checks)):
        return ["capsule admission evidence is missing or invalid"]
    names = {check["name"] for check in checks}
    if len(names) != len(checks) or not REQUIRED_ADMISSION_CHECKS <= names:
        return ["capsule admission checks are incomplete or duplicated"]
    statuses = {check["status"] for check in checks}
    blocker = admission_blocker(statuses)
    if status == "eligible":
        if blocker is not None:
            return ["capsule eligible admission requires every admission check to pass"]
    elif (not statuses.intersection(("failed", *ADMISSION_BLOCKERS))
            or blocker != capsule.get("blocking_classification")):
        return ["capsule admission blocker is not supported by admission checks"]
    elif any(gate_invocation_counts(capsule).values()):
        return ["blocked admission cannot contain later-stage invocations"]
    return []


def admission_receipt_errors(capsule, receipt):
    eligible = capsule.get("admission_status") == "eligible"
    expected = {"kind": "sanitized_validation_admission", "status": capsule.get("admission_status"),
        "eligible": eligible, "candidate_head": capsule.get("validated_candidate_head"),
        "blocking_classification": None if eligible else capsule.get("blocking_classification"),
        "checks": capsule.get("admission_checks")}
    if any(key not in receipt or encoded(receipt[key]) != encoded(value) for key, value in expected.items()):
        return ["admission receipt disagrees with the capsule verdict or checks"]
    return []


def strip_register_comments(line, in_comment):
    """Keep visible text and carry an HTML comment across line boundaries."""
    markers = list(REGISTER_INLINE_MARKUP.finditer(line))
    following_backtick = {}
    ends = {}
    for marker in reversed(markers):
        token = marker[0]
        if token.startswith("`"):
            ends[marker.start()] = following_backtick.get(token, marker.end())
            following_backtick[token] = marker.end()
    visible = []
    boundary = skip_until = 0
    for marker in markers:
        if marker.start() < skip_until:
            continue
        token = marker[0]
        if in_comment:
            if token == "-->":
                in_comment = False
                boundary = marker.end()
        elif token == "<!--":
            visible.append(line[boundary:marker.start()])
            in_comment = True
        elif token.startswith("`"):
            skip_until = ends[marker.start()]
    if not in_comment:
        visible.append(line[boundary:])
    return "".join(visible), in_comment


def visible_register_text(source):
    lines = []
    fence = None
    in_comment = False
    for line in source.splitlines():
        marker = FENCE_LINE.fullmatch(line)
        if fence is not None:
            if marker and marker[1][0] == fence[0] and len(marker[1]) >= len(fence) and not marker[2].strip():
                fence = None
        elif marker and not in_comment:
            fence = marker[1]
        elif in_comment or "<!--" in line:
            visible, in_comment = strip_register_comments(line, in_comment)
            lines.append(visible.rstrip())
        else:
            lines.append(line)
    if fence is not None:
        raise ValueError("the Decision register has an unclosed code fence")
    if in_comment:
        raise ValueError("the Decision register has an unclosed HTML comment")
    return "\n".join(lines)


def decision_register_facts(source):
    """Interpret the maintained register once for V11 and candidate input evidence."""
    source = visible_register_text(source)
    headings = [heading for heading in REGISTER_HEADING.finditer(source)
                if len(heading[1]) <= 2 or DECISION_TITLE_PREFIX.match(heading[2])]
    decision_ids = set()
    accepted_ids: list[str] = []
    for index, match in enumerate(headings):
        block_end = headings[index + 1].start() if index + 1 < len(headings) else len(source)
        block = source[match.end():block_end]
        fields = list(REGISTER_FIELD.finditer(block))
        statuses = [field[2].strip() for field in fields if field[1] == "상태"]
        triggers = [field for field in fields if field[1] == "재검토 조건"]
        if not (DECISION_TITLE_PREFIX.match(match[2]) or triggers or any(status.startswith("`") for status in statuses)):
            continue
        decision = DECISION_HEADING.fullmatch(match[0])
        if decision is None:
            raise ValueError("the Decision register has a malformed Decision heading")
        decision_id = decision[1]
        if decision_id in decision_ids:
            raise ValueError("the accepted Decision register repeats a Question decision ID")
        decision_ids.add(decision_id)
        if len(statuses) != 1:
            raise ValueError(f"Decision {decision_id} has no unambiguous maintained status")
        status = re.fullmatch(r"`([^`]+)`", statuses[0])
        if status is None or status[1] not in DECISION_STATUSES:
            raise ValueError(f"Decision {decision_id} has an unknown maintained status")
        if status[1] == "accepted":
            accepted_ids.append(decision_id)
            if len(triggers) != 1:
                raise ValueError(
                    f"accepted Decision {decision_id} has no unambiguous revisit-trigger section"
                )
            trigger = triggers[0]
            following_field = re.search(r"^\S", block[trigger.end():], re.MULTILINE)
            body_end = trigger.end() + following_field.start() if following_field else len(block)
            if not trigger[2].strip() and not REGISTER_TRIGGER_BODY.search(block[trigger.end():body_end]):
                raise ValueError(f"accepted Decision {decision_id} has an empty revisit-trigger section")

    if not accepted_ids:
        raise ValueError("the Decision register has no accepted Question decisions")

    first_section = next((heading.start() for heading in headings if len(heading[1]) == 2), len(source))
    unresolved = [field for field in REGISTER_FIELD.finditer(source) if field[1] == "미해결 필수 제품 질문"]
    if len(unresolved) != 1 or unresolved[0].start() >= first_section or not unresolved[0][2].strip():
        raise ValueError("the Decision register has no unambiguous unresolved-question state")
    declaration = unresolved[0][2].strip()
    active: list[str]
    if declaration == "없음":
        active = []
    else:
        active = DECISION_ID.findall(declaration)
        normalized = re.sub(r"[` ,·]", "", declaration)
        if not active or normalized != "".join(active):
            raise ValueError("the Decision register unresolved-question state is not a bounded ID list")
        if len(active) != len(set(active)) or any(value not in accepted_ids for value in active):
            raise ValueError("the Decision register names an unknown or duplicate active trigger")

    return {"assessed_decision_ids": accepted_ids, "active_decision_revisit_triggers": active}


def valid_decision_register_facts(facts):
    if not isinstance(facts, dict) or facts.keys() != {"assessed_decision_ids", "active_decision_revisit_triggers"}:
        return False
    ids = facts["assessed_decision_ids"]
    triggers = facts["active_decision_revisit_triggers"]
    return (isinstance(ids, list) and bool(ids)
            and all(isinstance(value, str) and DECISION_ID.fullmatch(value) for value in ids)
            and len(set(ids)) == len(ids) and isinstance(triggers, list)
            and all(isinstance(value, str) and value in ids for value in triggers)
            and len(set(triggers)) == len(triggers))


def assessed_decision_ids(source):
    if not isinstance(source, dict):
        return None
    ids = source.get("assessed_decision_ids")
    count = source.get("assessed_decision_count")
    if (source.get("kind") == "accepted_decision_register" and source.get("path") == DECISION_REGISTER_PATH
            and valid_digest(source.get("content_sha256")) and isinstance(ids, list) and ids
            and all(isinstance(value, str) and re.fullmatch(r"Q[0-9]+(?:-[A-Z])?", value) for value in ids)
            and len(set(ids)) == len(ids) and type(count) is int and count == len(ids)):
        return ids
    return None


def revisit_assessment_complete(capsule):
    ids = assessed_decision_ids(capsule.get("decision_revisit_trigger_source"))
    triggers = capsule.get("active_decision_revisit_triggers")
    return (capsule.get("decision_revisit_trigger_assessment") == REVISIT_ASSESSMENT and ids is not None
            and isinstance(triggers, list) and all(isinstance(value, str) and value in ids for value in triggers)
            and len(set(triggers)) == len(triggers))


def no_active_revisit_triggers(capsule):
    return revisit_assessment_complete(capsule) and capsule["active_decision_revisit_triggers"] == []


def failed_revisit_assessment_valid(result):
    source = result.get("decision_revisit_trigger_source")
    return (result.get("decision_revisit_trigger_assessment") == FAILED_REVISIT_ASSESSMENT
            and "active_decision_revisit_triggers" in result and result["active_decision_revisit_triggers"] is None
            and isinstance(source, dict) and source.get("kind") == "accepted_decision_register"
            and source.get("path") == DECISION_REGISTER_PATH and "content_sha256" in source
            and (source["content_sha256"] is None or valid_digest(source["content_sha256"]))
            and source.get("assessed_decision_ids") == []
            and type(source.get("assessed_decision_count")) is int and source["assessed_decision_count"] == 0)


def capsule_revisit_errors(capsule, *, has_result, official_passed):
    assessment = capsule.get("decision_revisit_trigger_assessment")
    if not has_result:
        if official_passed:
            return ["passed official V11 requires a usable result and a completed Decision assessment"]
        if not all(key in capsule and capsule[key] == expected for key, expected in (
                ("decision_revisit_trigger_assessment", "not_run"),
                ("active_decision_revisit_triggers", None), ("decision_revisit_trigger_source", None))):
            return ["capsule without a usable official V11 result contains inconsistent revisit assessment evidence"]
        return []
    errors = []
    if official_passed and not no_active_revisit_triggers(capsule):
        errors.append("passed official V11 requires a completed Decision assessment with no active revisit triggers")
    if assessment == REVISIT_ASSESSMENT or failed_revisit_assessment_valid(capsule):
        if not decision_source_matches(capsule, qualification_input(capsule, DECISION_REGISTER_PATH)):
            errors.append("Decision assessment disagrees with the candidate Decision register")
    elif not failed_revisit_assessment_valid(capsule):
        errors.append("capsule has invalid unassessed V11 revisit evidence")
    return errors


def technical_prerequisites_passed(capsule):
    """Compute readiness from observed stages, independently of archive state and claimed readiness."""
    def stage(name):
        value = capsule.get(name)
        return value if isinstance(value, dict) else {}

    outcomes = capsule.get("authenticated_codex_outcomes")
    final = stage("final_aggregate")
    return (capsule.get("admission_status") == "eligible"
            and capsule.get("blocking_classification") != "candidate_changed_during_qualification"
            and final.get("status") == "succeeded"
            and type(final.get("failure_count")) is int and final["failure_count"] == 0
            and not final_capsule_process_errors(final)
            and coverage_execution_matches(stage("contract_coverage_execution"), final,
                                           qualification_input(capsule, COVERAGE_MAPPING_PATH))
            and stage("dogfood_rehearsal").get("status") == "passed"
            and all(stage(name).get("status") == "passed" for name in STAGE_INVOCATIONS)
            and capsule_provider_evidence_passed(capsule)
            and stage("official_v11").get("phase_8_ready") is True
            and no_active_revisit_triggers(capsule)
            and decision_source_matches(capsule, qualification_input(capsule, DECISION_REGISTER_PATH))
            and all(same_session_artifact_flow(capsule).values())
            and isinstance(outcomes, list) and len(outcomes) == len(V11_TARGETS)
            and all(isinstance(value, dict) and value.get("target") == target
                    and value.get("status") == "passed" and value.get("classification") == "passed"
                    for value, target in zip(outcomes, V11_TARGETS)))


def archive_prerequisite_errors(capsule):
    archive = capsule.get("evidence_archive")
    if (not isinstance(archive, dict)
            or archive.get("prerequisites_passed") is not technical_prerequisites_passed(capsule)):
        return ["capsule evidence archive prerequisite state is inconsistent"]
    return []


def pending_archive_errors(capsule):
    archive = capsule.get("evidence_archive")
    prerequisites = archive.get("prerequisites_passed") if isinstance(archive, dict) else None
    if (type(prerequisites) is not bool or archive.get("status") != "pending"
            or capsule.get("phase_8_ready") is not False
            or archive.get("candidate_head") != capsule.get("validated_candidate_head")
            or any(key in archive for key in ARCHIVE_VERDICT_DETAILS)
            or "execution_stop" in capsule or "lifecycle_failure" in capsule):
        return ["archive does not contain a truthful pre-verification gate snapshot"]
    blocker = capsule.get("blocking_classification")
    if (not isinstance(blocker, str) or not blocker
            or prerequisites != (blocker == ARCHIVE_PENDING_BLOCKER)
            or (prerequisites and capsule.get("admission_status") != "eligible")):
        return ["pre-verification gate snapshot has a contradictory archive blocker or admission verdict"]
    return archive_prerequisite_errors(capsule)


def gate_invocation_counts(capsule):
    def attempted(name):
        stage = capsule.get(name)
        return int(isinstance(stage, dict) and stage.get("status") is not None and stage["status"] != "not_run")

    return {
        "final": attempted("final_aggregate"),
        "dogfood_rehearsal": attempted("dogfood_rehearsal"),
        "provider_live_qualification": attempted("live_provider_qualification"),
        "preflight": attempted("preflight"),
        "official_v11": attempted("official_v11"),
        "credential_audit": attempted("credential_retention_audit"),
    }


def gate_result_projection(capsule):
    archive = capsule["evidence_archive"]
    return {
        "kind": "validation_gate_result",
        "candidate_head": capsule.get("validated_candidate_head"),
        "status": "passed" if capsule["phase_8_ready"] else "blocked",
        "blocking_classification": capsule.get("blocking_classification"),
        "invocation_counts": gate_invocation_counts(capsule),
        "evidence_archive_status": archive["status"],
        **({"execution_stop": capsule["execution_stop"]} if "execution_stop" in capsule else {}),
        **{key: archive[key] for key in ARCHIVE_VERDICT_DETAILS if key in archive},
    }


def terminal_result_matches(result, capsule, capsule_hash):
    archive = capsule.get("evidence_archive")
    ready = capsule.get("phase_8_ready")
    if (not isinstance(archive, dict) or archive.get("status") not in (
            "not_run", "creation_failed", "verification_failed", "verified")
            or type(ready) is not bool or (ready and archive["status"] != "verified")
            or not isinstance(capsule_hash, str) or re.fullmatch(r"[0-9a-f]{64}", capsule_hash) is None
            or not isinstance(result, dict)):
        return False
    expected = {**gate_result_projection(capsule), "capsule_sha256": capsule_hash}
    return encoded(result) == encoded(expected)


def final_command_errors(command, *, spawn_failed):
    if "cleanup" in command and not valid_cleanup(command["cleanup"]) and command["cleanup"] is not None:
        return ["Final command cleanup receipt is invalid"]
    if command.get("outcome") == "succeeded" and not successful_execution(command, spawn_failed=spawn_failed):
        return ["successful Final command lacks successful process evidence, cooperative cleanup or captured streams"]
    return []


def final_capsule_process_errors(final):
    if not isinstance(final, dict):
        return []
    commands = final.get("commands")
    if not isinstance(commands, list):
        return ["Final capsule has no command records"] if final.get("status") == "succeeded" else []
    errors = []
    for index, command in enumerate(commands, 1):
        if not isinstance(command, dict):
            errors.append(f"Final command {index} is not a process record")
            continue
        errors.extend(f"Final command {index}: {error}" for error in
                      final_command_errors(command, spawn_failed=command.get("spawn_error") is not False))
    return errors


def stage_view(accepted, reported_status, execution):
    return {"status": "passed" if accepted else "failed", "reported_status": reported_status,
            "execution": process_view(execution), "streams": captured_streams(execution)}


def provider_qualification_passed(evidence, candidate_head, expected_model, source_identity):
    if not isinstance(evidence, dict):
        return False
    authorization = evidence.get("authorization")
    provider = evidence.get("provider")
    fixture = evidence.get("fixture")
    success = evidence.get("success")
    degradation = evidence.get("degradation")
    retained = evidence.get("retained_evidence")
    return bool(
        type(evidence.get("schema_version")) is int and evidence["schema_version"] == 1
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
        and fixture.get("source_locator") == PROVIDER_SOURCE_LOCATOR
        and type(fixture.get("source_count")) is int and fixture["source_count"] == 1
        and valid_qualification_input(PROVIDER_SOURCE_PATH, source_identity)
        and type(fixture.get("original_bytes")) is int and type(fixture.get("maintained_bytes")) is int
        and fixture["original_bytes"] == fixture["maintained_bytes"] == source_identity["bytes"]
        and fixture.get("content_sha256") == source_identity["content_sha256"]
        and type(fixture.get("transmitted_bytes")) is int
        and 0 < fixture["transmitted_bytes"] <= fixture["original_bytes"] <= PROVIDER_MAX_SOURCE_BYTES
        and isinstance(success, dict)
        and success.get("guarded_outcome") == "dispatched_and_completed"
        and success.get("provider_request_outcome") == "completed"
        and success.get("transmission_outcome") == "transmitted"
        and type(success.get("semantic_annotation_count")) is int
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


def capsule_provider_evidence_passed(capsule):
    stage = capsule.get("live_provider_qualification")
    configuration = capsule.get("gate_configuration")
    if not isinstance(stage, dict) or not isinstance(configuration, dict):
        return False
    transmission = configuration.get("provider_external_transmission")
    return (isinstance(transmission, dict)
            and transmission.get("authorization_assertion") == PROVIDER_AUTHORIZATION_ASSERTION
            and configuration.get("provider_authorization_assertion_id") == PROVIDER_AUTHORIZATION_ASSERTION
            and provider_qualification_passed(stage.get("evidence"), capsule.get("validated_candidate_head"),
                configuration.get("provider_model"), qualification_input(capsule, PROVIDER_SOURCE_PATH)))


def final_use_view(invocation, digest):
    return {"gate_invocation": invocation, "final_sha256": digest}


def final_use_matches(value, invocation, digest):
    return (isinstance(invocation, str) and bool(invocation) and valid_digest(digest)
            and value == final_use_view(invocation, digest))


def qualification_final_use(state, candidate, path, invocation, digest):
    if (not isinstance(state, dict) or state.get("same_gate_final_valid") is not True
            or state.get("validated_head") != candidate or state.get("final_artifact") != path):
        return None
    use = final_use_view(state.get("gate_invocation"), state.get("final_sha256"))
    return use if final_use_matches(use, invocation, digest) else None


def v11_qualification_view(qualification, candidate, final_path):
    if not isinstance(qualification, dict):
        return None
    invocation, digest = qualification.get("gate_invocation"), qualification.get("final_sha256")
    observations = {}
    for boundary in V11_QUALIFICATION_BOUNDARIES:
        observation = qualification.get(boundary)
        if isinstance(observation, dict):
            observations[boundary] = {
                **{key: observation.get(key) for key in V11_OBSERVATION_FIELDS},
                "final_use": qualification_final_use(observation, candidate, final_path, invocation, digest),
            }
    return {"status": qualification.get("status"), "observations": observations}


def v11_observation_passed(observation, candidate, invocation, digest):
    return (observation.get("head") == candidate and observation.get("validated_head") == candidate
            and all(observation.get(name) is True for name in V11_OBSERVATION_FIELDS[3:])
            and final_use_matches(observation.get("final_use"), invocation, digest))


def v11_qualification_errors(view, candidate, invocation, digest):
    observations = view.get("observations") if isinstance(view, dict) else None
    if (not isinstance(observations, dict) or set(observations) != set(V11_QUALIFICATION_BOUNDARIES)
            or not isinstance(invocation, str) or not invocation or not valid_digest(digest)):
        return ["V11 qualification requires observed start, end and publication for the exact gate"]
    for boundary, value in observations.items():
        if (not isinstance(value, dict) or set(value) != {*V11_OBSERVATION_FIELDS, "final_use"}
                or value["status"] not in ("passed", "failed") or value["validated_head"] != candidate
                or (value["head"] is not None and (not isinstance(value["head"], str)
                    or not re.fullmatch(r"[0-9a-f]{40}", value["head"])))
                or any(type(value[name]) is not bool for name in V11_OBSERVATION_FIELDS[3:])
                or (value["final_use"] is not None and (not value["same_gate_final_valid"] or not final_use_matches(
                    value["final_use"], invocation, digest)))
                or (value["status"] == "passed") != v11_observation_passed(value, candidate, invocation, digest)):
            return [f"invalid V11 {boundary} qualification observation"]
    if observations["start"]["status"] != "passed":
        return ["completed V11 requires a passed start observation"]
    expected = "passed" if all(value["status"] == "passed" for value in observations.values()) else "failed"
    if view.get("status") != expected:
        return ["V11 qualification verdict disagrees with its observations"]
    return []


def same_session_artifact_flow(capsule):
    invocation, digest = capsule.get("gate_invocation"), capsule.get("final_summary_sha256")

    def used(stage):
        value = capsule.get(stage)
        return isinstance(value, dict) and final_use_matches(value.get("final_use"), invocation, digest)

    return {
        "final_artifact_produced_by_gate": valid_digest(digest),
        "v11_preflight_consumed_same_gate_final_artifact": used("preflight"),
        "official_v11_consumed_same_gate_final_artifact": used("official_v11"),
    }


def audit_passed(value):
    return (isinstance(value, dict) and value.get("kind") == AUDIT_KIND
            and value.get("status") == "passed"
            and all(type(value.get(key)) is int and value[key] == 0 for key in AUDIT_COUNTS))


def audit_view(value, execution=None):
    if execution is None:
        return {"status": "not_run", **dict.fromkeys(AUDIT_COUNTS, 0)}
    value = value if isinstance(value, dict) else {}
    reported = value.get("status")
    receipt = stage_view(audit_passed(value) and command_passed(execution),
                         reported if reported in ("passed", "failed") else None, execution)
    return {**receipt, **{key: nonnegative_integer(value.get(key)) for key in AUDIT_COUNTS}}


def final_artifact_errors(stage, digest):
    if not isinstance(stage, dict) or "result_error" not in stage:
        return []
    error = stage["result_error"]
    if error in (SUMMARY_WRITE_FAILED, COMMAND_RECEIPT_WRITE_FAILED):
        return ([] if digest is None and stage.get("status") in ("failed", "interrupted")
                else ["Final write failure claims a persisted or successful result"])
    without_digest = error in ("missing_result", "unreadable_result")
    known = without_digest or error in ("invalid_result", "result_mismatch", "binding_failed")
    digest_valid = (digest is None if without_digest else
                    isinstance(digest, str) and re.fullmatch(r"[0-9a-f]{64}", digest) is not None)
    if (not known or not digest_valid or stage.get("status") != "failed"
            or any(type(stage.get(key)) is not int or stage[key] != 0 for key in ("command_count", "failure_count"))
            or stage.get("commands") != [] or "stop_cause" in stage or "unstarted_commands" in stage):
        return ["unusable Final result has inconsistent failure evidence"]
    return []


def interruption_signal(cause):
    if (isinstance(cause, dict) and set(cause) == {"kind", "signal"}
            and cause["kind"] == "interruption" and type(cause["signal"]) is int and cause["signal"] in (2, 15)):
        return cause["signal"]
    return None


def command_stopped(execution):
    return (interruption_signal(execution.get("stop_cause")) is not None
            or execution.get("receipt_error") == COMMAND_RECEIPT_WRITE_FAILED)


def execution_stop_errors(capsule):
    if "execution_stop" not in capsule:
        return []
    stop = capsule["execution_stop"]
    if not isinstance(stop, dict) or set(stop) != {
            "stage", "reason", "execution", "completed_stages", "unstarted_stages"}:
        return ["invalid gate execution stop"]
    stage, reason, execution = stop["stage"], stop["reason"], stop["execution"]
    if (stage not in GATE_STAGE_ORDER or reason not in ("interrupted", COMMAND_RECEIPT_WRITE_FAILED)
            or not valid_process_view(execution) or capsule.get("phase_8_ready") is not False):
        return ["invalid gate execution stop"]
    index = GATE_STAGE_ORDER.index(stage)
    archive = capsule.get("evidence_archive", {})
    if (stop["completed_stages"] != list(GATE_STAGE_ORDER[:index])
            or stop["unstarted_stages"] != list(GATE_STAGE_ORDER[index + 1:])
            or not isinstance(archive, dict)
            or archive.get("status") != ("verification_failed" if stage == "archive_verification" else "not_run")):
        return ["gate execution stop disagrees with lifecycle progress"]
    number = execution["stop_signal"]
    if reason == "interrupted" or number is not None:
        if (number not in (2, 15) or execution["outcome"] != "terminated" or not execution["stopped"]
                or execution["wrapper_exit_code"] != 128 + number):
            return ["gate execution stop has inconsistent signal evidence"]
    if stage == "archive_verification" and reason == "interrupted" and archive.get("verification_interruption") != execution:
        return ["archive verification stop disagrees with its interruption receipt"]
    if stage == "final":
        final = capsule.get("final_aggregate", {})
        commands = final.get("commands") if isinstance(final, dict) else None
        if (reason != COMMAND_RECEIPT_WRITE_FAILED or not isinstance(commands, list) or not commands
                or not isinstance(commands[-1], dict) or type(commands[-1].get("spawn_error")) is not bool
                or process_view(commands[-1], spawn_failed=commands[-1]["spawn_error"]) != execution):
            return ["Final command receipt stop disagrees with its last observed command"]
    if stage in STAGE_INVOCATIONS or stage == "dogfood_rehearsal":
        phase = capsule.get(stage)
        expected = execution if reason == "interrupted" else {**execution, "outcome": "failed", "wrapper_exit_code": 2}
        phase_execution = phase.get("execution") if isinstance(phase, dict) else None
        if stage == "dogfood_rehearsal" and isinstance(phase_execution, dict):
            phase_execution = phase_execution.get("process")
        if phase_execution != expected or phase.get("status") not in ("failed", "environment_blocked"):
            return ["gate execution stop disagrees with its stage receipt"]
    return []


def candidate_continuity_errors(capsule):
    """Require the producer's exact successful observation sequence for a promotable verdict."""
    archive = capsule.get("evidence_archive")
    terminal_ready = (capsule.get("phase_8_ready") is True and isinstance(archive, dict)
                      and archive.get("status") == "verified")
    if not terminal_ready and not (isinstance(archive, dict) and archive.get("prerequisites_passed") is True):
        return []
    boundaries = ARCHIVE_CONTINUITY_BOUNDARIES
    if terminal_ready or archive.get("publication_status") == "archive_changed_or_unavailable":
        boundaries += (TERMINAL_CONTINUITY_BOUNDARY,)
    observations = capsule.get("candidate_continuity_checks")
    if (not isinstance(observations, list) or len(observations) != len(boundaries)
            or any(not isinstance(check, dict) or check.get("boundary") != boundary
                   for check, boundary in zip(observations, boundaries))):
        return ["candidate continuity requires the complete ordered gate observations"]
    candidate = capsule.get("validated_candidate_head")
    expected = {"expected_candidate_head": candidate, "observed_candidate_head": candidate,
                "head_unchanged": True, "dirty_entry_count": 0, "dirty_entries": []}

    def passed(check):
        return (isinstance(check, dict) and check.get("name") == CANDIDATE_CHECK
                and check.get("status") == "passed" and encoded(check.get("details")) == encoded(expected))

    errors = [f"candidate continuity at {check['boundary']} lacks a clean exact-candidate observation"
              for check in observations if not passed(check)]
    if not passed(capsule.get("pre_final_candidate_check")):
        errors.append("pre-Final continuity lacks a clean exact-candidate observation")
    return errors


def stage_lifecycle_errors(capsule):
    def status(name):
        stage = capsule.get(name)
        return stage.get("status") if isinstance(stage, dict) else None

    blocker = capsule.get("blocking_classification")
    final = status("final_aggregate")
    coverage = status("contract_coverage_execution")
    rehearsal = status("dogfood_rehearsal")
    provider = status("live_provider_qualification")
    preflight = status("preflight")
    official = status("official_v11")
    audit = status("credential_retention_audit")
    external_started = any(value not in (None, "not_run") for value in (provider, preflight, official, audit))
    after_provider = any(value not in (None, "not_run") for value in (preflight, official, audit))
    outcomes = capsule.get("authenticated_codex_outcomes")
    stopped = capsule.get("execution_stop")
    checks = capsule.get("candidate_continuity_checks", [])
    if not isinstance(checks, list):
        return ["candidate continuity checks must be a list"]
    continuity_failed = any(isinstance(check, dict) and check.get("status") != "passed" for check in checks)
    if continuity_failed and (blocker != "candidate_changed_during_qualification" or capsule.get("phase_8_ready") is not False):
        return ["failed candidate continuity disagrees with the gate blocker"]
    if final in (None, "not_run"):
        return ["final-not-run state contains later-stage evidence"] if external_started or outcomes else []
    if final != "succeeded" or capsule["final_aggregate"].get("failure_count") != 0:
        return ["Final failure disagrees with gate blocker or later stages"] if (
            blocker != "final_failed" or external_started or outcomes) else []
    if blocker == "candidate_changed_during_qualification":
        if not continuity_failed:
            return ["candidate mutation blocker lacks a failed continuity check"]
        return []
    if coverage == "failed" or blocker == "contract_coverage_execution_failed":
        if coverage != "failed" or blocker != "contract_coverage_execution_failed" or external_started or outcomes:
            return ["contract execution failure disagrees with gate blocker or later stages"]
        return []
    if rehearsal in ("failed", "environment_blocked"):
        return ["rehearsal failure disagrees with gate blocker or later stages"] if (
            blocker != f"dogfood_rehearsal_{rehearsal}" or external_started or outcomes) else []
    if provider != "passed":
        return ["provider failure disagrees with gate blocker or later stages"] if (
            provider != "failed" or blocker != "provider_live_qualification_failed" or after_provider or outcomes) else []
    if official in (None, "not_run"):
        return ["preflight failure disagrees with gate blocker or later stages"] if (
            preflight != "failed" or blocker != "v11_preflight_failed" or outcomes
            or audit not in (None, "not_run")) else []
    if audit == "failed":
        expected = "credential_retention_audit_failed"
    elif official == "failed" and (audit == "passed" or (audit == "not_run"
            and isinstance(stopped, dict) and stopped.get("stage") == "official_v11")):
        expected = "v11_failed"
    elif official == audit == "passed":
        archive_status = status("evidence_archive")
        if archive_status not in ("not_run", "pending", "creation_failed", "verification_failed", "verified"):
            return ["invalid evidence archive lifecycle state"]
        expected = {"pending": ARCHIVE_PENDING_BLOCKER, "creation_failed": "evidence_archive_creation_failed",
                    "verification_failed": "evidence_archive_verification_failed"}.get(archive_status)
    else:
        return ["official V11 start requires credential-audit evidence"]
    return ["official V11 blocker classification is invalid for observed stages"] if blocker != expected else []


def capsule_stage_errors(capsule):
    errors = (final_artifact_errors(capsule.get("final_aggregate"), capsule.get("final_summary_sha256"))
              + final_capsule_process_errors(capsule.get("final_aggregate"))
              + execution_stop_errors(capsule) + candidate_continuity_errors(capsule)
              + capsule_admission_errors(capsule))
    archive = capsule.get("evidence_archive")
    ready = capsule.get("phase_8_ready") is True or (
        isinstance(archive, dict) and archive.get("prerequisites_passed") is True)
    preflight = capsule.get("preflight")
    official = capsule.get("official_v11")
    configuration = capsule.get("gate_configuration")
    flow = same_session_artifact_flow(capsule)
    coverage = capsule.get("contract_coverage_execution")
    if isinstance(coverage, dict) and coverage.get("status") == "passed" and not coverage_execution_matches(
            coverage, capsule.get("final_aggregate"), qualification_input(capsule, COVERAGE_MAPPING_PATH)):
        errors.append("passed mapped-test coverage lacks exact Final execution evidence")
    if not isinstance(configuration, dict) or configuration.get("same_session_artifact_flow") != flow:
        errors.append("same-session artifact flow disagrees with retained Final use")
    for name, stage in (("preflight", preflight), ("official_v11", official)):
        if not isinstance(stage, dict) or stage.get("status") not in ("not_run", "failed", "passed"):
            errors.append(f"invalid {name} stage")
            continue
        use = stage.get("final_use")
        if (use is not None and (stage["status"] == "not_run" or not final_use_matches(
                use, capsule.get("gate_invocation"), capsule.get("final_summary_sha256")))):
            errors.append(f"{name} Final use disagrees with the exact gate artifact")
        if stage["status"] == "passed" and use is None:
            errors.append(f"passed {name} requires observed Final use")
    if isinstance(official, dict) and official.get("status") in ("failed", "passed") and (
            not isinstance(preflight, dict) or preflight.get("status") != "passed"):
        errors.append("official V11 requires a passed preflight")
    if isinstance(official, dict):
        qualification = official.get("qualification")
        has_result = official.get("status") in ("passed", "failed") and official.get("result_error") is None
        errors += capsule_revisit_errors(capsule, has_result=has_result, official_passed=official.get("status") == "passed")
        if has_result:
            errors += v11_qualification_errors(qualification, capsule.get("validated_candidate_head"),
                capsule.get("gate_invocation"), capsule.get("final_summary_sha256"))
            if isinstance(qualification, dict) and (official.get("status") == "passed"
                    and qualification.get("status") != "passed"):
                errors.append("passed official V11 requires passed qualification observations")
        elif qualification is not None:
            errors.append("unavailable official V11 result cannot carry qualification observations")
    if isinstance(preflight, dict) and preflight.get("status") in ("failed", "passed"):
        reported = preflight.get("reported_status")
        stdout = preflight.get("stdout_identity")
        if ((reported is None and (stdout is not None or preflight.get("final_use") is not None))
                or (reported is not None and (not valid_stream_identity(stdout)
                    or stdout != captured_streams(preflight)["stdout"]))):
            errors.append("preflight response or Final use lacks capture-time stdout evidence")
        provider = capsule.get("live_provider_qualification")
        final = capsule.get("final_aggregate")
        if (not isinstance(provider, dict) or provider.get("status") != "passed"
                or not isinstance(final, dict) or final.get("status") != "succeeded"):
            errors.append("preflight requires successful Final and provider stages")
        if (preflight["status"] == "failed") != (capsule.get("blocking_classification") == "v11_preflight_failed"):
            errors.append("preflight verdict disagrees with the gate blocker")
    elif capsule.get("blocking_classification") == "v11_preflight_failed":
        errors.append("preflight blocker requires an attempted preflight")
    for name in STAGE_INVOCATIONS:
        stage = capsule.get(name)
        if ready and (not isinstance(stage, dict) or stage.get("status") != "passed"):
            errors.append(f"gate readiness requires a passed {name}")
        if not isinstance(stage, dict):
            continue
        status = stage.get("status")
        if status in ("passed", "failed") or any(key in stage for key in ("execution", "reported_status", "streams")):
            execution = stage.get("execution")
            if (status not in ("passed", "failed") or "reported_status" not in stage
                    or stage["reported_status"] not in (None, "passed", "failed")
                    or not valid_process_view(execution)
                    or not valid_streams(stage.get("streams"),
                        complete=isinstance(execution, dict) and execution.get("outcome") == "succeeded")):
                errors.append(f"invalid {name} execution receipt")
            elif status == "passed" and (stage["reported_status"] != "passed" or not process_passed(execution)):
                errors.append(f"{name} passed without successful execution and reported evidence")
        if name == "credential_retention_audit" and status == "passed" and not all(
                type(stage.get(key)) is int and stage[key] == 0 for key in AUDIT_COUNTS):
            errors.append("passed credential audit requires explicit zero counts")
        if name == "live_provider_qualification" and status == "passed":
            evidence = stage.get("evidence")
            try:
                bound = isinstance(evidence, dict) and evidence_sha256(evidence) == stage.get("evidence_sha256")
            except (ValueError, TypeError, RecursionError):
                bound = False
            if not bound or stage.get("result_error") is not None:
                errors.append("passed provider evidence digest does not bind the reported result")
            if not capsule_provider_evidence_passed(capsule):
                errors.append("passed provider qualification lacks bounded success/degradation evidence or matching authorization")
    return errors


def retained_stage_errors(capsule, processes):
    """Bind each attempted stage to its own wrapper's portable observation."""
    errors = []
    for name, (directory, subcommand) in STAGE_INVOCATIONS.items():
        stage = capsule.get(name, {})
        attempted = isinstance(stage, dict) and stage.get("status") in ("passed", "failed")
        matches = [process for process in processes
                   if process.get("artifact") == f"{directory}/result.json"]
        if len(matches) != int(attempted):
            errors.append(f"{name} invocation count disagrees with retained process evidence")
        elif attempted:
            process = matches[0]
            observed = portable_process_view(process)
            if (process["argv"][:2] != ["harness.py", subcommand] or "termination" not in process
                    or observed != stage.get("execution")):
                errors.append(f"{name} disagrees with its retained wrapper")
            streams = process.get("streams")
            if (not valid_streams(streams, complete=process.get("outcome") == "succeeded")
                    or streams != stage.get("streams")):
                errors.append(f"{name} disagrees with its retained wrapper streams")
    return errors


def final_progress_errors(summary, expected_commands):
    """Validate the outcome and ordered command coverage of an aggregate."""
    commands = summary.get("commands")
    outcome = summary.get("outcome")
    if (not isinstance(commands, list)
            or type(summary.get("command_count")) is not int or summary["command_count"] != len(commands)
            or len(commands) > len(expected_commands)
            or any(not isinstance(command, dict) or command.get("argv") != list(argv)
                   or command.get("outcome") not in PROCESS_OUTCOMES
                   for command, argv in zip(commands, expected_commands))):
        return ["invalid retained Final command coverage"]
    failures = sum(command["outcome"] != "succeeded" for command in commands)
    if type(summary.get("failure_count")) is not int or summary["failure_count"] != failures:
        return ["Final counts disagree with retained commands"]
    if any(type(command.get("wrapper_exit_code")) is not int
           or (command["wrapper_exit_code"] == 0) != (command["outcome"] == "succeeded")
           for command in commands):
        return ["Final wrapper exits disagree with retained command outcomes"]
    errors = [f"Final command {index}: {error}" for index, command in enumerate(commands, 1) for error in
              final_command_errors(command, spawn_failed=command.get("spawn_error", True) is not None)]
    if errors:
        return errors
    if any(not valid_streams(command.get("streams"), complete=outcome == "succeeded") for command in commands):
        return ["Final stream evidence is missing or malformed"]
    suffix = [list(argv) for argv in expected_commands[len(commands):]]
    if outcome == "interrupted":
        if interruption_signal(summary.get("stop_cause")) is None or summary.get("unstarted_commands") != suffix:
            return ["interrupted Final must account for the ordered unstarted commands"]
    elif (suffix or "stop_cause" in summary or "unstarted_commands" in summary or
          outcome != ("failed" if failures else "succeeded")):
        return ["completed Final has inconsistent outcome or coverage"]
    return final_timeline_errors(summary)


def execution_interval(receipt, label):
    try:
        wall_times = [datetime.fromisoformat(receipt[key]) for key in WALL_CLOCK_TIMES]
        start, end = (receipt[key] for key in MONOTONIC_TIMES)
        if (all(value.tzinfo is not None for value in wall_times)
                and type(start) is int and type(end) is int and 0 <= start <= end):
            return start, end
    except (KeyError, TypeError, ValueError):
        pass
    raise ValueError(f"{label} has an invalid execution interval")


def final_timeline_errors(summary):
    """Check that recorded leaves are serialized within the runner's Final window."""
    try:
        previous_end, aggregate_end = execution_interval(summary, "Final aggregate")
        for index, command in enumerate(summary["commands"], start=1):
            start, end = execution_interval(command, f"Final command {index}")
            if start < previous_end or end > aggregate_end:
                raise ValueError(f"Final command {index} is out of order or outside the aggregate interval")
            previous_end = end
    except ValueError as error:
        return [str(error)]
    return []


def final_evidence_errors(stage, summary, expected_commands):
    """Match the portable Final snapshot with the capsule."""
    commands = [
        {**command, "argv": [arg.removeprefix("./") if arg == "./rebuild/Cargo.toml" else arg
                             for arg in command["argv"]],
         "spawn_error": None if command["spawn"]["status"] == "started" else True}
        for command in summary["commands"]
    ]
    errors = final_progress_errors({**summary, "commands": commands}, expected_commands)
    if any(summary.get(key) != stage.get(key) for key in
           ("command_count", "failure_count", "stop_cause", "unstarted_commands", *EXECUTION_TIMES)):
        errors.append("Final counts, timing or interruption disagree with the capsule")
    outcome = summary.get("outcome")
    interrupted = outcome == "interrupted"
    expected_status = ("failed" if stage.get("result_error") == SUMMARY_WRITE_FAILED and not interrupted
                       else outcome)
    saved = stage.get("commands")
    if stage.get("status") != expected_status or not isinstance(saved, list) or len(saved) != len(commands):
        errors.append("Final capsule status or command list disagrees with retained summary")
        return errors
    for raw, portable in zip(saved, commands):
        if (not isinstance(raw, dict)
                or raw.get("spawn_error") is not (portable["spawn"]["status"] == "failed")
                or any(encoded(raw.get(key)) != encoded(portable.get(key))
                       for key in ("argv", "exit_code", "wrapper_exit_code", "outcome", "termination",
                                   "stop_cause", "cleanup", "duration_ms", "streams", "test_receipt_scope",
                                   "mapped_test_targets", *EXECUTION_TIMES))):
            errors.append("Final capsule command disagrees with retained execution or order")
    return errors


def candidate_continuity_check(
    candidate_head: str, observed_head: str | None, dirty_entry_count: int | None,
    dirty_entries: list[str] | None,
) -> dict[str, Any]:
    """Pure form of the maintained exact-candidate, clean-worktree observation."""
    head_matches = None if observed_head is None else observed_head == candidate_head
    worktree_clean = dirty_entry_count == 0
    passed = head_matches is True and worktree_clean
    return {
        "name": CANDIDATE_CHECK,
        "status": "passed" if passed else "environment_blocked",
        "summary": ("candidate HEAD matches and the worktree is clean" if passed
                    else "exact candidate HEAD and a clean worktree could not be confirmed"),
        "details": {"expected_candidate_head": candidate_head, "observed_candidate_head": observed_head,
                    "head_unchanged": head_matches, "dirty_entry_count": dirty_entry_count,
                    "dirty_entries": dirty_entries},
    }
