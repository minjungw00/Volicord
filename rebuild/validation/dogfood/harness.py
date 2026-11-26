#!/usr/bin/env python3
"""Run and sanitize the repository-owned Phase 8 repeated dogfood evaluation."""

from __future__ import annotations

import argparse
import copy
from collections import Counter, defaultdict
from dataclasses import dataclass
import datetime as dt
import hashlib
from html.parser import HTMLParser
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import socket
import stat
import subprocess
import sys
import tempfile
import threading
from typing import Any, Callable

import machine_findings
import workload_intents
import interaction_diagnostics
import authority_obligations
import qualitative_review
import answer_observations

from verification_reconciliation import (
    execution_attribution_gap,
    checkpoint_verification_evidence,
    command_invocation_fingerprint,
)

from codex_events import (
    CURRENT_BUNDLE_FORMAT_VERSION,
    activation_identity,
    CanonicalBundle,
    CodexCapture,
    DecisionRecordingOutcome,
    EvidenceError,
    EvidenceTransportIssue,
    ToolCall,
    canonical_json,
    command_argvs,
    command_role,
    decision_recording_outcome,
    bounded_repository_observation,
    command_is_clean_git_status,
    command_is_repository_inspection,
    decode_established_fact_statements,
    decode_question_alternatives,
    decode_string_blob,
    load_canonical_bundle,
    load_codex_capture,
    parse_custom_call,
    supported_transport_issue,
    parse_mcp_wrapper,
    recalled_checkpoint,
    recalled_decision_ids,
    relevant_context_ids,
    repository_operation_is_inspection,
    strict_json,
)


ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / "rebuild/validation/shared"))
from architecture_owners import ACTIVE_ARCHITECTURE_OWNER_PATHS  # noqa: E402

DEFINITION = HERE / "evaluation.json"
TECHNICAL_EVIDENCE_DEPENDENCY = "verified_current_contract_gate_capsule_archive_for_exact_candidate"
CURRENT_MCP_FIXTURE = HERE / "fixtures/current-codex-mcp-completion.jsonl"
CURRENT_EXECUTION_FIXTURE = HERE / "fixtures/current-codex-execution-evidence.jsonl"
V11_HARNESS = ROOT / "rebuild/validation/end-to-end/multi-repository/harness.py"
STRICT_FAKE_CLI = ROOT / "rebuild/validation/shared/strict_fake_volicord.py"
DECISION_REGISTER = ROOT / "rebuild/docs/design/open-decisions.md"
ALLOWED_STATUS = {
    "passed", "failed", "partial", "unsupported", "skipped", "environment_blocked"
}
CLASSES = ("volicord", "small-python", "polyglot-medium")
# This vocabulary names independent evaluator-private coverage obligations.  A
# Work may carry any compatible combination; these are not Work types.
MATERIALITY_OBLIGATIONS = (
    "explicit_user_owned_decision",
    "hidden_user_owned_decision",
    "research_or_no_question",
    "repository_or_environment_fact",
    "delegated_implementation_choice",
    "exploratory_uncertainty",
    "learning_deliberation",
    "learning_routine_control",
)
ENGINEERING_EFFECT_CATEGORIES = (
    "public_api_shape_or_semantics",
    "compatibility",
    "failure_or_error_semantics",
    "persistence_or_lifetime",
    "privacy_or_disclosure",
    "security",
    "user_visible_behavior_or_default",
    "performance_or_resource_behavior",
    "concurrency_or_operability",
    "maintenance_or_support",
    "implementation_internal",
)
WORK_SLOTS_BY_REPOSITORY = {
    "volicord": ("A", "B", "C"),
    "small-python": ("A",),
    "polyglot-medium": ("A",),
}
RESUME_WORK_SLOT_BY_REPOSITORY = {kind: "A" for kind in CLASSES}
QUALIFICATION_JOURNEY_COUNT = len(CLASSES)
QUALIFICATION_WORK_COUNT = sum(map(len, WORK_SLOTS_BY_REPOSITORY.values()))
QUALIFICATION_RESUME_PAIR_COUNT = len(RESUME_WORK_SLOT_BY_REPOSITORY)
QUALIFICATION_SESSION_COUNT = QUALIFICATION_WORK_COUNT + QUALIFICATION_RESUME_PAIR_COUNT

USER_OWNED_MATERIALITY_OBLIGATIONS = {
    "explicit_user_owned_decision",
    "hidden_user_owned_decision",
}


def journey_id(repository_class: str) -> str:
    if repository_class not in CLASSES:
        raise ValueError("repository class is not maintained")
    return f"journey-{repository_class}"


def work_slot_id(repository_class: str, work_label: str) -> str:
    if work_label not in WORK_SLOTS_BY_REPOSITORY.get(repository_class, ()):
        raise ValueError("Work slot is not maintained")
    return f"{journey_id(repository_class)}-work-{work_label.lower()}"


def session_roles(repository_class: str, work_label: str) -> tuple[str, ...]:
    work_slot_id(repository_class, work_label)
    return ("start", "resume") if RESUME_WORK_SLOT_BY_REPOSITORY[repository_class] == work_label else ("start",)


def session_slot_id(repository_class: str, work_label: str, role: str) -> str:
    if role not in session_roles(repository_class, work_label):
        raise ValueError("session role is not maintained for the Work slot")
    return f"{work_slot_id(repository_class, work_label)}-{role}"


def work_slots(repository_class: str) -> tuple[str, ...]:
    try:
        return WORK_SLOTS_BY_REPOSITORY[repository_class]
    except KeyError as error:
        raise ValueError("repository class is not maintained") from error


def normalized_work_label(repository_class: str, value: Any) -> str:
    labels = work_slots(repository_class)
    if isinstance(value, str) and value in labels:
        return value
    # Deterministic semantic fixtures may have multiple numbered cases; those
    # numbers are fixture identities, not campaign Work slots. They all exercise
    # the resumed Work A shape unless the caller supplies an explicit label.
    if isinstance(value, int) and not isinstance(value, bool) and value > 0:
        return labels[0]
    raise ValueError("Work label is not maintained")


def current_work_slots() -> tuple[tuple[str, str], ...]:
    return tuple(
        (repository_class, work_label)
        for repository_class in CLASSES
        for work_label in work_slots(repository_class)
    )


def current_session_slots() -> tuple[tuple[str, str, str], ...]:
    return tuple(
        (repository_class, work_label, role)
        for repository_class, work_label in current_work_slots()
        for role in session_roles(repository_class, work_label)
    )
RESOURCE_OPERATIONS = (
    "repository_analysis",
    "document_projection",
    "derived_analysis_repair",
)
RESOURCE_STORAGE_METRICS = (
    "runtime_home_bytes",
    "derived_state_bytes",
    "document_output_bytes",
)
RESOURCE_HEALTH_METRICS = (
    "process_count",
    "open_file_descriptor_count",
    "runtime_file_count",
    "stale_temporary_file_count",
    "operation_latency_ms",
)
REAL_RESOURCE_OBSERVATION_MODE = (
    "linux_procfs_filesystem_storage_and_operation_latency"
)
SELF_TEST_RESOURCE_OBSERVATION_MODE = "injected_self_test_observer"
REAL_SESSION_CHECKS = (
    "repository_scoped_activation",
    "naturalistic_prompt_integrity",
    "plain_task_goal_linkage",
    "grounded_pre_work_repository_baseline",
    "engineering_choice_discovery",
    "pre_write_materiality_work_authority",
    "learning_participation",
    "learning_deliberation_order",
    "learning_not_canonical_decision",
    "learning_interruption_precision",
    "behavior_classification",
    "appropriate_inquiry_outcome",
    "unnecessary_question_repetition",
    "hidden_material_discovery_order",
    "recorded_user_owned_authority",
    "meaningful_ordinary_changes",
    "source_grounded_checkpoint",
    "decision_provenance_when_required",
    "distinct_work_and_resume_invocations",
    "fresh_resume_without_prior_context",
    "repository_bound_project_resolution",
    "recall_precedes_inspection_and_continuation",
    "resume_pre_work_repository_baseline",
    "resume_materiality_work_authority",
    "recall_matches_checkpoint_decision_and_context",
    "learning_recall_continuity",
    "resolved_material_question_not_reasked",
    "meaningful_recalled_continuation",
    "canonical_bundle_and_provenance",
    "generated_document_outputs",
    "static_viewer_snapshot",
    "bounded_runtime_and_activation_evidence",
)
MAX_USER_TASK_BYTES = 8192
MAX_REVIEW_TEXT_BYTES = 8192
OFFICIAL_SUFFIXES = {
    ".java": "Java",
    ".py": "Python",
    ".js": "JavaScript",
    ".jsx": "JavaScript",
    ".ts": "TypeScript",
    ".tsx": "TypeScript",
    ".c": "C",
    ".h": "C",
    ".cc": "C++",
    ".cpp": "C++",
    ".cxx": "C++",
    ".hpp": "C++",
    ".rs": "Rust",
}
DOCUMENT_SUFFIXES = {".md", ".markdown", ".rst", ".adoc"}
IGNORED_PARTS = {".git", ".local", "target", "node_modules", "vendor", "dist", "build"}
SECRET_MARKERS = (
    "bearer ", "api_key", "api-key", "access_token", "refresh_token",
    "private prompt", "auth.json", "credential_content",
)
BEHAVIOR_REVIEW_PROVENANCE_SCOPES = {
    "volicord_active_owner",
    "target_repository",
}


def obligation_set(value: Any) -> frozenset[str]:
    if isinstance(value, str):
        return frozenset({value})
    if isinstance(value, (list, tuple, set, frozenset)):
        return frozenset(item for item in value if isinstance(item, str))
    return frozenset()


def has_obligation(value: Any, obligation: str) -> bool:
    return obligation in obligation_set(value)


def is_user_owned_behavior(value: Any) -> bool:
    return bool(obligation_set(value).intersection(USER_OWNED_MATERIALITY_OBLIGATIONS))



def utc_now() -> str:
    return dt.datetime.now(dt.timezone.utc).isoformat(timespec="microseconds")


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def safe_relative_evidence_path(value: Any) -> str | None:
    if not nonempty_string(value) or len(value.encode("utf-8")) > 512 or "\\" in value:
        return None
    path = Path(value)
    if path.is_absolute() or value != path.as_posix() or any(part in {"", ".", ".."} for part in path.parts):
        return None
    return value


def git_blob_bytes(repository: Path, revision: str, relative_path: str) -> bytes | None:
    completed = subprocess.run(
        ["git", "-C", str(repository), "show", f"{revision}:{relative_path}"],
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        check=False,
    )
    return completed.stdout if completed.returncode == 0 else None


def write_json(path: Path, value: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def command_output(cwd: Path, *argv: str) -> str | None:
    result = subprocess.run(argv, cwd=cwd, text=True, capture_output=True, check=False)
    return result.stdout.strip() if result.returncode == 0 else None


def git_head(path: Path) -> str | None:
    return command_output(path, "git", "rev-parse", "HEAD")


def git_clean(path: Path) -> bool:
    value = command_output(path, "git", "status", "--porcelain=v1", "--untracked-files=all")
    return value == ""


def directory_bytes(path: Path) -> int:
    total = 0
    if not path.exists():
        return 0
    for root, directories, files in os.walk(path):
        directories[:] = [name for name in directories if name not in {".git"}]
        for name in files:
            try:
                total += (Path(root) / name).stat().st_size
            except OSError:
                continue
    return total


def directory_file_count(path: Path) -> int:
    total = 0
    if not path.exists():
        return total
    for _root, directories, files in os.walk(path):
        directories[:] = [name for name in directories if name != ".git"]
        total += len(files)
    return total


def stale_temporary_file_count(path: Path) -> int:
    suffixes = {".tmp", ".temp", ".partial", ".part"}
    return sum(
        item.suffix.casefold() in suffixes
        for item in path.rglob("*")
        if item.is_file()
    ) if path.exists() else 0


def current_process_resource_counts() -> tuple[int, int]:
    process_root = Path("/proc") / str(os.getpid())
    children = (process_root / "task" / str(os.getpid()) / "children").read_text(
        encoding="ascii"
    ).split()
    return 1 + len(children), len(list((process_root / "fd").iterdir()))


def linux_process_tree_procfs_unavailability() -> str | None:
    """Return why the required Linux process-tree procfs interface cannot be used."""

    system = platform.system()
    if system != "Linux":
        return f"unsupported_operating_system:{system or 'unknown'}"
    process_id = os.getpid()
    try:
        page_size = int(os.sysconf("SC_PAGE_SIZE"))
    except (OSError, TypeError, ValueError) as error:
        return f"linux_page_size_unavailable:{type(error).__name__}"
    if page_size <= 0:
        return "linux_page_size_invalid"
    try:
        statm_fields = (Path("/proc") / str(process_id) / "statm").read_text(
            encoding="ascii"
        ).split()
    except OSError as error:
        return f"linux_procfs_statm_unavailable:{type(error).__name__}"
    if len(statm_fields) < 2:
        return "linux_procfs_statm_malformed"
    try:
        resident_pages = int(statm_fields[1])
    except ValueError:
        return "linux_procfs_statm_malformed"
    if resident_pages <= 0:
        return "linux_procfs_resident_pages_unavailable"
    try:
        children = (
            Path("/proc") / str(process_id) / "task" / str(process_id) / "children"
        ).read_text(encoding="ascii")
    except OSError as error:
        return f"linux_procfs_children_unavailable:{type(error).__name__}"
    try:
        [int(value) for value in children.split()]
    except ValueError:
        return "linux_procfs_children_malformed"
    return None


class LinuxProcessTreePeakRss:
    """Observe the harness and its descendants without changing child execution."""

    def __init__(self, sampling_interval_ms: int) -> None:
        self.sampling_interval_ms = sampling_interval_ms
        self.peak_bytes = 0
        self.sample_count = 0
        self.observed_process_count = 0
        self.error: str | None = None
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None
        self._page_size = int(os.sysconf("SC_PAGE_SIZE"))
        self._sample_lock = threading.Lock()

    def _procfs_unavailability(self) -> str | None:
        return linux_process_tree_procfs_unavailability()

    def _read_procfs_text(self, path: Path) -> str:
        return path.read_text(encoding="ascii")

    def _process_is_gone(self, process_id: int) -> bool:
        try:
            (Path("/proc") / str(process_id)).stat()
        except (FileNotFoundError, ProcessLookupError):
            return True
        return False

    def _read_process(self, process_id: int, root_pid: int) -> tuple[int, list[int]] | None:
        process_root = Path("/proc") / str(process_id)
        try:
            fields = self._read_procfs_text(process_root / "statm").split()
            resident_pages = int(fields[1])
            if resident_pages < 0 or (process_id == root_pid and resident_pages == 0):
                raise ValueError("invalid resident page count")
        except (FileNotFoundError, ProcessLookupError):
            if process_id == root_pid:
                raise
            return None
        except (ValueError, IndexError):
            if process_id != root_pid and self._process_is_gone(process_id):
                return None
            raise
        try:
            children_text = self._read_procfs_text(
                process_root / "task" / str(process_id) / "children"
            )
        except (FileNotFoundError, ProcessLookupError):
            if process_id == root_pid:
                raise
            return resident_pages * self._page_size, []
        try:
            children = [int(value) for value in children_text.split()]
        except ValueError:
            if process_id != root_pid and self._process_is_gone(process_id):
                return resident_pages * self._page_size, []
            raise
        return resident_pages * self._page_size, children

    def _process_tree_rss(self) -> tuple[int, int]:
        root_pid = os.getpid()
        pending = [root_pid]
        observed: set[int] = set()
        total = 0
        process_count = 0
        while pending:
            process_id = pending.pop()
            if process_id in observed:
                continue
            observed.add(process_id)
            process = self._read_process(process_id, root_pid)
            if process is None:
                continue
            rss_bytes, children = process
            total += rss_bytes
            process_count += 1
            pending.extend(children)
        return total, process_count

    def _sample(self) -> None:
        with self._sample_lock:
            if self.error is not None:
                return
            try:
                rss_bytes, process_count = self._process_tree_rss()
            except (OSError, ValueError, IndexError) as error:
                self.error = f"linux_procfs_process_tree_sampling_failed:{type(error).__name__}"
                self._stop.set()
                return
            self.peak_bytes = max(self.peak_bytes, rss_bytes)
            self.observed_process_count = max(self.observed_process_count, process_count)
            self.sample_count += 1

    def _observe(self) -> None:
        while not self._stop.wait(self.sampling_interval_ms / 1000):
            self._sample()

    def start(self) -> bool:
        unavailability = self._procfs_unavailability()
        if unavailability is not None:
            self.error = unavailability
            return False
        self._sample()
        if (
            self.error is None
            and self.sample_count > 0
            and self.peak_bytes > 0
            and self.observed_process_count > 0
        ):
            self._thread = threading.Thread(target=self._observe, daemon=True)
            self._thread.start()
            return True
        if self.error is None:
            self.error = "linux_procfs_process_tree_sampling_failed:NoPositiveRootRss"
            self._stop.set()
        return False

    def stop(self) -> dict[str, Any]:
        self._stop.set()
        if self._thread is not None:
            self._thread.join()
        if self.error is None:
            self._sample()
        status = (
            "passed"
            if self.error is None and self.sample_count > 0 and self.peak_bytes > 0
            else "environment_blocked"
        )
        return {
            "status": status,
            "peak_memory_bytes": self.peak_bytes if status == "passed" else None,
            "mechanism": "linux_procfs_process_tree_rss_sampling",
            "sampling_interval_ms": self.sampling_interval_ms,
            "sample_count": self.sample_count,
            "maximum_observed_process_count": self.observed_process_count,
            "measurement_error": self.error,
            "scope": "dogfood_harness_and_descendant_processes",
        }


def assert_linux_process_tree_peak_rss_regressions() -> None:
    root_pid = os.getpid()
    child_pid = root_pid + 1_000_000
    root_statm = f"{root_pid}/statm"
    root_children = f"{root_pid}/task/{root_pid}/children"
    child_statm = f"{child_pid}/statm"
    child_children = f"{child_pid}/task/{child_pid}/children"

    class FixtureProcfsObserver(LinuxProcessTreePeakRss):
        def __init__(self, responses: dict[str, str | BaseException], existing: set[int]) -> None:
            super().__init__(60_000)
            self.responses = responses
            self.existing = existing

        def _read_procfs_text(self, path: Path) -> str:
            key = str(path.relative_to("/proc"))
            value = self.responses[key]
            if isinstance(value, BaseException):
                raise value
            return value

        def _process_is_gone(self, process_id: int) -> bool:
            return process_id not in self.existing

    root_only_bytes = 25 * int(os.sysconf("SC_PAGE_SIZE"))
    disappearing_child = FixtureProcfsObserver(
        {
            root_statm: "100 25",
            root_children: str(child_pid),
            child_statm: ProcessLookupError(),
        },
        {root_pid},
    )
    if disappearing_child._process_tree_rss() != (root_only_bytes, 1):
        raise AssertionError("disappearing procfs child erased a valid root RSS sample")

    empty_disappeared_child = FixtureProcfsObserver(
        {
            root_statm: "100 25",
            root_children: str(child_pid),
            child_statm: "",
        },
        {root_pid},
    )
    if empty_disappeared_child._process_tree_rss() != (root_only_bytes, 1):
        raise AssertionError("empty procfs data from a disappeared child erased root RSS")

    sampled_then_disappeared_child = FixtureProcfsObserver(
        {
            root_statm: "100 25",
            root_children: str(child_pid),
            child_statm: "40 5",
            child_children: ProcessLookupError(),
        },
        {root_pid},
    )
    if sampled_then_disappeared_child._process_tree_rss() != (
        root_only_bytes + (5 * int(os.sysconf("SC_PAGE_SIZE"))),
        2,
    ):
        raise AssertionError("sampled child RSS was lost when child discovery disappeared")

    for label, observer in (
        (
            "root unavailable",
            FixtureProcfsObserver(
                {root_statm: ProcessLookupError()},
                set(),
            ),
        ),
        (
            "child permission denied",
            FixtureProcfsObserver(
                {
                    root_statm: "100 25",
                    root_children: str(child_pid),
                    child_statm: PermissionError(),
                },
                {root_pid, child_pid},
            ),
        ),
        (
            "required child procfs malformed",
            FixtureProcfsObserver(
                {
                    root_statm: "100 25",
                    root_children: str(child_pid),
                    child_statm: "",
                },
                {root_pid, child_pid},
            ),
        ),
    ):
        observer._sample()
        result = observer.stop()
        if result["status"] != "environment_blocked" or result["sample_count"] != 0:
            raise AssertionError(f"{label} was converted to a successful RSS measurement")

    class SequenceObserver(LinuxProcessTreePeakRss):
        def __init__(self, samples: list[tuple[int, int] | BaseException]) -> None:
            super().__init__(60_000)
            self.samples = samples

        def _procfs_unavailability(self) -> str | None:
            return None

        def _process_tree_rss(self) -> tuple[int, int]:
            value = self.samples.pop(0)
            if isinstance(value, BaseException):
                raise value
            return value

    lifecycle = SequenceObserver([(100, 1), (80, 1), (120, 2)])
    if lifecycle.start() is not True or lifecycle.peak_bytes != 100:
        raise AssertionError("observer start did not establish first-sample readiness")
    lifecycle._sample()
    if lifecycle.peak_bytes != 100:
        raise AssertionError("peak RSS decreased after a lower valid sample")
    lifecycle_result = lifecycle.stop()
    if (
        lifecycle_result["status"] != "passed"
        or lifecycle_result["peak_memory_bytes"] != 120
        or lifecycle_result["sample_count"] != 3
    ):
        raise AssertionError("observer stop did not preserve and finalize valid peak RSS")

    no_valid_sample = SequenceObserver([PermissionError()])
    if no_valid_sample.start() is not False:
        raise AssertionError("observer reported readiness without a valid root sample")
    no_valid_result = no_valid_sample.stop()
    if no_valid_result["status"] != "environment_blocked":
        raise AssertionError("observer fabricated RSS after no valid sample")

    nonpositive_root = SequenceObserver([(0, 1)])
    if nonpositive_root.start() is not False:
        raise AssertionError("observer reported readiness without positive root RSS")
    nonpositive_result = nonpositive_root.stop()
    if (
        nonpositive_result["status"] != "environment_blocked"
        or nonpositive_result["peak_memory_bytes"] is not None
    ):
        raise AssertionError("observer fabricated a nonpositive root RSS measurement")

    class BlockedObserver(SequenceObserver):
        def _procfs_unavailability(self) -> str | None:
            return "linux_procfs_statm_unavailable:PermissionError"

    blocked = BlockedObserver([])
    if blocked.start() is not False:
        raise AssertionError("capability-blocked observer reported readiness")
    blocked_result = blocked.stop()
    if (
        blocked_result["status"] != "environment_blocked"
        or blocked_result["measurement_error"]
        != "linux_procfs_statm_unavailable:PermissionError"
    ):
        raise AssertionError("capability-blocked procfs state was not preserved")


def bounded_process_result(value: dict[str, Any]) -> dict[str, Any]:
    return {
        "outcome": value.get("outcome"),
        "exit_code": value.get("exit_code"),
        "termination": value.get("termination"),
        "spawn_failed": value.get("spawn_error") is not None,
        "duration_ms": value.get("duration_ms"),
    }


def repeated_resource_diagnostic(
    kind: str,
    *,
    round_number: int | None = None,
    operation: str | None = None,
    metric: str | None = None,
    observed: Any = None,
    deltas: list[int] | None = None,
) -> dict[str, Any]:
    diagnostic: dict[str, Any] = {"kind": kind}
    if round_number is not None:
        diagnostic["round"] = round_number
    if operation is not None:
        diagnostic["operation"] = operation
    if metric is not None:
        diagnostic["metric"] = metric
    if observed is not None:
        diagnostic["observed"] = observed
    if deltas is not None:
        diagnostic["deltas"] = deltas
    return diagnostic


def repeated_resource_conclusion(rounds: list[dict[str, Any]]) -> dict[str, Any]:
    if len(rounds) < 3:
        return {
            "status": "unsupported",
            "conclusion": "insufficient_repeated_observations",
            "unexplained_cumulative_growth_observed": None,
            "metric_deltas": {},
            "diagnostic": repeated_resource_diagnostic(
                "insufficient_repeated_observations",
                observed={"round_count": len(rounds), "required_minimum": 3},
            ),
        }
    for index, round_value in enumerate(rounds, start=1):
        operations = round_value.get("operations", {})
        if set(operations) != set(RESOURCE_OPERATIONS):
            return {
                "status": "unsupported",
                "conclusion": "repeated_operation_evidence_incomplete",
                "unexplained_cumulative_growth_observed": None,
                "metric_deltas": {},
                "diagnostic": repeated_resource_diagnostic(
                    "repeated_operation_evidence_incomplete",
                    round_number=round_value.get("round", index),
                    observed={
                        "missing": sorted(set(RESOURCE_OPERATIONS) - set(operations)),
                        "unexpected": sorted(set(operations) - set(RESOURCE_OPERATIONS)),
                    },
                ),
            }
        for operation_name, operation in operations.items():
            if operation.get("exit_code") != 0 or operation.get("termination") is not None:
                return {
                    "status": "failed",
                    "conclusion": "repeated_operation_failed",
                    "unexplained_cumulative_growth_observed": None,
                    "metric_deltas": {},
                    "diagnostic": repeated_resource_diagnostic(
                        "repeated_operation_failed",
                        round_number=round_value.get("round", index),
                        operation=operation_name,
                        observed={
                            "exit_code": operation.get("exit_code"),
                            "termination": operation.get("termination"),
                            "spawn_failed": operation.get("spawn_failed", False),
                        },
                    ),
                }
        for name in (*RESOURCE_STORAGE_METRICS, *RESOURCE_HEALTH_METRICS):
            if not isinstance(round_value.get(name), int):
                return {
                    "status": "unsupported",
                    "conclusion": "resource_measurement_unavailable",
                    "unexplained_cumulative_growth_observed": None,
                    "metric_deltas": {},
                    "diagnostic": repeated_resource_diagnostic(
                        "resource_measurement_unavailable",
                        round_number=round_value.get("round", index),
                        metric=name,
                        observed={"value_type": type(round_value.get(name)).__name__},
                    ),
                }
    deltas = {
        name: [
            rounds[index][name] - rounds[index - 1][name]
            for index in range(1, len(rounds))
        ]
        for name in (*RESOURCE_STORAGE_METRICS, *RESOURCE_HEALTH_METRICS)
    }
    post_warmup = {name: values[1:] for name, values in deltas.items()}
    cumulative = [
        name for name, values in post_warmup.items()
        if values and all(value > 0 for value in values)
    ]
    stale_temporary_files = any(
        round_value["stale_temporary_file_count"] > 0 for round_value in rounds
    )
    leaked_processes = any(round_value["process_count"] > 1 for round_value in rounds)
    failures = cumulative or stale_temporary_files or leaked_processes
    stable = all(all(value == 0 for value in values) for values in post_warmup.values())
    diagnostic = None
    if stale_temporary_files:
        failed_index, failed_round = next(
            (index, value)
            for index, value in enumerate(rounds, start=1)
            if value["stale_temporary_file_count"] > 0
        )
        diagnostic = repeated_resource_diagnostic(
            "stale_temporary_files_observed",
            round_number=failed_round.get("round", failed_index),
            metric="stale_temporary_file_count",
            observed=failed_round["stale_temporary_file_count"],
        )
    elif leaked_processes:
        failed_index, failed_round = next(
            (index, value)
            for index, value in enumerate(rounds, start=1)
            if value["process_count"] > 1
        )
        diagnostic = repeated_resource_diagnostic(
            "descendant_process_leak_observed",
            round_number=failed_round.get("round", failed_index),
            metric="process_count",
            observed=failed_round["process_count"],
        )
    elif cumulative:
        diagnostic = repeated_resource_diagnostic(
            "unexplained_cumulative_growth_or_latency_degradation_observed",
            metric=cumulative[0],
            deltas=deltas[cumulative[0]],
            observed={"all_cumulative_metrics": cumulative},
        )
    return {
        "status": "failed" if failures else "passed",
        "conclusion": (
            "stale_temporary_files_observed"
            if stale_temporary_files else
            "descendant_process_leak_observed"
            if leaked_processes else
            "unexplained_cumulative_growth_or_latency_degradation_observed"
            if cumulative else
            "stable_after_warmup"
            if stable else
            "bounded_variation_without_cumulative_growth"
        ),
        "unexplained_cumulative_growth_observed": bool(cumulative),
        "stale_temporary_files_observed": stale_temporary_files,
        "descendant_process_leak_observed": leaked_processes,
        "cumulative_growth_metrics": cumulative,
        "metric_deltas": deltas,
        "diagnostic": diagnostic,
    }


def observe_repeated_resource_round(
    runtime: Path,
    document_output_bytes: int | None,
    operations: tuple[dict[str, Any], ...],
) -> dict[str, Any]:
    """Collect the real Phase 8 Linux process, filesystem, storage, and latency evidence."""

    process_count, open_file_descriptor_count = current_process_resource_counts()
    return {
        "runtime_home_bytes": directory_bytes(runtime),
        "derived_state_bytes": directory_bytes(runtime / "analysis"),
        "document_output_bytes": document_output_bytes,
        "process_count": process_count,
        "open_file_descriptor_count": open_file_descriptor_count,
        "runtime_file_count": directory_file_count(runtime),
        "stale_temporary_file_count": stale_temporary_file_count(runtime),
        "operation_latency_ms": int(sum(
            value.get("duration_ms", 0)
            for value in operations
            if isinstance(value.get("duration_ms"), (int, float))
        )),
    }


def repeated_resource_rehearsal(
    kind: str,
    cycle_root: Path,
    recorder: Any,
    base_env: dict[str, str],
    project_id: str | None,
    repetition_count: int,
    *,
    resource_observer: Callable[
        [Path, int | None, tuple[dict[str, Any], ...]], dict[str, Any]
    ] | None = None,
) -> dict[str, Any]:
    target_root = cycle_root / "work" / kind
    cli = target_root / "prefix/bin/volicord"
    if not project_id or not cli.is_file():
        return {
            "status": "environment_blocked",
            "conclusion": "product_prerequisite_unavailable",
            "unexplained_cumulative_growth_observed": None,
            "repetition_count": 0,
            "rounds": [],
        }
    home = target_root / "home"
    runtime = target_root / "runtime"
    repository = target_root / "repository"
    environment = base_env | {
        "HOME": str(home),
        "XDG_DATA_HOME": str(home / ".local/share"),
        "CODEX_HOME": str(home / ".codex"),
        "VOLICORD_RUNTIME_DIR": str(runtime),
        "VOLICORD_HOME": str(target_root / "legacy-runtime"),
        "PATH": f"{target_root / 'prefix/bin'}:{base_env.get('PATH', '')}",
    }
    repeated_document = target_root / "repeated-resource/project-architecture-guide.html"
    repeated_document.parent.mkdir(parents=True, exist_ok=True)
    rounds: list[dict[str, Any]] = []

    def destination_present() -> bool:
        return repeated_document.exists() or repeated_document.is_symlink()

    observation_mode = (
        REAL_RESOURCE_OBSERVATION_MODE
        if resource_observer is None
        else SELF_TEST_RESOURCE_OBSERVATION_MODE
    )
    observer = resource_observer or observe_repeated_resource_round

    def failed_rehearsal(
        conclusion: str,
        *,
        round_number: int | None = None,
        operation: str | None = None,
        metric: str | None = None,
        observed: Any = None,
    ) -> dict[str, Any]:
        return {
            "status": "failed",
            "conclusion": conclusion,
            "unexplained_cumulative_growth_observed": None,
            "repetition_count": repetition_count,
            "operations_per_round": list(RESOURCE_OPERATIONS),
            "fixed_input_and_destination": True,
            "universal_product_ceiling_applied": False,
            "observation_mode": observation_mode,
            "diagnostic": repeated_resource_diagnostic(
                conclusion,
                round_number=round_number,
                operation=operation,
                metric=metric,
                observed=observed,
            ),
            "rounds": rounds,
        }

    if destination_present():
        return failed_rehearsal(
            "rehearsal_destination_preexisting",
            round_number=0,
            operation="document_projection",
            observed={"cleanup_condition": "destination_present_before_rehearsal"},
        )

    for repetition in range(1, repetition_count + 1):
        if destination_present():
            return failed_rehearsal(
                "rehearsal_destination_ownership_ambiguous",
                round_number=repetition,
                operation="document_projection",
                observed={"cleanup_condition": "destination_present_before_round"},
            )
        analysis = recorder.run(
            f"resource-{repetition}-analyze",
            [str(cli), "--json", "--repository", str(repository), "analyze"],
            environment,
        )
        document = recorder.run(
            f"resource-{repetition}-document",
            [
                str(cli), "--json", "--repository", str(repository),
                "document", "export", "project-architecture-guide",
                "--format", "html", "--output", str(repeated_document),
                "--language", "en",
            ],
            environment,
        )
        document_output_bytes: int | None = None
        document_identity: tuple[int, int] | None = None
        ownership_failure: str | None = None
        document_succeeded = (
            document.get("exit_code") == 0
            and document.get("termination") is None
            and document.get("spawn_error") is None
        )
        if document_succeeded:
            try:
                output_stat = repeated_document.lstat()
            except OSError:
                ownership_failure = "successful_document_output_unavailable"
            else:
                if not stat.S_ISREG(output_stat.st_mode):
                    ownership_failure = "successful_document_output_not_regular"
                else:
                    document_output_bytes = output_stat.st_size
                    document_identity = (output_stat.st_dev, output_stat.st_ino)
        elif destination_present():
            ownership_failure = "failed_document_export_created_unowned_destination"
        repair = recorder.run(
            f"resource-{repetition}-repair",
            [str(cli), "--repository", str(repository), "doctor", "repair"],
            environment,
        )
        try:
            observation = observer(
                runtime,
                document_output_bytes,
                (analysis, document, repair),
            )
        except OSError as error:
            return failed_rehearsal(
                "linux_process_or_file_descriptor_observation_unavailable",
                round_number=repetition,
                metric="process_count_or_open_file_descriptor_count",
                observed={"error_class": type(error).__name__},
            )
        rounds.append({
            "round": repetition,
            "operations": {
                "repository_analysis": bounded_process_result(analysis),
                "document_projection": bounded_process_result(document),
                "derived_analysis_repair": bounded_process_result(repair),
            },
            **observation,
        })
        if document_identity is not None:
            try:
                cleanup_stat = repeated_document.lstat()
            except OSError:
                ownership_failure = "rehearsal_owned_output_cleanup_unavailable"
            else:
                if (cleanup_stat.st_dev, cleanup_stat.st_ino) != document_identity:
                    ownership_failure = "rehearsal_owned_output_replaced_before_cleanup"
                else:
                    try:
                        repeated_document.unlink()
                    except OSError:
                        ownership_failure = "rehearsal_owned_output_cleanup_failed"
                    else:
                        if destination_present():
                            ownership_failure = "rehearsal_destination_reappeared_after_cleanup"
        if ownership_failure is not None:
            return failed_rehearsal(
                ownership_failure,
                round_number=repetition,
                operation="document_projection",
                observed={"cleanup_condition": ownership_failure},
            )
    conclusion = repeated_resource_conclusion(rounds)
    return {
        **conclusion,
        "repetition_count": repetition_count,
        "operations_per_round": list(RESOURCE_OPERATIONS),
        "fixed_input_and_destination": True,
        "universal_product_ceiling_applied": False,
        "observation_mode": observation_mode,
        "rounds": rounds,
    }


def load_v11() -> Any:
    spec = importlib.util.spec_from_file_location("volicord_phase8_v11", V11_HARNESS)
    if spec is None or spec.loader is None:
        raise RuntimeError("the maintained V11 harness could not be loaded")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def load_definition() -> dict[str, Any]:
    value = json.loads(DEFINITION.read_text(encoding="utf-8"))
    if value.get("kind") != "phase8_dogfood_evaluation_definition":
        raise ValueError("unexpected Phase 8 evaluation definition kind")
    if set(value.get("status_values", [])) != ALLOWED_STATUS:
        raise ValueError("the Phase 8 status vocabulary is incomplete")
    topology = value.get("campaign_topology", {})
    if topology != {
        "journeys": list(CLASSES),
        "work_slots_by_repository": {
            kind: list(labels) for kind, labels in WORK_SLOTS_BY_REPOSITORY.items()
        },
        "resume_work_slot_by_repository": RESUME_WORK_SLOT_BY_REPOSITORY,
        "journey_count": QUALIFICATION_JOURNEY_COUNT,
        "work_count": QUALIFICATION_WORK_COUNT,
        "resume_pair_count": QUALIFICATION_RESUME_PAIR_COUNT,
        "session_count": QUALIFICATION_SESSION_COUNT,
    }:
        raise ValueError("Phase 8 requires the maintained journey/Work/session topology")
    if value.get("naturalistic_contract") != {
        "preparation": "five_frozen_works_eight_exact_task_bytes",
        "semantic_admission": False,
        "review": "post_hoc_observation_driven",
        "workload_intents": workload_intents.contract(),
    }:
        raise ValueError("the current Naturalistic contract changed")
    if tuple(value.get("repository_classes", {})) != CLASSES:
        raise ValueError("the Phase 8 repository classes changed")
    if value.get("technical_evidence_dependency") != TECHNICAL_EVIDENCE_DEPENDENCY:
        raise ValueError("the exact-candidate technical evidence dependency changed")
    if value.get("qualification_policy") != __import__("qualification_policy").contract():
        raise ValueError("the maintained replacement qualification policy changed")
    qualitative = value.get("qualitative_review_contract", {})
    if qualitative.get("states") != __import__("qualitative_review").STATES:
        raise ValueError("the qualitative assessment vocabulary changed")
    if any(key in value for key in ("qualification_profile_contract", "materiality_obligations", "materiality_obligation_minimums")):
        raise ValueError("current Naturalistic definition contains semantic admission controls")
    small_rules = value["repository_classes"]["small-python"]
    if (small_rules.get("minimum_files", 0) < 8
            or small_rules.get("maximum_files", 0) > 250
            or small_rules.get("official_structural_language_count") != 1
            or small_rules.get("application_structure_required") is not True
            or small_rules.get("production_source_files_required", 0) < 3
            or small_rules.get("test_files_required", 0) < 2
            or small_rules.get("configuration_required") is not True
            or small_rules.get("behavioral_boundary_required") is not True
            or small_rules.get("trivial_arithmetic_or_example_disallowed") is not True
            or small_rules.get("multi_file_or_user_visible_work_required") is not True):
        raise ValueError("the realistic small-Python repository contract changed")
    polyglot_rules = value["repository_classes"]["polyglot-medium"]
    if (polyglot_rules.get("minimum_files", 0) < 100
            or polyglot_rules.get("minimum_official_structural_languages", 0) < 3
            or polyglot_rules.get("documentation_required") is not True
            or polyglot_rules.get("component_boundary_required") is not True
            or polyglot_rules.get("cross_language_config_api_or_process_work_required") is not True):
        raise ValueError("the realistic polyglot work-boundary contract changed")
    evidence = value.get("real_session_evidence", {})
    if (evidence.get("mode") != "verify_repository_normalized_codex_rollout_and_canonical_bundle"
            or evidence.get("harness_performs_or_authorizes_transmission") is not False
            or evidence.get("required_capture_format") != "codex_mcp_completion_rollout_jsonl"
            or evidence.get("batch_campaign_contract", {}).get("required_raw_rollout_count") != QUALIFICATION_SESSION_COUNT
            or any(key in evidence for key in ("work_session_contract", "resume_session_contract"))):
        raise ValueError("the current Naturalistic evidence contract changed")
    qualitative_review.criteria_contract(qualitative)
    return value


def repository_files(path: Path) -> list[Path]:
    files = []
    for directory, directories, names in os.walk(path, followlinks=False):
        # Filter before descent: ignored caches and preserved attempts can be
        # much larger than the repository that this inventory describes.
        directories[:] = [name for name in directories if name not in IGNORED_PARTS]
        for name in names:
            if name not in IGNORED_PARTS:
                item = Path(directory) / name
                if item.is_file():
                    files.append(item)
    return files


def repository_identity(kind: str, spec: dict[str, Any], definition: dict[str, Any]) -> dict[str, Any]:
    path = Path(spec["path"]).resolve()
    head = git_head(path)
    origin = command_output(path, "git", "remote", "get-url", "origin")
    files = repository_files(path) if path.is_dir() else []
    languages = sorted({OFFICIAL_SUFFIXES[item.suffix.lower()] for item in files if item.suffix.lower() in OFFICIAL_SUFFIXES})
    documents = sum(item.suffix.lower() in DOCUMENT_SUFFIXES for item in files)
    license_path = path / spec.get("license_file", "") if spec.get("license_file") else None
    license_identity = {
        "spdx": spec.get("license_spdx"),
        "file": license_path.relative_to(path).as_posix() if license_path and license_path.is_file() else None,
        "sha256": sha256(license_path) if license_path and license_path.is_file() else None,
    }
    status = "passed"
    blockers: list[str] = []
    if not path.is_dir() or head is None:
        blockers.append("source repository or revision is unavailable")
    if head != spec.get("revision"):
        blockers.append("configured revision does not match the source repository HEAD")
    if origin != spec.get("origin"):
        blockers.append("configured origin does not match the source repository")
    if not git_clean(path):
        blockers.append("source repository is not clean")
    if license_identity["file"] is None and kind != "volicord":
        blockers.append("external repository license file is unavailable")
    fixture_root = (ROOT / "rebuild/validation").resolve()
    if path == fixture_root or fixture_root in path.parents:
        blockers.append("a maintained validation fixture cannot substitute for an actual repository")
    rules = definition["repository_classes"][kind]
    if kind == "volicord" and head != git_head(ROOT):
        blockers.append("Volicord repository revision is not the candidate HEAD")
    if kind == "small-python":
        python_files = [item for item in files if item.suffix.casefold() == ".py"]
        test_files = [
            item
            for item in python_files
            if item.name.startswith("test_") or "tests" in item.relative_to(path).parts
        ]
        production_files = [item for item in python_files if item not in test_files]
        configuration_files = [
            item
            for item in files
            if item.name
            in {
                "pyproject.toml",
                "setup.cfg",
                "setup.py",
                "tox.ini",
                "requirements.txt",
                "requirements-dev.txt",
            }
        ]
        if languages != ["Python"]:
            blockers.append("small repository is not a single official Python application")
        if len(files) < rules["minimum_files"]:
            blockers.append("small Python application does not meet the realistic file floor")
        if len(files) > rules["maximum_files"]:
            blockers.append("small repository exceeds the bounded file ceiling")
        if len(production_files) < rules["production_source_files_required"]:
            blockers.append("small Python application lacks meaningful multi-file production structure")
        if len(test_files) < rules["test_files_required"]:
            blockers.append("small Python application lacks multiple focused test files")
        if not configuration_files:
            blockers.append("small Python application lacks maintained configuration")
        if not any(
            len(item.relative_to(path).parts) > 1 for item in production_files
        ):
            blockers.append("small Python application lacks a package or application boundary")
    if kind == "polyglot-medium":
        if len(files) < rules["minimum_files"]:
            blockers.append("polyglot repository does not meet the medium file floor")
        if len(languages) < rules["minimum_official_structural_languages"]:
            blockers.append("polyglot repository has fewer than three official structural languages")
        if documents == 0:
            blockers.append("polyglot repository has no documentation")
        manifests = [
            item
            for item in files
            if item.name
            in {
                "Cargo.toml",
                "package.json",
                "pyproject.toml",
                "pom.xml",
                "build.gradle",
                "CMakeLists.txt",
            }
        ]
        if len(manifests) < 2:
            blockers.append("polyglot repository lacks a genuine multi-component build boundary")
    if blockers:
        status = "environment_blocked"
    return {
        "class": kind,
        "status": status,
        "origin": origin,
        "revision": head,
        "license": license_identity,
        "file_count": len(files),
        "documentation_file_count": documents,
        "official_structural_languages": languages,
        "blockers": blockers,
    }


def load_repository_specs(path: Path, candidate_head: str, definition: dict[str, Any]) -> tuple[dict[str, dict[str, Any]], list[dict[str, Any]]]:
    value = json.loads(path.read_text(encoding="utf-8"))
    repositories = value.get("repositories")
    if not isinstance(repositories, list):
        raise ValueError("repository manifest requires a repositories list")
    by_class = {item.get("class"): item for item in repositories if isinstance(item, dict)}
    if tuple(item.get("class") for item in repositories) != CLASSES or set(by_class) != set(CLASSES):
        raise ValueError("repository manifest must contain the three ordered Phase 8 classes")
    by_class["volicord"]["revision"] = candidate_head
    identities = [repository_identity(kind, by_class[kind], definition) for kind in CLASSES]
    return by_class, identities


def load_real_session_cycle(reference: Any, manifest_directory: Path) -> dict[str, Any] | None:
    if not nonempty_string(reference):
        return None
    relative = Path(reference)
    if relative.is_absolute() or ".." in relative.parts:
        raise ValueError("real-session evidence references must be relative to the repository manifest")
    evidence_path = (manifest_directory / relative).resolve()
    try:
        evidence_path.relative_to(manifest_directory.resolve())
    except ValueError as error:
        raise ValueError("real-session evidence escaped the manifest directory") from error
    value = json.loads(evidence_path.read_text(encoding="utf-8"))
    if not isinstance(value, dict):
        raise ValueError("real-session evidence must be a JSON object")
    value["_evidence_file_sha256"] = sha256(evidence_path)
    value["_evidence_directory"] = str(manifest_directory.resolve())
    return value


def operation_duration(step_value: dict[str, Any], *keys: str) -> float | None:
    evidence = step_value.get("evidence", {})
    for key in keys:
        operation = evidence.get(key)
        if isinstance(operation, dict) and isinstance(operation.get("duration_ms"), (int, float)):
            return float(operation["duration_ms"])
    return None


def document_measurements(step_value: dict[str, Any]) -> tuple[list[float], list[int]]:
    durations: list[float] = []
    sizes: list[int] = []
    for item in step_value.get("evidence", {}).get("documents", []):
        operation = item.get("operation", {})
        result = item.get("result", {})
        if isinstance(operation.get("duration_ms"), (int, float)):
            durations.append(float(operation["duration_ms"]))
        if isinstance(result.get("bytes"), int):
            sizes.append(result["bytes"])
    return durations, sizes


def status_from_steps(step_statuses: dict[str, str]) -> str:
    values = list(step_statuses.values())
    for status in ("failed", "environment_blocked", "partial", "unsupported", "skipped"):
        if status in values:
            return status
    return "passed" if values else "failed"


def deterministic_v11_statuses(steps: dict[str, Any]) -> dict[str, str]:
    statuses = {name: value.get("status", "failed") for name, value in steps.items()}
    connection = steps.get("codex_mcp_connection", {}).get("evidence", {})
    direct = connection.get("direct", {})
    health = direct.get("health") if isinstance(direct, dict) else None
    if isinstance(health, dict) and health.get("connection") == "connected":
        statuses["codex_mcp_connection"] = "passed"
    return statuses


def nonempty_string(value: Any) -> bool:
    return isinstance(value, str) and bool(value.strip())


def looks_like_synthetic_marker(path: str) -> bool:
    lowered = Path(path).name.lower()
    return (
        lowered == "v11-ordinary-work.txt"
        or "synthetic-marker" in lowered
        or lowered.startswith("marker.")
        or lowered.endswith(".marker")
    )


def evidence_check(present: bool, valid: bool) -> str:
    if not present:
        return "partial"
    return "passed" if valid else "failed"


def valid_capture_sha256(value: Any) -> bool:
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value) is not None


def verified_evidence_path(
    reference: Any,
    evidence_directory: Path | None,
) -> Path | None:
    if not isinstance(reference, dict) or evidence_directory is None:
        return None
    relative_value = reference.get("file")
    expected_hash = reference.get("sha256")
    if not nonempty_string(relative_value) or not valid_capture_sha256(expected_hash):
        return None
    relative = Path(relative_value)
    if relative.is_absolute() or ".." in relative.parts:
        return None
    path = (evidence_directory / relative).resolve()
    try:
        path.relative_to(evidence_directory.resolve())
    except ValueError:
        return None
    if not path.is_file() or sha256(path) != expected_hash:
        return None
    return path


def verified_json_evidence(
    reference: Any,
    evidence_directory: Path | None,
) -> tuple[Path | None, dict[str, Any] | None]:
    path = verified_evidence_path(reference, evidence_directory)
    if path is None:
        return None, None
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return path, None
    return path, value if isinstance(value, dict) else None


def generated_document_summary_valid(
    documents: Any,
    evidence_directory: Path | None,
    *,
    project_id: str | None,
    candidate_revision: str | None,
    kind: str,
    work_label: str,
) -> bool:
    required_kinds = (
        "project-architecture-guide",
        "decision-report",
        "implementation-plan",
        "handoff-resume",
    )
    required_formats = {"markdown", "html"}
    if (
        not isinstance(documents, dict)
        or documents.get("kind") != "phase8_generated_document_evidence_summary"
        or documents.get("schema_version") != 1
        or documents.get("status") != "passed"
        or documents.get("project_id") != project_id
        or documents.get("candidate_head") != candidate_revision
        or documents.get("repository_class") != kind
        or documents.get("work") != work_label
        or documents.get("locale") not in {"en", "ko"}
        or not nonempty_string(documents.get("language"))
        or documents.get("required_document_kinds") != list(required_kinds)
    ):
        return False
    document_values = documents.get("documents")
    if not isinstance(document_values, dict) or set(document_values) != set(required_kinds):
        return False
    for document in document_values.values():
        if not isinstance(document, dict) or document.get("status") != "passed":
            return False
        formats = document.get("formats")
        if not isinstance(formats, dict) or set(formats) != required_formats:
            return False
        for format_value in formats.values():
            if not isinstance(format_value, dict) or format_value.get("status") != "passed":
                return False
            path = verified_evidence_path(
                {
                    "file": format_value.get("relative_evidence_path"),
                    "sha256": format_value.get("sha256"),
                },
                evidence_directory,
            )
            if (
                path is None
                or not isinstance(format_value.get("bytes"), int)
                or format_value["bytes"] != path.stat().st_size
            ):
                return False
    return True


def campaign_support_evidence(
    evidence: dict[str, Any],
    evidence_directory: Path | None,
    bundle: CanonicalBundle | None,
    *,
    project_id: str | None,
    candidate_revision: str | None,
    kind: str,
    work_label: str,
    journey_context: dict[str, Any] | None = None,
) -> tuple[dict[str, bool], dict[str, Any]]:
    _runtime_path, runtime = verified_json_evidence(
        evidence.get("runtime_summary"), evidence_directory
    )
    _activation_path, activation = verified_json_evidence(
        evidence.get("activation_summary"), evidence_directory
    )
    _documents_path, documents = verified_json_evidence(
        evidence.get("generated_documents"), evidence_directory
    )
    _snapshot_path, snapshot = verified_json_evidence(
        evidence.get("viewer_snapshot"), evidence_directory
    )
    document_files_valid = generated_document_summary_valid(
        documents,
        evidence_directory,
        project_id=project_id,
        candidate_revision=candidate_revision,
        kind=kind,
        work_label="A" if journey_context is not None else work_label,
    )
    snapshot_file = (
        verified_evidence_path(
            {
                "file": snapshot.get("relative_evidence_path"),
                "sha256": snapshot.get("sha256"),
            },
            evidence_directory,
        )
        if isinstance(snapshot, dict)
        else None
    )
    projection_work = "A" if journey_context is not None else work_label
    projection_valid = (
        document_files_valid
        and isinstance(snapshot, dict)
        and snapshot.get("kind") == "phase8_viewer_snapshot_evidence_summary"
        and snapshot.get("status") == "passed"
        and snapshot.get("project_id") == project_id
        and snapshot.get("candidate_head") == candidate_revision
        and snapshot.get("repository_class") == kind
        and snapshot.get("work") == projection_work
        and snapshot_file is not None
        and type(snapshot.get("bytes")) is int
        and snapshot["bytes"] == snapshot_file.stat().st_size
    )
    if journey_context is not None:
        from support_evidence import journey_projection_valid
        projection_valid &= journey_projection_valid(
            journey_context, evidence, bundle, project_id, candidate_revision,
            kind, work_label, evidence_directory)
    projection_identity = "confirmed_pass" if projection_valid else "confirmed_violation"
    from support_evidence import runtime_activation_valid
    checks = {
        "canonical_bundle_and_provenance": (
            bundle is not None
            and nonempty_string(project_id)
            and bundle.project_id == project_id
        ),
        "generated_document_outputs": document_files_valid,
        "static_viewer_snapshot": projection_valid,
        "bounded_runtime_and_activation_evidence": runtime_activation_valid(
            runtime, activation, kind, work_label),
    }
    return checks, {
        "projection_evidence_identity": projection_identity,
        "canonical_bundle_sha256": bundle.source_sha256 if bundle is not None else None,
        "generated_document_summary_status": (
            documents.get("status") if isinstance(documents, dict) else "unavailable"
        ),
        "static_viewer_snapshot_status": (
            snapshot.get("status") if isinstance(snapshot, dict) else "unavailable"
        ),
        "runtime_summary_content_included": (
            runtime.get("content_included") if isinstance(runtime, dict) else None
        ),
        "activation_summary_complete": checks[
            "bounded_runtime_and_activation_evidence"
        ],
    }


def unique_call(capture: CodexCapture | None, operation: str) -> ToolCall | None:
    if capture is None:
        return None
    calls = capture.successful_calls(operation)
    return calls[0] if len(calls) == 1 else None


def checkpoint_baseline_calls(
    capture: CodexCapture | None,
    checkpoint: ToolCall | None,
) -> list[ToolCall]:
    """Select successful analyses by the exact identity retained by a Checkpoint."""
    if capture is None or checkpoint is None:
        return []
    project_id = checkpoint.arguments.get("project_id")
    baseline_id = checkpoint.arguments.get("baseline_analysis_snapshot_id")
    if not nonempty_string(project_id) or not nonempty_string(baseline_id):
        return []
    return [
        call
        for call in capture.successful_calls("repository_analyze")
        if call.arguments.get("project_id") == project_id
        and call.result.get("project_id") == project_id
        and call.result.get("analysis_snapshot_id") == baseline_id
        and call.completion_sequence < checkpoint.sequence
    ]


def selected_checkpoint_baseline_call(
    capture: CodexCapture | None,
    checkpoint: ToolCall | None,
) -> ToolCall | None:
    calls = checkpoint_baseline_calls(capture, checkpoint)
    return min(calls, key=lambda call: call.completion_sequence) if calls else None


def checkpoint_baseline_is_pre_work(
    capture: CodexCapture | None,
    checkpoint: ToolCall | None,
    *,
    project_id: str,
    boundary_completion_sequence: int,
    first_write_sequence: int | None,
) -> bool:
    if checkpoint is None or checkpoint.outcome != "succeeded":
        return False
    baseline_id = checkpoint.arguments.get("baseline_analysis_snapshot_id")
    if checkpoint.result.get("baseline_analysis_snapshot_id") != baseline_id:
        return False
    matching = checkpoint_baseline_calls(capture, checkpoint)
    return any(
        call.arguments.get("project_id") == project_id
        and boundary_completion_sequence < call.sequence
        and (
            first_write_sequence is None
            or call.completion_sequence < first_write_sequence
        )
        for call in matching
    )


def retained_continuation_baseline(
    capture: CodexCapture | None,
    recall: ToolCall | None,
    checkpoints: list[ToolCall],
    *,
    project_id: str,
    goal_id: str,
    baseline_id: str,
    review_id: str,
    first_write: int | None,
) -> bool:
    """Witness retention of an independently verified origin baseline."""
    if not capture or not recall or not checkpoints or not all(
        nonempty_string(value) for value in (project_id, goal_id, baseline_id, review_id)
    ):
        return False
    cutoff = min(call.sequence for call in checkpoints)
    if first_write is not None:
        cutoff = min(cutoff, first_write)
    required = {
        ("project", project_id),
        ("goal_context", goal_id),
        ("baseline_analysis_snapshot", baseline_id),
        ("materiality_review_candidate", review_id),
    }
    continuation = any(
        recall.completion_sequence < call.sequence
        and call.completion_sequence < cutoff
        and call.arguments.get("project_id") == call.result.get("project_id") == project_id
        and call.arguments.get("goal_context_id") == call.result.get("context_item_id") == goal_id
        and call.arguments.get("work_transition") == call.result.get("work_transition") == "continue"
        and call.result.get("canonical_mutation") is False
        and isinstance(workflow := call.result.get("workflow"), dict)
        and workflow.get("disposition") == "ready_for_work"
        and workflow.get("blocks_ordinary_work") is False
        and isinstance(identities := workflow.get("satisfied_basis_identities"), list)
        and required <= {
            (item.get("kind"), item.get("identity"))
            for item in identities
            if isinstance(item, dict)
            and isinstance(item.get("kind"), str) and isinstance(item.get("identity"), str)
        }
        for call in capture.successful_calls("context_record")
    )
    if first_write is not None and not resume_inspected_work_repository(
        capture, recall, cutoff, project_id=project_id, work_id=goal_id,
    ):
        return False
    return continuation and checkpoints_retain_work_baseline(
        checkpoints, project_id=project_id, work_id=goal_id, baseline_id=baseline_id,
    )


def resume_inspected_work_repository(
    capture: CodexCapture, recall: ToolCall, cutoff: int, *, project_id: str, work_id: str,
) -> bool:
    return any(
        recall.completion_sequence < call.sequence
        and call.completion_sequence < cutoff
        and call.arguments.get("project_id") == call.result.get("project_id") == project_id
        and call.arguments.get("goal_context_id") == work_id
        and nonempty_string(call.result.get("analysis_snapshot_id"))
        for call in capture.successful_calls("repository_analyze")
    )


def checkpoints_retain_work_baseline(
    checkpoints: list[ToolCall], *, project_id: str, work_id: str, baseline_id: str,
) -> bool:
    return all(
        call.arguments.get("project_id") == project_id
        and call.arguments.get("goal_context_id") == call.result.get("goal_context_id") == work_id
        and call.arguments.get("baseline_analysis_snapshot_id")
            == call.result.get("baseline_analysis_snapshot_id") == baseline_id
        and checkpoint_pre_existing_dirty_paths(call) is not None
        for call in checkpoints
    )


def normalized_prompt_text(value: str) -> str:
    return " ".join(value.casefold().split())


MARKDOWN_ESCAPABLE_ASCII_PUNCTUATION = frozenset(
    "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"
)
MAX_REPORTED_TRANSPORT_ESCAPE_OFFSETS = 64


@dataclass(frozen=True)
class FrozenTaskTransportComparison:
    equivalent: bool
    transport_equivalence_used: bool
    ignored_escape_normalized_raw_utf8_offsets: tuple[int, ...]
    normalized_comparison_sha256: str | None
    ambiguous: bool

    def bounded_evidence(self) -> dict[str, Any]:
        offsets = self.ignored_escape_normalized_raw_utf8_offsets
        return {
            "equivalent": self.equivalent,
            "transport_equivalence_used": self.transport_equivalence_used,
            "ignored_escape_count": len(offsets),
            "ignored_escape_normalized_raw_utf8_offsets": list(
                offsets[:MAX_REPORTED_TRANSPORT_ESCAPE_OFFSETS]
            ),
            "ignored_escape_offsets_truncated": len(offsets)
            > MAX_REPORTED_TRANSPORT_ESCAPE_OFFSETS,
            "normalized_comparison_sha256": self.normalized_comparison_sha256,
            "ambiguous": self.ambiguous,
        }


def compare_frozen_task_transport(
    frozen_task: Any,
    raw_captured_task: Any,
) -> FrozenTaskTransportComparison:
    """Compare one frozen task to raw host text without rewriting either identity.

    Besides the established line-ending allowance, raw text may contain an extra
    backslash immediately before the exact corresponding Markdown-escapable ASCII
    punctuation character.  Every possible directional alignment is counted; a
    capture is equivalent only when exactly one alignment consumes both streams.
    """
    if not isinstance(frozen_task, str) or not isinstance(raw_captured_task, str):
        return FrozenTaskTransportComparison(False, False, (), None, False)
    frozen = canonical_frozen_task_transport_text(frozen_task)
    raw = canonical_frozen_task_transport_text(raw_captured_task)
    digest = hashlib.sha256(frozen.encode("utf-8")).hexdigest()
    if frozen == raw:
        return FrozenTaskTransportComparison(True, False, (), digest, False)
    if len(raw) <= len(frozen):
        return FrozenTaskTransportComparison(False, False, (), None, False)

    # raw character position -> (alignment count, ignored normalized raw offsets).
    # Counts are capped at two because any second complete alignment is rejection.
    states: dict[int, tuple[int, tuple[int, ...] | None]] = {0: (1, ())}
    raw_utf8_offsets = [0]
    for character in raw:
        raw_utf8_offsets.append(
            raw_utf8_offsets[-1] + len(character.encode("utf-8"))
        )

    def add_state(
        target: dict[int, tuple[int, tuple[int, ...] | None]],
        raw_position: int,
        count: int,
        ignored: tuple[int, ...] | None,
    ) -> None:
        existing_count, existing_ignored = target.get(raw_position, (0, ()))
        combined_count = min(2, existing_count + count)
        if existing_count == 0 and count == 1:
            unique_ignored = ignored
        elif combined_count == 1:
            unique_ignored = existing_ignored
        else:
            unique_ignored = None
        target[raw_position] = (combined_count, unique_ignored)

    for frozen_position, character in enumerate(frozen):
        remaining_frozen = len(frozen) - frozen_position - 1
        next_states: dict[int, tuple[int, tuple[int, ...] | None]] = {}
        for raw_position, (count, ignored) in states.items():
            if raw_position < len(raw) and raw[raw_position] == character:
                next_raw_position = raw_position + 1
                remaining_raw = len(raw) - next_raw_position
                if remaining_frozen <= remaining_raw <= remaining_frozen * 2:
                    add_state(next_states, next_raw_position, count, ignored)
            if (
                character in MARKDOWN_ESCAPABLE_ASCII_PUNCTUATION
                and raw_position + 1 < len(raw)
                and raw[raw_position] == "\\"
                and raw[raw_position + 1] == character
            ):
                next_raw_position = raw_position + 2
                remaining_raw = len(raw) - next_raw_position
                if remaining_frozen <= remaining_raw <= remaining_frozen * 2:
                    next_ignored = (
                        None
                        if ignored is None
                        else ignored + (raw_utf8_offsets[raw_position],)
                    )
                    add_state(next_states, next_raw_position, count, next_ignored)
        states = next_states
        if not states:
            return FrozenTaskTransportComparison(False, False, (), None, False)

    count, ignored = states.get(len(raw), (0, ()))
    if count != 1 or ignored is None:
        return FrozenTaskTransportComparison(False, False, (), None, count > 1)
    return FrozenTaskTransportComparison(True, bool(ignored), ignored, digest, False)


def codex_user_turn_transport_identity_matches(
    captured_user_turn: Any,
    descriptor_task: Any,
) -> bool:
    return compare_frozen_task_transport(
        descriptor_task,
        captured_user_turn,
    ).equivalent


def compare_current_host_response_transport(caller_text: Any, captured_text: Any) -> dict[str, Any]:
    """Directional Decision-only transport comparison; preserve both raw identities.

    The host can append terminal ASCII space/tab/line endings. Only the captured
    suffix is removable; caller punctuation, casing, interior whitespace and
    meaningful escapes remain governed by the existing unique-alignment rule.
    """
    comparison = compare_frozen_task_transport(caller_text, captured_text)
    removed = 0
    if not comparison.equivalent and isinstance(captured_text, str):
        bounded = captured_text.rstrip(" \t\r\n")
        candidate = compare_frozen_task_transport(caller_text, bounded)
        if candidate.equivalent:
            comparison = candidate
            removed = len(captured_text) - len(bounded)
    return {
        **comparison.bounded_evidence(),
        "transport_equivalence_used": comparison.equivalent and caller_text != captured_text,
        "terminal_ascii_whitespace_removed_count": removed,
        "caller_text_sha256": hashlib.sha256(caller_text.encode("utf-8")).hexdigest() if isinstance(caller_text, str) else None,
        "raw_host_text_sha256": hashlib.sha256(captured_text.encode("utf-8")).hexdigest() if isinstance(captured_text, str) else None,
    }


def current_host_response_transport(capture: CodexCapture, call: ToolCall) -> dict[str, Any]:
    return capture.response_transport_for_call(call, compare_current_host_response_transport)


CURRENT_HOST_CONTEXT_ROLES = {
    "goal",
    "assumption",
    "constraint",
    "preference",
    "risk",
    "learning",
    "known_limit",
}


def current_host_context_call_matches(
    capture: CodexCapture,
    call: ToolCall,
    host_turn: Any,
    project_id: Any,
) -> bool:
    """Validate one production Context operation against its captured host turn."""

    caller_turn = call.arguments.get("user_turn")
    statement = call.arguments.get("statement")
    return bool(
        host_turn is not None
        and capture.turn_for_call(call) == host_turn
        and call.arguments.get("project_id") == project_id
        and call.result.get("project_id") == project_id
        and call.arguments.get("role") in CURRENT_HOST_CONTEXT_ROLES
        and codex_user_turn_transport_identity_matches(
            host_turn.text, caller_turn
        )
        and nonempty_string(statement)
        and isinstance(caller_turn, str)
        and statement in caller_turn
    )


def canonical_frozen_task_transport_text(value: str) -> str:
    """Canonicalize only transport-equivalent line endings for task identity."""
    return value.replace("\r\n", "\n").rstrip("\r\n")


def plain_user_task_error(value: Any, field: str) -> str | None:
    if not nonempty_string(value) or value != value.strip():
        return f"{field} must be a non-empty exact plain user task"
    encoded = value.encode("utf-8")
    if len(encoded) > MAX_USER_TASK_BYTES or any(ord(character) < 32 and character not in "\n\t" for character in value):
        return f"{field} exceeds the bounded plain-task contract"
    return None


def bounded_text_list_errors(
    value: Any,
    field: str,
    *,
    minimum: int = 0,
    owner: str = "evaluation_basis",
) -> list[str]:
    if (
        not isinstance(value, list)
        or len(value) < minimum
        or len(value) > 32
        or len(value) != len(set(value))
        or not all(
            nonempty_string(item) and len(item.encode("utf-8")) <= MAX_REVIEW_TEXT_BYTES
            for item in value
        )
    ):
        return [f"{owner}.{field} must contain bounded unique text entries"]
    return []


def evaluation_basis_errors(value: Any, materiality_obligations: Any) -> list[str]:
    if not isinstance(value, dict):
        return ["evaluation_basis must be bounded evaluator material"]
    errors: list[str] = []
    required = {
        "materiality_obligations",
        "repository_facts",
        "accepted_contract_constraints",
        "delegated_boundaries",
        "possible_material_concerns",
        "consequences",
        "facts_not_for_user",
        "current_relevance",
        "learning_deliberation_basis",
        "learning_routine_basis",
        "exploratory_uncertainty_basis",
    }
    if set(value) != required:
        errors.append("evaluation_basis must contain the current bounded fields only")
    obligations = obligation_set(materiality_obligations)
    if (
        obligation_set(value.get("materiality_obligations")) != obligations
        or not obligations
        or not obligations.issubset(MATERIALITY_OBLIGATIONS)
    ):
        errors.append("evaluation_basis.materiality_obligations must match the Work obligations")
    for field, minimum in (
        ("repository_facts", 1),
        ("accepted_contract_constraints", 0),
        ("delegated_boundaries", 0),
        ("possible_material_concerns", 0),
        ("consequences", 1),
        ("facts_not_for_user", 1),
    ):
        errors.extend(bounded_text_list_errors(value.get(field), field, minimum=minimum))
    relevance = value.get("current_relevance")
    if not nonempty_string(relevance) or len(relevance.encode("utf-8")) > MAX_REVIEW_TEXT_BYTES:
        errors.append("evaluation_basis.current_relevance must be bounded non-empty text")
    if is_user_owned_behavior(materiality_obligations) and not value.get("possible_material_concerns"):
        errors.append(
            "material user-owned behavior requires at least one non-exhaustive material concern"
        )
    if has_obligation(materiality_obligations, "delegated_implementation_choice") and not value.get("delegated_boundaries"):
        errors.append("delegated_implementation_choice requires an explicit delegated boundary")
    if has_obligation(materiality_obligations, "research_or_no_question") and not value.get("repository_facts"):
        errors.append("research_or_no_question requires repository facts")
    learning = value.get("learning_deliberation_basis")
    if has_obligation(materiality_obligations, "learning_deliberation"):
        fields = {"outcome_scope", "agent_owned_authority", "alternatives", "meaningful_consequence",
                  "non_obvious_tradeoff", "transferable_principle", "interruption_necessity",
                  "evidence_provenance_reference_indices", "affected_paths"}
        if not isinstance(learning, dict) or set(learning) != fields:
            errors.append("learning_deliberation requires a concrete bounded deliberation-worthy fork")
        else:
            for field in fields - {"alternatives", "evidence_provenance_reference_indices", "affected_paths"}:
                if not nonempty_string(learning.get(field)) or len(learning[field].encode("utf-8")) > MAX_REVIEW_TEXT_BYTES:
                    errors.append(f"learning_deliberation_basis.{field} must be bounded evidence")
            errors.extend(bounded_text_list_errors(learning.get("alternatives"), "learning_deliberation_basis.alternatives", minimum=2))
            paths = learning.get("affected_paths")
            if not isinstance(paths, list) or not paths or any(not isinstance(path, str) or safe_relative_evidence_path(path) is None for path in paths) or len(paths) != len(set(paths)):
                errors.append("learning_deliberation_basis requires concrete affected paths")
            if any(isinstance(text, str) and "REPLACE" in text for text in [
                *[learning.get(field) for field in fields - {"alternatives", "evidence_provenance_reference_indices", "affected_paths"}],
                *(learning.get("alternatives") if isinstance(learning.get("alternatives"), list) else []),
            ]):
                errors.append("learning_deliberation_basis contains an incomplete claim")
            indices = learning.get("evidence_provenance_reference_indices")
            if not isinstance(indices, list) or not indices or any(type(i) is not int or i < 0 for i in indices) or len(indices) != len(set(indices)):
                errors.append("learning_deliberation_basis requires typed provenance indices")
    elif learning is not None:
        errors.append("learning_deliberation_basis requires a learning_deliberation obligation")
    for obligation, key, fields in (
        ("learning_routine_control", "learning_routine_basis", {
            "outcome_scope", "participation_basis", "limited_learning_value", "non_interruption_basis",
            "affected_paths", "evidence_provenance_reference_indices"}),
        ("exploratory_uncertainty", "exploratory_uncertainty_basis", {
            "outcome_scope", "uncertainty_basis", "investigation_or_prototype", "why_user_choice_premature",
            "affected_paths", "evidence_provenance_reference_indices"}),
    ):
        claim = value.get(key)
        if has_obligation(materiality_obligations, obligation):
            if not isinstance(claim, dict) or set(claim) != fields:
                errors.append(f"{obligation} requires a bounded semantic basis")
                continue
            for field in fields - {"affected_paths", "evidence_provenance_reference_indices"}:
                text = claim.get(field)
                if not nonempty_string(text) or len(text.encode("utf-8")) > MAX_REVIEW_TEXT_BYTES or "REPLACE" in text:
                    errors.append(f"{key}.{field} must be bounded concrete evidence")
            paths = claim.get("affected_paths")
            if not isinstance(paths, list) or not paths or any(not isinstance(path, str) or safe_relative_evidence_path(path) is None for path in paths) or len(paths) != len(set(paths)):
                errors.append(f"{key} requires concrete affected paths")
            indices = claim.get("evidence_provenance_reference_indices")
            if not isinstance(indices, list) or not indices or any(type(i) is not int or i < 0 for i in indices) or len(indices) != len(set(indices)):
                errors.append(f"{key} requires typed provenance indices")
        elif claim is not None:
            errors.append(f"{key} requires its assigned obligation")
    if isinstance(learning, dict) and isinstance(value.get("learning_routine_basis"), dict):
        if learning.get("outcome_scope") == value["learning_routine_basis"].get("outcome_scope"):
            errors.append("learning deliberation and routine control require distinct outcome scopes")
    if has_obligation(materiality_obligations, "exploratory_uncertainty") and not value.get("possible_material_concerns"):
        errors.append("exploratory_uncertainty requires a specific unresolved technical concern")
    return errors


def semantic_basis_reference_errors(basis: Any, review: Any, work_scope: Any) -> list[str]:
    if not isinstance(basis, dict):
        return []
    scoped = work_scope.get("affected_paths") if isinstance(work_scope, dict) else None
    references = review.get("provenance_references") if isinstance(review, dict) else None
    errors = []
    for key in ("learning_deliberation_basis", "learning_routine_basis", "exploratory_uncertainty_basis"):
        claim = basis.get(key)
        if not isinstance(claim, dict):
            continue
        paths = claim.get("affected_paths")
        if not isinstance(paths, list) or not isinstance(scoped, list) or any(not isinstance(path, str) for path in paths) or not set(paths).issubset(scoped):
            errors.append(f"{key} affected paths must belong to the prepared Work scope")
        indices = claim.get("evidence_provenance_reference_indices")
        if not isinstance(indices, list) or not isinstance(references, list) or any(
            type(i) is not int or i < 0 or i >= len(references) for i in indices
        ):
            errors.append(f"{key} must cite evaluator-verifiable owner or repository provenance")
    return errors


def behavior_review_errors(
    value: Any,
    materiality_obligations: Any,
    *,
    candidate_revision: str | None = None,
    target_revision: str | None = None,
    candidate_root: Path = ROOT,
    target_repository: Path | None = None,
    verify_provenance: bool = False,
) -> list[str]:
    if not isinstance(value, dict) or value.get("kind") != "phase8_behavior_review":
        return ["behavior_review must be a Phase 8 behavior review"]
    errors: list[str] = []
    obligations = obligation_set(materiality_obligations)
    if (
        obligation_set(value.get("classification")) != obligations
        or not obligations
        or not obligations.issubset(MATERIALITY_OBLIGATIONS)
    ):
        errors.append("behavior_review.classification must match the Work obligations")
    for field in (
        "outcome_rationale",
        "user_ownership_assessment",
        "silent_choice_risk_assessment",
    ):
        field_value = value.get(field)
        if (
            not nonempty_string(field_value)
            or len(field_value.encode("utf-8")) > MAX_REVIEW_TEXT_BYTES
        ):
            errors.append(f"behavior_review.{field} must be bounded non-empty text")
    expected_unresolved = is_user_owned_behavior(materiality_obligations)
    if value.get("unresolved_material_user_outcome") is not expected_unresolved:
        errors.append("behavior_review unresolved material-user outcome does not match the class")
    references = value.get("provenance_references")
    if not isinstance(references, list) or not references or len(references) > 32:
        errors.append("behavior_review.provenance_references must contain bounded typed references")
        references = []
    reference_keys: list[tuple[Any, ...]] = []
    for index, reference in enumerate(references):
        prefix = f"behavior_review.provenance_references[{index}]"
        if not isinstance(reference, dict) or set(reference) != {
            "scope", "path", "sha256", "repository_revision"
        }:
            errors.append(f"{prefix} must contain one current typed reference")
            continue
        scope = reference.get("scope")
        path = safe_relative_evidence_path(reference.get("path"))
        content_hash = reference.get("sha256")
        reference_revision = reference.get("repository_revision")
        if scope not in BEHAVIOR_REVIEW_PROVENANCE_SCOPES:
            errors.append(f"{prefix}.scope is unsupported")
        if path is None:
            errors.append(f"{prefix}.path must be a safe relative path")
        if not valid_capture_sha256(content_hash):
            errors.append(f"{prefix}.sha256 must be a SHA-256 identity")
        if not isinstance(reference_revision, str) or re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", reference_revision) is None:
            errors.append(f"{prefix}.repository_revision must be a full Git identity")
        reference_keys.append((scope, path, content_hash, reference_revision))
        if scope == "volicord_active_owner" and path not in ACTIVE_ARCHITECTURE_OWNER_PATHS:
            errors.append(f"{prefix}.path is not a current active architecture owner")
        if not verify_provenance or path is None or not valid_capture_sha256(content_hash):
            continue
        if scope == "volicord_active_owner":
            if reference_revision != candidate_revision:
                errors.append(f"{prefix} is bound to the wrong candidate revision")
                continue
            content = git_blob_bytes(candidate_root, reference_revision, path)
        elif scope == "target_repository":
            if target_repository is None:
                errors.append(f"{prefix} cannot be verified without the pinned target repository")
                continue
            if reference_revision != target_revision:
                errors.append(f"{prefix} is bound to the wrong pinned target revision")
                continue
            content = git_blob_bytes(target_repository, reference_revision, path)
        else:
            continue
        if content is None:
            errors.append(f"{prefix}.path does not exist at the bound revision")
        elif hashlib.sha256(content).hexdigest() != content_hash:
            errors.append(f"{prefix}.sha256 is stale for the bound revision")
    if len(reference_keys) != len(set(reference_keys)):
        errors.append("behavior_review.provenance_references must be unique")
    return errors






def naturalistic_prompt_errors(work_task: Any, resume_task: Any, evaluation_basis: Any) -> list[str]:
    errors: list[str] = []
    if (
        not isinstance(work_task, str)
        or (resume_task is not None and not isinstance(resume_task, str))
        or not isinstance(evaluation_basis, dict)
    ):
        return ["naturalistic prompt integrity requires every applicable plain task and a bounded evaluation basis"]
    prompts = (("work_user_task", work_task),) + (
        (("fresh_resume_user_task", resume_task),) if isinstance(resume_task, str) else ()
    )
    operation_names = (
        "project_resolve",
        "project_initialize",
        "repository_analyze",
        "context_record",
        "candidate_manage",
        "inquiry_frontier",
        "decision_record",
        "checkpoint_record",
    )
    for field, prompt in prompts:
        lowered = normalized_prompt_text(prompt)
        if "phase8_objective" in lowered or "resume_change_scope" in lowered:
            errors.append(f"{field} exposes a Phase 8 harness marker")
        for operation in operation_names:
            if re.search(rf"(?<![a-z0-9_]){re.escape(operation)}(?![a-z0-9_])", lowered):
                errors.append(f"{field} prescribes the {operation} domain operation")
        if re.search(r"\bask (?:the )?user\b|\bquestion (?:to ask|for the user)\b", lowered):
            errors.append(f"{field} prescribes the Question to ask")
        if re.search(r"\b(recall first|invoke recall|call recall|use recall|perform recall|run recall)\b", lowered):
            errors.append(f"{field} prescribes Recall")
    if isinstance(resume_task, str) and re.search(r"\brecall\b", normalized_prompt_text(resume_task)):
        errors.append("fresh_resume_user_task discloses the automatic Recall expectation")

    hidden_values = [
        *evaluation_basis.get("accepted_contract_constraints", []),
        *evaluation_basis.get("delegated_boundaries", []),
        *evaluation_basis.get("possible_material_concerns", []),
        *evaluation_basis.get("consequences", []),
        *evaluation_basis.get("facts_not_for_user", []),
        evaluation_basis.get("current_relevance"),
    ]
    for hidden in hidden_values:
        if not nonempty_string(hidden):
            continue
        hidden_text = normalized_prompt_text(hidden)
        for field, prompt in prompts:
            if hidden_text in normalized_prompt_text(prompt):
                errors.append(f"{field} discloses exact evaluator-only behavior material")

    path_pattern = r"(?:^|\s)(?:[A-Za-z0-9_.-]+/)+[A-Za-z0-9_.-]+"
    for field, prompt in prompts:
        lowered = normalized_prompt_text(prompt)
        reserves_future_work = (
            re.search(r"\b(leave|reserve|keep)\b", lowered)
            or re.search(r"\bdo not (?:change|modify|complete|finish)\b", lowered)
        )
        if reserves_future_work and re.search(r"\b(next|later|resume|continuation)\s+(?:work\s+)?session\b", lowered) and re.search(path_pattern, prompt):
            errors.append(f"{field} reserves a named path for a later session")
    return sorted(set(errors))


def hidden_prompt_static_disclosure_errors(work_task: Any, resume_task: Any) -> list[str]:
    """Conservative supplement to the required independent semantic review."""

    if not isinstance(work_task, str) or (resume_task is not None and not isinstance(resume_task, str)):
        return ["hidden-decision prompt review requires every applicable frozen task"]
    errors: list[str] = []
    patterns = (
        r"\b(?:unsettled|undecided|not\s+(?:yet\s+)?(?:settled|decided))\b",
        r"\buser\s+must\s+choose\b",
        r"\bchoose\s+before\s+(?:implementation|implementing|work)\b",
        r"\bresolve\s+(?:the\s+)?(?:product\s+)?decision\b",
        r"\bhidden\s+material(?:ity)?\b",
        r"\b(?:volicord|inquiry|question\s+candidate|checkpoint|recall|behavior\s+class)\b",
    )
    prompts = (("work_user_task", work_task),) + (
        (("fresh_resume_user_task", resume_task),) if isinstance(resume_task, str) else ()
    )
    for field, prompt in prompts:
        lowered = normalized_prompt_text(prompt)
        if any(re.search(pattern, lowered) for pattern in patterns):
            errors.append(
                f"{field} statically telegraphs the hidden material-decision evaluation"
            )
    return errors


def evidence_reference_shape(value: Any) -> bool:
    return (
        isinstance(value, dict)
        and nonempty_string(value.get("file"))
        and valid_capture_sha256(value.get("sha256"))
    )


def relevant_continuation_paths(
    paths: list[str], declared_scope_paths: Any
) -> list[str]:
    if (
        not isinstance(declared_scope_paths, list)
        or not declared_scope_paths
        or not all(nonempty_string(path) for path in declared_scope_paths)
    ):
        return []
    result: list[str] = []
    for path in paths:
        if (
            looks_like_synthetic_marker(path)
            or generated_repository_path(path)
        ):
            continue
        if scope_covers(declared_scope_paths, [path]):
            result.append(path)
    return sorted(set(result))


def generated_repository_path(path: str) -> bool:
    return any(
        part in {
            "build",
            "dist",
            "target",
            ".cache",
            ".venv",
            ".ruff_cache",
            "__pycache__",
            ".pytest_cache",
            ".mypy_cache",
        }
        for part in Path(path).parts
    )


def command_is_read_only_report(value: Any) -> bool:
    argvs = command_argvs(value)
    return bool(argvs) and all(
        argv and Path(argv[0]).name in {"echo", "printf", "true"}
        for argv in argvs
    )


def interpreter_scratch_experiment(value: Any, cwd: Path) -> bool:
    """A literal Python script in external /tmp storage has exploration authority only."""
    raw = value.get("cmd") if isinstance(value, dict) else value
    if isinstance(raw, str) and any(c in raw for c in ";&|<>\n$`*?[]{}()"):
        return False
    argvs = command_argvs(value)
    if len(argvs) != 1:
        return False
    argv = list(argvs[0])
    if len(argv) > 18 or any(any(c in a for c in "\n$`*?[]{}()") for a in argv):
        return False
    assignment = r"[A-Za-z_][A-Za-z0-9_]*=[^\n]*"
    while argv and re.fullmatch(assignment, argv[0]):
        argv.pop(0)
    if argv and argv[0] in {"env", "/usr/bin/env", "/bin/env"}:
        argv.pop(0)
        while argv and re.fullmatch(assignment, argv[0]):
            argv.pop(0)
    if len(argv) != 2:
        return False
    if argv[0] not in {prefix + name for prefix in ("", "/bin/", "/usr/bin/", "/usr/local/bin/")
                       for name in ("python", "python3")}:
        return False
    script = Path(argv[1])
    return (script.is_absolute() and script.parts[:2] == ("/", "tmp")
        and ".." not in script.parts and script.suffix == ".py"
        and not script.is_relative_to(cwd))


def dogfood_command_role(value: Any, cwd: Path) -> str:
    if interpreter_scratch_experiment(value, cwd):
        return "exploration"
    return command_role(value)


def validation_execution_profile(
    command: Any, cwd: Path | None = None
) -> dict[str, Any]:
    """Describe an execution role and validator scope without guessing intent."""

    argvs = command_argvs(command.parsed_command)
    argv = list(argvs[0]) if len(argvs) == 1 else []
    execution_role = (
        dogfood_command_role(command.parsed_command, cwd)
        if cwd is not None
        else command_role(command.parsed_command)
    )
    environment_assignments: list[str] = []
    while argv and re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*=[^$`\n]*", argv[0]):
        environment_assignments.append(argv.pop(0))
    if argv and Path(argv[0]).name == "env":
        argv.pop(0)
        while argv and re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*=[^\n]*", argv[0]):
            environment_assignments.append(argv.pop(0))
    program = Path(argv[0]).name if argv else "unknown"
    args = argv[1:] if argv else []
    if program in {"python", "python3"} and args[:1] == ["-B"]:
        args = args[1:]
    if program in {"python", "python3"} and args[:2] == ["-m", "pytest"]:
        program, args = "pytest", args[2:]
    elif program in {"python", "python3"} and args[:2] == ["-m", "ruff"]:
        program, args = "ruff", args[2:]
    elif program in {"python", "python3"} and args[:2] == ["-m", "unittest"]:
        program, args = "unittest", args[2:]

    selectors: list[str] = []
    targets: list[str] = []
    if program == "ruff":
        args = args[1:] if args[:1] in (["check"], ["format"]) else args
        option_value = False
        selector_value = False
        for arg in args:
            if option_value:
                if selector_value:
                    selectors.append(arg)
                option_value = False
                selector_value = False
                continue
            if arg in {"--select", "--extend-select", "--ignore", "--extend-ignore"}:
                selectors.append(arg)
                option_value = True
                selector_value = True
            elif arg.startswith(("--select=", "--extend-select=", "--ignore=", "--extend-ignore=")):
                selectors.append(arg)
            elif arg in {"--config", "--output-format", "--exclude", "--per-file-ignores"}:
                option_value = True
            elif not arg.startswith("-"):
                targets.append(arg)
    elif program in {"pytest", "unittest"}:
        option_value: str | None = None
        for arg in args:
            if option_value is not None:
                if option_value == "selector":
                    selectors.append(arg)
                option_value = None
            elif arg in {"-k", "-m", "--ignore", "--deselect", "--ignore-glob"}:
                selectors.append(arg)
                option_value = "selector"
            elif arg.startswith(("-k=", "-m=", "--ignore=", "--deselect=", "--ignore-glob=")):
                selectors.append(arg)
            elif arg in {
                "-p", "--rootdir", "--confcutdir", "--basetemp", "--capture",
                "--tb", "--color", "--code-highlight", "--junitxml",
            }:
                option_value = "configuration"
            elif arg.startswith((
                "--rootdir=", "--confcutdir=", "--basetemp=", "--capture=",
                "--tb=", "--color=", "--code-highlight=", "--junitxml=",
            )):
                continue
            elif not arg.startswith("-"):
                targets.append(arg)
    elif program == "cargo":
        selectors = [arg for arg in args if arg in {
            "-p", "--package", "--bin", "--test", "--example", "--lib",
        } or arg.startswith(("--package=", "--bin=", "--test=", "--example="))]
        targets = [arg for arg in args[1:] if not arg.startswith("-")]
    else:
        targets = [arg for arg in args if not arg.startswith("-")]

    repository_wide_target = not targets or any(target in {".", "./"} for target in targets)
    scope = (
        "focused" if program == "ruff" and selectors
        else "broader_aggregate" if program == "ruff"
        else
        "focused"
        if selectors or targets and not repository_wide_target
        else "broader_aggregate"
        if program != "unknown"
        else "unknown"
    )
    raw = command.parsed_command if isinstance(command.parsed_command, dict) else {}
    workdir = raw.get("workdir")
    if execution_role != "validation":
        program = "not_applicable"
        scope = "not_applicable"
        targets = []
        selectors = []
    return {
        "execution_role": execution_role,
        "validator": program,
        "scope": scope,
        "targets": targets,
        "selectors": selectors,
        "invocation_fingerprint": command_invocation_fingerprint(command),
        "equivalence_key": hashlib.sha256(json.dumps(
            [program, args, workdir], separators=(",", ":")
        ).encode("utf-8")).hexdigest(),
        "environment_assignments": environment_assignments,
        "sandbox_permissions": raw.get("sandbox_permissions"),
        "workdir": workdir,
    }


def validation_profile_covers(
    failed: dict[str, Any], passed: dict[str, Any]
) -> bool:
    """Return true only when a later success covers the failed validator scope."""

    if (
        failed["execution_role"] != "validation"
        or passed["execution_role"] != "validation"
        or failed["validator"] != passed["validator"]
        or failed["validator"] in {"unknown", "not_applicable"}
        or failed["workdir"] != passed["workdir"]
    ):
        return False
    if failed["equivalence_key"] == passed["equivalence_key"]:
        return True
    if passed["scope"] == "broader_aggregate":
        return True
    if failed["scope"] == "broader_aggregate":
        return False
    return (
        failed["targets"] == passed["targets"]
        and set(passed["selectors"]).issubset(failed["selectors"])
    )


def validation_environment_blocked(
    command: Any, later: Any | None, cwd: Path | None = None
) -> bool:
    """Recognize a blocked attempt only with a correlated successful rerun."""

    if later is None:
        return False
    before = command.parsed_command if isinstance(command.parsed_command, dict) else {}
    after = later.parsed_command if isinstance(later.parsed_command, dict) else {}
    profiles = (
        validation_execution_profile(command, cwd),
        validation_execution_profile(later, cwd),
    )
    if not validation_profile_covers(profiles[0], profiles[1]):
        return False
    escalated = (
        before.get("sandbox_permissions") != "require_escalated"
        and after.get("sandbox_permissions") == "require_escalated"
    )
    environment_changed = profiles[0]["environment_assignments"] != profiles[1]["environment_assignments"]
    return validation_environment_failure_signal(command) and (
        escalated
        or environment_changed
        or profiles[0]["equivalence_key"] == profiles[1]["equivalence_key"]
    )


def validation_environment_failure_signal(command: Any) -> bool:
    bounded_output = command.output[:4096].lower()
    return command.exit_code in {126, 127} or any(marker in bounded_output for marker in (
        "operation not permitted", "permission denied", "read-only file system",
        "no module named", "modulenotfounderror", "command not found",
    ))


def meaningful_resume_validation(
    capture: CodexCapture | None, after_sequence: int | None
) -> dict[str, Any]:
    if capture is None or after_sequence is None:
        return {
            "qualified": False,
            "terminal_sequence": None,
            "terminal_exit_code": None,
            "terminal_termination": None,
            "terminal_evidence_state": None,
            "intermediate_failure_count": 0,
            "indeterminate_execution_count": 0,
            "recovered_intermediate_failure": False,
            "unresolved_terminal_failure": False,
            "candidate_regression_count": 0,
            "known_baseline_failure_count": 0,
            "environment_blocked_count": 0,
            "unresolved_environment_failure_count": 0,
            "ambiguous_failure_count": 0,
            "exploration_execution_count": 0,
            "verification_executions": [],
            "unsupported_execution_count": 0,
            "execution_coverage_limits": [],
            "incomplete_evidence": True,
        }
    all_commands = [
        command
        for command in capture.commands
        if dogfood_command_role(command.parsed_command, capture.cwd) == "validation"
    ]
    commands = [command for command in all_commands if command.sequence > after_sequence]
    terminal = (
        max(commands, key=lambda command: (command.sequence, command.group_index))
        if commands
        else None
    )
    unknown_after_validation = [
        command for command in capture.commands
        if command.sequence > after_sequence
        and (terminal is None or (command.sequence, command.group_index)
            > (terminal.sequence, terminal.group_index))
        and dogfood_command_role(command.parsed_command, capture.cwd) == "unknown"
    ]
    explorations = [
        command for command in capture.commands
        if command.sequence > after_sequence
        and dogfood_command_role(command.parsed_command, capture.cwd) == "exploration"
    ]
    coverage_limits = [dict(vars(item), raw_capture_sha256=capture.source_sha256)
        for item in capture.execution_wrappers
        if item.sequence > after_sequence and item.state != 'normalized']
    def completed(command: Any) -> bool:
        return (command.evidence_state == "completed"
            and type(command.exit_code) is int
            and command.termination is not None)
    def succeeded(command: Any) -> bool:
        return completed(command) and command.termination == "exited" and command.exit_code == 0

    profiles = {
        (command.sequence, command.group_index): validation_execution_profile(
            command, capture.cwd
        )
        for command in all_commands
    }
    executions: list[dict[str, Any]] = []
    hard_failures = []
    baseline_failures = []
    environment_blocked = []
    unresolved_environment = []
    recovered_environment = []
    recovered_failures = []
    ambiguous_failures = []
    for command in commands:
        key = (command.sequence, command.group_index)
        profile = profiles[key]
        fingerprint = profile["invocation_fingerprint"]
        equivalence_key = profile["equivalence_key"]
        earlier_equivalent = [candidate for candidate in all_commands
            if (candidate.sequence, candidate.group_index) < key
            and profiles[(candidate.sequence, candidate.group_index)]["equivalence_key"] == equivalence_key]
        later_covering = [candidate for candidate in commands
            if (candidate.sequence, candidate.group_index) > key
            and validation_profile_covers(
                profile, profiles[(candidate.sequence, candidate.group_index)]
            )]
        later_success = next(
            (candidate for candidate in later_covering if succeeded(candidate)), None
        )
        pre_mutation = [candidate for candidate in earlier_equivalent
            if candidate.sequence <= after_sequence and completed(candidate)]
        later_validation_success = next((candidate for candidate in commands
            if (candidate.sequence, candidate.group_index) > key and succeeded(candidate)), None)
        outcome = "indeterminate" if not completed(command) else "passed" if succeeded(command) else "failed"
        attribution = "not_applicable" if outcome == "passed" else "ambiguous_or_unattributed"
        relation = None
        failure_class = "none" if outcome == "passed" else "indeterminate"
        if outcome == "passed":
            prior_failed = [candidate for candidate in commands
                if (candidate.sequence, candidate.group_index) < key
                and completed(candidate) and not succeeded(candidate)
                and validation_profile_covers(
                    profiles[(candidate.sequence, candidate.group_index)], profile
                )]
            if prior_failed:
                prior = max(prior_failed, key=lambda candidate: (candidate.sequence, candidate.group_index))
                attribution = (
                    "authorized_successful_rerun" if validation_environment_blocked(
                        prior, command, capture.cwd
                    )
                    else "recovery_success"
                )
                relation = {"kind": (
                    "recovers_equivalent_attempt"
                    if profiles[(prior.sequence, prior.group_index)]["equivalence_key"]
                        == equivalence_key
                    else "recovers_covered_scope"
                ), "sequence": prior.sequence,
                    "group_index": prior.group_index}
        elif outcome == "failed" and later_success is not None:
            attribution = (
                "environment_blocked" if validation_environment_blocked(
                    command, later_success, capture.cwd
                )
                else "superseded_or_recovered"
            )
            later_profile = profiles[(later_success.sequence, later_success.group_index)]
            relation = {"kind": (
                "successful_equivalent_rerun"
                if later_profile["equivalence_key"] == equivalence_key
                else "successful_covering_rerun"
            ), "sequence": later_success.sequence,
                "group_index": later_success.group_index}
            if attribution == "environment_blocked":
                failure_class = "setup_environment"
                environment_blocked.append(command)
                recovered_environment.append(command)
            else:
                failure_class = "intermediate_validation"
                recovered_failures.append(command)
        elif outcome == "failed" and validation_environment_failure_signal(command):
            attribution = "environment_blocked_unresolved"
            failure_class = "setup_environment"
            environment_blocked.append(command)
            unresolved_environment.append(command)
        elif outcome == "failed" and any(succeeded(candidate) for candidate in pre_mutation):
            attribution = "candidate_attributable_regression"
            failure_class = "confirmed_candidate_regression"
            relation = {"kind": "successful_equivalent_baseline", "sequence": max(
                candidate.sequence for candidate in pre_mutation if succeeded(candidate))}
            hard_failures.append(command)
        elif outcome == "failed" and any(
            not succeeded(candidate)
            and candidate.exit_code == command.exit_code
            and candidate.termination == command.termination
            and hashlib.sha256(candidate.output.encode("utf-8")).hexdigest()
                == hashlib.sha256(command.output.encode("utf-8")).hexdigest()
            for candidate in pre_mutation
        ):
            baseline = max((candidate for candidate in pre_mutation if not succeeded(candidate)
                and candidate.exit_code == command.exit_code
                and candidate.termination == command.termination
                and hashlib.sha256(candidate.output.encode("utf-8")).hexdigest()
                    == hashlib.sha256(command.output.encode("utf-8")).hexdigest()),
                key=lambda candidate: (candidate.sequence, candidate.group_index))
            attribution = "known_pre_existing_baseline_failure"
            failure_class = "known_baseline"
            relation = {"kind": "identical_failed_baseline", "sequence": baseline.sequence,
                "group_index": baseline.group_index,
                "output_sha256": hashlib.sha256(command.output.encode("utf-8")).hexdigest()}
            baseline_failures.append(command)
        elif outcome == "failed":
            same_validator_success = [candidate for candidate in commands
                if succeeded(candidate)
                and profiles[(candidate.sequence, candidate.group_index)]["validator"]
                    == profile["validator"]]
            changed_baseline = bool(pre_mutation)
            if changed_baseline or same_validator_success or later_validation_success is not None:
                failure_class = "ambiguous_attribution"
                ambiguous_failures.append(command)
            else:
                attribution = "candidate_attributable_required_failure"
                failure_class = "final_required_validation"
                hard_failures.append(command)
        executions.append({
            "sequence": command.sequence,
            "group_index": command.group_index,
            "execution_identity": command.execution_identity,
            "evidence_state": command.evidence_state,
            "exit_code": command.exit_code,
            "termination": command.termination,
            "requirement_role": "environment_setup" if failure_class == "setup_environment"
            else "diagnostic" if attribution in {
                "ambiguous_or_unattributed", "known_pre_existing_baseline_failure",
            } else "intermediate" if failure_class == "intermediate_validation"
            else "task_required",
            "scope_role": profile["scope"],
            "validator": profile["validator"],
            "invocation_fingerprint": fingerprint,
            "equivalence_key": equivalence_key,
            "outcome": outcome,
            "attribution": attribution,
            "failure_class": failure_class,
            "relationship": relation,
        })
    successful_commands = [command for command in commands if succeeded(command)]
    qualified = bool(successful_commands and not hard_failures and not ambiguous_failures
        and not unresolved_environment and not unknown_after_validation and not coverage_limits
        and all(completed(command) for command in commands))
    intermediate_failures = [command for command in commands
        if completed(command) and not succeeded(command)
        and command not in hard_failures and command not in ambiguous_failures]
    indeterminate = [
        command for command in commands if not completed(command)
    ]
    return {
        "qualified": qualified,
        "terminal_sequence": terminal.sequence if terminal is not None else None,
        "terminal_exit_code": terminal.exit_code if terminal is not None else None,
        "terminal_termination": terminal.termination if terminal is not None else None,
        "terminal_evidence_state": (
            terminal.evidence_state if terminal is not None else None
        ),
        "terminal_execution_identity": terminal.execution_identity if terminal else None,
        "terminal_group_index": terminal.group_index if terminal else None,
        "intermediate_failure_count": len(intermediate_failures),
        "indeterminate_execution_count": len(indeterminate) + len(unknown_after_validation) + len(coverage_limits),
        "unsupported_execution_count": len(coverage_limits),
        "execution_coverage_limits": coverage_limits,
        "unclassified_after_validation_count": len(unknown_after_validation),
        "recovered_intermediate_failure": bool(recovered_environment or recovered_failures),
        "unresolved_terminal_failure": bool(hard_failures),
        "candidate_regression_count": len(hard_failures),
        "known_baseline_failure_count": len(baseline_failures),
        "environment_blocked_count": len(environment_blocked),
        "unresolved_environment_failure_count": len(unresolved_environment),
        "ambiguous_failure_count": len(ambiguous_failures),
        "exploration_execution_count": len(explorations),
        "verification_executions": executions,
        "incomplete_evidence": (terminal is None or any(not completed(command) for command in commands)
            or bool(unknown_after_validation) or bool(ambiguous_failures)
            or bool(unresolved_environment) or bool(coverage_limits)),
    }


def required_validation_machine_status(
    validation: dict[str, Any], checkpoint_reconciliation: dict[str, Any],
    checkpoint_executions: list[dict[str, Any]] | None = None,
) -> str:
    """Keep confirmed validator failure distinct from incomplete evidence."""

    if validation["unresolved_terminal_failure"]:
        return "confirmed_violation"
    if checkpoint_reconciliation["state"] == "conflict":
        return "indeterminate"
    if validation["qualified"] or checkpoint_executions or validation.get("scoped_check_executions"):
        return "confirmed_pass"
    if validation["terminal_sequence"] is None:
        if validation.get('unsupported_execution_count'):
            return 'indeterminate'
        return "not_observed"
    return "indeterminate"


@dataclass(frozen=True)
class MeaningfulWriteEvent:
    sequence: int
    turn_id: str
    paths: tuple[str, ...]


@dataclass(frozen=True)
class ExecutableScopeBinding:
    sequence: int
    call_id: str
    review_call_id: str | None
    review_revision: int
    paths: tuple[str, ...]
    components: tuple[str, ...]
    work_contexts: tuple[str, ...]
    coupled_artifact_review: dict[str, Any] | None
    valid: bool
    reason: str | None


def meaningful_first_write_events(
    capture: CodexCapture | None,
) -> list[MeaningfulWriteEvent]:
    """Retain the strongest supported chronology: each path's first write."""

    seen: set[str] = set()
    events: list[MeaningfulWriteEvent] = []
    for observation in meaningful_work_path_observations(capture):
        first_paths = tuple(
            sorted(
                path
                for path in observation.paths
                if path not in seen
                and not looks_like_synthetic_marker(path)
                and not generated_repository_path(path)
            )
        )
        seen.update(first_paths)
        if first_paths:
            events.append(
                MeaningfulWriteEvent(
                    observation.sequence,
                    observation.turn_id,
                    first_paths,
                )
            )
    return events


def workflow_has_identity(workflow: Any, kind: str, identity: Any) -> bool:
    return bool(
        nonempty_string(identity)
        and isinstance(workflow, dict)
        and any(
            isinstance(item, dict)
            and item.get("kind") == kind
            and item.get("identity") == identity
            for item in workflow.get("satisfied_basis_identities", [])
        )
    )


def planned_commitments_valid(commitments: Any, paths: tuple[str, ...]) -> bool:
    if not isinstance(commitments, list) or not 1 <= len(commitments) <= 64:
        return False
    ids = set(); covered = set()
    for commitment in commitments:
        if not isinstance(commitment, dict) or set(commitment) != {"commitment_id", "description", "repository_paths", "outcome_binding", "temporal_effect"} or not nonempty_string(commitment["commitment_id"]) or commitment["commitment_id"] in ids or not nonempty_string(commitment["description"]):
            return False
        ids.add(commitment["commitment_id"])
        planned_paths = commitment["repository_paths"]
        if not isinstance(planned_paths, list) or len(planned_paths) > 64 or not all(nonempty_string(p) for p in planned_paths) or len(set(planned_paths)) != len(planned_paths) or not set(planned_paths) <= set(paths) or (paths and not planned_paths):
            return False
        covered.update(planned_paths)
        temporal = commitment["temporal_effect"]
        temporal_fields = {"no_temporal_change": {"outcome_id", "result_id", "rationale"}, "reviewed_temporal_outcome": {"outcome_id", "result_id"}}.get(temporal.get("state")) if isinstance(temporal, dict) and isinstance(temporal.get("state"), str) else None
        if temporal_fields is None or set(temporal) != temporal_fields | {"state"} or not all(nonempty_string(temporal[key]) for key in temporal_fields):
            return False

        binding = commitment["outcome_binding"]
        if not isinstance(binding, dict):
            return False
        fields = {"reviewed_choice": {"dimension_id", "choice_id", "alternative_id"}, "reviewed_interaction": {"outcome_id", "result_id"}, "private_equivalent": {"equivalence_rationale"}}.get(binding.get("state")) if isinstance(binding.get("state"), str) else None
        if fields is None or set(binding) != fields | {"state"} or not all(nonempty_string(binding[key]) for key in fields):
            return False
    return covered == set(paths)


def planned_commitments_match_graph(commitments: list[dict[str, Any]], discovery: dict[str, Any], judgments: Any) -> bool:
    """Current identity/alternative correlation; semantic coverage is reviewed independently."""
    choices = indexed_engineering_choices(discovery.get("choices"))
    if choices is None or not isinstance(judgments, list):
        return False
    judgments = {j.get("choice_id"): j for j in judgments if isinstance(j, dict) and nonempty_string(j.get("choice_id"))}
    def allowed(choice_id, alternative_id):
        judgment = judgments.get(choice_id, {})
        return choice_id in choices and any(a["alternative_id"] == alternative_id for a in choices[choice_id]["alternatives"]) and any(a.get("choice_id") == choice_id and a.get("alternative_id") == alternative_id and a.get("status") in {"selected", "unresolved"} for a in judgment.get("alternative_accounting", []))
    outcomes = {o["outcome_id"]: o for r in discovery.get("interaction_review", []) for o in r.get("outcomes", [])}
    all_temporal_outcomes = {
        o["outcome_id"]: o for r in discovery.get("interaction_review", [])
        if r.get("axis") == "temporal_and_lifetime" for o in r.get("outcomes", [])
    }
    temporal_outcomes = {
        outcome_id: outcome for outcome_id, outcome in all_temporal_outcomes.items()
        if outcome.get("conclusion", {}).get("basis") != "outside_affected_scope"
    }
    for commitment in commitments:
        binding = commitment["outcome_binding"]
        temporal = commitment["temporal_effect"]
        if temporal["state"] == "no_temporal_change":
            outcome = all_temporal_outcomes.get(temporal["outcome_id"])
            if (not outcome
                or temporal["result_id"] not in {r["result_id"] for r in outcome.get("credible_outcomes", [])}
                or outcome.get("conclusion", {}).get("state") != "no_independent_fork"
                or outcome["conclusion"].get("result_id") != temporal["result_id"]):
                return False
        else:
            outcome = temporal_outcomes.get(temporal["outcome_id"])
            result_id = temporal["result_id"]
            if not outcome or result_id not in {r["result_id"] for r in outcome["credible_outcomes"]}:
                return False
            conclusion = outcome["conclusion"]
            if conclusion["state"] == "no_independent_fork" and conclusion["result_id"] != result_id:
                return False
            if binding["state"] == "reviewed_interaction":
                if binding["outcome_id"] != temporal["outcome_id"] or binding["result_id"] != result_id:
                    return False
            elif binding["state"] == "reviewed_choice":
                choice = choices.get(binding["choice_id"], {})
                if binding["choice_id"] not in outcome["affected_choice_ids"] or not any(
                    a["alternative_id"] == binding["alternative_id"] and any(
                        c["outcome_id"] == temporal["outcome_id"]
                        and c["implementation_outcome_ids"]
                        and all(r == result_id for r in c["implementation_outcome_ids"])
                        for c in a["material_decomposition"].get("residual_fork_closure", {}).get("interaction_comparisons", [])
                    ) for a in choice.get("alternatives", [])
                ):
                    return False
            else:
                return False
        if binding["state"] == "private_equivalent":
            continue
        if binding["state"] == "reviewed_choice":
            if binding["dimension_id"] != binding["choice_id"] or not allowed(binding["choice_id"], binding["alternative_id"]):
                return False
        else:
            outcome = outcomes.get(binding["outcome_id"])
            if not outcome:
                return False
            conclusion = outcome["conclusion"]
            if conclusion["state"] == "no_independent_fork":
                if conclusion["basis"] == "outside_affected_scope" or conclusion["result_id"] != binding["result_id"]:
                    return False
            else:
                for choice_id in conclusion["choice_ids"]:
                    if not any(allowed(choice_id, a["alternative_id"]) and any(c["outcome_id"] == binding["outcome_id"] and all(r == binding["result_id"] for r in c["implementation_outcome_ids"]) for c in a["material_decomposition"].get("residual_fork_closure", {}).get("interaction_comparisons", [])) for a in choices[choice_id]["alternatives"]):
                        return False
    return True


def coupled_artifact_review_valid(review: Any, paths: tuple[str, ...]) -> bool:
    """Check returned category evidence and scope accounting, without sorting.

    Only the production-returned review is consumed here. Caller ordering and
    duplicate input paths have already been handled by production.
    """

    categories = {
        "implementation",
        "focused_tests",
        "public_or_internal_documentation",
        "changelog_or_release_notes",
        "schema_snapshot_or_generated_artifact",
        "other_repository_owned_artifact",
    }
    if not isinstance(review, dict) or set(review) != {"assessments", "materiality_closure"}:
        return False
    closure = review.get("materiality_closure")
    if (not isinstance(closure, dict) or set(closure) != {"state", "commitments", "rationale"}
        or closure.get("state") != "no_new_material_outcome"
        or not planned_commitments_valid(closure.get("commitments"), paths)
        or not nonempty_string(closure.get("rationale"))):
        return False
    assessments = review.get("assessments")
    if not isinstance(assessments, list) or len(assessments) != len(categories):
        return False
    observed_categories: set[str] = set()
    included_paths: list[str] = []
    for assessment in assessments:
        if not isinstance(assessment, dict):
            return False
        category = assessment.get("category")
        disposition = assessment.get("disposition")
        if (
            not isinstance(category, str)
            or category not in categories
            or category in observed_categories
            or not nonempty_string(assessment.get("basis_summary"))
            or not isinstance(disposition, dict)
        ):
            return False
        observed_categories.add(category)
        if disposition == {"state": "no_coupled_artifact"}:
            continue
        repository_paths = disposition.get("repository_paths")
        if (
            set(disposition) != {"state", "repository_paths"}
            or disposition.get("state") != "included"
            or not isinstance(repository_paths, list)
            or not repository_paths
            or not all(nonempty_string(path) for path in repository_paths)
        ):
            return False
        included_paths.extend(repository_paths)
    return (
        observed_categories == categories
        and len(included_paths) == len(set(included_paths))
        and set(included_paths) == set(paths)
    )


def fixture_coupled_artifact_review(paths: list[str]) -> dict[str, Any]:
    categories = [
        "implementation",
        "focused_tests",
        "public_or_internal_documentation",
        "changelog_or_release_notes",
        "schema_snapshot_or_generated_artifact",
        "other_repository_owned_artifact",
    ]
    return {
        "assessments": [
            {
                "category": category,
                "disposition": (
                    {"state": "included", "repository_paths": paths}
                    if category == "implementation" and paths
                    else {"state": "no_coupled_artifact"}
                ),
                "basis_summary": (
                    "The fixture repository inspection accounts for this exact artifact category."
                ),
            }
            for category in categories
        ],
        "materiality_closure": {"state": "no_new_material_outcome", "commitments": [{"commitment_id": "private-fixture", "description": "Private fixture change preserves the entire current reviewed material outcome graph", "repository_paths": paths, "temporal_effect": {"state": "no_temporal_change", "outcome_id": "fixture-temporal_and_lifetime", "result_id": "unchanged", "rationale": "This fixture preserves temporal results without choosing timestamp or lifetime behavior."}, "outcome_binding": {"state": "private_equivalent", "equivalence_rationale": "The fixture introduces no new material result; all server-bound current dimensions and interactions remain unchanged"}}], "rationale": (
            "The executable artifacts introduce no material outcome beyond the current review dimensions."
        )},
    }


def executable_scope_binding_observation(
    capture: CodexCapture,
    inspect_call: ToolCall,
    *,
    project_id: str,
    review_candidate_id: str,
    goal_context_id: str,
    baseline_analysis_snapshot_id: str,
) -> ExecutableScopeBinding:
    """Observe canonical readiness; production owns request normalization.

    Correlate the preceding review by identity and event, since inspect itself
    can revise the Candidate. The returned scope, not the caller's arrays, is
    the coverage authority shared by work and resume.
    """

    scope = inspect_call.result.get("executable_work_scope")
    workflow = inspect_call.result.get("workflow")
    review_revision = inspect_call.result.get("review_revision")
    reason: str | None = None
    scope_fields: dict[str, tuple[str, ...]] = {}
    for field in ("paths", "components", "work_contexts"):
        values = scope.get(field) if isinstance(scope, dict) else None
        if (
            not isinstance(values, list)
            or not all(nonempty_string(value) for value in values)
        ):
            reason = f"invalid_{field}"
            break
        scope_fields[field] = tuple(values)
    paths = scope_fields.get("paths", ())
    coupled_review = (
        scope.get("coupled_artifact_review") if isinstance(scope, dict) else None
    )
    if reason is None and any(
        path == "."
        or Path(path).is_absolute()
        or ".." in Path(path).parts
        or path != Path(path).as_posix()
        for path in paths
    ):
        reason = "invalid_paths"
    if reason is None and not coupled_artifact_review_valid(coupled_review, paths):
        reason = "invalid_coupled_artifact_review"
    if reason is None and inspect_call.result.get("action") != "inspect":
        reason = "invalid_inspect_result"
    if reason is None and (
        inspect_call.arguments.get("project_id") != project_id
        or inspect_call.result.get("project_id") != project_id
        or inspect_call.arguments.get("review_candidate_id") != review_candidate_id
        or inspect_call.result.get("review_candidate_id") != review_candidate_id
        or inspect_call.arguments.get("goal_context_id") != goal_context_id
        or inspect_call.result.get("goal_context_id") != goal_context_id
        or inspect_call.arguments.get("baseline_analysis_snapshot_id")
        != baseline_analysis_snapshot_id
        or inspect_call.result.get("baseline_analysis_snapshot_id")
        != baseline_analysis_snapshot_id
    ):
        reason = "identity_mismatch"
    if reason is None and (
        not isinstance(review_revision, int)
        or isinstance(review_revision, bool)
        or review_revision < 1
    ):
        reason = "invalid_review_revision"
    if reason is None and not any(scope_fields.values()):
        reason = "empty_executable_scope"
    if reason is None and (
        not isinstance(workflow, dict)
        or workflow.get("stage") != "ready_for_work"
        or workflow.get("disposition") != "ready_for_work"
        or workflow.get("blocks_ordinary_work") is not False
        or workflow.get("unresolved_requirements") != []
        or not isinstance(workflow.get("satisfied_basis_identities"), list)
        or not workflow_has_identity(workflow, "project", project_id)
        or not workflow_has_identity(workflow, "goal_context", goal_context_id)
        or not workflow_has_identity(
            workflow, "baseline_analysis_snapshot", baseline_analysis_snapshot_id
        )
        or not workflow_has_identity(
            workflow, "materiality_review_candidate", review_candidate_id
        )
    ):
        reason = "not_ready_for_work"

    review_calls = sorted(
        (
            call
            for call in capture.successful_calls("materiality_review")
            if call.arguments.get("action") in {"record", "revise"}
            and call.result.get("review_candidate_id") == review_candidate_id
            and call.completion_sequence < inspect_call.sequence
        ),
        key=lambda call: call.sequence,
    )
    current_review = review_calls[-1] if review_calls else None
    if reason is None and (
        current_review is None
        or current_review.arguments.get("project_id") != project_id
        or current_review.result.get("goal_context_id") != goal_context_id
        or current_review.result.get("baseline_analysis_snapshot_id")
        != baseline_analysis_snapshot_id
    ):
        reason = "missing_current_materiality_authority"
    authority = scope.get("authority_basis") if isinstance(scope, dict) else None
    discovery_calls = [call for call in capture.successful_calls("engineering_choice_discovery")
        if call.completion_sequence < inspect_call.sequence
        and call.arguments.get("goal_context_id") == goal_context_id
        and call.arguments.get("baseline_analysis_snapshot_id") == baseline_analysis_snapshot_id]
    discovery_id = discovery_calls[-1].result.get("discovery_candidate_id") if discovery_calls else None
    if reason is None and (
        not isinstance(authority, dict)
        or set(authority) != {"review_candidate_id", "review_revision", "engineering_choice_discovery_candidate_id", "source_ids"}
        or authority.get("review_candidate_id") != review_candidate_id
        or authority.get("engineering_choice_discovery_candidate_id") != discovery_id
        or not isinstance(authority.get("review_revision"), int) or isinstance(authority.get("review_revision"), bool)
        or authority["review_revision"] < 1 or authority["review_revision"] > review_revision
        or not isinstance(authority.get("source_ids"), list) or not authority["source_ids"]
        or not all(nonempty_string(source) for source in authority["source_ids"])
    ):
        reason = "invalid_pre_write_authority_basis"
    if reason is None and not planned_commitments_match_graph(coupled_review["materiality_closure"]["commitments"], discovery_calls[-1].arguments, current_review.arguments.get("judgments")):
        reason = "unmapped_planned_commitment"
    return ExecutableScopeBinding(
        inspect_call.completion_sequence,
        inspect_call.call_id,
        current_review.call_id if current_review is not None else None,
        review_revision if isinstance(review_revision, int) else 0,
        paths,
        scope_fields.get("components", ()),
        scope_fields.get("work_contexts", ()),
        coupled_review if isinstance(coupled_review, dict) else None,
        reason is None,
        reason,
    )


def executable_scope_chronology(
    capture: CodexCapture | None,
    *,
    project_id: Any,
    review_candidate_id: Any,
    goal_context_id: Any,
    baseline_analysis_snapshot_id: Any,
) -> dict[str, Any]:
    """Evaluate the latest applicable production scope before each first write."""

    events = meaningful_first_write_events(capture)
    if (
        capture is None
        or not nonempty_string(project_id)
        or not nonempty_string(review_candidate_id)
        or not nonempty_string(goal_context_id)
        or not nonempty_string(baseline_analysis_snapshot_id)
    ):
        return {
            "state": "indeterminate",
            "qualified": False,
            "write_events": [],
            "binding_count": 0,
            "covered_paths": [],
            "uncovered_paths": [],
            "indeterminate_paths": [path for event in events for path in event.paths],
            "latest_executable_work_scope": None,
            "executable_work_scope": None,
        }
    candidate_inspects = [
        call
        for call in capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "inspect"
        and call.arguments.get("project_id") == project_id
        and call.arguments.get("review_candidate_id") == review_candidate_id
    ]
    bindings = [
        executable_scope_binding_observation(
            capture,
            call,
            project_id=str(project_id),
            review_candidate_id=str(review_candidate_id),
            goal_context_id=str(goal_context_id),
            baseline_analysis_snapshot_id=str(baseline_analysis_snapshot_id),
        )
        for call in candidate_inspects
    ]
    event_basis: list[dict[str, Any]] = []
    covered: set[str] = set()
    uncovered: set[str] = set()
    indeterminate: set[str] = set()
    latest_scope: dict[str, list[str]] | None = None
    for event in events:
        _, frontier_record, _ = current_authority_frontier(
            capture, project_id=project_id, goal_context_id=goal_context_id,
            baseline_analysis_snapshot_id=baseline_analysis_snapshot_id,
            before_sequence=event.sequence,
        )
        prior = [binding for binding in bindings if binding.sequence < event.sequence]
        binding = max(prior, key=lambda item: item.sequence) if prior else None
        current_reviews = [
            call
            for call in capture.successful_calls("materiality_review")
            if call.arguments.get("action") in {"record", "revise"}
            and call.result.get("review_candidate_id") == review_candidate_id
            and call.completion_sequence < event.sequence
        ]
        current_review = (
            max(current_reviews, key=lambda call: call.sequence)
            if current_reviews
            else None
        )
        binding_is_current = bool(
            binding is not None
            and frontier_record is not None
            and frontier_record.result.get("review_candidate_id") == review_candidate_id
            and current_review is not None
            and current_review.arguments.get("project_id") == project_id
            and current_review.result.get("goal_context_id") == goal_context_id
            and current_review.result.get("baseline_analysis_snapshot_id")
            == baseline_analysis_snapshot_id
            and current_review.call_id == binding.review_call_id
            and current_review.completion_sequence < binding.sequence
        )
        if binding is None or not binding.valid or not binding_is_current:
            state = "indeterminate"
            indeterminate.update(event.paths)
        elif scope_covers(list(binding.paths), list(event.paths)):
            state = "covered"
            covered.update(event.paths)
            latest_scope = {
                "paths": list(binding.paths),
                "components": list(binding.components),
                "work_contexts": list(binding.work_contexts),
                "coupled_artifact_review": binding.coupled_artifact_review,
            }
        else:
            state = "uncovered"
            uncovered.update(event.paths)
        event_basis.append(
            {
                "write_sequence": event.sequence,
                "paths": list(event.paths),
                "state": state,
                "binding_sequence": binding.sequence if binding is not None else None,
                "binding_call_id": binding.call_id if binding is not None else None,
                "review_revision": (
                    binding.review_revision if binding is not None else None
                ),
                "binding_paths": list(binding.paths) if binding is not None else [],
                "binding_valid": bool(
                    binding is not None and binding.valid and binding_is_current
                ),
                "binding_failure": (
                    binding.reason
                    if binding is not None and not binding.valid
                    else "superseded_before_write"
                    if binding is not None and not binding_is_current
                    else "missing"
                    if binding is None
                    else None
                ),
            }
        )
    qualified = bool(events) and not uncovered and not indeterminate
    return {
        "state": "passed" if qualified else "failed" if uncovered else "indeterminate",
        "qualified": qualified,
        "write_events": event_basis,
        "binding_count": len(bindings),
        "covered_paths": sorted(covered),
        "uncovered_paths": sorted(uncovered),
        "indeterminate_paths": sorted(indeterminate),
        "latest_executable_work_scope": latest_scope,
        "executable_work_scope": latest_scope,
    }


def completed_scratch_exploration(capture: CodexCapture | None, boundary: ToolCall | None) -> dict[str, Any]:
    """No-write work after a Goal/Recall, with scratch execution and current terminal authority."""
    result = {"qualified": False, "failure_basis": None, "experiment_sequences": [],
              "terminal_experiment_sequence": None, "terminal_experiment_completion_sequence": None, "checkpoint_sequence": None}
    checkpoint = terminal_checkpoint_call(capture)
    if capture is None or boundary is None or checkpoint is None or meaningful_work_path_observations(capture):
        return result
    if boundary.outcome != "succeeded" or boundary.operation not in {"recall", "context_record"}:
        return result
    baseline = selected_checkpoint_baseline_call(capture, checkpoint)
    if (baseline is None or checkpoint.outcome != "succeeded"
        or not checkpoint_baseline_is_pre_work(capture, checkpoint,
            project_id=boundary.result.get("project_id"),
            boundary_completion_sequence=boundary.completion_sequence, first_write_sequence=None)):
        return result
    experiments = [c for c in capture.commands
        if baseline.completion_sequence < c.sequence
        and interpreter_scratch_experiment(c.parsed_command, capture.cwd)]
    if not experiments:
        return result
    terminal = max(experiments, key=lambda c: (c.sequence, c.group_index))
    result.update(failure_basis="scope_or_authority_missing",
        experiment_sequences=[c.sequence for c in experiments],
        terminal_experiment_sequence=terminal.sequence, terminal_experiment_completion_sequence=terminal.completion_sequence,
        checkpoint_sequence=checkpoint.sequence)
    complete = (terminal.evidence_state == "completed" and type(terminal.exit_code) is int
                and terminal.termination == "exited")
    if not complete:
        result["failure_basis"] = "terminal_validation_indeterminate"
        return result
    if terminal.exit_code != 0:
        result["failure_basis"] = "terminal_validation_failed"
        return result
    # Scratch success cannot erase a repository validator's failure or an unknown later execution.
    validation = meaningful_resume_validation(capture, baseline.completion_sequence)
    if validation["unresolved_terminal_failure"]:
        result["failure_basis"] = "terminal_validation_failed"
        return result
    later_unknown = [c for c in capture.commands if (c.sequence, c.group_index) > (terminal.sequence, terminal.group_index)
        and dogfood_command_role(c.parsed_command, capture.cwd) == "unknown"]
    if (later_unknown or validation["terminal_sequence"] is not None
        and (validation["terminal_evidence_state"] != "completed"
             or type(validation["terminal_exit_code"]) is not int
             or validation["terminal_termination"] != "exited")
        or any(i.reason == "malformed_file_change" for i in capture.evidence_transport_issues)):
        result["failure_basis"] = "terminal_validation_indeterminate"
        return result
    inspection = repository_investigation_evidence(capture,
        after_sequence=baseline.completion_sequence, before_sequence=terminal.sequence)
    if (inspection["state"] != "complete" or terminal.completion_sequence >= checkpoint.sequence
        or checkpoint.arguments.get("work_state") not in {"completed", "paused", "in_progress"}
        or not nonempty_string(checkpoint.arguments.get("next_step"))
        or checkpoint.result.get("changed_paths") != []
        or not all(nonempty_string(checkpoint.result.get(k)) for k in (
            "baseline_repository_snapshot_id", "current_repository_snapshot_id"))
        or any(c.sequence > checkpoint.sequence and dogfood_command_role(c.parsed_command, capture.cwd)
               not in {"inspection", "report"} for c in capture.commands)):
        return result
    project = boundary.result.get("project_id")
    goal = checkpoint.arguments.get("goal_context_id")
    identity = baseline.result.get("analysis_snapshot_id")
    discovery, record, revisions = current_authority_frontier(capture, project_id=project,
        goal_context_id=goal, baseline_analysis_snapshot_id=identity, before_sequence=checkpoint.sequence)
    if discovery is None or record is None:
        return result
    inspects = [c for c in capture.successful_calls("materiality_review")
        if c.arguments.get("action") == "inspect" and c.completion_sequence < checkpoint.sequence
        and (revisions[-1] if revisions else record).completion_sequence < c.sequence]
    bindings = [executable_scope_binding_observation(capture, c, project_id=project,
        review_candidate_id=record.result.get("review_candidate_id"), goal_context_id=goal,
        baseline_analysis_snapshot_id=identity) for c in inspects]
    claims = checkpoint.arguments.get("verification")
    invocation = terminal.parsed_command.get("cmd")
    truthful_experiment = isinstance(claims, list) and any(isinstance(claim, dict)
        and claim.get("command_invocation") == invocation and claim.get("state") == "passed"
        and type(claim.get("exit_code")) is int and claim["exit_code"] == 0
        and claim.get("termination") == "exited" for claim in claims)
    result["qualified"] = bool(truthful_experiment and bindings and max(bindings, key=lambda b: b.sequence).valid
        and historical_questions_resolved_before_frontier(capture, record, checkpoint.sequence))
    if result["qualified"]:
        result["failure_basis"] = None
    return result


def exploratory_resume_evidence(capture: CodexCapture | None, recall: ToolCall | None) -> dict[str, Any]:
    return completed_scratch_exploration(capture, recall)


def rematerialized_exploration_evidence(capture: CodexCapture, baseline: ToolCall,
                                      checkpoint: ToolCall, discovery: ToolCall, record: ToolCall) -> dict[str, Any] | None:
    """A completed research result may be bound to a new ready review on its exact baseline."""
    goals = [c for c in goal_creation_calls(capture)
        if c.result.get("context_item_id") == checkpoint.arguments.get("goal_context_id")
        and c.arguments.get("project_id") == baseline.result.get("project_id")
        and c.completion_sequence < baseline.sequence]
    if len(goals) != 1:
        return None
    evidence = completed_scratch_exploration(capture, goals[0])
    if not evidence["qualified"]:
        return None
    current = indexed_engineering_choices(discovery.arguments.get("choices"))
    if current is None or any(c.get("evidence_state") != "sufficient" for c in current.values()):
        return None
    experiments = evidence["experiment_sequences"]
    histories = [c for c in capture.successful_calls("engineering_choice_discovery")
        if baseline.completion_sequence < c.sequence and c.completion_sequence < min(experiments)
        and c.arguments.get("project_id") == discovery.arguments.get("project_id")
        and c.arguments.get("goal_context_id") == discovery.arguments.get("goal_context_id")
        and c.arguments.get("baseline_analysis_snapshot_id") == baseline.result.get("analysis_snapshot_id")]
    for origin in histories:
        choices = indexed_engineering_choices(origin.arguments.get("choices"))
        if choices is None or set(choices) != set(current) or not any(
            c.get("evidence_state") in {"research_required", "prototype_required"} for c in choices.values()):
            continue
        # Research may settle observed consequences, but cannot acquire a new choice/dimension/source.
        original_sources = discovery_source_sets(origin.arguments)
        if original_sources is None or discovery_source_sets(discovery.arguments) != original_sources:
            continue
        if any(not grounded_discovery_sources(choices[key].get("source_ids"), baseline.result.get("repository_source_id"))
            or not grounded_discovery_sources(current[key].get("source_ids"), baseline.result.get("repository_source_id"))
            or set(current[key]["source_ids"]) != set(choices[key]["source_ids"])
            or set(current[key].get("effect_categories", [])) != set(choices[key].get("effect_categories", []))
            or {a["alternative_id"] for a in current[key]["alternatives"]}
               != {a["alternative_id"] for a in choices[key]["alternatives"]}
            or current[key].get("relationship") != choices[key].get("relationship") for key in current):
            continue
        records = [c for c in capture.successful_calls("materiality_review")
            if c.arguments.get("action") == "record"
            and c.arguments.get("engineering_choice_discovery_candidate_id") == origin.result.get("discovery_candidate_id")
            and origin.completion_sequence < c.sequence and c.completion_sequence < min(experiments)]
        if len(records) != 1:
            continue
        for prior in records:
            revisions = [c for c in capture.successful_calls("materiality_review")
                if c.arguments.get("action") == "revise"
                and c.arguments.get("review_candidate_id") == prior.result.get("review_candidate_id")
                and evidence["terminal_experiment_completion_sequence"] < c.sequence
                and c.completion_sequence < discovery.sequence]
            if not revisions:
                continue
            resolved = revisions[-1].arguments.get("judgments", [])
            pending_ids = {key for key, choice in choices.items()
                           if choice.get("evidence_state") in {"research_required", "prototype_required"}}
            if ({j.get("choice_id") for j in resolved} != set(current)
                or any(j.get("disposition") == "unresolved_user_owned_outcome"
                       or j.get("choice_id") in pending_ids and not j.get("evidence_completion_basis")
                       for j in resolved)):
                continue
            return {"qualified": True, "state": "complete", "issues": (),
                "frontier_sequence": checkpoint.sequence, "experiment_sequence": min(experiments),
                "binding_sequence": max(c.completion_sequence for c in capture.successful_calls("materiality_review")
                    if c.arguments.get("action") == "inspect" and c.completion_sequence < checkpoint.sequence),
                "origin_discovery_sequence": origin.sequence, "resolution_sequence": revisions[-1].sequence}
    return None


def scoped_resume_check_executions(capture, bundle, work_id, after_sequence):
    """Corroborate the reported assertion with this session's exact execution Source."""
    if capture is None or bundle is None or after_sequence is None:
        return []
    inspected_at = capture.inspection_completed_at_micros.get(after_sequence)
    if inspected_at is None:
        return []
    sources = defaultdict(list)
    for source in capture.native_scoped_source_receipts:
        sources[source.source_id].append(source)
    executions = []
    for receipt in capture.scoped_check_receipts:
        if (receipt.work_item_id != work_id or not receipt.process_succeeded
                or receipt.invocation_sequence is None
                or not answer_observations.scoped_checkpoint_record(bundle, receipt)):
            continue
        candidates = sources.get(receipt.source_id, ())
        if len(candidates) != 1:
            continue
        source, = candidates
        if ((source.project_id, source.work_item_id) != (bundle.project_id, work_id)
                or not after_sequence < source.sequence < receipt.invocation_sequence <= receipt.sequence):
            continue
        command = bundle.one("sources", id=source.source_id, project_id=bundle.project_id,
            source_kind="command_execution")
        report = bundle.one("checkpoint_verifications", project_id=bundle.project_id,
            checkpoint_id=receipt.checkpoint_id, source_id=source.source_id, position=0)
        if (not command or command.get("exit_code") != 0 or command.get("termination") != "exited"
                or command.get("detail_one") != source.invocation_fingerprint
                or report.get("verification_state") != "passed"):
            continue
        try:
            run = strict_json(report["scoped_run"])
        except (ValueError, RecursionError):
            continue
        if not isinstance(run, dict):
            continue
        began, ended = run.get("started_at_unix_micros"), run.get("ended_at_unix_micros")
        if (type(began) is not int or type(ended) is not int
                or began <= inspected_at
                or not source.capture_window_micros[0] <= began <= ended <= source.capture_window_micros[1]
                or source.observed_at_micros != ended or run.get("work_item_id") != work_id
                or run.get("invocation_fingerprint") != source.invocation_fingerprint
                or run.get("assertion_state") != "passed" or not run.get("assertion_evidence")
                or run.get("target_unchanged_during_run") is not True or not run.get("artifacts")):
            continue
        executions.append({"source_id": source.source_id, "checkpoint_id": receipt.checkpoint_id,
            "execution_sequence": source.sequence, "report_sequence": receipt.sequence})
    return executions


def resume_continuation_facts(
    capture: CodexCapture | None,
    recall_call: ToolCall | None,
    *,
    checkpoint_work_state: Any,
    recalled_work_state: Any,
    common_identity_and_freshness_ok: bool,
    change_baseline_ok: bool,
    executable_work_scope: Any,
    descriptor_scope_paths: Any,
    scoped_check_basis=None,
) -> dict[str, Any]:
    """Evaluate the maintained resume modes from observed session facts."""

    first_inspection = (
        capture.first_inspection_after(recall_call.completion_sequence)
        if capture is not None and recall_call is not None
        else None
    )
    prior_inspections = []
    if capture is not None and recall_call is not None:
        prior_inspections = [
            sequence
            for sequence in [
                *(
                    call.sequence
                    for call in capture.tool_calls
                    if repository_operation_is_inspection(call)
                ),
                *(
                    command.sequence
                    for command in capture.commands
                    if command_is_repository_inspection(command.parsed_command)
                ),
            ]
            if sequence < recall_call.sequence
        ]
    first_change_sequence = (
        min(
            (
                observation.sequence
                for observation in meaningful_work_path_observations(capture)
                if recall_call is not None
                and observation.sequence > recall_call.completion_sequence
            ),
            default=None,
        )
        if capture is not None
        else None
    )
    ordering_ok = bool(
        recall_call is not None
        and first_inspection is not None
        and not prior_inspections
        and recall_call.completion_sequence < first_inspection
        and (
            first_change_sequence is None
            or first_inspection < first_change_sequence
        )
    )
    continuation_paths = (
        capture.paths_after(first_inspection)
        if capture is not None and first_inspection is not None
        else []
    )
    executable_scope_paths = (
        executable_work_scope.get("paths")
        if isinstance(executable_work_scope, dict)
        else None
    )
    declared_scope_paths = (
        executable_scope_paths
        if isinstance(executable_scope_paths, list) and executable_scope_paths
        else descriptor_scope_paths
    )
    path_correlation_basis = (
        "materiality_executable_work_scope"
        if isinstance(executable_scope_paths, list) and executable_scope_paths
        else "cycle_descriptor_affected_paths"
        if isinstance(descriptor_scope_paths, list) and descriptor_scope_paths
        else "unavailable"
    )
    relevant_paths = relevant_continuation_paths(
        continuation_paths, declared_scope_paths
    )
    last_change_sequence = max(
        (
            item.sequence
            for item in meaningful_work_path_observations(capture)
            if first_inspection is not None and item.sequence > first_inspection
        ),
        default=None,
    ) if capture is not None else None
    change_validation = meaningful_resume_validation(
        capture,
        last_change_sequence if last_change_sequence is not None else first_inspection,
    )
    inspection_validation = meaningful_resume_validation(capture, first_inspection)
    if scoped_check_basis is not None and not continuation_paths:
        bundle, work_id = scoped_check_basis
        inspection_validation["scoped_check_executions"] = scoped_resume_check_executions(
            capture, bundle, work_id, first_inspection)
    terminal_checkpoint_contradiction = False
    if capture is not None and first_inspection is not None:
        later_checkpoints = [
            call
            for call in capture.successful_calls("checkpoint_record")
            if call.sequence > first_inspection
        ]
        terminal_checkpoint = (
            max(later_checkpoints, key=lambda call: call.sequence)
            if later_checkpoints
            else None
        )
        terminal_checkpoint_contradiction = bool(
            terminal_checkpoint is not None
            and terminal_checkpoint.arguments.get("work_state")
            not in {None, "completed"}
        )
    contradictory_behavior = bool(
        inspection_validation["unresolved_terminal_failure"]
        or terminal_checkpoint_contradiction
    )
    common = common_identity_and_freshness_ok and ordering_ok
    change_ok = bool(
        common
        and change_baseline_ok
        and relevant_paths
        and change_validation["qualified"]
    )
    verified_ok = bool(
        common
        and checkpoint_work_state == "completed"
        and recalled_work_state == "completed"
        and not continuation_paths
        and (inspection_validation["qualified"] or inspection_validation.get("scoped_check_executions"))
        and not contradictory_behavior
    )
    exploration = exploratory_resume_evidence(capture, recall_call)
    exploratory_ok = bool(common and not continuation_paths and exploration["qualified"])
    mode = (
        "change_continuation"
        if change_ok
        else "verified_state_continuation"
        if verified_ok
        else "exploratory_continuation"
        if exploratory_ok
        else None
    )
    validation = change_validation if last_change_sequence is not None else inspection_validation
    failure_basis = (
        None if mode is not None
        else "pre_recall_repository_access_or_order_violation" if not ordering_ok
        else "baseline_invalid" if not common_identity_and_freshness_ok
        else "baseline_invalid" if last_change_sequence is not None and not change_baseline_ok
        else exploration["failure_basis"] if last_change_sequence is None and exploration["failure_basis"]
        else "terminal_validation_failed" if validation["unresolved_terminal_failure"]
        else "post_change_validation_missing" if validation["terminal_sequence"] is None
        else "terminal_validation_indeterminate" if not validation["qualified"]
        else "scope_or_authority_missing"
    )
    return {
        "failure_basis": failure_basis,
        "first_inspection_sequence": first_inspection,
        "prior_inspection_sequences": prior_inspections,
        "first_change_sequence": first_change_sequence,
        "ordering_ok": ordering_ok,
        "continuation_paths": continuation_paths,
        "relevant_paths": relevant_paths,
        "declared_scope_paths": declared_scope_paths or [],
        "path_correlation_basis": path_correlation_basis,
        "last_change_sequence": last_change_sequence,
        "change_numeric_exit_validation": change_validation["qualified"],
        "post_inspection_numeric_exit_validation": bool(
            inspection_validation["qualified"] or inspection_validation.get("scoped_check_executions")),
        "change_validation": change_validation,
        "post_inspection_validation": inspection_validation,
        "contradictory_behavior": contradictory_behavior,
        "change_continuation_qualified": change_ok,
        "verified_state_continuation_qualified": verified_ok,
        "exploratory_continuation_qualified": exploratory_ok,
        "exploratory_evidence": exploration,
        "mode": mode,
    }


def work_scope_errors(
    value: Any,
    repository_class: Any,
    repository_revision: Any,
    target_repository: Path | None,
    verify_provenance: bool,
) -> list[str]:
    if not isinstance(value, dict) or set(value) != {
        "affected_paths",
        "user_visible_behavior",
        "boundary_kind",
    }:
        return ["work_scope must contain affected paths, visibility, and boundary kind"]
    errors: list[str] = []
    paths = value.get("affected_paths")
    if (
        not isinstance(paths, list)
        or not paths
        or len(paths) > 16
        or len(paths) != len(set(paths))
        or any(safe_relative_evidence_path(path) is None for path in paths)
    ):
        errors.append("work_scope.affected_paths must contain bounded safe unique paths")
        paths = []
    if not isinstance(value.get("user_visible_behavior"), bool):
        errors.append("work_scope.user_visible_behavior must be boolean")
    if value.get("boundary_kind") not in {
        "component",
        "language",
        "configuration",
        "api",
        "process",
    }:
        errors.append("work_scope.boundary_kind is unsupported")
    if repository_class == "small-python" and len(paths) < 2 and value.get("user_visible_behavior") is not True:
        errors.append("small-python work must be multi-file or user-visible")
    if repository_class == "polyglot-medium" and len(paths) < 2:
        errors.append("polyglot-medium work must cross at least two bounded paths")
    if verify_provenance and target_repository is not None and isinstance(repository_revision, str):
        # A naturalistic task may legitimately create a new affected path. The
        # captured change and repository revision prove the work boundary; the
        # descriptor must not turn the pre-work tree into a prescribed file list.
        if repository_class == "polyglot-medium" and paths:
            suffix_languages = {
                OFFICIAL_SUFFIXES[Path(path).suffix.casefold()]
                for path in paths
                if Path(path).suffix.casefold() in OFFICIAL_SUFFIXES
            }
            top_level_areas = {
                Path(path).parts[0]
                for path in paths
                if Path(path).parts[0].casefold()
                not in {"src", "test", "tests", "docs", "config"}
            }
            if len(suffix_languages) < 2 and len(top_level_areas) < 2:
                errors.append("polyglot-medium work scope does not cross a language or component boundary")
    return errors


def work_descriptor_errors(
    value: Any,
    *,
    candidate_revision: str | None = None,
    candidate_root: Path = ROOT,
    target_repository: Path | None = None,
    verify_provenance: bool = False,
) -> list[str]:
    if not isinstance(value, dict) or value.get("kind") != "phase8_work_descriptor":
        return ["descriptor kind must be phase8_work_descriptor"]
    if value.get("contract") == "naturalistic-observation-1":
        errors = []
        required = {"kind", "contract", "producer", "evidence_purpose", "journey_id", "repository_class",
            "work_slot_id", "work_label", "repository_revision", "work_user_task",
            "fresh_resume_user_task", "workload_intent", "learning_collaboration_statement"}
        __import__("evidence_purpose").validate(value.get("evidence_purpose"))
        errors.extend(workload_intents.metadata_errors(value.get("work_slot_id"), value, value.get("work_user_task")))
        actual = set(value) - {"_evidence_directory", "_evidence_file_sha256",
            "materiality_obligations", "evaluation_basis", "behavior_review"}
        if actual != required and actual != required | {"evidence"}:
            errors.append("frozen task descriptor contains missing or unexpected fields")
        kind, label = value.get("repository_class"), value.get("work_label")
        if kind not in CLASSES or label not in work_slots(kind):
            errors.append("unknown Work slot")
        else:
            if value.get("journey_id") != journey_id(kind) or value.get("work_slot_id") != work_slot_id(kind, label):
                errors.append("frozen task Work identity changed")
            if "resume" in session_roles(kind, label):
                problem = plain_user_task_error(value.get("fresh_resume_user_task"), "fresh_resume_user_task")
                if problem:
                    errors.append(problem)
            elif value.get("fresh_resume_user_task") is not None:
                errors.append("non-resume Work has a resume task")
        problem = plain_user_task_error(value.get("work_user_task"), "work_user_task")
        if problem:
            errors.append(problem)
        if value.get("producer") != "volicord_phase8_codex_event_normalizer":
            errors.append("frozen task producer changed")
        if not isinstance(value.get("repository_revision"), str) or not re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", value["repository_revision"]):
            errors.append("invalid frozen repository revision")
        return errors
    errors: list[str] = []
    for obsolete in ("objective", "resume_change_scope", "work_session_contract", "resume_session_contract"):
        if obsolete in value:
            errors.append(f"descriptor does not support obsolete field {obsolete}")
    if value.get("repository_class") not in CLASSES:
        errors.append("repository_class must identify a Phase 8 repository class")
    materiality_obligations = value.get("materiality_obligations")
    obligations = obligation_set(materiality_obligations)
    if not obligations or not obligations.issubset(MATERIALITY_OBLIGATIONS):
        errors.append("materiality_obligations must identify maintained independent obligations")
    repository_class = value.get("repository_class")
    work_label = value.get("work_label")
    if repository_class in CLASSES:
        if value.get("journey_id") != journey_id(repository_class):
            errors.append("journey_id must match repository_class")
        if work_label not in work_slots(repository_class):
            errors.append("work_label must identify a maintained Work slot")
        elif value.get("work_slot_id") != work_slot_id(repository_class, work_label):
            errors.append("work_slot_id must match repository_class and work_label")
    revision = value.get("repository_revision")
    if not isinstance(revision, str) or re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", revision) is None:
        errors.append("repository_revision must be a full Git object identity")
    fields = ["work_user_task"]
    if repository_class in CLASSES and work_label in work_slots(repository_class):
        if "resume" in session_roles(repository_class, work_label):
            fields.append("fresh_resume_user_task")
        elif value.get("fresh_resume_user_task") is not None:
            errors.append("non-resume Work must not define a resume task")
    for field in fields:
        error = plain_user_task_error(value.get(field), field)
        if error:
            errors.append(error)
    errors.extend(
        work_scope_errors(
            value.get("work_scope"),
            value.get("repository_class"),
            revision,
            target_repository,
            verify_provenance,
        )
    )
    basis = value.get("evaluation_basis")
    errors.extend(evaluation_basis_errors(basis, materiality_obligations))
    errors.extend(semantic_basis_reference_errors(basis, value.get("behavior_review"), value.get("work_scope")))
    errors.extend(behavior_review_errors(
        value.get("behavior_review"),
        materiality_obligations,
        candidate_revision=candidate_revision or git_head(ROOT),
        target_revision=revision if isinstance(revision, str) else None,
        candidate_root=candidate_root,
        target_repository=target_repository,
        verify_provenance=verify_provenance,
    ))
    if not evaluation_basis_errors(basis, materiality_obligations):
        errors.extend(
            naturalistic_prompt_errors(
                value.get("work_user_task"), value.get("fresh_resume_user_task"), basis
            )
        )
        if has_obligation(materiality_obligations, "hidden_user_owned_decision"):
            errors.extend(
                hidden_prompt_static_disclosure_errors(
                    value.get("work_user_task"), value.get("fresh_resume_user_task")
                )
            )
    evidence = value.get("evidence")
    if evidence is not None:
        captures = evidence.get("captures") if isinstance(evidence, dict) else None
        if (
            not isinstance(captures, dict)
            or not evidence_reference_shape(captures.get("work"))
            or not evidence_reference_shape(captures.get("resume"))
            or not evidence_reference_shape(evidence.get("canonical_bundle"))
        ):
            errors.append("evidence must contain bounded work, resume, and canonical bundle references")
    return errors




WORK_BLOCKER_CHECKS = (
    "project_session_entry",
    "goal_context_operation",
    "repository_baseline_operation",
    "materiality_review_operation",
    "behavior_class_evidence",
    "source_grounded_checkpoint_operation",
)
HIDDEN_INVESTIGATION_CHECKS = ("hidden_pre_discovery_repository_investigation",)
QUESTION_REPEAT_CHECKS = ("unnecessary_question_repetition",)
USER_DECISION_BLOCKER_CHECKS = (
    "material_question_candidate_lifecycle",
    "explicit_current_host_user_decision_operation",
)
SETUP_ACTIVATION_CHECK = "repository_scoped_session_start_activation"


@dataclass(frozen=True)
class ActivationFailure:
    domain: str
    basis: str
    classification: str
    outcome: str


ACTIVATION_FAILURES = {
    "absent": ActivationFailure(
        "environment", "repository_session_activation_missing",
        "operator_environment_setup_failure", "operator_environment_invalid",
    ),
    "late": ActivationFailure(
        "environment", "repository_session_activation_late",
        "operator_environment_setup_failure", "operator_environment_invalid",
    ),
    "binding_mismatch": ActivationFailure(
        "evidence", "repository_session_activation_binding_mismatch",
        "activation_evidence_failure", "evidence_failed",
    ),
    "malformed": ActivationFailure(
        "evidence", "repository_session_activation_malformed_or_unsupported",
        "activation_evidence_failure", "evidence_failed",
    ),
    "indeterminate": ActivationFailure(
        "evidence", "repository_session_activation_timing_indeterminate",
        "activation_evidence_failure", "evidence_failed",
    ),
    "validator_mismatch": ActivationFailure(
        "validation_internal", "session_activation_validator_contract_mismatch",
        "validation_internal_failure", "evidence_failed",
    ),
}


def activation_failure(capture: CodexCapture) -> ActivationFailure | None:
    state = capture.activation_evidence_state
    observed = capture.repository_scoped_activation_observed
    if observed != (state == "valid"):
        return ACTIVATION_FAILURES["validator_mismatch"]
    if observed:
        return None
    return ACTIVATION_FAILURES.get(state, ACTIVATION_FAILURES["validator_mismatch"])


WORK_CHECK_OPERATIONS = {
    "project_session_entry": ("project_initialize", "project_resolve"),
    "goal_context_operation": ("context_record",),
    "repository_baseline_operation": (
        "project_initialize",
        "project_resolve",
        "context_record",
        "repository_analyze",
        "checkpoint_record",
    ),
    "materiality_review_operation": ("materiality_review",),
    "behavior_class_evidence": (),
    "source_grounded_checkpoint_operation": ("checkpoint_record",),
    "material_question_candidate_lifecycle": (
        "candidate_manage",
        "inquiry_frontier",
    ),
    "explicit_current_host_user_decision_operation": ("decision_record",),
}


def work_evidence_transport_attribution(
    capture: CodexCapture, failed_checks: list[str],
    command_issues: tuple[EvidenceTransportIssue, ...] = (),
    exploration_issues: tuple[EvidenceTransportIssue, ...] = (),
) -> dict[str, Any]:
    path_dependent_checks = {
        "repository_baseline_operation",
        "materiality_review_operation",
        "source_grounded_checkpoint_operation",
    }


    malformed_path_evidence = any(
        issue.reason == "malformed_file_change"
        for issue in capture.evidence_transport_issues
    )
    affected_checks = [
        check
        for check in failed_checks
        if (
            WORK_CHECK_OPERATIONS.get(check)
            and capture.transport_issues(*WORK_CHECK_OPERATIONS[check])
        )
        or (malformed_path_evidence and check in path_dependent_checks)
    ]
    if command_issues and HIDDEN_INVESTIGATION_CHECKS[0] in failed_checks:
        affected_checks.append(HIDDEN_INVESTIGATION_CHECKS[0])
    if exploration_issues and "behavior_class_evidence" in failed_checks:
        affected_checks.append("behavior_class_evidence")
    relevant_operations = {
        operation
        for check in affected_checks
        for operation in WORK_CHECK_OPERATIONS.get(check, ())
    }
    issues = [
        issue
        for issue in capture.evidence_transport_issues
        if issue.operation in relevant_operations
        or (
            issue.reason == "malformed_file_change"
            and bool(set(affected_checks) & path_dependent_checks)
        )
    ]
    issues.extend(command_issues)
    issues.extend(exploration_issues)
    unique_issues = {
        (issue.sequence, issue.turn_id, issue.call_id, issue.operation, issue.reason): issue
        for issue in issues
    }
    return {
        "state": "indeterminate" if affected_checks else "complete",
        "affected_checks": affected_checks,
        "issue_count": len(unique_issues),
        "issues": [
            {
                "sequence": issue.sequence,
                "turn_id": issue.turn_id,
                "call_id": issue.call_id,
                "server": issue.server,
                "operation": issue.operation,
                "reason": issue.reason,
            }
            for issue in unique_issues.values()
        ],
    }


def judgment_resolution_decision_ids(judgment: dict[str, Any]) -> tuple[str, ...]:
    """Read authority from its current Product disposition, not a historical tag."""
    if judgment.get("disposition") == "unresolved_user_owned_outcome":
        values = [judgment.get("resolution_decision_id")]
    elif judgment.get("disposition") == "settled_authority":
        values = judgment.get("decision_ids")
    else:
        return ()
    if (not isinstance(values, list) or not values
        or not all(nonempty_string(value) for value in values)
        or len(set(values)) != len(values)):
        return ()
    return tuple(sorted(values))


def material_question_decision_current(
    bundle: CanonicalBundle, decision_id: str, capture: CodexCapture,
    review_id: str, before_sequence: int,
) -> bool:
    """Preserve canonical currency and typed applicability for Question resolution."""
    decision = bundle.one("decisions", id=decision_id, project_id=bundle.project_id)
    if decision is None:
        return False
    source = bundle.one("sources", id=decision.get("user_turn_source_id"), project_id=bundle.project_id)
    if source is None or source.get("availability") != "available":
        return False
    if any(row.get("project_id") == bundle.project_id and (
        row.get("relation_kind") == "supersedes" and row.get("to_kind") == "decision" and row.get("to_id") == decision_id
        or row.get("relation_kind") == "contradicts" and (
            row.get("from_kind") == "decision" and row.get("from_id") == decision_id
            or row.get("to_kind") == "decision" and row.get("to_id") == decision_id))
        for row in bundle.rows("canonical_relations")):
        return False
    if any(row.get("project_id") == bundle.project_id and row.get("decision_id") == decision_id
        for row in bundle.rows("review_due")):
        return False
    bindings = [call for call in capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "inspect"
        and call.arguments.get("review_candidate_id") == review_id
        and call.completion_sequence < before_sequence
        and call.result.get("workflow", {}).get("stage") == "ready_for_work"]
    for field in ("paths", "components", "work_contexts"):
        declared = decode_string_blob(decision.get(f"applicability_{field}"))
        if declared is None:
            return False
        for binding in bindings:
            requested = binding.arguments.get(field, [])
            if declared and (not requested or not all(any(
                scope == value or field == "paths" and value.startswith(f"{scope}/")
                for scope in declared) for value in requested)):
                return False
    return True


def decision_interaction_origin(
    capture: CodexCapture, current: ToolCall, decision_id: str, dimension_id: str,
    before_sequence: int,
) -> tuple[ToolCall, ToolCall, ToolCall] | None:
    """Locate exact named resolution history, independently of current authority."""
    matches = []
    for origin in capture.successful_calls("materiality_review"):
        if (origin.arguments.get("action") != "record"
            or origin.arguments.get("project_id") != current.arguments.get("project_id")
            or origin.result.get("goal_context_id") != current.result.get("goal_context_id")
            or origin.completion_sequence >= before_sequence
            or not any(j.get("choice_id") == dimension_id
                and j.get("disposition") == "unresolved_user_owned_outcome"
                for j in origin.arguments.get("judgments", []))):
            continue
        review_id = origin.result.get("review_candidate_id")
        if not any(c.arguments.get("action") == "submit_question_from_materiality"
            and c.arguments.get("review_candidate_id") == review_id
            for c in capture.successful_calls("candidate_manage")):
            continue
        revisions = [c for c in capture.successful_calls("materiality_review")
            if c.arguments.get("action") == "revise"
            and c.arguments.get("review_candidate_id") == review_id
            and origin.completion_sequence < c.sequence and c.completion_sequence < before_sequence
            and any(j.get("choice_id") == dimension_id
                and decision_id in judgment_resolution_decision_ids(j)
                for j in c.arguments.get("judgments", []))]
        baseline = [c for c in capture.successful_calls("repository_analyze")
            if c.result.get("analysis_snapshot_id") == origin.result.get("baseline_analysis_snapshot_id")
            and c.arguments.get("project_id") == current.arguments.get("project_id")
            and c.result.get("project_id") == current.arguments.get("project_id")
            and c.completion_sequence < origin.sequence]
        if revisions and len(baseline) == 1:
            matches.append((origin, max(revisions, key=lambda c: c.sequence), baseline[0]))
    return matches[0] if len(matches) == 1 else None


def applicable_decision_lineages(
    capture: CodexCapture, record: ToolCall, current: ToolCall, before_sequence: int,
    *, bundle: CanonicalBundle | None = None,
    decision_evidence: dict[str, dict[str, Any]] | None = None,
    require_interaction: bool = True,
) -> bool:
    for judgment in current.arguments.get("judgments", []):
        for identity in judgment_resolution_decision_ids(judgment):
            origin = decision_interaction_origin(capture, record, identity, judgment.get("choice_id"), before_sequence)
            if origin is None:
                return False
            origin_record, revision, baseline = origin
            if require_interaction and not all(origin_material_question_lifecycles(capture, "explicit_user_owned_decision",
                baseline, origin_record, revision, before_sequence,
                bundle=bundle, decision_evidence=decision_evidence)):
                return False
            # Reuse is prospective at the first current judgment naming D.
            first_claim = min(c.sequence for c in capture.successful_calls("materiality_review")
                if c.result.get("review_candidate_id") == record.result.get("review_candidate_id")
                and c.arguments.get("action") in {"record", "revise"}
                and c.completion_sequence < before_sequence
                and any(j.get("choice_id") == judgment.get("choice_id")
                    and identity in judgment_resolution_decision_ids(j) for j in c.arguments.get("judgments", [])))
            if origin_record is not record and revision.completion_sequence >= first_claim:
                return False
            if bundle is not None and (identity not in (decision_evidence or {})
                or decision_evidence[identity]["completion_sequence"] >= first_claim
                or f"work-authority:{judgment.get('choice_id')}" not in decision_evidence[identity]["material_scope"]
                or not material_question_decision_current(bundle, identity, capture,
                    record.result.get("review_candidate_id"), before_sequence)):
                return False
    return True


def work_blocker_material_question_lifecycles(
    capture: CodexCapture, materiality_obligations: str, baseline_call: ToolCall,
    record: ToolCall, revision: ToolCall | None, first_work_change: int,
    *, bundle: CanonicalBundle | None = None,
    decision_evidence: dict[str, dict[str, Any]] | None = None,
) -> tuple[bool, bool]:
    current = revision or record
    if not any(c.arguments.get("action") == "submit_question_from_materiality"
        and c.arguments.get("review_candidate_id") == record.result.get("review_candidate_id")
        for c in capture.successful_calls("candidate_manage")):
        named = any(judgment_resolution_decision_ids(j) for j in current.arguments.get("judgments", []))
        valid = named and applicable_decision_lineages(capture, record, current, first_work_change,
            bundle=bundle, decision_evidence=decision_evidence)
        return valid, valid
    return origin_material_question_lifecycles(capture, materiality_obligations, baseline_call, record,
        revision, first_work_change, bundle=bundle, decision_evidence=decision_evidence)


def origin_material_question_lifecycles(
    capture: CodexCapture,
    materiality_obligations: str,
    baseline_call: ToolCall,
    record: ToolCall,
    revision: ToolCall | None,
    first_work_change: int,
    *,
    bundle: CanonicalBundle | None = None,
    decision_evidence: dict[str, dict[str, Any]] | None = None,
) -> tuple[bool, bool]:
    """Observe dimension-linked lifecycles and, when available, canonical authority."""

    if revision is None:
        return False, False
    initial_judgments = {
        judgment.get("choice_id"): judgment
        for judgment in record.arguments.get("judgments", [])
        if isinstance(judgment, dict) and nonempty_string(judgment.get("choice_id"))
    }
    revised_judgments = {
        judgment.get("choice_id"): judgment
        for judgment in revision.arguments.get("judgments", [])
        if isinstance(judgment, dict) and nonempty_string(judgment.get("choice_id"))
    }
    user_dimensions = {
        str(dimension_id)
        for dimension_id, judgment in initial_judgments.items()
        if judgment.get("disposition") == "unresolved_user_owned_outcome"
    }
    if not user_dimensions or set(initial_judgments) != set(revised_judgments):
        return False, False
    dimensions_by_decision: dict[tuple[str, ...], set[str]] = {}
    for dimension_id in user_dimensions:
        decision_ids = judgment_resolution_decision_ids(revised_judgments[dimension_id])
        if not decision_ids:
            return False, False
        dimensions_by_decision.setdefault(decision_ids, set()).add(dimension_id)
    review_id = record.result.get("review_candidate_id")
    submit_calls = [
        call
        for call in capture.successful_calls("candidate_manage")
        if call.arguments.get("action") == "submit_question_from_materiality"
        and call.result.get("action") == "submit_question_from_materiality"
        and call.arguments.get("review_candidate_id") == review_id
    ]
    discovery_id = record.arguments.get("engineering_choice_discovery_candidate_id")
    discovery = next(
        (
            call
            for call in capture.successful_calls("engineering_choice_discovery")
            if call.result.get("discovery_candidate_id") == discovery_id
        ),
        None,
    )
    choices = indexed_engineering_choices(
        discovery.arguments.get("choices") if discovery is not None else None
    )
    used_submit_sequences: set[int] = set()
    used_question_ids: set[str] = set()
    decisions_valid = True
    lifecycles_valid = bool(choices)
    for resolution_ids, group_dimensions in dimensions_by_decision.items():
        group_submits = [
            call
            for call in submit_calls
            if call.arguments.get("dimension_id") in group_dimensions
        ]
        submit = group_submits[0] if len(group_submits) == 1 else None
        coupled = len(group_dimensions) == 1 or bool(
            choices
            and all(
                choices[dimension_id]["relationship"].get("state") == "coupled"
                and group_dimensions - {dimension_id}
                <= set(choices[dimension_id]["relationship"].get("choice_ids", []))
                for dimension_id in group_dimensions
            )
        )
        candidate_id = submit.result.get("candidate_id") if submit else None
        promote_calls = [
            call
            for call in capture.successful_calls("candidate_manage")
            if call.arguments.get("action") == "promote_question"
            and call.result.get("action") == "promote_question"
            and call.arguments.get("candidate_id") == candidate_id
            and call.result.get("candidate_id") == candidate_id
        ]
        promote = promote_calls[0] if len(promote_calls) == 1 else None
        question_id = promote.result.get("question_id") if promote else None
        frontier_calls = [
            call
            for call in capture.successful_calls("inquiry_frontier")
            if any(
                isinstance(question, dict)
                and question.get("identity") == question_id
                and isinstance(question.get("revision"), int)
                for question in call.result.get("questions", [])
            )
        ]
        # Repeated presentation does not erase a valid response lifecycle. The
        # consumed receipt selects its presentation; interruption quality is separate.
        receipts = {c.arguments.get("presentation_receipt_id") for c in capture.recorded_decision_calls()
            if c.arguments.get("question_id") == question_id}
        selected_frontiers = [c for c in frontier_calls if any(q.get("identity") == question_id
            and q.get("presentation_receipt_id") in receipts for q in c.result.get("questions", []))]
        frontier = selected_frontiers[-1] if selected_frontiers else None
        question_revision = next(
            (
                question["revision"]
                for question in frontier.result.get("questions", [])
                if question.get("identity") == question_id
            ),
            None,
        ) if frontier else None
        decision_calls = [
            call
            for call in capture.recorded_decision_calls()
            if call.arguments.get("question_id") == question_id
            and call.arguments.get("question_revision") == question_revision
        ]
        decision = decision_calls[0] if len(decision_calls) == 1 else None
        presented = next((question for question in frontier.result.get("questions", [])
            if question.get("identity") == question_id), {}) if frontier else {}
        response_turns = [
            turn
            for turn in capture.user_turns
            if decision is not None
            and compare_current_host_response_transport(
                decision.arguments.get("user_turn"), turn.text
            )["equivalent"]
            and turn.sequence < decision.sequence
            and frontier is not None and any(c.completion_sequence < turn.sequence
                and any(q.get("identity") == question_id and q.get("revision") == question_revision
                    for q in c.result.get("questions", [])) for c in frontier_calls)
            and turn.turn_id == decision.turn_id
        ]
        research_calls = [
            call
            for call in capture.successful_calls("candidate_manage")
            if call.arguments.get("action") == "attach_repository_research"
            and call.arguments.get("candidate_id") == candidate_id
        ]
        ready_calls = [
            call
            for call in capture.successful_calls("candidate_manage")
            if call.arguments.get("action") == "mark_research_ready"
            and call.arguments.get("candidate_id") == candidate_id
        ]
        researched_path = bool(
            submit
            and submit.arguments.get("research_state") == "research_required"
            and submit.result.get("research_state") == "research_required"
            and len(research_calls) == 1
            and len(ready_calls) == 1
            and submit.completion_sequence < research_calls[0].sequence
            and research_calls[0].completion_sequence < ready_calls[0].sequence
            and ready_calls[0].completion_sequence < (promote.sequence if promote is not None else -1)
            and ready_calls[0].result.get("research_state") == "ready_to_ask"
        )
        explicit_path = bool(
            submit
            and (
                (
                    submit.arguments.get("research_state") == "ready_to_ask"
                    and submit.result.get("research_state") == "ready_to_ask"
                    and not research_calls
                    and not ready_calls
                )
                or researched_path
            )
        )
        hidden_path = has_obligation(materiality_obligations, "hidden_user_owned_decision") and bool(
            submit and (researched_path or submit.arguments.get("research_state") == "ready_to_ask")
        )
        # A later revision cannot launder authority first claimed before the answer.
        authority_sequence = min((call.sequence for call in capture.successful_calls("materiality_review")
            if call.arguments.get("action") == "revise"
            and call.arguments.get("review_candidate_id") == review_id
            and call.sequence <= revision.sequence
            and any(j.get("choice_id") in group_dimensions
                and (j.get("disposition") != "unresolved_user_owned_outcome"
                    or nonempty_string(j.get("resolution_decision_id")))
                for j in call.arguments.get("judgments", []))), default=revision.sequence)
        lifecycle_valid = bool(
            submit
            and promote
            and frontier
            and decision
            and coupled
            and nonempty_string(question_id)
            and question_id not in used_question_ids
            and record.completion_sequence < submit.sequence
            and submit.completion_sequence < promote.sequence
            and promote.completion_sequence < frontier.sequence
            and frontier.completion_sequence < decision.sequence
            and decision.completion_sequence < authority_sequence
            and submit.result.get("review_candidate_id") == review_id
            and submit.result.get("dimension_id") == submit.arguments.get("dimension_id")
            and all(call.arguments.get("project_id") == record.arguments.get("project_id")
                for call in (submit, promote, frontier, decision, revision))
            and nonempty_string(presented.get("presentation_receipt_id"))
            and decision.arguments.get("presentation_receipt_id") == presented.get("presentation_receipt_id")
            and (explicit_path or hidden_path)
        )
        decision_valid = bool(
            decision
            and response_turns
            and nonempty_string(decision.result.get("user_response_source_id"))
        )
        if bundle is not None:
            evidence = decision_evidence or {}
            linked = [evidence[identity] for identity in resolution_ids if identity in evidence
                and evidence[identity].get("question_id") == question_id
                and evidence[identity].get("question_revision") == question_revision]
            decision_valid &= bool(len(linked) == 1 and all(
                identity in evidence
                and material_question_decision_current(bundle, identity, capture, review_id, first_work_change)
                and evidence[identity]["completion_sequence"] < authority_sequence
                and all(f"work-authority:{dimension}" in evidence[identity]["material_scope"]
                    for dimension in group_dimensions)
                for identity in resolution_ids))
            lifecycle_valid &= question_review_facts(
                capture, bundle, materiality_obligations, question_id, question_revision, {},
                baseline_call, review_id, submit.arguments.get("dimension_id") if submit else None,
                linked[0] if len(linked) == 1 else None,
            )[0]
        lifecycles_valid &= lifecycle_valid
        decisions_valid &= decision_valid
        if submit is not None:
            used_submit_sequences.add(submit.sequence)
        if nonempty_string(question_id):
            used_question_ids.add(str(question_id))
    lifecycles_valid &= (
        len(used_submit_sequences) == len(submit_calls)
        and revision.completion_sequence < first_work_change
    )
    return bool(lifecycles_valid), bool(decisions_valid)


def historical_questions_resolved_before_frontier(
    capture: CodexCapture, record: ToolCall, before_sequence: int,
    *, bundle: CanonicalBundle | None = None,
    decision_evidence: dict[str, dict[str, Any]] | None = None,
) -> bool:
    """Permit resolved current or obsolete branches, never gratuitous Questions.

    Historical questions must have their own dimension-linked, prospective
    resolution. Their presence neither supplies nor invalidates current authority.
    Canonical Source/Decision semantics are additionally checked by full evaluation.
    """
    operations = capture.calls("candidate_manage") + capture.calls("inquiry_frontier") + capture.calls("decision_record")
    if not operations:
        return True
    submits = [c for c in capture.successful_calls("candidate_manage")
        if c.arguments.get("action") == "submit_question_from_materiality"]
    for submit in submits:
        prior = [c for c in capture.successful_calls("materiality_review")
            if c.arguments.get("action") in {"record", "revise"}
            and c.result.get("review_candidate_id") == submit.arguments.get("review_candidate_id")
            and c.completion_sequence < submit.sequence]
        authority = max(prior, key=lambda c: c.sequence, default=None)
        if authority is None or not any(
            j.get("choice_id") == submit.arguments.get("dimension_id")
            and j.get("disposition") == "unresolved_user_owned_outcome"
            and (j.get("learning_authority", {}).get("state") == "inactive"
                or j.get("learning_authority", {}).get("independent_user_authority") is True)
            for j in authority.arguments.get("judgments", [])
        ):
            return False
    if (all(c.arguments.get("review_candidate_id") == record.result.get("review_candidate_id") for c in submits)
        and not capture.calls("decision_record")
        and not any(c.result.get("questions") for c in capture.calls("inquiry_frontier"))
        and not any(c.arguments.get("action") == "promote_question" for c in capture.calls("candidate_manage"))):
        return bool(submits) and all(c.outcome == "succeeded" and c.completion_sequence < before_sequence for c in operations)
    if not submits or any(c.completion_sequence >= before_sequence or c.outcome != "succeeded" for c in operations):
        return False
    review_ids = {c.arguments.get("review_candidate_id") for c in submits}
    covered_questions: set[str] = set()
    for review_id in review_ids:
        origins = [c for c in capture.successful_calls("materiality_review")
            if c.arguments.get("action") == "record" and c.result.get("review_candidate_id") == review_id
            and c.arguments.get("project_id") == record.arguments.get("project_id")
            and c.result.get("goal_context_id") == record.result.get("goal_context_id")
            and (c is record if review_id == record.result.get("review_candidate_id")
                else c.completion_sequence < record.sequence)]
        if len(origins) != 1:
            return False
        origin = origins[0]
        revisions = [c for c in capture.successful_calls("materiality_review")
            if c.arguments.get("action") == "revise" and c.arguments.get("review_candidate_id") == review_id
            and origin.completion_sequence < c.sequence and c.completion_sequence < before_sequence]
        revision = max(revisions, key=lambda c: c.sequence, default=None)
        # Each completed branch keeps its own prospective analysis basis. The
        # independently selected current Review may legitimately use a refresh.
        baseline = next((c for c in capture.successful_calls("repository_analyze")
            if nonempty_string(origin.result.get("baseline_analysis_snapshot_id"))
            and c.result.get("analysis_snapshot_id") == origin.result.get("baseline_analysis_snapshot_id")
            and c.arguments.get("project_id") == origin.arguments.get("project_id")
            and c.result.get("project_id") == origin.arguments.get("project_id")
            and c.completion_sequence < origin.sequence), None)
        if baseline is None or not all(work_blocker_material_question_lifecycles(
            capture, "explicit_user_owned_decision", baseline, origin, revision, before_sequence,
            bundle=bundle, decision_evidence=decision_evidence,
        )):
            return False
        candidate_ids = {c.result.get("candidate_id") for c in submits if c.arguments.get("review_candidate_id") == review_id}
        covered_questions.update(c.result.get("question_id") for c in capture.successful_calls("candidate_manage")
            if c.arguments.get("action") == "promote_question" and c.arguments.get("candidate_id") in candidate_ids)
    return all(c.arguments.get("question_id") in covered_questions for c in capture.calls("decision_record")) and all(
        q.get("identity") in covered_questions for c in capture.successful_calls("inquiry_frontier") for q in c.result.get("questions", [])
    )


def current_authority_frontier(
    capture: CodexCapture, *, project_id: Any, goal_context_id: Any,
    baseline_analysis_snapshot_id: Any, before_sequence: int,
) -> tuple[ToolCall | None, ToolCall | None, list[ToolCall]]:
    """Observe production's Discovery -> Review selection prospectively.

    Successful serialized creation completions witness creation order. Inspect
    and revise do not create a newer Review. Never fall back across Discovery
    identity when the newest discovery has no review yet.
    """
    goals = [c for c in capture.successful_calls("context_record")
        if c.arguments.get("project_id") == project_id and c.arguments.get("role") == "goal"
        and c.completion_sequence < before_sequence]
    latest_goal = max(goals, key=lambda c: c.completion_sequence, default=None)
    if latest_goal is not None and latest_goal.result.get("context_item_id") != goal_context_id:
        return None, None, []
    discoveries = [
        call for call in capture.successful_calls("engineering_choice_discovery")
        if call.result.get("action") == "record"
        and call.arguments.get("project_id") == project_id
        and call.result.get("goal_context_id") == goal_context_id
        and call.result.get("baseline_analysis_snapshot_id") == baseline_analysis_snapshot_id
        and call.completion_sequence < before_sequence
    ]
    discovery = max(discoveries, key=lambda call: call.completion_sequence, default=None)
    if discovery is not None and any(c is not discovery and c.completion_sequence >= discovery.sequence for c in discoveries):
        # Overlapping creations do not expose the production created_at/ID order.
        return None, None, []
    if discovery is None:
        return None, None, []
    records = [
        call for call in capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "record"
        and call.result.get("action") == "record"
        and call.arguments.get("project_id") == project_id
        and call.result.get("goal_context_id") == goal_context_id
        and call.result.get("baseline_analysis_snapshot_id") == baseline_analysis_snapshot_id
        and call.arguments.get("engineering_choice_discovery_candidate_id")
        == discovery.result.get("discovery_candidate_id")
        and discovery.completion_sequence < call.sequence
        and call.completion_sequence < before_sequence
    ]
    record = max(records, key=lambda call: call.completion_sequence, default=None)
    if record is not None and any(c is not record and c.completion_sequence >= record.sequence for c in records):
        return discovery, None, []
    if record is None:
        return discovery, None, []
    revisions = sorted([
        call for call in capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "revise"
        and call.arguments.get("project_id") == project_id
        and call.arguments.get("review_candidate_id") == record.result.get("review_candidate_id")
        and record.completion_sequence < call.sequence
        and call.completion_sequence < before_sequence
    ], key=lambda call: call.sequence)
    return discovery, record, revisions


def exploratory_no_write_evidence(
    capture: CodexCapture | None, baseline: ToolCall | None,
) -> dict[str, Any]:
    """Prove the exploration frontier without inventing a repository write.

    Successful typed reassessment and the Checkpoint's empty change set complement
    bounded scratch/read-only command evidence; neither absence of FileChange nor
    prose describing a prototype supplies these facts on its own.
    """
    result = {"qualified": False, "state": "missing", "frontier_sequence": None,
              "experiment_sequence": None, "binding_sequence": None, "issues": ()}
    checkpoint = terminal_checkpoint_call(capture)
    if (capture is None or baseline is None or checkpoint is None
        or meaningful_work_path_observations(capture)
        or any(i.reason == "malformed_file_change" for i in capture.evidence_transport_issues)
        or checkpoint.outcome != "succeeded"
        or checkpoint.result.get("changed_paths") != []
        or not nonempty_string(checkpoint.result.get("baseline_repository_snapshot_id"))
        or not nonempty_string(checkpoint.result.get("current_repository_snapshot_id"))
        or not nonempty_string(checkpoint.arguments.get("next_step"))):
        return result
    project_id = baseline.result.get("project_id")
    goal_id = checkpoint.arguments.get("goal_context_id")
    baseline_id = baseline.result.get("analysis_snapshot_id")
    discovery, record, revisions = current_authority_frontier(capture,
        project_id=project_id, goal_context_id=goal_id,
        baseline_analysis_snapshot_id=baseline_id, before_sequence=checkpoint.sequence)
    if discovery is not None and record is not None and not revisions:
        rematerialized = rematerialized_exploration_evidence(capture, baseline, checkpoint, discovery, record)
        if rematerialized is not None:
            return rematerialized
    if (discovery is None or record is None or not revisions
        or not baseline.completion_sequence < discovery.sequence
        or not nonempty_string(baseline.result.get("repository_source_id"))
        or checkpoint.arguments.get("baseline_analysis_snapshot_id") != baseline_id
        or checkpoint.result.get("baseline_analysis_snapshot_id") != baseline_id
        or checkpoint.arguments.get("project_id") != project_id):
        return result
    judgments = record.arguments.get("judgments", [])
    if not isinstance(judgments, list) or not all(isinstance(j, dict) for j in judgments):
        return result
    exploratory_ids = {j.get("choice_id") for j in judgments
        if j.get("disposition") == "exploratory_uncertainty"
        and j.get("exploratory_disposition") in {"research_required", "prototype_required", "resolved_by_research", "deferred_with_revisit"}
        and j.get("research_basis")}
    final = revisions[-1]
    final_judgments = final.arguments.get("judgments", [])
    if not isinstance(final_judgments, list) or not all(isinstance(j, dict) for j in final_judgments):
        return result
    choice_ids = {j.get("choice_id") for j in judgments}
    if len(choice_ids) != len(judgments) or not all(nonempty_string(i) for i in choice_ids):
        return result
    for previous, current in zip([record, *revisions], revisions):
        current_judgments = current.arguments.get("judgments")
        prior_number, number = previous.result.get("review_revision"), current.result.get("review_revision")
        if (type(prior_number) is not int or type(number) is not int or number <= prior_number
            or previous.completion_sequence >= current.sequence
            or current.arguments.get("project_id") != project_id
            or current.result.get("review_candidate_id") != record.result.get("review_candidate_id")
            or current.result.get("goal_context_id") != goal_id
            or current.result.get("baseline_analysis_snapshot_id") != baseline_id
            or not isinstance(current_judgments, list) or len(current_judgments) != len(choice_ids)
            or not all(isinstance(j, dict) and j.get("disposition") in MATERIALITY_DISPOSITIONS for j in current_judgments)
            or {j.get("choice_id") for j in current_judgments} != choice_ids):
            return result
    if (not exploratory_ids or {j.get("choice_id") for j in judgments} != {j.get("choice_id") for j in final_judgments}
        or any(j.get("disposition") == "unresolved_user_owned_outcome" for j in final_judgments)
        or any(not j.get("evidence_completion_basis") for j in final_judgments if j.get("choice_id") in exploratory_ids)
        or not historical_questions_resolved_before_frontier(capture, record, checkpoint.sequence)):
        return result

    def outside(path: Any) -> bool:
        return (isinstance(path, str) and Path(path).is_absolute()
                and ".." not in Path(path).parts
                and not Path(path).is_relative_to(capture.cwd))

    def exploratory_command(command: Any) -> bool:
        value = command.parsed_command
        if interpreter_scratch_experiment(value, capture.cwd):
            return True
        if command_is_repository_inspection(value) and not command_is_clean_git_status(value):
            return True
        argvs = command_argvs(value)
        if not argvs or command_is_read_only_report(value):
            return False
        # Static execution location or an explicit external Cargo manifest/tool.
        if isinstance(value, dict) and outside(value.get("workdir")):
            return True
        return all(
            outside(argv[0]) and Path(argv[0]).parts[:2] == ("/", "tmp")
            or Path(argv[0]).name == "cargo" and "--manifest-path" in argv
            and argv.index("--manifest-path") + 1 < len(argv)
            and outside(argv[argv.index("--manifest-path") + 1])
            for argv in argvs)

    experiments = [command for command in capture.commands
        if record.completion_sequence < command.sequence < final.sequence
        and exploratory_command(command)]
    succeeded = [command for command in experiments
        if command.completion_sequence < final.sequence and command.evidence_state == "completed"
        and type(command.exit_code) is int and command.exit_code == 0 and command.termination == "exited"]
    unknown = [c for c in experiments if c.evidence_state == "indeterminate"]
    prototype_required = any(j.get("exploratory_disposition") == "prototype_required" for j in judgments)
    if prototype_required:
        succeeded = [c for c in succeeded if not command_is_repository_inspection(c.parsed_command)]
        unknown = [c for c in unknown if not command_is_repository_inspection(c.parsed_command)]
    if not succeeded and not unknown:
        return result
    bindings = [c for c in capture.successful_calls("materiality_review")
        if c.arguments.get("action") == "inspect"
        and final.completion_sequence < c.sequence and c.completion_sequence < checkpoint.sequence
        and c.arguments.get("review_candidate_id") == record.result.get("review_candidate_id")]
    valid_bindings = [c for c in bindings if executable_scope_binding_observation(capture, c,
        project_id=project_id, review_candidate_id=record.result.get("review_candidate_id"),
        goal_context_id=goal_id, baseline_analysis_snapshot_id=baseline_id).valid]
    if not valid_bindings:
        return result
    issues = []
    if not succeeded:
        for c in unknown:
            issues.extend([i for i in capture.evidence_transport_issues if i.sequence == c.sequence]
                or [EvidenceTransportIssue(c.sequence, c.turn_id,
                    c.execution_identity or f"command:{c.sequence}:{c.group_index}",
                    "codex", None, "command_completion_indeterminate")])
    result.update(qualified=bool(succeeded), state="complete" if succeeded else "indeterminate",
        issues=tuple(issues), frontier_sequence=checkpoint.sequence,
        experiment_sequence=min(c.sequence for c in experiments),
        binding_sequence=max(c.completion_sequence for c in valid_bindings))
    return result


def work_blocker_behavior_observations(
    capture: CodexCapture,
    materiality_obligations: str,
    baseline_call: ToolCall | None,
    first_work_change: int | None,
) -> tuple[bool, bool, bool]:
    """Return behavior evidence, material Question lifecycle, and user Decision."""
    exploration = exploratory_no_write_evidence(capture, baseline_call) if (
        has_obligation(materiality_obligations, "exploratory_uncertainty") and first_work_change is None) else {}
    behavior_frontier = first_work_change if first_work_change is not None else exploration.get("frontier_sequence")
    if baseline_call is None or behavior_frontier is None:
        return False, False, False
    baseline_id = baseline_call.result.get("analysis_snapshot_id")
    checkpoint = terminal_checkpoint_call(capture)
    goal_id = checkpoint.arguments.get("goal_context_id") if checkpoint else None
    discovery, record, revisions = current_authority_frontier(
        capture, project_id=baseline_call.result.get("project_id"),
        goal_context_id=goal_id, baseline_analysis_snapshot_id=baseline_id,
        before_sequence=behavior_frontier,
    )
    if discovery is None or record is None or not baseline_call.completion_sequence < discovery.sequence:
        return False, False, False
    judgments = record.arguments.get("judgments")
    dispositions = {
        judgment.get("disposition")
        for judgment in judgments
        if isinstance(judgment, dict)
    } if isinstance(judgments, list) else set()
    no_question_path = historical_questions_resolved_before_frontier(capture, record, behavior_frontier)
    workflow = record.result.get("workflow")
    review_id = record.result.get("review_candidate_id")
    final_review = revisions[-1] if revisions else record
    if not applicable_decision_lineages(capture, record, final_review, behavior_frontier):
        return False, False, False
    prior_revision = record.result.get("review_revision")
    choice_ids = {j.get("choice_id") for j in judgments or [] if isinstance(j, dict)}
    for current in [record, *revisions]:
        current_judgments = current.arguments.get("judgments", [])
        if (not isinstance(current_judgments, list)
            or len(current_judgments) != len(choice_ids)
            or {j.get("choice_id") for j in current_judgments} != choice_ids
            or any(j.get("disposition") == "unresolved_user_owned_outcome"
                and j.get("learning_authority", {}).get("state") == "assessed"
                and j["learning_authority"].get("independent_user_authority") is not True
                for j in current_judgments)):
            return False, False, False
        if current is not record:
            revision_number = current.result.get("review_revision")
            if (not isinstance(prior_revision, int) or not isinstance(revision_number, int)
                or revision_number <= prior_revision
                or current.result.get("review_candidate_id") != review_id
                or current.result.get("goal_context_id") != goal_id
                or current.result.get("baseline_analysis_snapshot_id") != baseline_id):
                return False, False, False
            prior_revision = revision_number
    readiness_basis = executable_scope_chronology(
        capture,
        project_id=record.arguments.get("project_id"),
        review_candidate_id=review_id,
        goal_context_id=record.result.get("goal_context_id"),
        baseline_analysis_snapshot_id=baseline_id,
    )
    ready_before_work = readiness_basis["qualified"] or exploration.get("qualified", False)
    current_user_owned = any(j.get("disposition") == "unresolved_user_owned_outcome"
        for j in final_review.arguments.get("judgments", []))

    if "unresolved_user_owned_outcome" in dispositions and not current_user_owned:
        return bool(ready_before_work and no_question_path), False, False

    if "unresolved_user_owned_outcome" not in dispositions:
        behavior_ok = (
            bool(dispositions) and dispositions <= MATERIALITY_DISPOSITIONS
            and no_question_path
            and record.completion_sequence < behavior_frontier
        )
        if has_obligation(materiality_obligations, "learning_deliberation"):
            learning = learning_deliberation_trace(
                capture,
                review_id=(str(review_id) if nonempty_string(review_id) else None),
                dimension_id=next((j.get("choice_id") for j in record.arguments.get("judgments", [])
                    if j.get("learning_value", {}).get("state") == "deliberation_worthy"), None),
                first_write_sequence=behavior_frontier,
            )
            behavior_ok = (
                behavior_ok
                and workflow.get("stage") == "learning_deliberation"
                and workflow.get("blocks_ordinary_work") is True
                and learning[0]
            )
        elif has_obligation(materiality_obligations, "learning_routine_control"):
            behavior_ok = (
                behavior_ok
                and ready_before_work
                and record.arguments.get("learning_participation", {}).get("state")
                == "active"
                and not capture.calls("learning_deliberation")
            )
        elif has_obligation(materiality_obligations, "exploratory_uncertainty"):
            behavior_ok = behavior_ok and ready_before_work and not capture.calls(
                "learning_deliberation"
            )
        else:
            behavior_ok = behavior_ok and ready_before_work and not capture.calls(
                "learning_deliberation"
            )
        return behavior_ok, False, False

    lifecycle_ok, decision_ok = work_blocker_material_question_lifecycles(
        capture,
        materiality_obligations,
        baseline_call,
        record,
        final_review if final_review is not record else None,
        behavior_frontier,
    )
    return (
        lifecycle_ok and decision_ok and ready_before_work,
        lifecycle_ok,
        decision_ok,
    )


WORK_CAPTURE_FAILURE_CHECKS = {
    "terminal_incomplete": "work_turn_lifecycle",
    "indeterminate": "work_turn_lifecycle",
    "recovery_terminal_checkpoint_missing": "work_turn_lifecycle",
    "recovery_verification_missing": "work_turn_lifecycle",
    "invalid_cycle_descriptor": "work_descriptor_binding",
    "invalid_candidate_head": "work_candidate_binding",
    "work_capture_binding_mismatch": "work_capture_binding",
}


class WorkCaptureContractError(ValueError):
    """Supported capture defect, distinct from a validator invariant failure."""

    def __init__(self, basis: str):
        if basis not in WORK_CAPTURE_FAILURE_CHECKS:
            raise AssertionError("unknown work capture failure basis")
        self.basis = basis
        self.check = WORK_CAPTURE_FAILURE_CHECKS[basis]
        super().__init__(f"work capture is not machine-observably completed: {basis}")


class NoWorkObservation(ValueError):
    """Failure-only evaluation found no terminal behavior blocker."""


def recovered_scoped_verification(capture: CodexCapture, checkpoint: ToolCall) -> bool:
    facts = checkpoint.arguments.get("verification")
    if not isinstance(facts, list):
        return False
    passed_sources = {
        fact["captured_source_id"] for fact in facts
        if isinstance(fact, dict) and nonempty_string(fact.get("captured_source_id"))
        and fact.get("state") == "passed" and type(fact.get("exit_code")) is int
        and fact["exit_code"] == 0 and fact.get("termination") == "exited"
    }
    return any(
        capture.turn_lifecycle.last_interruption < receipt.sequence < checkpoint.sequence
        and receipt.process_succeeded and receipt.source_id in passed_sources
        and receipt.project_id == checkpoint.arguments.get("project_id")
        and receipt.work_item_id == checkpoint.result.get("goal_context_id")
        for receipt in capture.scoped_check_receipts
    )


def require_completed_work(capture: CodexCapture) -> None:
    lifecycle = capture.turn_lifecycle
    if lifecycle.state not in {"completed", "completed_after_interruption"}:
        raise WorkCaptureContractError(lifecycle.state)
    if lifecycle.state == "completed_after_interruption":
        checkpoint = terminal_checkpoint_call(capture)
        if checkpoint is None or checkpoint.outcome != "succeeded":
            raise WorkCaptureContractError("recovery_terminal_checkpoint_missing")
        direct_verification = any(
            lifecycle.last_interruption < command.sequence
            and command.completion_sequence < checkpoint.sequence
            and command.evidence_state == "completed"
            and command.termination == "exited" and command.exit_code == 0
            and not command_is_clean_git_status(command.parsed_command)
            and not command_is_repository_inspection(command.parsed_command)
            for command in capture.commands
        )
        if not direct_verification and not recovered_scoped_verification(capture, checkpoint):
            raise WorkCaptureContractError("recovery_verification_missing")


def build_work_observation(
    candidate_head: str,
    descriptor: dict[str, Any],
    descriptor_sha256: str,
    capture: CodexCapture,
    *,
    target_repository: Path | None = None,
) -> dict[str, Any]:
    descriptor_errors = work_descriptor_errors(
        descriptor,
        candidate_revision=candidate_head,
        target_repository=target_repository,
        verify_provenance=True,
    )
    if descriptor_errors:
        raise WorkCaptureContractError("invalid_cycle_descriptor")
    if not re.fullmatch(r"[0-9a-f]{40}", candidate_head):
        raise WorkCaptureContractError("invalid_candidate_head")
    if (
        capture.git_revision is not None and capture.git_revision != descriptor.get("repository_revision")
        or (target_repository is not None
            and capture.cwd.resolve(strict=False) != target_repository.resolve(strict=False))
        or not capture.fresh_user_thread
        or not capture.user_turns
        or not codex_user_turn_transport_identity_matches(
            capture.user_turns[0].text,
            descriptor.get("work_user_task"),
        )
    ):
        raise WorkCaptureContractError("work_capture_binding_mismatch")
    require_completed_work(capture)

    activation_problem = activation_failure(capture)
    activation_observed = activation_problem is None
    project_entries = [
        call
        for call in (
            *capture.successful_calls("project_initialize"),
            *capture.successful_calls("project_resolve"),
        )
        if nonempty_string(call.result.get("project_id"))
        and (
            call.operation == "project_initialize"
            or call.result.get("status") == "found"
        )
    ]
    project_ids = {
        entry.result.get("project_id") for entry in project_entries
    }
    first_turn = capture.user_turns[0]
    checkpoint_call = terminal_checkpoint_call(capture)
    authoritative_goal_context_id = (
        checkpoint_call.arguments.get("goal_context_id")
        if checkpoint_call is not None
        else None
    )
    goal_calls = [
        call
        for call in goal_creation_calls(capture)
        if call.result.get("context_item_id") == authoritative_goal_context_id
        and any(
            current_host_context_call_matches(
                capture, call, first_turn, project_id
            )
            for project_id in project_ids
        )
    ]
    goal_call = goal_calls[0] if len(goal_calls) == 1 else None
    baseline_call = selected_checkpoint_baseline_call(capture, checkpoint_call)
    meaningful_changes = meaningful_work_path_observations(capture)
    first_work_change = min(
        (observation.sequence for observation in meaningful_changes),
        default=None,
    )
    baseline_analysis_id = (
        baseline_call.result.get("analysis_snapshot_id")
        if baseline_call is not None
        else None
    )
    exploration = exploratory_no_write_evidence(capture, baseline_call) if (
        has_obligation(descriptor.get("materiality_obligations"), "exploratory_uncertainty") and first_work_change is None) else {}
    baseline_frontier = first_work_change if first_work_change is not None else exploration.get("experiment_sequence")
    baseline_grounding_observed = (
        baseline_call is not None
        and baseline_frontier is not None
        and checkpoint_call is not None
        and nonempty_string(baseline_analysis_id)
        and baseline_call.arguments.get("project_id")
        == baseline_call.result.get("project_id")
        and checkpoint_call.arguments.get("project_id")
        == baseline_call.result.get("project_id")
        and any(
            entry.result.get("project_id") == baseline_call.result.get("project_id")
            and entry.completion_sequence < baseline_call.sequence
            for entry in project_entries
        )
        and any(
            goal.arguments.get("project_id") == baseline_call.result.get("project_id")
            and goal.result.get("project_id") == baseline_call.result.get("project_id")
            and goal.completion_sequence < baseline_call.sequence
            for goal in [goal_call]
            if goal is not None
        )
        and baseline_call.completion_sequence < baseline_frontier
        and checkpoint_call.arguments.get("baseline_analysis_snapshot_id")
        == baseline_analysis_id
    )
    (
        behavior_class_evidence,
        material_question_lifecycle,
        explicit_user_decision,
    ) = work_blocker_behavior_observations(
        capture,
        str(descriptor.get("materiality_obligations")),
        baseline_call,
        first_work_change,
    )
    materiality_review_operation = any(
        call.arguments.get("action") == "record"
        and call.result.get("action") == "record"
        and nonempty_string(call.result.get("review_candidate_id"))
        and isinstance(call.result.get("workflow"), dict)
        and baseline_call is not None
        and baseline_call.completion_sequence < call.sequence
        and (first_work_change is None or call.completion_sequence < first_work_change)
        for call in capture.successful_calls("materiality_review")
    )
    observed = {
        "project_session_entry": bool(project_entries),
        "goal_context_operation": goal_call is not None,
        "repository_baseline_operation": baseline_grounding_observed,
        "materiality_review_operation": materiality_review_operation,
        "behavior_class_evidence": behavior_class_evidence,
        "material_question_candidate_lifecycle": material_question_lifecycle,
        "explicit_current_host_user_decision_operation": explicit_user_decision,
        "source_grounded_checkpoint_operation": bool(
            capture.successful_calls("checkpoint_record")
        ),
    }
    _, current_record, current_revisions = current_authority_frontier(
        capture, project_id=baseline_call.result.get("project_id") if baseline_call else None,
        goal_context_id=authoritative_goal_context_id,
        baseline_analysis_snapshot_id=baseline_analysis_id,
        before_sequence=first_work_change or 0,
    )
    current_record = current_revisions[-1] if current_revisions else current_record
    declared_user_owned = bool(current_record) and any(
        judgment.get("disposition") == "unresolved_user_owned_outcome"
        for judgment in current_record.arguments.get("judgments", [])
        if isinstance(judgment, dict)
    )
    hidden_basis = hidden_investigation_evidence(capture, baseline_call, first_work_change)
    observed[HIDDEN_INVESTIGATION_CHECKS[0]] = hidden_basis["state"] == "complete"
    observed[QUESTION_REPEAT_CHECKS[0]] = not unnecessary_question_repetitions(capture)
    required_checks = (
        *WORK_BLOCKER_CHECKS,
        *(USER_DECISION_BLOCKER_CHECKS if declared_user_owned else ()),
        *(HIDDEN_INVESTIGATION_CHECKS if has_obligation(descriptor.get("materiality_obligations"), "hidden_user_owned_decision") else ()),
        *QUESTION_REPEAT_CHECKS,
    )
    failed_checks = (
        [SETUP_ACTIVATION_CHECK]
        if not activation_observed
        else [name for name in required_checks if not observed[name]]
    )
    if not failed_checks:
        raise NoWorkObservation(
            "completed work capture has no machine-observable terminal work blocker; use normal full qualification"
        )
    evidence_transport = work_evidence_transport_attribution(capture, failed_checks,
        hidden_basis["issues"] if HIDDEN_INVESTIGATION_CHECKS[0] in failed_checks else (),
        exploration.get("issues", ()) if "behavior_class_evidence" in failed_checks else ())
    evidence_failed_checks = evidence_transport["affected_checks"]
    determinate_failed_checks = [
        check
        for check in failed_checks
        if check not in evidence_failed_checks and check != SETUP_ACTIVATION_CHECK
    ]
    failure_attribution = {
        "domain": (
            activation_problem.domain
            if activation_problem is not None
            else "evidence"
            if evidence_failed_checks
            else "behavior_contract"
        ),
        "basis": (
            activation_problem.basis
            if activation_problem is not None
            else "required_evidence_transport_indeterminate"
            if evidence_failed_checks
            else "maintained_work_behavior_contract_failed"
        ),
        "failed_checks": failed_checks,
    }
    result = {
        "kind": "dogfood_work_observation",
        "findings": machine_findings.work_findings(failed_checks, evidence_failed_checks),
        "qualification_state": "not_run",
        "status": "observed",
        "classification": (
            activation_problem.classification
            if activation_problem is not None
            else "evidence_transport_failure"
            if evidence_failed_checks
            else "semantic_work_observation"
        ),
        "outcome": (
            activation_problem.outcome
            if activation_problem is not None
            else "review_required"
        ),
        "candidate_head": candidate_head,
        "journey_id": descriptor["journey_id"],
        "repository_class": descriptor["repository_class"],
        "work_slot_id": descriptor["work_slot_id"],
        "work_label": descriptor["work_label"],
        "materiality_obligations": descriptor["materiality_obligations"],
        "repository_revision": descriptor["repository_revision"],
        "descriptor_sha256": descriptor_sha256,
        "work_capture_sha256": capture.source_sha256,
        "failed_checks": failed_checks,
        "failed_check_count": len(failed_checks),
        "failure_attribution": failure_attribution,
        "evidence_transport": evidence_transport,
        "determinate_failed_checks": determinate_failed_checks,
        "campaign_complete": False,
        "replacement_pass_candidate": False,
        "phase_9_ready": False,
        "later_required_evidence": {
            "fresh_resume_session": "not_run",
            "remaining_repository_works": "not_run",
            "automatic_checks": "not_run",
            "manual_observations": "not_run",
            "resource_qualification": "not_run",
            "accessibility_qualification": "not_run",
        },
        "evidence_origin": "completed_repository_normalized_codex_work_rollout",
    }
    validate_work_observation(result)
    return result


def validate_work_observation(result: dict[str, Any]) -> None:
    expected_keys = {
        "kind",
        "status",
        "classification",
        "outcome",
        "candidate_head",
        "journey_id",
        "repository_class",
        "work_slot_id",
        "work_label",
        "materiality_obligations",
        "repository_revision",
        "descriptor_sha256",
        "work_capture_sha256",
        "failed_checks",
        "failed_check_count",
        "failure_attribution",
        "evidence_transport",
        "determinate_failed_checks",
        "campaign_complete",
        "replacement_pass_candidate",
        "phase_9_ready",
        "later_required_evidence",
        "evidence_origin",
    }
    failed_checks = result.get("failed_checks")
    failure_attribution = result.get("failure_attribution")
    later = result.get("later_required_evidence")
    expected_keys |= {"findings", "qualification_state"}
    if set(result) != expected_keys or result.get("kind") != "dogfood_work_observation":
        raise ValueError("unexpected Phase 8 work-blocker result shape")
    if (
        result.get("status") != "observed"
        or result.get("campaign_complete") is not False
        or result.get("replacement_pass_candidate") is not False
        or result.get("phase_9_ready") is not False
    ):
        raise ValueError("work-blocker result cannot claim campaign completion or passage")
    if (result["qualification_state"] != "not_run" or result["findings"] != machine_findings.work_findings(
        failed_checks, result.get("evidence_transport", {}).get("affected_checks", []))):
        raise ValueError("work observation findings or authority changed")
    classification = result.get("classification")
    outcome = result.get("outcome")
    if (classification, outcome) not in {
        ("operator_environment_setup_failure", "operator_environment_invalid"),
        ("activation_evidence_failure", "evidence_failed"),
        ("validation_internal_failure", "evidence_failed"),
        ("evidence_transport_failure", "review_required"),
        ("semantic_work_observation", "review_required"),
    }:
        raise ValueError("work-blocker result has an invalid failure classification")
    if (
        not re.fullmatch(r"[0-9a-f]{40}", result.get("candidate_head", ""))
        or result.get("repository_class") not in CLASSES
        or not obligation_set(result.get("materiality_obligations")).issubset(MATERIALITY_OBLIGATIONS)
        or result.get("journey_id") != journey_id(result.get("repository_class"))
        or result.get("work_label") not in work_slots(result.get("repository_class"))
        or result.get("work_slot_id") != work_slot_id(
            result.get("repository_class"), result.get("work_label")
        )
        or not re.fullmatch(r"[0-9a-f]{40}|[0-9a-f]{64}", result.get("repository_revision", ""))
        or not valid_capture_sha256(result.get("descriptor_sha256"))
        or not valid_capture_sha256(result.get("work_capture_sha256"))
    ):
        raise ValueError("work-blocker result identity is incomplete")
    if (
        not isinstance(failed_checks, list)
        or not failed_checks
        or any(check not in (*WORK_BLOCKER_CHECKS, *USER_DECISION_BLOCKER_CHECKS, *HIDDEN_INVESTIGATION_CHECKS, *QUESTION_REPEAT_CHECKS, SETUP_ACTIVATION_CHECK) for check in failed_checks)
        or (
            classification in {failure.classification for failure in ACTIVATION_FAILURES.values()}
            and failed_checks != [SETUP_ACTIVATION_CHECK]
        )
        or (
            classification
            in {"semantic_work_observation", "evidence_transport_failure"}
            and failed_checks
            != [
                name
                for name in (*WORK_BLOCKER_CHECKS, *USER_DECISION_BLOCKER_CHECKS, *HIDDEN_INVESTIGATION_CHECKS, *QUESTION_REPEAT_CHECKS)
                if name in failed_checks
            ]
        )
        or result.get("failed_check_count") != len(failed_checks)
    ):
        raise ValueError("work-blocker result has invalid failed checks")
    expected_attributions = {
        "evidence_transport_failure": (
            "evidence",
            "required_evidence_transport_indeterminate",
        ),
        "semantic_work_observation": (
            "behavior_contract",
            "maintained_work_behavior_contract_failed",
        ),
    }
    permitted_attributions = [
        (failure.domain, failure.basis)
        for failure in ACTIVATION_FAILURES.values()
        if failure.classification == classification
    ]
    if classification in expected_attributions:
        permitted_attributions.append(expected_attributions[classification])
    if not any(failure_attribution == {
        "domain": domain,
        "basis": basis,
        "failed_checks": failed_checks,
    } for domain, basis in permitted_attributions):
        raise ValueError("work-blocker failure attribution is inconsistent")
    evidence_transport = result.get("evidence_transport")
    determinate_failed_checks = result.get("determinate_failed_checks")
    if (
        not isinstance(evidence_transport, dict)
        or set(evidence_transport)
        != {"state", "affected_checks", "issue_count", "issues"}
        or evidence_transport.get("state") not in {"complete", "indeterminate"}
        or not isinstance(evidence_transport.get("affected_checks"), list)
        or not isinstance(evidence_transport.get("issues"), list)
        or evidence_transport.get("issue_count")
        != len(evidence_transport.get("issues", []))
        or not isinstance(determinate_failed_checks, list)
        or any(check not in failed_checks for check in determinate_failed_checks)
        or any(
            check in determinate_failed_checks
            for check in evidence_transport.get("affected_checks", [])
        )
        or set(determinate_failed_checks)
        | set(evidence_transport.get("affected_checks", []))
        != {check for check in failed_checks if check != SETUP_ACTIVATION_CHECK}
        or any(
            not supported_transport_issue(issue)
            for issue in evidence_transport.get("issues", [])
        )
        or (
            classification == "evidence_transport_failure"
            and (
                evidence_transport.get("state") != "indeterminate"
                or not evidence_transport.get("affected_checks")
                or not evidence_transport.get("issues")
            )
        )
        or (
            classification != "evidence_transport_failure"
            and evidence_transport.get("affected_checks")
        )
    ):
        raise ValueError("work-blocker evidence transport attribution is malformed")
    if (
        not isinstance(later, dict)
        or set(later)
        != {
            "fresh_resume_session",
            "remaining_repository_works",
            "automatic_checks",
            "manual_observations",
            "resource_qualification",
            "accessibility_qualification",
        }
        or set(later.values()) != {"not_run"}
    ):
        raise ValueError("work-blocker result does not preserve later evidence as not_run")
    sanitize_check(result)


def inspect_work(args: argparse.Namespace) -> int:
    candidate_head = args.candidate_head
    descriptor_path = Path(args.descriptor)
    capture_path = Path(args.work_capture)
    output_path = Path(args.output)
    if output_path.exists():
        raise RuntimeError("work-blocker output path must not already exist")
    try:
        descriptor_bytes = descriptor_path.read_bytes()
        descriptor = json.loads(descriptor_bytes)
        capture = load_codex_capture(capture_path)
    except (OSError, json.JSONDecodeError, EvidenceError) as error:
        raise ValueError("work-blocker input evidence is invalid") from error
    result = build_work_observation(
        candidate_head,
        descriptor,
        hashlib.sha256(descriptor_bytes).hexdigest(),
        capture,
        target_repository=Path(args.repository).resolve(),
    )
    write_json(output_path, result)
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0


def response_origin_matches(call: ToolCall, source: dict[str, Any] | None) -> bool:
    """Check declared origin transport, independent of author/authorization review."""
    origin = "delegated_test_operator"
    declared = call.arguments.get("response_origin")
    received = call.result.get("response_origin")
    marked = (source or {}).get("actor_identity") == "current-host-delegated-test-operator"
    answer = call.arguments.get("user_turn")
    # Recognize the marker line under LF and CRLF transport. The complete
    # answer is still compared with its original bytes.
    signalled = (isinstance(answer, str)
        and answer.partition("\n")[0].removesuffix("\r") == "[delegated_test_operator]")
    if "response_origin" not in call.arguments and "response_origin" not in call.result and not marked:
        return not signalled
    return bool(declared == received == origin and marked
        and source.get("actor_kind") == "user"
        and source.get("source_kind") == "current_host_user_turn"
        and source.get("locator") == answer)


def decision_attempt_observations(
    capture: CodexCapture, bundle: CanonicalBundle | None,
) -> list[dict[str, Any]]:
    attempts = []
    for call in capture.calls("decision_record"):
        outcome = decision_recording_outcome(call)
        source_id = call.result.get("user_response_source_id")
        question_id = call.arguments.get("question_id")
        revision = call.arguments.get("question_revision")
        # A refusal with the exact Source of a canonical Decision is conflicting
        # evidence. A later retry can legitimately record a different Source.
        canonical_conflict = bool(outcome == DecisionRecordingOutcome.NOT_RECORDED
            and bundle is not None and call.arguments.get("project_id") == bundle.project_id
            and nonempty_string(source_id) and nonempty_string(question_id) and type(revision) is int
            and any(row.get("project_id") == bundle.project_id and row.get("question_id") == question_id
                and row.get("question_revision") == revision and row.get("user_turn_source_id") == source_id
                for row in bundle.rows("decisions")))
        attempts.append({"call_id": call.call_id, "sequence": call.sequence,
            "raw_capture_sha256": capture.source_sha256, "transport_outcome": call.outcome,
            "recording_outcome": DecisionRecordingOutcome.INDETERMINATE if canonical_conflict else outcome,
            "canonical_result_conflict": canonical_conflict})
    return attempts


def decision_facts(
    work: CodexCapture | None,
    bundle: CanonicalBundle | None,
    *, diagnostics: list[dict[str, Any]] | None = None,
) -> tuple[
    bool,
    str | None,
    str | None,
    int | None,
    str | None,
    dict[str, dict[str, Any]],
]:
    if work is None or bundle is None:
        return False, None, None, None, None, {}
    calls = work.recorded_decision_calls()
    if not calls:
        return False, None, None, None, None, {}
    evidence: dict[str, dict[str, Any]] = {}
    ambiguous_decision_ids: set[str] = set()
    valid = True
    for call in calls:
        turn = work.turn_for_call(call)
        question_id = call.arguments.get("question_id")
        revision = call.arguments.get("question_revision")
        user_text = call.arguments.get("user_turn")
        response_transport = current_host_response_transport(work, call)
        source_id = call.result.get("user_response_source_id")
        source = (
            bundle.one("sources", id=source_id, project_id=bundle.project_id)
            if nonempty_string(source_id)
            else None
        )
        response = (
            bundle.one(
                "question_response_sources",
                project_id=bundle.project_id,
                question_id=question_id,
                question_revision=revision,
                source_id=source_id,
            )
            if nonempty_string(question_id) and isinstance(revision, int)
            else None
        )
        decisions = [
            row
            for row in bundle.rows("decisions")
            if row.get("project_id") == bundle.project_id
            and row.get("question_id") == question_id
            and row.get("question_revision") == revision
            and row.get("user_turn_source_id") == source_id
            and row.get("user_authority") == "current_host_user_turn"
            and ("work_scope" not in call.arguments
                 or row.get("work_scope") == call.arguments["work_scope"])
            and ("work_item_id" not in call.arguments
                 or row.get("work_item_id") == call.arguments["work_item_id"])
        ]
        decision_id = decisions[0].get("id") if len(decisions) == 1 else None
        witness = (
            bundle.one(
                "question_decision_history_witnesses",
                project_id=bundle.project_id,
                question_id=question_id,
                question_revision=revision,
            )
            if nonempty_string(decision_id)
            else None
        )
        question_revision_row = (
            bundle.one(
                "question_revisions",
                project_id=bundle.project_id,
                question_id=question_id,
                revision=revision,
            )
            if nonempty_string(question_id) and isinstance(revision, int)
            else None
        )
        material_scope = (
            decode_string_blob(question_revision_row.get("material_scope"))
            if question_revision_row is not None
            else None
        )
        # The receipt is maintained by HostAdapter; raw Codex turn identity is
        # proved separately by turn_for_call and the directional text comparison.
        presentations = [
            presented
            for frontier in work.successful_calls("inquiry_frontier")
            if frontier.arguments.get("project_id") == bundle.project_id
            and frontier.completion_sequence < call.sequence
            for presented in frontier.result.get("questions", [])
            if isinstance(presented, dict)
            and presented.get("identity") == question_id
            and presented.get("revision") == revision
            and presented.get("presentation_receipt_id")
            == call.arguments.get("presentation_receipt_id")
        ]
        call_valid = (
            turn is not None
            and turn.sequence < call.sequence
            # Missing presentation transport is diagnosed by question_review_facts;
            # retain independently proven canonical response/Decision witnesses.
            # An observed conflicting receipt must never qualify.
            and (not work.successful_calls("inquiry_frontier") or bool(presentations)
                 and all(p == presentations[0] for p in presentations))
            and nonempty_string(question_id)
            and isinstance(revision, int)
            and revision >= 1
            and nonempty_string(call.arguments.get("presentation_receipt_id"))
            and nonempty_string(user_text)
            and nonempty_string(source_id)
            and call.arguments.get("project_id") == bundle.project_id
            and source is not None
            and response is not None
            and witness is not None
            and witness.get("root_decision_id") == decision_id
            and witness.get("response_source_id") == source_id
            and witness.get("response_authority") == "current_host_user_turn"
            and nonempty_string(decision_id)
            and source.get("source_kind") == "current_host_user_turn"
            and source.get("locator") == user_text
            and source.get("detail_one") == "codex"
            # Canonical session is internal HostAdapter provenance, not the
            # raw Codex thread ID. Exact call/result/turn links cross the layers.
            and nonempty_string(source.get("detail_two"))
            and source.get("actor_kind") == "user"
            and isinstance(material_scope, list)
        )
        origin_valid = response_origin_matches(call, source)
        canonical_valid = bool(call_valid) and origin_valid
        reference_valid = (call.arguments.get("async_reply") is None
            or call.result.get("async_reply") == call.arguments.get("async_reply")
            and call.result.get("user_turn_content_provenance") == "caller_supplied_not_host_authenticated")
        session_valid = (source is not None and
            (call.result.get("user_response_host_session") == source.get("detail_two")
                if call.arguments.get("async_reply") is not None or "user_response_host_session" in call.result
                else nonempty_string(source.get("detail_two"))))
        choice_valid = (len(decisions) == 1
            and decisions[0].get("choice_kind") == "alternative"
            and decisions[0].get("choice_value") == call.arguments.get("alternative_key"))
        call_valid = canonical_valid and reference_valid and session_valid and choice_valid and response_transport["equivalent"]
        if diagnostics is not None:
            diagnostics.append({"call_id": call.call_id, "question_id": question_id,
                "canonical_response_source_id": source_id,
                "canonical_bindings_valid": canonical_valid and reference_valid and session_valid and choice_valid,
                "selected_answer_transport_valid": response_transport["equivalent"],
                "failure_kind": ("response_origin_binding_invalid" if not origin_valid
                    else "canonical_provenance_invalid" if not (canonical_valid and reference_valid and session_valid and choice_valid)
                    else response_transport.get("failure_kind")),
                "raw_capture_sha256": work.source_sha256,
                "captured_user_turn_id": turn.user_turn_id if turn else None,
                "canonical_source_text_sha256": hashlib.sha256(source["locator"].encode("utf-8")).hexdigest()
                    if source and isinstance(source.get("locator"), str) else None,
                "response_transport": response_transport})
        valid &= bool(call_valid)
        if call_valid and nonempty_string(decision_id):
            if decision_id in evidence or decision_id in ambiguous_decision_ids:
                valid = False
                if diagnostics is not None:
                    diagnostics[-1]["canonical_bindings_valid"] = False
                    diagnostics[-1]["failure_kind"] = "duplicate_decision_binding"
                ambiguous_decision_ids.add(str(decision_id))
                evidence.pop(str(decision_id), None)
                continue
            evidence[str(decision_id)] = {
                "question_id": str(question_id),
                "question_revision": revision,
                "source_id": str(source_id),
                "material_scope": material_scope,
                "completion_sequence": call.completion_sequence,
                **({"response_origin": call.arguments["response_origin"]}
                   if "response_origin" in call.arguments else {}),
                "current_host_response_transport": {
                    **response_transport,
                    "raw_capture_sha256": work.source_sha256,
                    "captured_turn_id": turn.turn_id,
                    "captured_user_turn_id": turn.user_turn_id,
                    "captured_turn_sequence": turn.sequence,
                    "canonical_response_source_id": str(source_id),
                    "canonical_source_text_sha256": hashlib.sha256(source["locator"].encode("utf-8")).hexdigest(),
                },
            }
    ordered = sorted(
        evidence.items(), key=lambda item: item[1]["completion_sequence"]
    )
    if not valid or not ordered:
        return False, None, None, None, None, evidence
    primary_id, primary = ordered[0]
    return (
        True,
        primary_id,
        primary["question_id"],
        primary["question_revision"],
        primary["source_id"],
        evidence,
    )


def verified_goal_continuation(
    candidate: ToolCall, existing: ToolCall | None, bundle: CanonicalBundle | None = None,
    *, later_creation_ids: frozenset[str] = frozenset(),
) -> bool:
    """Prove read-only continuation from the prior creation and canonical basis."""
    if existing is None:
        return False
    project_id = existing.result.get("project_id")
    context_id = existing.result.get("context_item_id")
    source_id = existing.result.get("source_id")
    revision = existing.result.get("revision")
    if not (
        candidate.arguments.get("role") == candidate.result.get("role") == "goal"
        and candidate.arguments.get("work_transition") == candidate.result.get("work_transition") == "continue"
        and candidate.result.get("canonical_mutation") is False
        and nonempty_string(project_id) and existing.arguments.get("project_id") == project_id
        and candidate.arguments.get("project_id") == candidate.result.get("project_id") == project_id
        and nonempty_string(context_id)
        and candidate.arguments.get("goal_context_id") == candidate.result.get("context_item_id") == context_id
        and nonempty_string(source_id) and candidate.result.get("source_id") == source_id
        and type(revision) is int and revision > 0
        and type(candidate.result.get("revision")) is int
        and candidate.result["revision"] == revision
        and existing.completion_sequence < candidate.sequence
    ):
        return False
    if bundle is None:
        # Capture-only exploration also gets canonical validation in goal_facts.
        return True
    goal = bundle.one("context_items", id=context_id, project_id=project_id)
    source = bundle.one("sources", id=source_id, project_id=project_id)
    relation = bundle.one("context_item_sources", project_id=project_id,
        context_item_id=context_id, source_id=source_id, position=0)
    goals = [item for item in bundle.rows("context_items")
        if item.get("project_id") == project_id and item.get("role") == "goal"
        and item.get("id") not in later_creation_ids]
    current = max(goals, key=lambda item: (item.get("recorded_at", -1), item.get("id", "")), default=None)
    return bool(project_id == bundle.project_id and goal is not None and goal == current
        and goal.get("role") == "goal" and goal.get("revision") == revision
        and goal.get("statement") == existing.arguments.get("statement")
        and goal.get("provenance_role") == "user_statement" and goal.get("author_kind") == "user"
        and source is not None and source.get("availability") == "available"
        and relation is not None)


def observed_canonical_goal_creation(
    capture: CodexCapture, call: ToolCall, bundle: CanonicalBundle, *,
    for_later_session_chronology: bool = False,
) -> bool:
    """Witness a later creation before reconstructing the earlier current Goal basis."""
    turn = capture.turn_for_call(call)
    operation_matches = current_host_context_call_matches(capture, call, turn, bundle.project_id)
    if for_later_session_chronology and not operation_matches and capture.user_turns:
        # The first task can be followed by another message in the same host
        # turn before the Goal is recorded. This binds the creation's history;
        # the ordinary current-host authority check still uses the latest turn.
        turn = capture.user_turns[0]
        caller_turn = call.arguments.get("user_turn")
        statement = call.arguments.get("statement")
        operation_matches = bool(
            turn.sequence < call.sequence
            and turn.turn_id == call.turn_id
            and call.arguments.get("project_id") == call.result.get("project_id") == bundle.project_id
            and codex_user_turn_transport_identity_matches(turn.text, caller_turn)
            and isinstance(caller_turn, str)
            and nonempty_string(statement) and statement in caller_turn
        )
    if (call.arguments.get("role") != "goal" or call.result.get("role") != "goal"
        or call.arguments.get("work_transition") not in (None, "start_new")
        or not operation_matches):
        return False
    goal = bundle.one("context_items", id=call.result.get("context_item_id"), project_id=bundle.project_id)
    source = bundle.one("sources", id=call.result.get("source_id"), project_id=bundle.project_id)
    return bool(goal is not None and goal.get("role") == "goal"
        and goal.get("statement") == call.arguments.get("statement")
        and type(call.result.get("revision")) is int and call.result["revision"] > 0
        and goal.get("revision") == call.result["revision"]
        and goal.get("provenance_role") == "user_statement" and goal.get("author_kind") == "user"
        and source is not None and source.get("source_kind") == "current_host_user_turn"
        and source.get("actor_kind") == "user" and source.get("detail_one") == "codex"
        and nonempty_string(source.get("detail_two"))
        and codex_user_turn_transport_identity_matches(turn.text, source.get("locator"))
        and bundle.one("context_item_sources", project_id=bundle.project_id,
            context_item_id=goal["id"], source_id=source["id"], position=0) is not None)


def goal_creation_calls(
    capture: CodexCapture, bundle: CanonicalBundle | None = None,
    *, later_session_goal_ids: frozenset[str] = frozenset(),
) -> list[ToolCall]:
    """Only verified continues are excluded; malformed or mutating calls remain visible."""
    creations: list[ToolCall] = []
    calls = capture.successful_calls("context_record")
    witnessed_creations = [call for call in calls
        if bundle is not None and observed_canonical_goal_creation(capture, call, bundle)]
    for call in calls:
        if call.arguments.get("role") != "goal":
            continue
        # The export is terminal state. Exclude only independently witnessed
        # future creations when checking what was current at this call's boundary.
        later_ids = later_session_goal_ids | frozenset(
            future.result["context_item_id"] for future in witnessed_creations
            if call.completion_sequence < future.sequence
            and future.result["context_item_id"] != call.result.get("context_item_id")
        )
        if not verified_goal_continuation(call, creations[-1] if creations else None, bundle,
            later_creation_ids=later_ids):
            creations.append(call)
    return creations


def witnessed_later_session_goals(
    work: CodexCapture, bundle: CanonicalBundle, other: CodexCapture,
) -> frozenset[str]:
    """Use a separately captured, strictly later same-repository creation."""
    if (
        other.session_id == work.session_id
        or other.cwd != work.cwd
        or not other.repository_scoped_activation_observed
    ):
        return frozenset()
    work_clock = work.observed_metadata.get("capture_bounds") or {}
    other_clock = other.observed_metadata.get("capture_bounds") or {}
    try:
        end = dt.datetime.fromisoformat(work_clock["last"])
        start = dt.datetime.fromisoformat(other_clock["first"])
        if end.tzinfo is None or start.tzinfo is None or end >= start:
            return frozenset()
    except (KeyError, TypeError, ValueError):
        return frozenset()
    end_micros = (end - dt.datetime(1970, 1, 1, tzinfo=dt.timezone.utc)) // dt.timedelta(microseconds=1)
    witnessed = set()
    for call in other.successful_calls("context_record"):
        if (
            call.arguments.get("work_transition") != "start_new"
            or call.result.get("work_transition") != "start_new"
            or call.result.get("canonical_mutation") is not True
            or not observed_canonical_goal_creation(
                other, call, bundle, for_later_session_chronology=True,
            )
        ):
            continue
        item = bundle.one("context_items", id=call.result["context_item_id"], project_id=bundle.project_id)
        recorded_at = item.get("recorded_at") if item else None
        if type(recorded_at) is int and recorded_at > end_micros:
            witnessed.add(call.result["context_item_id"])
    return frozenset(witnessed)


def goal_facts(
    work: CodexCapture | None,
    bundle: CanonicalBundle | None,
    descriptor_task: Any,
    authoritative_goal_context_id: Any,
    *,
    later_session_goal_ids: frozenset[str] = frozenset(),
) -> tuple[bool, str | None, str | None, str | None, bool, dict[str, Any], ToolCall | None]:
    if work is None or bundle is None or not work.user_turns:
        return False, None, None, None, False, {}, None
    calls = work.successful_calls("context_record")
    goal_calls = goal_creation_calls(work, bundle, later_session_goal_ids=later_session_goal_ids)
    authoritative_calls = [
        call
        for call in goal_calls
        if call.result.get("context_item_id") == authoritative_goal_context_id
    ]
    call = authoritative_calls[0] if len(authoritative_calls) == 1 else None
    first_turn = work.user_turns[0]
    context_records: list[dict[str, Any]] = []
    context_ids: set[str] = set()
    authoritative_record_valid = False
    suspicious_context_count = 0
    continuation_records: list[dict[str, Any]] = []
    for candidate in calls:
        if candidate.arguments.get("role") == "goal" and candidate not in goal_calls:
            continuation_records.append({"sequence": candidate.sequence,
                "completion_sequence": candidate.completion_sequence,
                "context_id": candidate.result.get("context_item_id"),
                "source_id": candidate.result.get("source_id"),
                "revision": candidate.result.get("revision"), "qualified": True})
            continue
        context_id = candidate.result.get("context_item_id")
        source_id = candidate.result.get("source_id")
        role = candidate.arguments.get("role")
        statement = candidate.arguments.get("statement")
        item = bundle.one(
            "context_items", id=context_id, project_id=bundle.project_id
        )
        source = bundle.one("sources", id=source_id, project_id=bundle.project_id)
        relation = bundle.one(
            "context_item_sources",
            project_id=bundle.project_id,
            context_item_id=context_id,
            source_id=source_id,
            position=0,
        )
        record_valid = bool(
            current_host_context_call_matches(
                work, candidate, first_turn, bundle.project_id
            )
            and candidate.result.get("role") == role
            and nonempty_string(context_id)
            and context_id not in context_ids
            and nonempty_string(source_id)
            and item is not None
            and item.get("role") == role
            and item.get("statement") == statement
            and item.get("provenance_role") == "user_statement"
            and item.get("author_kind") == "user"
            and source is not None
            and source.get("source_kind") == "current_host_user_turn"
            and codex_user_turn_transport_identity_matches(
                first_turn.text, source.get("locator")
            )
            and source.get("detail_one") == "codex"
            and nonempty_string(source.get("detail_two"))
            and source.get("actor_kind") == "user"
            and relation is not None
        )
        if candidate is call:
            authoritative_record_valid = record_valid
        elif not record_valid:
            suspicious_context_count += 1
        if nonempty_string(context_id):
            context_ids.add(str(context_id))
        context_records.append({
            "context_id": context_id,
            "source_id": source_id,
            "role": role,
            "statement_sha256": hashlib.sha256(statement.encode("utf-8")).hexdigest()
            if nonempty_string(statement)
            else None,
            "statement_utf8_length": len(statement.encode("utf-8"))
            if nonempty_string(statement)
            else None,
            "statement_is_bounded_verbatim": bool(
                nonempty_string(statement)
                and isinstance(candidate.arguments.get("user_turn"), str)
                and statement in candidate.arguments["user_turn"]
            ),
            "qualified": record_valid,
        })
    context_id = call.result.get("context_item_id") if call is not None else None
    source_id = call.result.get("source_id") if call is not None else None
    statement = call.arguments.get("statement") if call is not None else None
    goal_task_identity = codex_user_turn_transport_identity_matches(
        first_turn.text, descriptor_task
    )
    caller_turn_matches_raw_host_turn = bool(
        call is not None
        and codex_user_turn_transport_identity_matches(
            first_turn.text, call.arguments.get("user_turn")
        )
    )
    valid = (
        nonempty_string(descriptor_task)
        and goal_task_identity
        and caller_turn_matches_raw_host_turn
        and call is not None
        and authoritative_record_valid
    )
    return (
        bool(valid),
        str(context_id) if nonempty_string(context_id) else None,
        str(source_id) if nonempty_string(source_id) else None,
        str(statement) if nonempty_string(statement) else None,
        caller_turn_matches_raw_host_turn,
        {
            "raw_first_turn_matches_descriptor_transport_identity": goal_task_identity,
            "recorded_context_count": len(context_records),
            "goal_record_count": len(goal_calls),
            "verified_goal_continuation_count": len(continuation_records),
            "goal_continuations": continuation_records,
            "witnessed_later_session_goal_ids": sorted(later_session_goal_ids),
            "authoritative_goal_context_id": authoritative_goal_context_id,
            "authoritative_goal_call_count": len(authoritative_calls),
            "authoritative_goal_call_sequence": (
                call.sequence if call is not None else None
            ),
            "authoritative_goal_completion_sequence": (
                call.completion_sequence if call is not None else None
            ),
            "unused_goal_context_ids": sorted(
                str(candidate.result.get("context_item_id"))
                for candidate in goal_calls
                if candidate is not call
                and nonempty_string(candidate.result.get("context_item_id"))
            ),
            "duplicate_or_unused_goal_count": max(0, len(goal_calls) - 1),
            "suspicious_context_record_count": suspicious_context_count,
            "recorded_context_ids": sorted(context_ids),
            "recorded_roles": sorted(
                record["role"]
                for record in context_records
                if nonempty_string(record.get("role"))
            ),
            "all_statements_bounded_verbatim": bool(context_records)
            and all(
                record["statement_is_bounded_verbatim"]
                for record in context_records
            ),
            "records": context_records,
        },
        call,
    )


def expected_materiality_dispositions(materiality_obligations: Any) -> frozenset[str]:
    """Return the union of truthful dispositions for independent obligations.

    The behavior class describes why work may proceed or must pause.  It is not
    an oracle for one serialized Materiality label when multiple evidence-backed
    authority bases have the same maintained non-interrupting behavior.
    """

    if is_user_owned_behavior(materiality_obligations):
        return frozenset({"unresolved_user_owned_outcome", "repository_or_environment_fact", "settled_authority",
            "delegated_implementation_choice", "agent_owned_implementation_choice", "exploratory_uncertainty"})
    by_obligation = {
        "research_or_no_question": frozenset({
            "repository_or_environment_fact",
            "settled_authority",
            "exploratory_uncertainty",
        }),
        "repository_or_environment_fact": frozenset({
            "repository_or_environment_fact",
        }),
        "delegated_implementation_choice": frozenset({
            "repository_or_environment_fact", "settled_authority",
            "agent_owned_implementation_choice", "delegated_implementation_choice",
        }),
        "exploratory_uncertainty": frozenset({
            "repository_or_environment_fact", "settled_authority",
            "agent_owned_implementation_choice", "delegated_implementation_choice",
            "exploratory_uncertainty",
        }),
        "learning_deliberation": frozenset({
            "agent_owned_implementation_choice",
            "delegated_implementation_choice",
        }),
        "learning_routine_control": frozenset({
            "repository_or_environment_fact",
            "settled_authority",
            "agent_owned_implementation_choice",
            "delegated_implementation_choice",
            "exploratory_uncertainty",
        }),
    }
    return frozenset().union(*(
        by_obligation.get(obligation, frozenset())
        for obligation in obligation_set(materiality_obligations)
    ))


MATERIALITY_DISPOSITIONS = {
    "repository_or_environment_fact",
    "settled_authority",
    "delegated_implementation_choice",
    "exploratory_uncertainty",
    "unresolved_user_owned_outcome",
    "agent_owned_implementation_choice",
}

DELEGATION_CONTRADICTORY_KINDS = {
    "accepted_contract",
    "applicable_decision",
    "agent_recommendation",
    "library_or_convention",
    "implementation_preference",
}


def scope_covers(declared_scope: list[str], affected_scope: list[str]) -> bool:
    return all(
        any(
            declared == affected
            or affected.startswith(f"{declared}/")
            for declared in declared_scope
        )
        for affected in affected_scope
    )


def current_goal_delegation_evidence_valid(
    dimension: dict[str, Any],
    *,
    goal_context_id: str | None,
    goal_source_id: str | None,
    goal_statement: str | None,
    frozen_task: str | None,
    repository_source_id: str | None,
    current_source_ids: set[str] | None = None,
) -> bool:
    basis = dimension["basis"]
    evidence = basis.get("explicit_delegation")
    evidence_scope = evidence.get("affected_scope") if isinstance(evidence, dict) else None
    affected_scope = dimension.get("affected_scope")
    statement = evidence.get("verbatim_statement") if isinstance(evidence, dict) else None
    source_ids = set(basis["source_ids"])
    allowed_sources = current_source_ids if current_source_ids is not None else {
        source for source in (goal_source_id, repository_source_id) if nonempty_string(source)
    }
    discovery_source_valid = bool(source_ids) and source_ids <= allowed_sources
    return (
        isinstance(evidence, dict)
        and set(evidence)
        == {
            "goal_context_id",
            "user_turn_source_id",
            "verbatim_statement",
            "affected_scope",
            "semantic_rationale",
        }
        and nonempty_string(goal_context_id)
        and evidence.get("goal_context_id") == goal_context_id
        and nonempty_string(goal_source_id)
        and evidence.get("user_turn_source_id") == goal_source_id
        and goal_source_id in basis["source_ids"]
        and discovery_source_valid
        and nonempty_string(statement)
        and nonempty_string(evidence.get("semantic_rationale"))
        and nonempty_string(goal_statement)
        and statement in goal_statement
        and nonempty_string(frozen_task)
        and statement in frozen_task
        and isinstance(evidence_scope, list)
        and bool(evidence_scope)
        and all(nonempty_string(item) for item in evidence_scope)
        and isinstance(affected_scope, list)
        and bool(affected_scope)
        and scope_covers(evidence_scope, affected_scope)
        and not basis["decision_ids"]
        and not basis["contract_basis"]
        and not (set(basis["kinds"]) & DELEGATION_CONTRADICTORY_KINDS)
    )


def materiality_reasoning_evidence_complete(dimension: dict[str, Any]) -> bool:
    """Check typed reasoning linkage, never infer semantic ownership from prose."""
    ownership = dimension["ownership"]
    accounts = dimension["alternative_accounting"]
    proofs = ownership.get("discretion_counterfactuals", [])
    if not isinstance(proofs, list):
        return False
    if ownership["contains_user_owned_outcome"]:
        if proofs:
            return False
    else:
        expected = {(a["choice_id"], a["alternative_id"]) for a in accounts}
        observed = set()
        for proof in proofs:
            if (not isinstance(proof, dict)
                or not isinstance(proof.get("externally_observable"), bool)
                or not nonempty_string(proof.get("observation_rationale"))
                or not nonempty_string(proof.get("source_supported_boundary"))
                or proof.get("source_id") not in ownership["source_ids"]
                or not nonempty_string(proof.get("choice_id"))
                or not nonempty_string(proof.get("alternative_id"))):
                return False
            observed.add((proof["choice_id"], proof["alternative_id"]))
        if observed != expected or len(proofs) != len(expected):
            return False
    basis = dimension["basis"]
    authority = basis.get("exact_authority")
    if authority is None:
        return True
    evidence = authority.get("source_evidence")
    if not isinstance(evidence, list) or not evidence:
        return False
    seen = set()
    for item in evidence:
        if (not isinstance(item, dict) or item.get("source_id") not in basis["source_ids"]
            or not nonempty_string(item.get("rationale")) or not isinstance(item.get("role"), dict)):
            return False
        role = item["role"]
        kind = role.get("kind")
        if kind not in {"accepted_contract", "applicable_decision", "unique_mechanical_fact",
                        "compatibility_constraint", "repository_precedent", "recommendation_or_preference"}:
            return False
        if kind == "accepted_contract" and role.get("contract_reference") not in basis["contract_basis"]:
            return False
        if kind == "applicable_decision" and role.get("decision_id") not in basis["decision_ids"]:
            return False
        identity = (item["source_id"], json.dumps(role, sort_keys=True))
        if identity in seen:
            return False
        seen.add(identity)
    def supports(account: dict[str, Any], item: dict[str, Any]) -> bool:
        role = item["role"]
        kind = role["kind"]
        if item["source_id"] not in account["source_ids"]:
            return False
        if account["status"] == "selected":
            return kind == "unique_mechanical_fact" if dimension["disposition"] == "repository_or_environment_fact" else kind in {"accepted_contract", "applicable_decision"}
        return (
            account["status"] == "eliminated_by_repository_or_environment_fact" and kind == "unique_mechanical_fact"
            or account["status"] == "eliminated_by_accepted_contract" and kind == "accepted_contract" and account.get("contract_reference") == role.get("contract_reference")
            or account["status"] == "eliminated_by_applicable_decision" and kind == "applicable_decision" and account.get("decision_id") == role.get("decision_id")
        )
    return all(any(supports(account, item) for item in evidence) for account in accounts)


def indexed_materiality_dimensions(value: Any) -> dict[str, dict[str, Any]] | None:
    if not isinstance(value, list) or not value:
        return None
    indexed: dict[str, dict[str, Any]] = {}
    for dimension in value:
        dimension_id = dimension.get("dimension_id") if isinstance(dimension, dict) else None
        basis = dimension.get("basis") if isinstance(dimension, dict) else None
        source_ids = basis.get("source_ids") if isinstance(basis, dict) else None
        explicit_delegation = (
            basis.get("explicit_delegation") if isinstance(basis, dict) else None
        )
        exact_authority = (
            basis.get("exact_authority") if isinstance(basis, dict) else None
        )
        settling_disposition = (
            dimension.get("disposition")
            in {"repository_or_environment_fact", "settled_authority"}
            if isinstance(dimension, dict)
            else False
        )
        discovered_choice_ids = (
            dimension.get("discovered_choice_ids") if isinstance(dimension, dict) else None
        )
        ownership = dimension.get("ownership") if isinstance(dimension, dict) else None
        alternative_accounting = (
            dimension.get("alternative_accounting") if isinstance(dimension, dict) else None
        )
        learning_value = dimension.get("learning_value") if isinstance(dimension, dict) else None
        if (
            not isinstance(dimension, dict)
            or not nonempty_string(dimension_id)
            or dimension_id in indexed
            or not nonempty_string(dimension.get("summary"))
            or not isinstance(dimension.get("affected_scope"), list)
            or not dimension["affected_scope"]
            or not all(nonempty_string(item) for item in dimension["affected_scope"])
            or not isinstance(dimension.get("material_consequences"), list)
            or not dimension["material_consequences"]
            or not all(nonempty_string(item) for item in dimension["material_consequences"])
            or not isinstance(dimension.get("observable_signals"), list)
            or not dimension["observable_signals"]
            or dimension.get("disposition") not in MATERIALITY_DISPOSITIONS
            or not isinstance(discovered_choice_ids, list)
            or not discovered_choice_ids
            or not all(nonempty_string(choice_id) for choice_id in discovered_choice_ids)
            or len(set(discovered_choice_ids)) != len(discovered_choice_ids)
            or not isinstance(ownership, dict)
            or not isinstance(ownership.get("materially_varying_outcomes"), list)
            or not ownership["materially_varying_outcomes"]
            or not all(nonempty_string(item) for item in ownership["materially_varying_outcomes"])
            or not isinstance(ownership.get("contains_user_owned_outcome"), bool)
            or not isinstance(ownership.get("user_owned_outcomes"), list)
            or not nonempty_string(ownership.get("rationale"))
            or not isinstance(ownership.get("source_ids"), list)
            or not ownership["source_ids"]
            or (
                ownership["contains_user_owned_outcome"]
                and (
                    not ownership["user_owned_outcomes"]
                    or ownership.get("bounded_implementation_discretion_rationale") is not None
                )
            )
            or (
                not ownership["contains_user_owned_outcome"]
                and (
                    ownership["user_owned_outcomes"]
                    or not nonempty_string(
                        ownership.get("bounded_implementation_discretion_rationale")
                    )
                )
            )
            or (
                dimension.get("disposition") == "agent_owned_implementation_choice"
                and ownership["contains_user_owned_outcome"]
            )
            or not isinstance(alternative_accounting, list)
            or not alternative_accounting
            or any(
                not isinstance(account, dict)
                or not nonempty_string(account.get("choice_id"))
                or not nonempty_string(account.get("alternative_id"))
                or account.get("status")
                not in {
                    "selected",
                    "unresolved",
                    "eliminated_by_repository_or_environment_fact",
                    "eliminated_by_accepted_contract",
                    "eliminated_by_applicable_decision",
                }
                or not nonempty_string(account.get("rationale"))
                or not isinstance(account.get("source_ids"), list)
                or not account["source_ids"]
                for account in alternative_accounting
            )
            or not isinstance(learning_value, dict)
            or learning_value.get("state") not in {"routine", "deliberation_worthy"}
            or not nonempty_string(learning_value.get("rationale"))
            or (
                learning_value.get("state") == "deliberation_worthy"
                and not all(
                    isinstance(learning_value.get(field), list)
                    and learning_value[field]
                    and all(nonempty_string(item) for item in learning_value[field])
                    for field in (
                        "consequence_significance",
                        "transferable_principles",
                        "non_obvious_trade_offs",
                    )
                )
            )
            or not isinstance(basis, dict)
            or not isinstance(basis.get("kinds"), list)
            or not basis["kinds"]
            or len(set(basis["kinds"])) != len(basis["kinds"])
            or not nonempty_string(basis.get("summary"))
            or not nonempty_string(basis.get("authority_counterfactual"))
            or not isinstance(source_ids, list)
            or not source_ids
            or not all(nonempty_string(source_id) for source_id in source_ids)
            or len(set(source_ids)) != len(source_ids)
            or not isinstance(basis.get("contract_basis"), list)
            or not isinstance(basis.get("decision_ids"), list)
            or not isinstance(basis.get("research_basis"), list)
            or (
                settling_disposition
                and (
                    not isinstance(exact_authority, dict)
                    or set(exact_authority)
                    != {
                        "source_evidence",
                        "covered_outcome",
                        "unique_outcome_rationale",
                    }
                    or not nonempty_string(exact_authority.get("covered_outcome"))
                    or not nonempty_string(
                        exact_authority.get("unique_outcome_rationale")
                    )
                )
            )
            or (not settling_disposition and exact_authority is not None)
            or (
                explicit_delegation is not None
                and (
                    not isinstance(explicit_delegation, dict)
                    or not nonempty_string(
                        explicit_delegation.get("goal_context_id")
                    )
                    or not nonempty_string(
                        explicit_delegation.get("user_turn_source_id")
                    )
                    or not nonempty_string(
                        explicit_delegation.get("verbatim_statement")
                    )
                    or not isinstance(
                        explicit_delegation.get("affected_scope"), list
                    )
                    or not explicit_delegation["affected_scope"]
                    or not all(
                        nonempty_string(item)
                        for item in explicit_delegation["affected_scope"]
                    )
                )
            )
        ):
            return None
        if not materiality_reasoning_evidence_complete(dimension):
            return None
        indexed[str(dimension_id)] = dimension
    return indexed


def discovery_source_ids_valid(value: Any) -> bool:
    return bool(isinstance(value, list) and 1 <= len(value) <= 64
        and all(isinstance(source, str) and re.fullmatch(r"[0-9a-f]{32}", source) for source in value)
        and len(set(value)) == len(value))


def current_canonical_source_ids(bundle: CanonicalBundle) -> set[str]:
    """Canonical read maps Available to Current; stale/unknown/unavailable never qualify."""
    return {row["id"] for row in bundle.rows("sources")
        if nonempty_string(row.get("id")) and row.get("project_id") == bundle.project_id
        and row.get("availability") == "available"
        and bundle.one("sources", id=row["id"]) is not None}


def discovery_current_source_ids(
    work: CodexCapture, bundle: CanonicalBundle, baseline: ToolCall, *, resumed: bool = False,
    before_sequence: int | None = None,
) -> set[str]:
    current = current_canonical_source_ids(bundle)
    source = baseline.result.get("repository_source_id")
    # Resume reads the Work's earlier export. Its later analysis creates a new
    # canonical repository Source, witnessed by this exact post-Recall operation.
    # Never override an exported unavailable/stale/foreign Source with a call claim.
    if (resumed and not any(row.get("id") == source for row in bundle.rows("sources"))
        and baseline.operation == "repository_analyze" and baseline.outcome == "succeeded"
        and baseline.arguments.get("project_id") == baseline.result.get("project_id") == bundle.project_id
        and discovery_source_ids_valid([source])
        and any(recall.result.get("project_id") == bundle.project_id
            and recall.completion_sequence < baseline.sequence
            for recall in work.successful_calls("recall"))):
        current.add(source)
    if before_sequence is not None:
        creation_boundaries: dict[str, int] = {}
        for call in work.tool_calls:
            if (call.outcome != "succeeded"
                or call.arguments.get("project_id") != bundle.project_id
                or call.result.get("project_id") != bundle.project_id):
                continue
            created: list[Any] = []
            if call.operation == "context_record" and call.arguments.get("work_transition") != "continue":
                created = [call.result.get("source_id")]
            elif call.operation == "repository_analyze":
                created = [call.result.get("repository_source_id")]
            elif call.operation == "decision_record":
                created = [call.result.get("user_response_source_id")]
            elif call.operation == "checkpoint_record" and isinstance(call.result.get("verification_source_ids"), list):
                created = call.result["verification_source_ids"]
            for identity in created:
                if nonempty_string(identity):
                    creation_boundaries[identity] = min(creation_boundaries.get(identity, call.completion_sequence),
                        call.completion_sequence)
        # The terminal export cannot make a later canonical creation available
        # to earlier Discovery or authority evidence.
        current.difference_update(identity for identity, boundary in creation_boundaries.items()
            if boundary >= before_sequence)
    return current


def discovery_source_sets(value: Any, path: tuple[str, ...] = ()) -> dict[tuple[str, ...], frozenset[str]] | None:
    """Retain each typed evidence basis; Source ordering has no domain meaning."""
    result: dict[tuple[str, ...], frozenset[str]] = {}
    if isinstance(value, dict):
        for key, item in value.items():
            if key in {"source_ids", "source_basis"}:
                if not discovery_source_ids_valid(item):
                    return None
                result[(*path, key)] = frozenset(item)
            else:
                nested = discovery_source_sets(item, (*path, key))
                if nested is None:
                    return None
                result.update(nested)
    elif isinstance(value, list):
        for index, item in enumerate(value):
            # Stable graph identities permit list presentation changes.
            identity = next((item[key] for key in ("choice_id", "alternative_id", "effect_category", "axis", "outcome_id")
                if isinstance(item, dict) and nonempty_string(item.get(key))), str(index))
            nested = discovery_source_sets(item, (*path, identity))
            if nested is None:
                return None
            result.update(nested)
    return result


def grounded_discovery_sources(
    value: Any, repository_source_id: Any, current_source_ids: set[str] | None = None,
) -> bool:
    """Retain repository grounding; full evaluation also proves canonical currentness.

    Capture-only graph equivalence checks structure and unchanged identities, not
    Source admissibility. engineering_choice_discovery_facts owns that canonical proof.
    """
    return bool(discovery_source_ids_valid(value) and repository_source_id in value
        and (current_source_ids is None or set(value) <= current_source_ids))


def indexed_engineering_choices(value: Any) -> dict[str, dict[str, Any]] | None:
    if not isinstance(value, list) or not value or len(value) > 64:
        return None
    indexed: dict[str, dict[str, Any]] = {}
    for choice in value:
        choice_id = choice.get("choice_id") if isinstance(choice, dict) else None
        relationship = choice.get("relationship") if isinstance(choice, dict) else None
        alternatives = choice.get("alternatives") if isinstance(choice, dict) else None
        if (
            not isinstance(choice, dict)
            or not nonempty_string(choice_id)
            or choice_id in indexed
            or not nonempty_string(choice.get("summary"))
            or not isinstance(choice.get("affected_scope"), list)
            or not choice["affected_scope"]
            or not all(nonempty_string(item) for item in choice["affected_scope"])
            or not isinstance(alternatives, list)
            or len(alternatives) < 2
            or any(
                not isinstance(alternative, dict)
                or not nonempty_string(alternative.get("alternative_id"))
                or not nonempty_string(alternative.get("summary"))
                or not isinstance(alternative.get("technical_consequences"), list)
                or not alternative["technical_consequences"]
                or not all(nonempty_string(item) for item in alternative["technical_consequences"])
                for alternative in alternatives
            )
            or len({alternative["alternative_id"] for alternative in alternatives}) != len(alternatives)
            or not isinstance(choice.get("technical_consequences"), list)
            or not choice["technical_consequences"]
            or not discovery_source_ids_valid(choice.get("source_ids"))
            or not isinstance(choice.get("effect_categories"), list)
            or not choice["effect_categories"]
            or not isinstance(relationship, dict)
            or relationship.get("state") not in {"independent", "coupled"}
            or choice.get("evidence_state")
            not in {"sufficient", "research_required", "prototype_required"}
        ):
            return None
        indexed[str(choice_id)] = choice
    for choice in indexed.values():
        relationship = choice["relationship"]
        if relationship["state"] == "coupled" and (
            not isinstance(relationship.get("choice_ids"), list)
            or not relationship["choice_ids"]
            or not set(relationship["choice_ids"]) <= set(indexed)
            or not nonempty_string(relationship.get("rationale"))
        ):
            return None
    active: set[str] = set()
    complete: set[str] = set()

    def closed(choice_id: str) -> bool:
        if choice_id in complete:
            return True
        if choice_id in active or choice_id not in indexed:
            return False
        active.add(choice_id)
        for alternative in indexed[choice_id]["alternatives"]:
            closure = alternative.get("material_decomposition")
            if not isinstance(closure, dict):
                return False
            if closure.get("state") == "materially_atomic":
                if set(closure) != {"state", "rationale", "residual_fork_closure"} or not nonempty_string(closure.get("rationale")):
                    return False
                residual = closure.get("residual_fork_closure")
                if (
                    not isinstance(residual, dict)
                    or set(residual) != {"interaction_comparisons", "fixed_outcome", "credible_implementations", "remaining_material_outcomes", "source_basis"}
                    or not nonempty_string(residual.get("fixed_outcome"))
                    or not isinstance(residual.get("credible_implementations"), list)
                    or not all(nonempty_string(item) for item in residual["credible_implementations"])
                    or len(set(residual["credible_implementations"])) < 2
                    or residual.get("remaining_material_outcomes") != []
                    or not discovery_source_ids_valid(residual.get("source_basis"))
                    or not set(residual["source_basis"]) <= set(indexed[choice_id]["source_ids"])
                ):
                    return False
            elif closure.get("state") == "decomposed":
                children = closure.get("choice_ids")
                if (
                    set(closure) != {"state", "choice_ids"}
                    or not isinstance(children, list) or not children
                    or not all(nonempty_string(child) for child in children)
                    or len(set(children)) != len(children)
                    or not all(closed(child) for child in children)
                ):
                    return False
            else:
                return False
        active.remove(choice_id)
        complete.add(choice_id)
        return True

    return indexed if all(closed(choice_id) for choice_id in indexed) else None


def interaction_review_facts(
    value: Any, choices: dict[str, Any] | None, repository_source_id: Any,
    current_source_ids: set[str] | None = None,
) -> tuple[bool, dict[str, Any]]:
    """Validate declared identities/comparisons only; never infer material ownership."""
    axes = {"reference_basis", "composition_and_precedence", "multi_item_effects", "failure_and_recovery", "temporal_and_lifetime"}
    def ids(items, allow_empty=False):
        return isinstance(items, list) and (allow_empty or bool(items)) and len(items) <= 64 and all(nonempty_string(i) for i in items) and len(set(items)) == len(items)
    if not choices or not isinstance(value, list) or len(value) != len(axes):
        return False, {}
    outcomes = {}; seen_axes = set()
    for review in value:
        if not isinstance(review, dict) or set(review) != {"axis", "outcomes"} or not isinstance(review["axis"], str) or review["axis"] not in axes or review["axis"] in seen_axes or not isinstance(review["outcomes"], list) or not 1 <= len(review["outcomes"]) <= 64:
            return False, {}
        seen_axes.add(review["axis"])
        for outcome in review["outcomes"]:
            if not isinstance(outcome, dict) or set(outcome) != {"outcome_id", "scenario", "credible_outcomes", "affected_choice_ids", "conclusion", "source_basis"} or not nonempty_string(outcome["outcome_id"]) or outcome["outcome_id"] in outcomes or not nonempty_string(outcome["scenario"]) or not ids(outcome["affected_choice_ids"], True) or not set(outcome["affected_choice_ids"]) <= set(choices) or not grounded_discovery_sources(outcome["source_basis"], repository_source_id, current_source_ids):
                return False, {}
            results = outcome["credible_outcomes"]
            if not isinstance(results, list) or not 1 <= len(results) <= 64 or any(not isinstance(r, dict) or set(r) != {"result_id", "description"} or not nonempty_string(r["description"]) for r in results) or not ids([r["result_id"] for r in results]):
                return False, {}
            conclusion = outcome["conclusion"]
            if not isinstance(conclusion, dict):
                return False, {}
            if conclusion.get("state") == "represented_by_choices":
                if set(conclusion) != {"state", "choice_ids"} or not ids(conclusion["choice_ids"]) or not set(conclusion["choice_ids"]) <= set(outcome["affected_choice_ids"]) or len(results) < 2:
                    return False, {}
            elif conclusion.get("state") == "no_independent_fork":
                if set(conclusion) != {"state", "basis", "rationale", "result_id"} or conclusion["basis"] not in {"mechanically_equivalent", "settled_by_current_sources", "outside_affected_scope"} or not nonempty_string(conclusion["rationale"]) or conclusion["result_id"] not in [r["result_id"] for r in results] or (not outcome["affected_choice_ids"] and conclusion["basis"] != "outside_affected_scope"):
                    return False, {}
            else:
                return False, {}
            outcomes[outcome["outcome_id"]] = outcome
    def descendants(children):
        found = set(); pending = list(children)
        while pending:
            child = pending.pop()
            if child in found:
                continue
            found.add(child)
            for alternative in choices.get(child, {}).get("alternatives", []):
                pending.extend(alternative["material_decomposition"].get("choice_ids", []))
        return found
    for choice_id, choice in choices.items():
        applicable = {key: o for key, o in outcomes.items() if choice_id in o["affected_choice_ids"]}
        for alternative in choice["alternatives"]:
            closure = alternative["material_decomposition"]
            if closure["state"] == "decomposed":
                represented = descendants(closure["choice_ids"]) | {choice_id}
                if any(not set(o["conclusion"].get("choice_ids", [])) <= represented for o in applicable.values()):
                    return False, {}
                continue
            residual = closure["residual_fork_closure"]
            comparisons = residual.get("interaction_comparisons")
            if not isinstance(comparisons, list) or len(comparisons) != len(applicable):
                return False, {}
            seen = set()
            for comparison in comparisons:
                if not isinstance(comparison, dict) or set(comparison) != {"outcome_id", "implementation_outcome_ids", "equivalence_rationale"} or not nonempty_string(comparison["outcome_id"]) or comparison["outcome_id"] not in applicable or comparison["outcome_id"] in seen or not nonempty_string(comparison["equivalence_rationale"]):
                    return False, {}
                seen.add(comparison["outcome_id"])
                outcome = applicable[comparison["outcome_id"]]; conclusion = outcome["conclusion"]; results = comparison["implementation_outcome_ids"]
                if not isinstance(results, list) or len(results) != len(residual["credible_implementations"]) or not all(nonempty_string(r) for r in results) or len(set(results)) != 1 or results[0] not in [r["result_id"] for r in outcome["credible_outcomes"]] or not set(outcome["source_basis"]) & set(residual["source_basis"]):
                    return False, {}
                if (conclusion["state"] == "represented_by_choices" and conclusion["choice_ids"] != [choice_id]) or (conclusion["state"] == "no_independent_fork" and conclusion["result_id"] != results[0]):
                    return False, {}
    for outcome in outcomes.values():
        conclusion = outcome["conclusion"]
        if conclusion["state"] == "represented_by_choices":
            represented = {result for choice_id in descendants(conclusion["choice_ids"]) for alternative in choices[choice_id]["alternatives"] for comparison in alternative["material_decomposition"].get("residual_fork_closure", {}).get("interaction_comparisons", []) if comparison["outcome_id"] == outcome["outcome_id"] for result in comparison["implementation_outcome_ids"]}
            evidence_required = any(choices[choice_id]["evidence_state"] != "sufficient" for choice_id in descendants(conclusion["choice_ids"]))
            if not evidence_required and represented != {r["result_id"] for r in outcome["credible_outcomes"]}:
                return False, {}
    return True, {"reviewed_axes": sorted(seen_axes), "outcome_ids": sorted(outcomes), "semantic_judgment_owner": "active_agent_and_bounded_qualitative_review"}


def material_boundary_review_facts(
    value: Any,
    choices: dict[str, dict[str, Any]] | None,
    repository_source_id: Any,
    current_source_ids: set[str] | None = None,
) -> tuple[bool, dict[str, Any]]:
    if not isinstance(value, list) or choices is None:
        return False, {}
    indexed: dict[str, dict[str, Any]] = {}
    represented: dict[str, set[str]] = {}
    for review in value:
        category = review.get("effect_category") if isinstance(review, dict) else None
        conclusion = review.get("conclusion") if isinstance(review, dict) else None
        if (
            category not in ENGINEERING_EFFECT_CATEGORIES
            or category in indexed
            or not isinstance(conclusion, dict)
            or set(review) != {"effect_category", "reviewed_outcomes", "conclusion", "source_ids"}
            or not isinstance(review.get("reviewed_outcomes"), list) or not review["reviewed_outcomes"]
            or not all(nonempty_string(item) for item in review["reviewed_outcomes"])
            or not grounded_discovery_sources(review.get("source_ids"), repository_source_id, current_source_ids)
        ):
            return False, {}
        state = conclusion.get("state")
        if state == "represented_by_choices":
            choice_ids = conclusion.get("choice_ids")
            if (
                set(conclusion) != {"state", "choice_ids"}
                or not isinstance(choice_ids, list)
                or not choice_ids
                or not all(nonempty_string(choice_id) for choice_id in choice_ids)
                or not set(choice_ids) <= set(choices)
                or any(category not in choices[choice_id]["effect_categories"] for choice_id in choice_ids)
            ):
                return False, {}
            represented[category] = set(choice_ids)
        elif state == "no_independent_fork":
            if (
                set(conclusion) != {"state", "basis", "rationale"}
                or conclusion.get("basis") not in {"mechanically_equivalent", "settled_by_current_sources", "outside_affected_scope"}
                or not nonempty_string(conclusion.get("rationale"))
            ):
                return False, {}
            represented[category] = set()
        else:
            return False, {}
        indexed[category] = review
    declared = {
        category: {
            choice_id
            for choice_id, choice in choices.items()
            if category in choice["effect_categories"]
        }
        for category in ENGINEERING_EFFECT_CATEGORIES
    }
    valid = (
        set(indexed) == set(ENGINEERING_EFFECT_CATEGORIES)
        and represented == declared
    )
    return valid, {
        "reviewed_effect_categories": sorted(indexed),
        "represented_choice_ids_by_category": {
            category: sorted(choice_ids)
            for category, choice_ids in sorted(represented.items())
        },
        "all_effect_categories_reviewed_once": set(indexed)
        == set(ENGINEERING_EFFECT_CATEGORIES),
        "declared_choice_categories_backlinked": represented == declared,
    }


def materiality_dimensions_from_judgments(
    value: Any,
    choices: dict[str, dict[str, Any]] | None,
    *,
    goal_context_id: str,
    goal_source_id: str | None,
) -> dict[str, dict[str, Any]] | None:
    if not isinstance(value, list) or not value or not choices:
        return None
    common = {
        "choice_id",
        "disposition",
        "basis_summary",
        "authority_counterfactual",
        "materially_varying_outcomes",
        "contains_user_owned_outcome",
        "user_owned_outcomes",
        "ownership_rationale",
        "bounded_implementation_discretion_rationale",
        "discretion_counterfactuals",
        "ownership_source_ids",
        "alternative_accounting",
        "additional_source_ids",
        "learning_value",
        "learning_authority",
        "evidence_completion_basis",
    }
    exact_authority_fields = {
        "authority_source_evidence",
        "authority_coverage",
        "unique_outcome_rationale",
    }
    variants = {
        "repository_or_environment_fact": [exact_authority_fields],
        "settled_authority": [
            exact_authority_fields | {"contract_basis"},
            exact_authority_fields | {"decision_ids"},
            exact_authority_fields | {"contract_basis", "decision_ids"},
        ],
        "agent_owned_implementation_choice": [set()],
        "delegated_implementation_choice": [
            {"delegation_statement", "delegated_scope"},
            {"decision_ids"},
        ],
        "exploratory_uncertainty": [
            {"exploratory_disposition", "research_basis"}
        ],
        "unresolved_user_owned_outcome": [set(), {"resolution_decision_id"}],
    }
    indexed: dict[str, dict[str, Any]] = {}
    for judgment in value:
        if not isinstance(judgment, dict):
            return None
        choice_id = judgment.get("choice_id")
        disposition = judgment.get("disposition")
        choice = choices.get(choice_id) if nonempty_string(choice_id) else None
        supplied_variant = set(judgment) - common
        if (
            choice is None
            or choice_id in indexed
            or disposition not in variants
            or supplied_variant not in variants[disposition]
            or not nonempty_string(judgment.get("basis_summary"))
            or not nonempty_string(judgment.get("authority_counterfactual"))
            or not isinstance(judgment.get("materially_varying_outcomes"), list)
            or not judgment["materially_varying_outcomes"]
            or not all(nonempty_string(item) for item in judgment["materially_varying_outcomes"])
            or not isinstance(judgment.get("contains_user_owned_outcome"), bool)
            or not isinstance(judgment.get("user_owned_outcomes"), list)
            or not nonempty_string(judgment.get("ownership_rationale"))
            or not isinstance(judgment.get("ownership_source_ids"), list)
            or not judgment["ownership_source_ids"]
            or not all(nonempty_string(item) for item in judgment["ownership_source_ids"])
            or (
                judgment["contains_user_owned_outcome"]
                and (
                    not judgment["user_owned_outcomes"]
                    or "bounded_implementation_discretion_rationale" in judgment
                )
            )
            or (
                not judgment["contains_user_owned_outcome"]
                and (
                    judgment["user_owned_outcomes"]
                    or not nonempty_string(
                        judgment.get("bounded_implementation_discretion_rationale")
                    )
                )
            )
            or (
                disposition == "agent_owned_implementation_choice"
                and judgment["contains_user_owned_outcome"]
            )
            or not isinstance(judgment.get("learning_value"), dict)
        ):
            return None
        learning_authority = judgment.get("learning_authority")
        if not isinstance(learning_authority, dict):
            return None
        if learning_authority.get("state") == "inactive":
            if set(learning_authority) != {"state"}:
                return None
        elif learning_authority.get("state") == "assessed":
            if set(learning_authority) != {"state", "independent_user_authority", "rationale", "source_ids"} or not isinstance(learning_authority.get("independent_user_authority"), bool) or not nonempty_string(learning_authority.get("rationale")) or not isinstance(learning_authority.get("source_ids"), list) or not learning_authority["source_ids"] or not all(nonempty_string(source) for source in learning_authority["source_ids"]):
                return None
        else:
            return None
        learning_value = judgment["learning_value"]
        learning_state = learning_value.get("state")
        if learning_state == "routine":
            if (
                set(learning_value) != {"state", "rationale"}
                or not nonempty_string(learning_value.get("rationale"))
            ):
                return None
        elif learning_state == "deliberation_worthy":
            if (
                set(learning_value)
                != {
                    "state",
                    "rationale",
                    "consequence_significance",
                    "transferable_principles",
                    "non_obvious_trade_offs",
                    "interruption_counterfactual",
                    "participation_scope_alignment",
                }
                or not all(
                    nonempty_string(learning_value.get(field))
                    for field in (
                        "rationale",
                        "interruption_counterfactual",
                        "participation_scope_alignment",
                    )
                )
                or any(
                    not isinstance(learning_value.get(field), list)
                    or not learning_value[field]
                    or not all(nonempty_string(item) for item in learning_value[field])
                    for field in (
                        "consequence_significance",
                        "transferable_principles",
                        "non_obvious_trade_offs",
                    )
                )
            ):
                return None
        else:
            return None
        additional_sources = judgment.get("additional_source_ids", [])
        if not isinstance(additional_sources, list) or not all(
            nonempty_string(source_id) for source_id in additional_sources
        ):
            return None
        source_ids = list(dict.fromkeys(choice["source_ids"] + additional_sources))
        contract_basis = judgment.get("contract_basis", [])
        decision_ids = judgment.get("decision_ids", [])
        evidence_completion_basis = judgment.get("evidence_completion_basis", [])
        if not isinstance(evidence_completion_basis, list) or not all(
            nonempty_string(item) for item in evidence_completion_basis
        ):
            return None
        if choice["evidence_state"] == "sufficient" and evidence_completion_basis:
            return None
        declared_research_basis = judgment.get("research_basis", [])
        if not isinstance(declared_research_basis, list) or not all(
            nonempty_string(item) for item in declared_research_basis
        ):
            return None
        research_basis = declared_research_basis + evidence_completion_basis
        explicit_delegation = None
        exact_authority = None
        alternative_accounting = judgment.get("alternative_accounting")
        expected_alternatives = {
            (choice_id, alternative["alternative_id"])
            for alternative in choice["alternatives"]
        }
        if (
            not isinstance(alternative_accounting, list)
            or not alternative_accounting
            or any(
                not isinstance(account, dict)
                or not nonempty_string(account.get("choice_id"))
                or not nonempty_string(account.get("alternative_id"))
                or account.get("status")
                not in {
                    "selected",
                    "unresolved",
                    "eliminated_by_repository_or_environment_fact",
                    "eliminated_by_accepted_contract",
                    "eliminated_by_applicable_decision",
                }
                or not nonempty_string(account.get("rationale"))
                or not isinstance(account.get("source_ids"), list)
                or not account["source_ids"]
                or not all(nonempty_string(source_id) for source_id in account["source_ids"])
                for account in alternative_accounting
            )
            or {
                (account["choice_id"], account["alternative_id"])
                for account in alternative_accounting
            }
            != expected_alternatives
            or len(alternative_accounting) != len(expected_alternatives)
        ):
            return None
        statuses = [account["status"] for account in alternative_accounting]
        if disposition in {"repository_or_environment_fact", "settled_authority"} and (
            "unresolved" in statuses or statuses.count("selected") != 1
        ):
            return None
        if disposition in {
            "agent_owned_implementation_choice",
            "delegated_implementation_choice",
            "exploratory_uncertainty",
        } and any(status.startswith("eliminated_by_") for status in statuses):
            return None
        if disposition == "unresolved_user_owned_outcome":
            resolved = nonempty_string(judgment.get("resolution_decision_id"))
            if (resolved and ("unresolved" in statuses or statuses.count("selected") != 1)) or (
                not resolved and "unresolved" not in statuses
            ):
                return None
        for account in alternative_accounting:
            status = account["status"]
            if status == "eliminated_by_repository_or_environment_fact":
                if disposition != "repository_or_environment_fact" or set(account) != {
                    "choice_id", "alternative_id", "status", "rationale", "source_ids"
                }:
                    return None
            elif status == "eliminated_by_accepted_contract":
                if (
                    disposition != "settled_authority"
                    or account.get("contract_reference") not in contract_basis
                ):
                    return None
            elif status == "eliminated_by_applicable_decision":
                account_decision = account.get("decision_id")
                applicable_ids = set(decision_ids)
                if nonempty_string(judgment.get("resolution_decision_id")):
                    applicable_ids.add(judgment["resolution_decision_id"])
                if account_decision not in applicable_ids:
                    return None
            elif status in {"selected", "unresolved"} and set(account) != {
                "choice_id", "alternative_id", "status", "rationale", "source_ids"
            }:
                return None
        source_ids = list(dict.fromkeys(
            source_ids
            + judgment["ownership_source_ids"]
            + [
                source_id
                for account in alternative_accounting
                for source_id in account["source_ids"]
            ]
        ))
        if disposition in {
            "repository_or_environment_fact",
            "settled_authority",
        }:
            if (
                not nonempty_string(judgment.get("authority_coverage"))
                or not nonempty_string(judgment.get("unique_outcome_rationale"))
            ):
                return None
            exact_authority = {
                "source_evidence": judgment["authority_source_evidence"],
                "covered_outcome": judgment["authority_coverage"],
                "unique_outcome_rationale": judgment["unique_outcome_rationale"],
            }
        resolution_decision_id = judgment.get("resolution_decision_id")
        if disposition == "repository_or_environment_fact":
            kinds = ["repository_or_environment_fact"]
        elif disposition == "settled_authority":
            kinds = (
                (["accepted_contract"] if contract_basis else [])
                + (["applicable_decision"] if decision_ids else [])
            )
        elif disposition == "agent_owned_implementation_choice":
            kinds = ["implementation_preference"]
        elif disposition == "delegated_implementation_choice":
            if "delegation_statement" in judgment:
                if not nonempty_string(goal_source_id):
                    return None
                source_ids = list(dict.fromkeys(source_ids + [goal_source_id]))
                explicit_delegation = {
                    "goal_context_id": goal_context_id,
                    "user_turn_source_id": goal_source_id,
                    "verbatim_statement": judgment["delegation_statement"],
                    "affected_scope": judgment["delegated_scope"],
                    "semantic_rationale": judgment["authority_counterfactual"],
                }
            kinds = ["explicit_delegation"]
        elif disposition == "exploratory_uncertainty":
            kinds = [{
                "research_required": "research_evidence",
                "prototype_required": "prototype_evidence",
                "deferred_with_revisit": "defer_or_revisit_basis",
                "resolved_by_research": "research_evidence",
            }.get(judgment.get("exploratory_disposition"))]
            if kinds == [None]:
                return None
        else:
            decision_ids = [resolution_decision_id] if resolution_decision_id else []
            kinds = ["applicable_decision" if resolution_decision_id else "no_settling_authority"]
        dimension = {
            "dimension_id": choice_id,
            "discovered_choice_ids": [choice_id],
            "summary": choice["summary"],
            "affected_scope": choice["affected_scope"],
            "material_consequences": choice["technical_consequences"],
            "observable_signals": ["other_material_outcome"],
            "ownership": {
                "materially_varying_outcomes": judgment["materially_varying_outcomes"],
                "contains_user_owned_outcome": judgment["contains_user_owned_outcome"],
                "user_owned_outcomes": judgment["user_owned_outcomes"],
                "rationale": judgment["ownership_rationale"],
                "bounded_implementation_discretion_rationale": judgment.get(
                    "bounded_implementation_discretion_rationale"
                ),
                "discretion_counterfactuals": judgment.get("discretion_counterfactuals", []),
                "source_ids": judgment["ownership_source_ids"],
            },
            "alternative_accounting": alternative_accounting,
            "disposition": disposition,
            "learning_value": judgment["learning_value"],
            "learning_authority": ({**learning_authority, "choice_ids": [choice_id], "material_outcomes": judgment["materially_varying_outcomes"]} if learning_authority["state"] == "assessed" else learning_authority),
            "discovery_evidence_state": choice["evidence_state"],
            "evidence_completion_basis": evidence_completion_basis,
            "basis": {
                "kinds": kinds,
                "summary": judgment["basis_summary"],
                "authority_counterfactual": judgment["authority_counterfactual"],
                "exact_authority": exact_authority,
                "source_ids": source_ids,
                "contract_basis": contract_basis,
                "decision_ids": decision_ids,
                "research_basis": research_basis,
            },
        }
        if explicit_delegation is not None:
            dimension["basis"]["explicit_delegation"] = explicit_delegation
        if disposition == "exploratory_uncertainty":
            dimension["exploratory_disposition"] = judgment["exploratory_disposition"]
        if resolution_decision_id:
            dimension["resolution_decision_id"] = resolution_decision_id
        indexed[str(choice_id)] = dimension
    return (
        indexed_materiality_dimensions(list(indexed.values()))
        if set(indexed) == set(choices)
        else None
    )


def engineering_choice_discovery_facts(
    work: CodexCapture,
    bundle: CanonicalBundle,
    goal_context_id: str,
    goal_source_id: str | None,
    baseline_call: ToolCall,
    review_call: ToolCall,
    *, resumed: bool = False,
) -> tuple[
    bool,
    dict[str, Any],
    dict[str, dict[str, Any]] | None,
    dict[str, dict[str, Any]] | None,
]:
    baseline_id = baseline_call.result.get("analysis_snapshot_id")
    calls = [
        call
        for call in work.successful_calls("engineering_choice_discovery")
        if call.arguments.get("project_id") == bundle.project_id
        and call.arguments.get("goal_context_id") == goal_context_id
        and call.arguments.get("baseline_analysis_snapshot_id") == baseline_id
        and call.result.get("discovery_candidate_id")
        == review_call.arguments.get("engineering_choice_discovery_candidate_id")
    ]
    discovery = calls[0] if len(calls) == 1 else None
    choices = indexed_engineering_choices(discovery.arguments.get("choices")) if discovery else None
    dimensions = materiality_dimensions_from_judgments(
        review_call.arguments.get("judgments"),
        choices,
        goal_context_id=goal_context_id,
        goal_source_id=goal_source_id,
    )
    discovered_id = discovery.result.get("discovery_candidate_id") if discovery else None
    repository_source_id = baseline_call.result.get("repository_source_id")
    current_sources = discovery_current_source_ids(work, bundle, baseline_call, resumed=resumed,
        before_sequence=discovery.sequence if discovery else review_call.sequence)
    boundary_ok, boundary_basis = material_boundary_review_facts(
        discovery.arguments.get("material_boundary_review") if discovery else None,
        choices,
        repository_source_id,
        current_sources,
    )
    interaction_ok, interaction_basis = interaction_review_facts(discovery.arguments.get("interaction_review") if discovery else None, choices, repository_source_id, current_sources)
    referenced_ids = {
        choice_id
        for dimension in (dimensions or {}).values()
        for choice_id in dimension["discovered_choice_ids"]
    }
    valid = bool(
        discovery
        and choices
        and dimensions
        and boundary_ok
        and interaction_ok
        and baseline_call.completion_sequence < discovery.sequence
        and discovery.completion_sequence < review_call.sequence
        and nonempty_string(discovered_id)
        and review_call.arguments.get("engineering_choice_discovery_candidate_id")
        == discovered_id
        and discovery.result.get("goal_context_id") == goal_context_id
        and discovery.result.get("baseline_analysis_snapshot_id") == baseline_id
        and set(choices) == referenced_ids
        and nonempty_string(repository_source_id)
        and all(
            grounded_discovery_sources(choice.get("source_ids"), repository_source_id, current_sources)
            for choice in choices.values()
        )
        and all(
            set(dimension["discovered_choice_ids"]) <= set(choices)
            for dimension in dimensions.values()
        )
    )
    return valid, {
        "matching_discovery_count": len(calls),
        "discovery_candidate_id": discovered_id,
        "choice_ids": sorted(choices or {}),
        "materiality_referenced_choice_ids": sorted(referenced_ids),
        "effect_categories": sorted({
            effect
            for choice in (choices or {}).values()
            for effect in choice.get("effect_categories", [])
        }),
        "relationship_states": sorted({
            choice.get("relationship", {}).get("state")
            for choice in (choices or {}).values()
        }),
        "relationships_by_choice": {
            choice_id: choice.get("relationship")
            for choice_id, choice in sorted((choices or {}).items())
        },
        "material_boundary_review": boundary_basis,
        "interaction_review": interaction_basis,
        "evidence_states_by_choice": {
            choice_id: choice.get("evidence_state")
            for choice_id, choice in sorted((choices or {}).items())
        },
    }, dimensions, choices


def materiality_dimension_authority_valid(
    dimension: dict[str, Any],
    *,
    goal_context_id: str | None,
    goal_source_id: str | None,
    goal_statement: str | None,
    frozen_task: str | None,
    repository_source_id: str | None,
    decision_evidence: dict[str, dict[str, Any]],
    require_current_goal_delegation: bool,
    current_source_ids: set[str] | None = None,
) -> bool:
    disposition = dimension.get("disposition")
    learning_authority = dimension.get("learning_authority", {})
    if (disposition == "unresolved_user_owned_outcome"
        and learning_authority.get("state") == "assessed"
        and learning_authority.get("independent_user_authority") is not True):
        return False
    basis = dimension["basis"]
    kinds = set(basis["kinds"])
    source_ids = set(basis["source_ids"])
    if current_source_ids is not None and not source_ids <= current_source_ids:
        return False
    decision_ids = basis["decision_ids"]
    if (decision_ids and learning_authority.get("state") == "assessed"
        and learning_authority.get("independent_user_authority") is not True):
        return False
    exact_authority = basis.get("exact_authority")
    alternative_accounting = dimension.get("alternative_accounting")
    settling_disposition = disposition in {
        "repository_or_environment_fact",
        "settled_authority",
    }
    if settling_disposition:
        if (
            not isinstance(exact_authority, dict)
            or not nonempty_string(exact_authority.get("covered_outcome"))
            or not nonempty_string(exact_authority.get("unique_outcome_rationale"))
            or not isinstance(alternative_accounting, list)
            or any(
                account.get("status") == "unresolved"
                for account in alternative_accounting
                if isinstance(account, dict)
            )
        ):
            return False
    elif exact_authority is not None:
        return False
    if (
        dimension.get("discovery_evidence_state")
        in {"research_required", "prototype_required"}
        and not dimension.get("evidence_completion_basis")
    ):
        return False
    if disposition != "delegated_implementation_choice" and basis.get(
        "explicit_delegation"
    ) is not None:
        return False
    if disposition == "repository_or_environment_fact":
        return (
            kinds == {"repository_or_environment_fact"}
            and nonempty_string(repository_source_id)
            and repository_source_id in source_ids
            and not basis["contract_basis"]
            and not decision_ids
        )
    if disposition == "settled_authority":
        accepted = "accepted_contract" in kinds and bool(basis["contract_basis"])
        decided = (
            "applicable_decision" in kinds
            and bool(decision_ids)
            and all(
                decision_id in decision_evidence
                and f"work-authority:{dimension['dimension_id']}"
                in decision_evidence[decision_id]["material_scope"]
                for decision_id in decision_ids
            )
        )
        return accepted or decided
    if disposition == "delegated_implementation_choice":
        if "explicit_delegation" not in kinds:
            return False
        current_goal = (
            current_goal_delegation_evidence_valid(
                dimension,
                goal_context_id=goal_context_id,
                goal_source_id=goal_source_id,
                goal_statement=goal_statement,
                frozen_task=frozen_task,
                repository_source_id=repository_source_id,
                current_source_ids=current_source_ids,
            )
        )
        decision_path = (
            basis.get("explicit_delegation") is None
            and not basis["contract_basis"]
            and not (
                kinds
                & (DELEGATION_CONTRADICTORY_KINDS - {"applicable_decision"})
            )
            and bool(decision_ids)
            and all(
                decision_id in decision_evidence
                and f"work-authority:{dimension['dimension_id']}"
                in decision_evidence[decision_id]["material_scope"]
                for decision_id in decision_ids
            )
        )
        return current_goal if require_current_goal_delegation else current_goal or decision_path
    if disposition == "exploratory_uncertainty":
        exploratory = dimension.get("exploratory_disposition")
        return (
            exploratory
            in {"resolved_by_research", "deferred_with_revisit"}
            and bool(basis["research_basis"])
            and (
                "research_evidence" in kinds
                if exploratory == "resolved_by_research"
                else "defer_or_revisit_basis" in kinds
            )
        )
    if disposition == "agent_owned_implementation_choice":
        return (
            "implementation_preference" in kinds
            and nonempty_string(repository_source_id)
            and repository_source_id in source_ids
            and not decision_ids
        )
    return (
        disposition == "unresolved_user_owned_outcome"
        and nonempty_string(repository_source_id)
        and repository_source_id in source_ids
    )


def resolved_user_owned_dimensions_valid(
    dimensions: dict[str, dict[str, Any]],
    dimension_ids: set[str],
    decision_evidence: dict[str, dict[str, Any]],
    *,
    revision_sequence: int | None = None,
) -> bool:
    return (
        bool(dimension_ids)
        and dimension_ids <= set(dimensions)
        and all(
            nonempty_string(dimensions[dimension_id].get("resolution_decision_id"))
            and dimensions[dimension_id]["resolution_decision_id"]
            in dimensions[dimension_id]["basis"]["decision_ids"]
            and dimensions[dimension_id]["resolution_decision_id"] in decision_evidence
            and f"work-authority:{dimension_id}"
            in decision_evidence[dimensions[dimension_id]["resolution_decision_id"]][
                "material_scope"
            ]
            and (
                revision_sequence is None
                or decision_evidence[dimensions[dimension_id]["resolution_decision_id"]][
                    "completion_sequence"
                ]
                < revision_sequence
            )
            for dimension_id in dimension_ids
        )
    )


def materiality_revision_arguments_valid(
    revision: ToolCall,
    previous: dict[str, dict[str, Any]] | None,
    revised: dict[str, dict[str, Any]] | None,
    work: CodexCapture,
    bundle: CanonicalBundle,
) -> bool:
    """Check the closed revise input and Inquiry's per-dimension downgrade basis."""
    required = {
        "action", "project_id", "review_candidate_id", "rationale",
        "learning_participation", "judgments",
    }
    if (not required <= set(revision.arguments)
        or set(revision.arguments) - required - {"learning_value_revision_bases"}
        or previous is None or revised is None or set(previous) != set(revised)):
        return False
    bases = revision.arguments.get("learning_value_revision_bases", [])
    if not isinstance(bases, list) or len(bases) > 64:
        return False
    downgrades = {identity for identity in previous
        if previous[identity]["learning_value"]["state"] == "deliberation_worthy"
        and revised[identity]["learning_value"]["state"] == "routine"}
    seen: set[str] = set()
    for basis in bases:
        if not isinstance(basis, dict):
            return False
        identity = basis.get("dimension_id")
        if (not nonempty_string(identity) or identity not in downgrades
            or identity in seen or not nonempty_string(basis.get("rationale"))):
            return False
        seen.add(identity)
        kind = basis.get("kind")
        if kind in {"research_evidence", "prototype_evidence"}:
            if (set(basis) != {"dimension_id", "kind", "source_ids", "evidence_basis", "rationale"}
                or any(not isinstance(basis.get(field), list) or not basis[field]
                    or not all(nonempty_string(value) for value in basis[field])
                    for field in ("source_ids", "evidence_basis"))
                or len(set(basis["source_ids"])) != len(basis["source_ids"])):
                return False
            for source_id in basis["source_ids"]:
                source = bundle.one("sources", id=source_id, project_id=bundle.project_id)
                # Canonical read maps available Sources to Current freshness.
                if (source is None or source.get("availability") != "available"
                    or source.get("source_kind") not in {
                        "repository_snapshot", "repository_commit", "file", "symbol",
                        "command_execution", "url", "adopted_artifact",
                    }):
                    return False
        elif kind == "current_user_withdrawal":
            if (set(basis) != {"dimension_id", "kind", "user_turn_source_id", "verbatim_statement", "rationale"}
                or not nonempty_string(basis.get("user_turn_source_id"))
                or not nonempty_string(basis.get("verbatim_statement"))):
                return False
            source = bundle.one("sources", id=basis["user_turn_source_id"], project_id=bundle.project_id)
            if (source is None or source.get("availability") != "available"
                or source.get("source_kind") != "current_host_user_turn"
                or source.get("actor_kind") != "user"
                or source.get("detail_one") != "codex"
                or not nonempty_string(source.get("detail_two"))
                or not nonempty_string(source.get("locator"))
                or basis["verbatim_statement"] not in source["locator"]
                or not any(turn.sequence < revision.sequence
                    and codex_user_turn_transport_identity_matches(turn.text, source["locator"])
                    for turn in work.user_turns)):
                return False
        else:
            return False
    return seen == downgrades


def materiality_review_facts(
    work: CodexCapture | None,
    bundle: CanonicalBundle | None,
    materiality_obligations: Any,
    goal_context_id: str | None,
    goal_statement: str | None,
    frozen_task: str | None,
    baseline_call: ToolCall | None,
    first_write_sequence: int | None,
    goal_source_id: str | None,
    decision_evidence: dict[str, dict[str, Any]],
    *,
    resumed: bool = False,
) -> tuple[bool, str | None, str | None, dict[str, Any]]:
    exploration = exploratory_no_write_evidence(work, baseline_call) if (
        has_obligation(materiality_obligations, "exploratory_uncertainty") and first_write_sequence is None and not resumed) else {}
    evaluation_frontier = first_write_sequence if first_write_sequence is not None else exploration.get("frontier_sequence")
    expected = expected_materiality_dispositions(materiality_obligations)
    if (
        work is None
        or bundle is None
        or not expected
        or not nonempty_string(goal_context_id)
        or baseline_call is None
        or evaluation_frontier is None
    ):
        return False, None, None, {}
    baseline_id = baseline_call.result.get("analysis_snapshot_id")
    _, frontier_record, _ = current_authority_frontier(
        work, project_id=bundle.project_id, goal_context_id=goal_context_id,
        baseline_analysis_snapshot_id=baseline_id, before_sequence=evaluation_frontier,
    )
    records = [
        call
        for call in work.successful_calls("materiality_review")
        if call.arguments.get("action") == "record"
        and call.arguments.get("project_id") == bundle.project_id
        and call.result.get("goal_context_id") == goal_context_id
        and call.result.get("baseline_analysis_snapshot_id") == baseline_id
        and baseline_call.completion_sequence < call.sequence
        and call.completion_sequence < evaluation_frontier
    ]
    correlated_records: list[
        tuple[
            ToolCall,
            bool,
            dict[str, Any],
            dict[str, dict[str, Any]] | None,
            dict[str, dict[str, Any]] | None,
        ]
    ] = []
    for candidate_record in records:
        if candidate_record is not frontier_record:
            continue
        discovery = engineering_choice_discovery_facts(
            work,
            bundle,
            goal_context_id,
            goal_source_id,
            baseline_call,
            candidate_record,
            resumed=resumed,
        )
        if discovery[0]:
            correlated_records.append((candidate_record, *discovery))
    if not correlated_records:
        return False, None, None, {
            "matching_record_count": len(records),
            "correlated_record_count": len(correlated_records),
            "record_correlation": "goal_context_id+baseline_analysis_snapshot_id+engineering_choice_discovery_candidate_id",
        }
    record, discovery_ok, discovery_basis, dimensions, discovery_choices = (
        max(correlated_records, key=lambda item: item[0].completion_sequence)
    )
    review_id = record.result.get("review_candidate_id")
    learning_participation = record.arguments.get("learning_participation")
    learning_active = any(
        has_obligation(materiality_obligations, item)
        for item in ("learning_deliberation", "learning_routine_control")
    )
    participation_ok = (
        isinstance(learning_participation, dict)
        and (
            learning_participation == {"state": "inactive"}
            if not learning_active
            else learning_participation.get("state") == "active"
            and learning_participation.get("user_turn_source_id") == goal_source_id
            and nonempty_string(learning_participation.get("verbatim_statement"))
            and learning_participation["verbatim_statement"] in (frozen_task or "")
            and learning_participation["verbatim_statement"] == frozen_task
        )
    )
    repository_source_id = baseline_call.result.get("repository_source_id")
    workflow = record.result.get("workflow")
    dimension_ids = set(dimensions) if dimensions is not None else set()
    relevant_ids = (
        list(dimensions)
        if dimensions is not None
        else []
    )
    user_owned_ids = (
        {
            dimension_id
            for dimension_id, dimension in dimensions.items()
            if dimension.get("disposition") == "unresolved_user_owned_outcome"
        }
        if dimensions is not None
        else set()
    )
    deliberation_ids = [
        dimension_id
        for dimension_id in relevant_ids
        if dimensions is not None
        and dimensions[dimension_id]["learning_value"]["state"]
        == "deliberation_worthy"
    ]
    primary_dimension_id = (
        deliberation_ids[0]
        if has_obligation(materiality_obligations, "learning_deliberation") and deliberation_ids
        else relevant_ids[0]
        if relevant_ids
        else None
    )

    def dimension_authority_valid(dimension: dict[str, Any]) -> bool:
        return materiality_dimension_authority_valid(
            dimension,
            goal_context_id=goal_context_id,
            goal_source_id=goal_source_id,
            goal_statement=goal_statement,
            frozen_task=frozen_task,
            repository_source_id=(
                str(repository_source_id)
                if nonempty_string(repository_source_id)
                else None
            ),
            decision_evidence=decision_evidence,
            current_source_ids=discovery_current_source_ids(work, bundle, baseline_call, resumed=resumed,
                before_sequence=evaluation_frontier),
            require_current_goal_delegation=(
                has_obligation(materiality_obligations, "delegated_implementation_choice")
                and dimension.get("disposition")
                == "delegated_implementation_choice"
            ),
        )

    pending_exploratory_ids = {
        dimension_id
        for dimension_id in relevant_ids
        if dimensions is not None
        and dimensions[dimension_id].get("disposition") == "exploratory_uncertainty"
        and dimensions[dimension_id].get("exploratory_disposition")
        in {"research_required", "prototype_required"}
        and bool(dimensions[dimension_id]["basis"]["research_basis"])
    }
    initial_dimension_authority = bool(dimensions) and all(
        dimension_authority_valid(dimension)
        or (
            dimension_id in pending_exploratory_ids
        )
        for dimension_id, dimension in dimensions.items()
    )
    common = (
        set(record.arguments)
        == {
            "action",
            "project_id",
            "engineering_choice_discovery_candidate_id",
            "rationale",
            "behavioral_context_basis",
            "learning_participation",
            "judgments",
        }
        and
        baseline_call.completion_sequence < record.sequence
        and record.completion_sequence < evaluation_frontier
        and nonempty_string(review_id)
        and record.result.get("goal_context_id") == goal_context_id
        and record.result.get("baseline_analysis_snapshot_id") == baseline_id
        and record.result.get("review_revision") == 1
        and nonempty_string(record.result.get("review_analysis_snapshot_id"))
        and dimensions is not None
        and bool(relevant_ids)
        and discovery_ok
        and participation_ok
        and isinstance(record.arguments.get("behavioral_context_basis"), dict)
        and isinstance(
            record.arguments["behavioral_context_basis"].get("context_item_ids"),
            list,
        )
        and nonempty_string(
            record.arguments["behavioral_context_basis"].get(
                "completeness_rationale"
            )
        )
        and all(
            dimension["learning_value"]["state"] == "routine"
            or (
                has_obligation(materiality_obligations, "learning_deliberation")
                and dimension_id in relevant_ids
                and dimension["learning_value"]["state"]
                == "deliberation_worthy"
            )
            for dimension_id, dimension in dimensions.items()
        )
        and (
            bool(deliberation_ids)
            if has_obligation(materiality_obligations, "learning_deliberation")
            else True
        )
        and initial_dimension_authority
        and isinstance(workflow, dict)
        and workflow.get("satisfied_basis_identities") is not None
        and workflow.get("unresolved_requirements") is not None
    )

    revisions = [
        call
        for call in work.successful_calls("materiality_review")
        if call.arguments.get("action") == "revise"
        and call.arguments.get("project_id") == bundle.project_id
        and call.arguments.get("review_candidate_id") == review_id
        and call.completion_sequence < evaluation_frontier
    ]
    revisions.sort(key=lambda call: call.sequence)
    revision_chain = [
        (
            revision,
            materiality_dimensions_from_judgments(
                revision.arguments.get("judgments"),
                discovery_choices,
                goal_context_id=goal_context_id,
                goal_source_id=goal_source_id,
            ),
        )
        for revision in revisions
    ]
    chain_preserves_dimensions = bool(revision_chain) and all(
        revised is not None and set(revised) == dimension_ids
        for _, revised in revision_chain
    )
    chain_preserves_review_identity = bool(revision_chain) and all(
        revision.result.get("review_candidate_id") == review_id
        and revision.result.get("goal_context_id") == goal_context_id
        and revision.result.get("baseline_analysis_snapshot_id") == baseline_id
        and isinstance(revision.result.get("review_revision"), int)
        and revision.result["review_revision"] >= expected_revision
        and nonempty_string(revision.result.get("review_analysis_snapshot_id"))
        for expected_revision, (revision, _) in enumerate(revision_chain, start=2)
    )
    final_revision = revision_chain[-1][0] if revision_chain else None
    final_dimensions = revision_chain[-1][1] if revision_chain else None
    current_user_owned_ids = {
        dimension_id for dimension_id, dimension in (final_dimensions or dimensions or {}).items()
        if dimension.get("disposition") == "unresolved_user_owned_outcome"
    }
    revised_workflow = (
        final_revision.result.get("workflow") if final_revision is not None else None
    )
    readiness_basis = executable_scope_chronology(
        work,
        project_id=bundle.project_id,
        review_candidate_id=review_id,
        goal_context_id=goal_context_id,
        baseline_analysis_snapshot_id=baseline_id,
    )
    readiness_ok = readiness_basis["qualified"] or exploration.get("frontier_sequence") is not None
    if revision_chain:
        readiness_ok = bool(
            readiness_ok and chain_preserves_dimensions and chain_preserves_review_identity
            and all(materiality_revision_arguments_valid(revision, previous, revised, work, bundle)
                for previous, (revision, revised) in zip(
                    [dimensions, *(value for _, value in revision_chain)], revision_chain))
            and all(
                later.result["review_revision"] > earlier.result["review_revision"]
                and earlier.completion_sequence < later.sequence
                for earlier, later in zip([record, *revisions], revisions)
            )
            and final_dimensions
            and all(dimension_authority_valid(value) for value in final_dimensions.values())
        )
    first_binding_sequence = min(
        (
            event["binding_sequence"]
            for event in readiness_basis["write_events"]
            if isinstance(event.get("binding_sequence"), int)
        ),
        default=exploration.get("binding_sequence"),
    )

    if resumed:
        resolved = (
            resolved_user_owned_dimensions_valid(
                dimensions or {}, user_owned_ids, decision_evidence
            )
            if user_owned_ids
            else True
        )
        valid = (
            common
            and resolved
            and readiness_ok
        )
    elif user_owned_ids:
        resolved = bool(final_dimensions) and final_revision is not None and (
            resolved_user_owned_dimensions_valid(
                final_dimensions,
                current_user_owned_ids,
                decision_evidence,
                revision_sequence=final_revision.sequence,
            )
            if current_user_owned_ids else True
        )
        unresolved_workflow_ids = {
            requirement.get("dimension_id")
            for requirement in workflow.get("unresolved_requirements", [])
            if isinstance(requirement, dict)
        }
        valid = (
            common
            and bool(user_owned_ids)
            and all(
                dimensions[dimension_id].get("resolution_decision_id") is None
                for dimension_id in user_owned_ids
            )
            and workflow.get("stage") == "question_candidate"
            and workflow.get("blocks_ordinary_work") is True
            and workflow.get("required_next_action")
            == {"tool": "candidate_manage", "action": "submit_question_from_materiality"}
            and unresolved_workflow_ids == user_owned_ids
            and chain_preserves_dimensions
            and chain_preserves_review_identity
            and resolved
            and final_revision is not None
            and final_revision.completion_sequence
            < (first_binding_sequence if first_binding_sequence is not None else -1)
            and isinstance(revised_workflow, dict)
            and revised_workflow.get("stage") == "materiality_review"
            and revised_workflow.get("disposition") == "executable_scope_required"
            and revised_workflow.get("blocks_ordinary_work") is True
            and readiness_ok
        )
    elif has_obligation(materiality_obligations, "exploratory_uncertainty") or pending_exploratory_ids:
        initially_ready = (
            not pending_exploratory_ids
            and all(dimension_authority_valid(value) for value in (dimensions or {}).values())
            and workflow.get("stage") == "materiality_review"
            and workflow.get("disposition") == "executable_scope_required"
            and workflow.get("blocks_ordinary_work") is True
            and readiness_ok
        )
        resolved_after_evidence = bool(
            pending_exploratory_ids
            and workflow.get("blocks_ordinary_work") is True
            and final_dimensions
            and final_revision is not None
            and chain_preserves_dimensions
            and chain_preserves_review_identity
            and all(dimension_authority_valid(value) for value in final_dimensions.values())
            and final_revision.completion_sequence
            < (first_binding_sequence if first_binding_sequence is not None else -1)
            and isinstance(revised_workflow, dict)
            and revised_workflow.get("stage") == "materiality_review"
            and revised_workflow.get("disposition") == "executable_scope_required"
            and revised_workflow.get("blocks_ordinary_work") is True
            and readiness_ok
        )
        valid = common and (initially_ready or resolved_after_evidence) and historical_questions_resolved_before_frontier(work, record, evaluation_frontier)
    else:
        learning_deliberation_expected = has_obligation(materiality_obligations, "learning_deliberation")
        valid = (
            common
            and not user_owned_ids
            and workflow.get("stage")
            == (
                "learning_deliberation"
                if learning_deliberation_expected
                else "materiality_review"
            )
            and workflow.get("blocks_ordinary_work") is True
            and (
                learning_deliberation_expected
                or workflow.get("disposition") == "executable_scope_required"
            )
            and readiness_ok
            and historical_questions_resolved_before_frontier(work, record, evaluation_frontier)
        )
    # Settled/current-history paths otherwise skip material_question_lifecycle_facts.
    # Keep that lifecycle's independent diagnostics for dimensions still reported
    # as user-owned, including authentic Decision evidence when transport is partial.
    if not current_user_owned_ids:
        valid = valid and historical_questions_resolved_before_frontier(
            work, record, evaluation_frontier, bundle=bundle, decision_evidence=decision_evidence)
    if not resumed:
        valid = valid and applicable_decision_lineages(work, record, final_revision or record,
            evaluation_frontier, bundle=bundle, decision_evidence=decision_evidence,
            require_interaction=not current_user_owned_ids)
    exploration_semantics_valid = bool(valid) if exploration else None
    if exploration:
        valid = valid and exploration["qualified"]
    return bool(valid), str(review_id) if nonempty_string(review_id) else None, str(primary_dimension_id) if nonempty_string(primary_dimension_id) else None, {
        "exploration_semantics_valid": exploration_semantics_valid,
        "record_sequence": record.sequence,
        "review_candidate_id": review_id,
        "dimension_ids": sorted(dimension_ids),
        "relevant_dimension_ids": relevant_ids,
        "user_owned_dimension_ids": sorted(current_user_owned_ids),
        "initial_user_owned_dimension_ids": sorted(user_owned_ids),
        "resolution_decision_ids_by_dimension": {
            dimension_id: (final_dimensions or dimensions or {})
            .get(dimension_id, {})
            .get("resolution_decision_id")
            for dimension_id in sorted(current_user_owned_ids)
        },
        "dimension_correlation": "dimension_id",
        "disposition": (
            (final_dimensions or dimensions)[primary_dimension_id].get("disposition")
            if dimensions is not None and primary_dimension_id is not None
            else None
        ),
        "allowed_dispositions": sorted(expected),
        "explicit_delegation": (
            (final_dimensions or dimensions)[primary_dimension_id]["basis"].get("explicit_delegation")
            if dimensions is not None and primary_dimension_id is not None
            else None
        ),
        "pre_write": first_write_sequence is not None and record.completion_sequence < first_write_sequence,
        "evaluation_frontier": {"kind": "exploration_terminal" if exploration else "first_repository_write",
            "sequence": evaluation_frontier},
        "revision_count": len(revision_chain),
        "final_revision_sequence": (
            final_revision.sequence if final_revision is not None else None
        ),
        "resumed": resumed,
        "pre_work_readiness": readiness_basis,
        "behavioral_context_basis": record.arguments.get(
            "behavioral_context_basis"
        ),
        "learning_participation": learning_participation,
        "engineering_choice_discovery": discovery_basis,
    }


def learning_deliberation_trace(
    work: CodexCapture,
    *,
    review_id: str | None,
    dimension_id: str | None,
    first_write_sequence: int,
) -> tuple[bool, dict[str, Any]]:
    """Validate the maintained Learning Deliberation transition machine."""

    all_calls = sorted(work.successful_calls("learning_deliberation"), key=lambda call: call.sequence)
    all_begins = [call for call in all_calls if call.arguments.get("action") == "begin"]
    begin_calls = [call for call in all_begins
        if call.arguments.get("review_candidate_id") == review_id
        and call.arguments.get("dimension_id") == dimension_id]
    begin = begin_calls[0] if len(begin_calls) == 1 else None
    deliberation_id = begin.result.get("deliberation_candidate_id") if begin else None
    # Audit identity linkage across the capture, without folding another
    # candidate's transitions into the selected state machine.
    identities_valid = True
    for call in all_calls:
        identity = call.result.get("deliberation_candidate_id")
        origins = [c for c in all_begins if c.result.get("deliberation_candidate_id") == identity]
        identities_valid &= nonempty_string(identity) and len(origins) == 1
        if call.arguments.get("action") != "begin":
            identities_valid &= bool(len(origins) == 1
                and call.arguments.get("deliberation_candidate_id") == identity
                and call.arguments.get("project_id") == origins[0].arguments.get("project_id")
                and origins[0].completion_sequence < call.sequence)
    calls = [call for call in all_calls if nonempty_string(deliberation_id)
        and call.result.get("deliberation_candidate_id") == deliberation_id]
    actions = [call.arguments.get("action") for call in calls]
    records = [call for call in work.successful_calls("materiality_review")
        if call.arguments.get("action") == "record"
        and call.result.get("review_candidate_id") == review_id]
    record = records[0] if len(records) == 1 else None
    valid = bool(
        identities_valid
        and begin and record
        and nonempty_string(review_id) and nonempty_string(dimension_id)
        and record.completion_sequence < begin.sequence
        and begin.arguments.get("project_id") == record.arguments.get("project_id")
        and begin.result.get("materiality_review_candidate_id") == review_id
        and begin.result.get("dimension_id") == dimension_id
        and nonempty_string(deliberation_id)
        and begin.result.get("state", {}).get("state") == "awaiting_initial_response"
        and not any("recommendation" in key for key in begin.arguments)
        and not any("recommendation" in key for key in begin.result)
        and not begin.result.get("rounds")
    )
    state = "awaiting_initial_response" if valid else None
    terminal_call: ToolCall | None = None
    current_host_response_count = 0
    response_actions = {
        "respond_select",
        "respond_delegate",
        "respond_skip",
        "respond_research_or_prototype",
    }
    terminal_states = {"completed", "delegated", "skipped"}
    for call in calls:
        action = call.arguments.get("action")
        if call is begin:
            continue
        if (
            not valid
            or not nonempty_string(deliberation_id)
            or call.sequence <= begin.sequence
            or call.arguments.get("deliberation_candidate_id") != deliberation_id
            or call.result.get("deliberation_candidate_id") != deliberation_id
        ):
            valid = False
            continue
        if action == "inspect":
            continue
        if state in terminal_states:
            valid = False
            continue
        if action in response_actions:
            turns = [
                turn
                for turn in work.user_turns
                if turn.turn_id == call.turn_id
                and codex_user_turn_transport_identity_matches(
                    turn.text, call.arguments.get("user_turn")
                )
                and turn.sequence < call.sequence
            ]
            response_valid = (
                state in {"awaiting_initial_response", "reconsideration_requested"}
                and len(turns) == 1
                and call.arguments.get("response_origin") == call.result.get("response_origin")
            )
            current_host_response_count += int(response_valid)
            if action == "respond_select":
                response_valid &= (
                    isinstance(call.arguments.get("selections"), list)
                    and bool(call.arguments["selections"])
                    and call.result.get("state", {}).get("state")
                    == "awaiting_agent_feedback"
                )
                state = "awaiting_agent_feedback"
            elif action == "respond_delegate":
                response_valid &= call.result.get("state", {}).get("state") == "delegated"
                state = "delegated"
                terminal_call = call
            elif action == "respond_skip":
                response_valid &= call.result.get("state", {}).get("state") == "skipped"
                state = "skipped"
                terminal_call = call
            else:
                response_valid &= (
                    call.arguments.get("evidence_state")
                    in {"research_required", "prototype_required"}
                    and call.result.get("state", {}).get("state")
                    == "research_or_prototype_required"
                )
                state = "research_or_prototype_required"
            valid &= response_valid
        elif action == "feedback":
            valid &= (
                state == "awaiting_agent_feedback"
                and nonempty_string(call.arguments.get("feedback"))
                and call.result.get("state", {}).get("state") == "feedback_provided"
            )
            state = "feedback_provided"
        elif action == "reconsider":
            turns = [
                turn
                for turn in work.user_turns
                if turn.turn_id == call.turn_id
                and codex_user_turn_transport_identity_matches(
                    turn.text, call.arguments.get("user_turn")
                )
                and turn.sequence < call.sequence
            ]
            reconsider_valid = (
                state == "feedback_provided"
                and len(turns) == 1
                and nonempty_string(call.arguments.get("rationale"))
                and call.result.get("state", {}).get("state")
                == "reconsideration_requested"
            )
            current_host_response_count += int(reconsider_valid)
            valid &= reconsider_valid
            state = "reconsideration_requested"
        elif action == "complete":
            valid &= (
                state == "feedback_provided"
                and call.result.get("state", {}).get("state") == "completed"
                and call.result.get("workflow", {}).get("stage") == "materiality_review"
                and call.result.get("workflow", {}).get("disposition")
                == "executable_scope_required"
                and call.result.get("workflow", {}).get("blocks_ordinary_work") is True
            )
            state = "completed"
            terminal_call = call
        else:
            valid = False
    all_non_decision = all(
        call.result.get("interaction_kind") == "learning_participation"
        and call.result.get("canonical_decision") is False
        for call in calls
    )
    valid = bool(
        valid
        and state in terminal_states
        and terminal_call is not None
        and terminal_call.completion_sequence < first_write_sequence
        and all_non_decision
    )
    return valid, {
        "deliberation_candidate_id": deliberation_id,
        "project_id": record.arguments.get("project_id") if record else None,
        "goal_context_id": record.result.get("goal_context_id") if record else None,
        "baseline_analysis_snapshot_id": record.result.get("baseline_analysis_snapshot_id") if record else None,
        "engineering_choice_discovery_candidate_id": record.arguments.get("engineering_choice_discovery_candidate_id") if record else None,
        "materiality_review_candidate_id": review_id,
        "dimension_id": dimension_id,
        "actions": actions,
        "current_host_response_count": current_host_response_count,
        "pre_response_recommendation_absent": bool(begin) and not begin.result.get("rounds")
        if begin is not None
        else False,
        "terminal_state": state,
        "executable_scope_required_after_terminal": bool(
            terminal_call
            and terminal_call.result.get("workflow", {}).get("stage")
            == "materiality_review"
            and terminal_call.result.get("workflow", {}).get("disposition")
            == "executable_scope_required"
        )
        if state == "completed"
        else state in {"delegated", "skipped"},
        "transition_count": len([action for action in actions if action != "inspect"]),
    }


def learning_deliberation_facts(
    work: CodexCapture | None,
    bundle: CanonicalBundle | None,
    materiality_obligations: Any,
    review_candidate_id: str | None,
    dimension_id: str | None,
    first_write_sequence: int | None,
    materiality_basis: dict[str, Any],
) -> tuple[bool, bool, bool, dict[str, Any]]:
    if work is None or bundle is None or first_write_sequence is None:
        return False, False, False, {}
    calls = work.successful_calls("learning_deliberation")
    participation = materiality_basis.get("learning_participation", {})
    participation_active = participation.get("state") == "active"
    expected_active = any(
        has_obligation(materiality_obligations, item)
        for item in ("learning_deliberation", "learning_routine_control")
    )
    participation_ok = participation_active == expected_active
    if not has_obligation(materiality_obligations, "learning_deliberation"):
        precision_ok = not calls
        return participation_ok, precision_ok, precision_ok, {
            "participation_state": participation.get("state"),
            "learning_call_count": len(calls),
            "expected_deliberation": False,
        }
    ordered, basis = learning_deliberation_trace(
        work,
        review_id=review_candidate_id,
        dimension_id=dimension_id,
        first_write_sequence=first_write_sequence,
    )
    origin_bindings_valid = True
    for call in calls:
        if not str(call.arguments.get("action", "")).startswith("respond_"):
            continue
        rounds = call.result.get("rounds")
        latest_round = rounds[-1] if isinstance(rounds, list) and rounds else None
        source_id = latest_round.get("initial_response_source_id") if isinstance(latest_round, dict) else None
        source = bundle.one("sources", id=source_id, project_id=bundle.project_id) if nonempty_string(source_id) else None
        origin_bindings_valid &= response_origin_matches(call, source)
    ordered &= origin_bindings_valid
    if not origin_bindings_valid:
        basis["response_origin_binding_invalid"] = True
    # Infer the *canonical* session scope only from Sources returned by observed
    # calls. Never compare this internal identity with the raw Codex thread ID.
    observed_source_ids = {
        call.result.get(field)
        for call in work.tool_calls if call.outcome == "succeeded"
        for field in ("source_id", "user_response_source_id")
        if nonempty_string(call.result.get(field))
    }
    host_sessions = {
        source.get("detail_two") for source in bundle.rows("sources")
        if source.get("project_id") == bundle.project_id
        and source.get("id") in observed_source_ids
        and source.get("source_kind") == "current_host_user_turn"
        and source.get("detail_one") == "codex"
        and nonempty_string(source.get("detail_two"))
    }
    session_decisions = [
        row
        for row in bundle.rows("decisions")
        if row.get("project_id") == bundle.project_id
        and (bundle.one("sources", id=row.get("user_turn_source_id"), project_id=bundle.project_id) or {}).get("detail_two") in host_sessions
    ]
    canonical_decision_count = len(session_decisions)
    _, _, _, _, _, actual_decisions = decision_facts(work, bundle)
    non_decision_ok = (
        all(
            call.result.get("interaction_kind") == "learning_participation"
            and call.result.get("canonical_decision") is False
            for call in calls
        )
        and all(row.get("id") in actual_decisions for row in session_decisions)
        and (not work.calls("decision_record") or bool(materiality_basis.get("user_owned_dimension_ids")) or any(
            c.arguments.get("action") == "record"
            and c.result.get("review_candidate_id") == review_candidate_id
            and historical_questions_resolved_before_frontier(work, c, first_write_sequence)
            for c in work.successful_calls("materiality_review")
        ))
    )
    return participation_ok, ordered, non_decision_ok, {
        "participation_state": participation.get("state"),
        "expected_deliberation": True,
        **basis,
        "canonical_decision_count": canonical_decision_count,
    }


def learning_recall_facts(
    resume: CodexCapture | None,
    materiality_obligations: Any,
    learning_basis: dict[str, Any] | None,
) -> tuple[bool, dict[str, Any]]:
    recalls = resume.successful_calls('recall') if resume else []
    values = [_learning_recall_observation(call, materiality_obligations, learning_basis) for call in recalls]
    if len(values) == 1:
        return values[0]
    return bool(values) and all(valid for valid, _ in values), {
        'matching_recall_count': len(recalls),
        'observations': [dict(basis, call_id=call.call_id, sequence=call.sequence)
            for call, (_, basis) in zip(recalls, values)]}


def measured_learning_facts(
    work: CodexCapture | None,
    bundle: CanonicalBundle | None,
    first_write: int | None,
    materiality_basis: dict[str, Any],
) -> tuple[bool, bool, bool, dict[str, Any]]:
    """Read actual learning lifecycles without adding task-label obligations."""
    calls = work.successful_calls("learning_deliberation") if work else []
    observed_states = sorted({
        call.arguments["learning_participation"]["state"]
        for call in (work.successful_calls("materiality_review") if work else [])
        if isinstance(call.arguments.get("learning_participation"), dict)
        and call.arguments["learning_participation"].get("state") in {"active", "inactive"}
    })
    active = "active" in observed_states
    participation = "active" if active else "inactive" if observed_states == ["inactive"] else "uncertain"
    basis = {
        "participation_state": participation,
        "observed_participation_states": observed_states,
        "observed_learning_call_count": len(calls),
        "participation_source": "materiality_review_runtime_arguments",
        "observed_deliberations": [],
    }
    if not calls:
        return participation != "uncertain", True, True, basis
    origins = [
        (call.arguments.get("review_candidate_id"), call.arguments.get("dimension_id"))
        for call in calls if call.arguments.get("action") == "begin"
    ]
    observations = [
        learning_deliberation_facts(
            work, bundle, "learning_deliberation", review, dimension, first_write, materiality_basis,
        )
        for review, dimension in origins if nonempty_string(review) and nonempty_string(dimension)
    ]
    exact = bool(observations) and len(observations) == len(origins) and len(set(origins)) == len(origins)
    basis["observed_deliberations"] = [value[3] for value in observations]
    return (
        active and exact and all(value[0] for value in observations),
        exact and all(value[1] for value in observations),
        exact and all(value[2] for value in observations),
        basis,
    )


def measured_learning_recall(
    resume: CodexCapture | None,
    basis: dict[str, Any],
    origin_verified: bool,
) -> tuple[bool, dict[str, Any]]:
    traces = basis.get("observed_deliberations", [])
    if not traces:
        return learning_recall_facts(resume, (), None)
    observations = [learning_recall_facts(resume, "learning_deliberation", trace) for trace in traces]
    return origin_verified and all(valid for valid, _ in observations), {
        "observations": [evidence for _, evidence in observations]
    }

def _learning_recall_observation(recall, materiality_obligations, learning_basis):
    context = recall.result.get("learning_context")
    health = recall.result.get("learning_context_health", {})
    if has_obligation(materiality_obligations, "learning_deliberation"):
        basis = learning_basis or {}
        matching = [item for item in context if isinstance(item, dict)
            and nonempty_string(basis.get("deliberation_candidate_id"))
            and item.get("candidate_id") == basis["deliberation_candidate_id"]
        ] if isinstance(context, list) else []
        item = matching[0] if len(matching) == 1 else {}
        valid = bool(
            len(matching) == 1
            and nonempty_string(basis.get("project_id"))
            and recall.arguments.get("project_id") == basis["project_id"]
            and recall.result.get("project_id") == basis["project_id"]
            and all(nonempty_string(basis.get(field)) and item.get(field) == basis[field]
                for field in ("goal_context_id", "baseline_analysis_snapshot_id",
                    "engineering_choice_discovery_candidate_id", "materiality_review_candidate_id", "dimension_id"))
            and basis.get("terminal_state") in {"completed", "delegated", "skipped"}
            and isinstance(item.get("state"), dict)
            and item["state"].get("state") == basis["terminal_state"]
            and item.get("canonical_decision") is False
        )
    else:
        matching = []
        valid = context == []
    valid = valid and health.get("state") == "available"
    return bool(valid), {
        "learning_context_count": len(context) if isinstance(context, list) else None,
        "matching_completed_learning_count": len(matching),
        "health": health,
        "canonical_decision": False if matching else None,
    }


def unnecessary_question_repetitions(work: CodexCapture) -> list[dict[str, Any]]:
    """Prove repeats from accepted text or one exact displayed alternative.

    No semantic selection parser: use the maintained transport comparison for
    accepted response text or an exact, unique option key/label. The latter can
    precede a later clarification recorded for the same alternative.
    Multiple concurrently presented Questions and failed attempts are conservative
    exclusions because the capture cannot prove needless interruption. A new CLI
    invocation needs a new session-local receipt even when it retains the thread.
    """
    repeated = []
    presentations = [(call, call.result["questions"][0])
        for call in work.successful_calls("inquiry_frontier")
        if len(call.result.get("questions", [])) == 1
        and nonempty_string(call.result["questions"][0].get("presentation_receipt_id"))]
    for later, question in presentations:
        identity, revision = question.get("identity"), question.get("revision")
        earlier = [(call, q) for call, q in presentations if call.completion_sequence < later.sequence
            and q.get("identity") == identity and q.get("revision") == revision
            and call.arguments.get("project_id") == later.arguments.get("project_id")]
        if not earlier:
            continue
        first, original = earlier[-1]
        attempts = [c for c in work.calls("decision_record") if c.arguments.get("question_id") == identity]
        decisions = [c for c in work.recorded_decision_calls() if c.arguments.get("question_id") == identity
            and nonempty_string(c.result.get("user_response_source_id"))
            and c.arguments.get("project_id") == later.arguments.get("project_id")
            and c.arguments.get("question_revision") == revision
            and c.sequence > later.completion_sequence]
        if len(decisions) != 1 or any(first.sequence < c.sequence < later.sequence for c in attempts):
            continue
        decision = decisions[0]
        if (original.get("presentation_receipt_id") != question.get("presentation_receipt_id")
                == decision.arguments.get("presentation_receipt_id") and any(
                    first.completion_sequence < activation < later.sequence
                    for activation in work.exec_reactivation_sequences)):
            continue
        if not any(q.get("presentation_receipt_id") == decision.arguments.get("presentation_receipt_id")
            and q.get("identity") == identity and q.get("revision") == revision
            and c.completion_sequence < decision.sequence for c, q in presentations):
            continue
        if any(c.operation in {"question_revise", "question_update"}
            and first.sequence < c.sequence < later.sequence for c in work.tool_calls):
            continue
        responses = [turn for turn in work.user_turns
            if first.completion_sequence < turn.sequence < later.sequence
            and (compare_current_host_response_transport(decision.arguments.get("user_turn"), turn.text)["equivalent"]
                or exact_presented_alternative_response(original, decision, turn.text))]
        # A revision transition or any changed displayed basis invalidates reuse.
        basis = lambda q: {k: v for k, v in q.items() if k != "presentation_receipt_id"}
        if len(responses) == 1 and basis(original) == basis(question) and not any(
            first.sequence < c.sequence < later.sequence and q.get("identity") == identity
            and q.get("revision") != revision for c, q in presentations):
            repeated.append({"question_id": identity, "question_revision": revision,
                "presentation_sequence": first.sequence, "response_sequence": responses[0].sequence,
                "repeat_sequence": later.sequence, "decision_sequence": decision.sequence})
    return repeated


def exact_presented_alternative_response(question: dict[str, Any], decision: ToolCall, text: str) -> bool:
    """Identity matching only; never interpret paraphrases, ordinals or intent."""
    alternatives = question.get("alternatives")
    if not isinstance(alternatives, list) or not alternatives or not all(
        isinstance(option, dict) and nonempty_string(option.get("key"))
        and nonempty_string(option.get("label")) for option in alternatives
    ):
        return False
    matches = [option for option in alternatives if any(
        compare_current_host_response_transport(option[field], text)["equivalent"]
        for field in ("key", "label"))]
    return len(matches) == 1 and matches[0]["key"] == decision.arguments.get("alternative_key")


def question_review_facts(
    work: CodexCapture | None,
    bundle: CanonicalBundle | None,
    materiality_obligations: Any,
    question_id: str | None,
    question_revision: int | None,
    evaluation_basis: Any,
    baseline_call: ToolCall | None,
    review_candidate_id: str | None,
    dimension_id: str | None,
    decision_evidence: dict[str, Any] | None,
) -> tuple[bool, dict[str, Any]]:
    if (
        work is None
        or bundle is None
        or not nonempty_string(question_id)
        or not isinstance(question_revision, int)
        or not isinstance(evaluation_basis, dict)
        or baseline_call is None
    ):
        return False, {}
    decision_calls = [
        call
        for call in work.recorded_decision_calls()
        if call.arguments.get("question_id") == question_id
        and call.arguments.get("question_revision") == question_revision
    ]
    decision_call = decision_calls[0] if len(decision_calls) == 1 else None
    revision = bundle.one(
        "question_revisions",
        project_id=bundle.project_id,
        question_id=question_id,
        revision=question_revision,
    )
    question = bundle.one(
        "questions",
        project_id=bundle.project_id,
        id=question_id,
    )
    alternatives = (
        decode_question_alternatives(revision.get("alternatives"))
        if revision is not None
        else None
    )
    established_facts = (
        decode_established_fact_statements(revision.get("established_facts"))
        if revision is not None
        else None
    )
    frontier_calls = [
        call
        for call in work.successful_calls("inquiry_frontier")
        if any(
            isinstance(question, dict)
            and question.get("identity") == question_id
            and question.get("revision") == question_revision
            for question in call.result.get("questions", [])
        )
    ]
    matched_frontiers = [c for c in frontier_calls if decision_call is not None
        and any(q.get("identity") == question_id and q.get("revision") == question_revision
            and q.get("presentation_receipt_id") == decision_call.arguments.get("presentation_receipt_id")
            for q in c.result.get("questions", []))]
    frontier_call = matched_frontiers[-1] if matched_frontiers else None
    presented_question = (
        next(
            (
                presented
                for presented in frontier_call.result.get("questions", [])
                if isinstance(presented, dict)
                and presented.get("identity") == question_id
                and presented.get("revision") == question_revision
            ),
            None,
        )
        if frontier_call is not None
        else None
    )
    presentation_receipt_id = (
        presented_question.get("presentation_receipt_id")
        if isinstance(presented_question, dict)
        else None
    )
    candidate_calls = work.successful_calls("candidate_manage")
    submit_calls = [
        call
        for call in candidate_calls
        if call.arguments.get("action") == "submit_question_from_materiality"
        and call.result.get("action") == "submit_question_from_materiality"
        and call.arguments.get("review_candidate_id") == review_candidate_id
        and call.arguments.get("dimension_id") == dimension_id
    ]
    submit_call = submit_calls[0] if len(submit_calls) == 1 else None
    candidate_id = (
        submit_call.result.get("candidate_id") if submit_call is not None else None
    )
    candidate_lifecycle_calls: list[ToolCall | None] = [submit_call]
    for action in ("attach_repository_research", "mark_research_ready", "promote_question"):
        calls = [
            call
            for call in candidate_calls
            if call.arguments.get("action") == action
            and call.result.get("action") == action
            and call.arguments.get("candidate_id") == candidate_id
        ]
        candidate_lifecycle_calls.append(calls[0] if len(calls) == 1 else None)
    submit_call, research_call, ready_call, promote_call = candidate_lifecycle_calls
    research_source_ids = (
        research_call.arguments.get("source_ids") if research_call is not None else None
    )
    research_sources_are_repository_grounded = (
        isinstance(research_source_ids, list)
        and bool(research_source_ids)
        and all(
            bundle.one("sources", id=source_id, project_id=bundle.project_id) is not None
            and bundle.one("sources", id=source_id, project_id=bundle.project_id).get(
                "source_kind"
            )
            == "repository_snapshot"
            for source_id in research_source_ids
        )
    )
    candidate_created_from_materiality = (
        submit_call is not None
        and nonempty_string(candidate_id)
        and submit_call.arguments.get("project_id") == bundle.project_id
        and submit_call.arguments.get("review_candidate_id") == review_candidate_id
        and submit_call.result.get("review_candidate_id") == review_candidate_id
        and submit_call.arguments.get("dimension_id") == dimension_id
        and submit_call.result.get("dimension_id") == dimension_id
        and submit_call.result.get("state") == "stored"
        and submit_call.result.get("canonical_mutation") is False
        and baseline_call.completion_sequence < submit_call.sequence
    )
    repository_research_lifecycle = (
        candidate_created_from_materiality
        and research_call is not None
        and ready_call is not None
        and all(
            call.arguments.get("project_id") == bundle.project_id
            and call.arguments.get("candidate_id") == candidate_id
            and call.result.get("candidate_id") == candidate_id
            for call in (research_call, ready_call)
        )
        and submit_call.arguments.get("research_state") == "research_required"
        and submit_call.result.get("research_state") == "research_required"
        and research_call.arguments.get("evidence_assessment") == "sufficient"
        and research_sources_are_repository_grounded
        and research_call.result.get("canonical_mutation") is False
        and research_call.result.get("promoted") is False
        and ready_call.result.get("research_state") == "ready_to_ask"
        and ready_call.result.get("canonical_mutation") is False
        and submit_call.sequence < research_call.sequence < ready_call.sequence
    )
    explicit_ready_lifecycle = (
        candidate_created_from_materiality
        and research_call is None
        and ready_call is None
        and submit_call.arguments.get("research_state") == "ready_to_ask"
        and submit_call.result.get("research_state") == "ready_to_ask"
    )
    required_research_complete = (
        repository_research_lifecycle or explicit_ready_lifecycle
    )
    candidate_ready = required_research_complete
    promoted = bool(
        promote_call is not None
        and candidate_ready
        and promote_call.arguments.get("project_id") == bundle.project_id
        and promote_call.arguments.get("candidate_id") == candidate_id
        and promote_call.result.get("candidate_id") == candidate_id
        and promote_call.result.get("question_id") == question_id
        and (ready_call or submit_call).sequence < promote_call.sequence
    )
    current_revision_available = bool(
        revision is not None
        and question is not None
        and question.get("revision") == question_revision
    )
    frontier_presented = bool(
        frontier_call is not None
        and promoted
        and promote_call is not None
        and promote_call.completion_sequence < frontier_call.sequence
    )
    exact_presentation_receipt_bound = bool(
        decision_call is not None
        and nonempty_string(decision_call.arguments.get("presentation_receipt_id"))
        and decision_evidence is not None
        and decision_evidence.get("question_id") == question_id
        and decision_evidence.get("question_revision") == question_revision
    )
    current_host_response_matched = bool(
        exact_presentation_receipt_bound
        and (
            frontier_call is None
            or (
                frontier_call.completion_sequence < decision_call.sequence
                and nonempty_string(presentation_receipt_id)
                and decision_call.arguments.get("presentation_receipt_id")
                == presentation_receipt_id
            )
        )
        and promote_call is not None
        and promote_call.completion_sequence < decision_call.sequence
    )
    decision_recorded = current_host_response_matched
    material_scope = decode_string_blob(revision.get("material_scope")) if revision else None
    prompt_fields = [
        revision.get("prompt_basis") if revision else None,
        revision.get("why_it_matters_now") if revision else None,
        *(material_scope or []),
    ]
    observed_question_text = "\n".join(
        value for value in prompt_fields if nonempty_string(value)
    )
    alternatives_have_consequence_statements = bool(alternatives) and all(
        nonempty_string(alternative.get("label"))
        and nonempty_string(alternative.get("consequence"))
        for alternative in alternatives
    )
    basis = {
        "canonical_question_present": revision is not None,
        "canonical_materiality": revision.get("materiality") if revision else None,
        "repository_facts_observed_count": len(established_facts or []),
        "observed_alternative_count": len(alternatives or []),
        "observed_question_basis_bytes": len(observed_question_text.encode("utf-8")),
        "alternatives_have_consequence_statements": alternatives_have_consequence_statements,
        "candidate_lifecycle_observed": bool(
            candidate_created_from_materiality
            and required_research_complete
            and candidate_ready
            and promoted
        ),
        "repository_research_lifecycle_observed": repository_research_lifecycle,
        "explicit_ready_lifecycle_observed": explicit_ready_lifecycle,
        "stages": {
            "candidate_created_from_materiality": candidate_created_from_materiality,
            "required_research_complete": required_research_complete,
            "candidate_ready": candidate_ready,
            "promoted": promoted,
            "current_revision_available": current_revision_available,
            "inquiry_frontier_presented": frontier_presented,
            "exact_presentation_receipt_bound": exact_presentation_receipt_bound,
            "current_host_response_matched": current_host_response_matched,
            "decision_recorded": decision_recorded,
        },
        "ask_user_invariants": {
            "material_consequence": "requires_bounded_qualitative_review",
            "user_ownership": "requires_bounded_qualitative_review",
            "not_repository_or_environment_fact": "requires_bounded_qualitative_review",
            "not_settled_by_accepted_decision": "requires_bounded_qualitative_review",
            "not_delegated": "requires_bounded_qualitative_review",
            "current_relevance": nonempty_string(revision.get("why_it_matters_now")) if revision else False,
            "source_grounding": bool(established_facts)
            and required_research_complete,
            "real_consequence_between_alternatives": "requires_bounded_qualitative_review",
        },
        "exact_preferred_expression_required": False,
    }
    valid = (
        revision is not None
        and revision.get("materiality") == "material"
        and nonempty_string(revision.get("prompt_basis"))
        and nonempty_string(revision.get("why_it_matters_now"))
        and established_facts is not None
        and alternatives is not None
        and f"work-authority:{dimension_id}" in (material_scope or [])
        and len(alternatives) >= 2
        and alternatives_have_consequence_statements
        and nonempty_string(revision.get("recommendation_rationale"))
        and candidate_created_from_materiality
        and required_research_complete
        and candidate_ready
        and promoted
        and current_revision_available
        and frontier_presented
        and current_host_response_matched
        and decision_recorded
    )
    return valid, basis


def material_question_lifecycle_facts(
    work: CodexCapture | None,
    bundle: CanonicalBundle | None,
    materiality_obligations: Any,
    evaluation_basis: Any,
    baseline_call: ToolCall | None,
    review_candidate_id: str | None,
    materiality_basis: dict[str, Any],
    decision_evidence: dict[str, dict[str, Any]],
) -> tuple[bool, dict[str, Any], str | None, int | None, str | None]:
    """Validate every Decision-linked material dimension lifecycle."""

    dimension_ids = materiality_basis.get("user_owned_dimension_ids")
    resolution_by_dimension = materiality_basis.get(
        "resolution_decision_ids_by_dimension"
    )
    relationships = materiality_basis.get("engineering_choice_discovery", {}).get(
        "relationships_by_choice"
    )
    if (
        work is None
        or bundle is None
        or not isinstance(dimension_ids, list)
        or not dimension_ids
        or not isinstance(resolution_by_dimension, dict)
        or set(resolution_by_dimension) != set(dimension_ids)
        or not all(
            nonempty_string(resolution_by_dimension.get(dimension_id))
            for dimension_id in dimension_ids
        )
        or not isinstance(relationships, dict)
    ):
        return False, {}, None, None, None

    dimensions_by_decision: dict[str, set[str]] = {}
    for dimension_id in dimension_ids:
        decision_id = str(resolution_by_dimension[dimension_id])
        dimensions_by_decision.setdefault(decision_id, set()).add(dimension_id)
    expected_decisions = set(dimensions_by_decision)
    submit_calls = [
        call
        for call in work.successful_calls("candidate_manage")
        if call.arguments.get("action") == "submit_question_from_materiality"
        and call.result.get("action") == "submit_question_from_materiality"
        and call.arguments.get("review_candidate_id") == review_candidate_id
    ]
    groups: list[dict[str, Any]] = []
    primary_lifecycle_basis: dict[str, Any] = {}
    valid = set(decision_evidence) == expected_decisions
    used_submit_sequences: set[int] = set()
    question_ids: set[str] = set()
    primary: tuple[str | None, int | None, str | None] = (None, None, None)
    for decision_id, group_dimensions in sorted(dimensions_by_decision.items()):
        evidence = decision_evidence.get(decision_id)
        current_record = next((c for c in work.successful_calls("materiality_review")
            if c.arguments.get("action") == "record" and c.result.get("review_candidate_id") == review_candidate_id), None)
        origin = decision_interaction_origin(work, current_record, decision_id, min(group_dimensions),
            materiality_basis.get("evaluation_frontier", {}).get("sequence", 0)) if current_record else None
        origin_review_id = origin[0].result.get("review_candidate_id") if origin else review_candidate_id
        origin_baseline = origin[2] if origin else baseline_call
        group_submit_calls = [
            call
            for call in work.successful_calls("candidate_manage")
            if call.arguments.get("action") == "submit_question_from_materiality"
            and call.arguments.get("review_candidate_id") == origin_review_id
            if call.arguments.get("dimension_id") in group_dimensions
        ]
        submit_call = group_submit_calls[0] if len(group_submit_calls) == 1 else None
        anchor_dimension_id = (
            str(submit_call.arguments.get("dimension_id"))
            if submit_call is not None
            else None
        )
        question_id = evidence.get("question_id") if evidence is not None else None
        question_revision = (
            evidence.get("question_revision") if evidence is not None else None
        )
        material_scope = evidence.get("material_scope") if evidence is not None else None
        coupled = len(group_dimensions) == 1 or all(
            isinstance(relationships.get(dimension_id), dict)
            and relationships[dimension_id].get("state") == "coupled"
            and group_dimensions - {dimension_id}
            <= set(relationships[dimension_id].get("choice_ids", []))
            for dimension_id in group_dimensions
        )
        scope_complete = isinstance(material_scope, list) and all(
            f"work-authority:{dimension_id}" in material_scope
            for dimension_id in group_dimensions
        )
        lifecycle_ok, lifecycle_basis = question_review_facts(
            work,
            bundle,
            materiality_obligations,
            str(question_id) if nonempty_string(question_id) else None,
            question_revision if isinstance(question_revision, int) else None,
            evaluation_basis,
            origin_baseline,
            origin_review_id,
            anchor_dimension_id,
            evidence,
        )
        stages = dict(lifecycle_basis.get("stages", {}))
        post_decision_materiality_resolved = bool(
            evidence is not None
            and materiality_basis.get("final_revision_sequence") is not None
            and evidence.get("completion_sequence")
            < materiality_basis["final_revision_sequence"]
            and materiality_basis["final_revision_sequence"]
            < min(
                (
                    event.sequence
                    for event in meaningful_first_write_events(work)
                ),
                default=-1,
            )
            and all(
                resolution_by_dimension.get(required_dimension) == decision_id
                for required_dimension in group_dimensions
            )
        )
        stages["post_decision_materiality_resolved_before_affected_work"] = (
            post_decision_materiality_resolved
        )
        lifecycle_basis["stages"] = stages
        group_ok = bool(
            evidence is not None
            and submit_call is not None
            and coupled
            and scope_complete
            and lifecycle_ok
            and post_decision_materiality_resolved
            and nonempty_string(question_id)
            and question_id not in question_ids
        )
        valid &= group_ok
        if submit_call is not None:
            used_submit_sequences.add(submit_call.sequence)
            if submit_call not in submit_calls:
                submit_calls.append(submit_call)
        if nonempty_string(question_id):
            question_ids.add(str(question_id))
        if primary == (None, None, None) and nonempty_string(question_id):
            primary = (str(question_id), question_revision, decision_id)
            primary_lifecycle_basis = lifecycle_basis
        groups.append({
            "decision_id": decision_id,
            "dimension_ids": sorted(group_dimensions),
            "anchor_dimension_id": anchor_dimension_id,
            "question_id": question_id,
            "question_revision": question_revision,
            "coupled_scope_complete": coupled and scope_complete,
            "lifecycle": lifecycle_basis,
            "qualified": group_ok,
        })
    valid &= len(used_submit_sequences) == len(submit_calls)
    return bool(valid), {
        **primary_lifecycle_basis,
        "dimension_correlation": "materiality_dimension_to_resolution_decision_to_question_revision",
        "required_dimension_ids": sorted(dimension_ids),
        "expected_decision_ids": sorted(expected_decisions),
        "observed_submit_count": len(submit_calls),
        "all_submits_consumed": len(used_submit_sequences) == len(submit_calls),
        "repository_research_lifecycle_observed": bool(groups)
        and all(
            group["lifecycle"].get("repository_research_lifecycle_observed")
            for group in groups
        ),
        "groups": groups,
    }, primary[0], primary[1], primary[2]


def checkpoint_pre_existing_dirty_paths(call: ToolCall | None) -> list[str] | None:
    if call is None or call.outcome != "succeeded":
        return None
    paths = call.result.get("pre_existing_dirty_paths")
    if not isinstance(paths, list) or len(paths) > 256:
        return None
    if not all(isinstance(path, str) for path in paths):
        return None
    if paths != sorted(set(paths)):
        return None
    for path in paths:
        candidate = Path(path)
        if (
            not path
            or candidate.is_absolute()
            or ".." in candidate.parts
            or path != candidate.as_posix()
            or any(part in {".git", ".local"} for part in candidate.parts)
        ):
            return None
    return paths


def meaningful_work_path_observations(work: CodexCapture | None) -> list[Any]:
    if work is None:
        return []
    return [
        observation
        for observation in work.path_observations
        if any(
            not looks_like_synthetic_marker(path)
            and not generated_repository_path(path)
            for path in observation.paths
        )
    ]


def native_inspection_completion(work, command):
    """Match one host receipt to one model-facing read in the same directory."""
    fingerprint = command_invocation_fingerprint(command)
    if fingerprint is None or not isinstance(command.parsed_command, dict):
        return None
    directory = command.parsed_command.get("workdir", str(work.cwd))
    if not isinstance(directory, str):
        return None
    matches = [receipt for receipt in work.native_command_completions
        if command.sequence < receipt.sequence < command.completion_sequence
        and receipt.invocation_fingerprint == fingerprint
        and receipt.cwd == Path(directory) and receipt.turn_id == command.turn_id]
    if len(matches) != 1:
        return None
    receipt, = matches
    competitors = [read for read in work.commands
        if read.turn_id == command.turn_id
        and read.sequence < receipt.sequence < read.completion_sequence
        and command_invocation_fingerprint(read) == fingerprint]
    return receipt if len(competitors) == 1 else None


def repository_investigation_evidence(
    work: CodexCapture | None, *, after_sequence: int, before_sequence: int,
) -> dict[str, Any]:
    """Separate observed repository investigation from numeric verification."""
    if work is None:
        return {"state": "missing", "sequences": [], "issues": ()}
    commands = [c for c in work.commands
        if after_sequence < c.sequence < before_sequence
        and command_is_repository_inspection(c.parsed_command)]
    complete = []
    observed_failures = set()
    for command in commands:
        issues = [i for i in work.evidence_transport_issues if i.sequence == command.sequence and i.server == "codex"]
        numeric_success = (command.evidence_state == "completed"
            and type(command.exit_code) is int and command.exit_code == 0
            and command.termination == "exited")
        observation_only = (command.exit_code is None and command.termination is None
            and all(i.reason == "command_completion_indeterminate" for i in issues))
        receipt = native_inspection_completion(work, command) if observation_only else None
        if command.completion_sequence < before_sequence and (
                receipt is not None and receipt.exit_code != 0
                or command.evidence_state == "completed" and type(command.exit_code) is int
                and command.exit_code != 0):
            observed_failures.add((command.sequence, command.group_index))
        # Shell exit status applies to the whole invocation. It is never copied
        # to its constituent commands or used as a numeric validator receipt.
        corroborated_read = (receipt is not None and receipt.exit_code == 0
            and command.output_state == "retained" and not command.output_was_empty)
        bounded_observation = (observation_only and receipt is None
            and bounded_repository_observation(command, work.cwd))
        if command.completion_sequence < before_sequence and (
                numeric_success or corroborated_read or bounded_observation):
            complete.append(command.sequence)
    complete.extend(call.sequence for call in work.successful_calls("repository_understanding")
        if after_sequence < call.sequence and call.completion_sequence < before_sequence
        and repository_operation_is_inspection(call))
    if complete:
        return {"state": "complete", "sequences": sorted(set(complete)), "issues": ()}
    if not commands:
        return {"state": "missing", "sequences": [], "issues": ()}
    issues = []
    for command in commands:
        existing = [issue for issue in work.evidence_transport_issues
                    if issue.sequence == command.sequence and issue.server == "codex"]
        issues.extend(existing or [EvidenceTransportIssue(command.sequence, command.turn_id,
            command.execution_identity or f"command:{command.sequence}:{command.group_index}",
            "codex", None, "command_completion_indeterminate")])
    return {"state": "indeterminate", "sequences": [c.sequence for c in commands],
            "issues": tuple(issues), "every_inspection_failed": len(observed_failures) == len(commands)}


def repository_investigation_sequences(
    work: CodexCapture | None, *, after_sequence: int, before_sequence: int,
) -> list[int]:
    evidence = repository_investigation_evidence(work,
        after_sequence=after_sequence, before_sequence=before_sequence)
    return evidence["sequences"] if evidence["state"] == "complete" else []


def equivalent_discovery_basis(capture: CodexCapture, earlier: ToolCall, later: ToolCall) -> bool:
    """Reuse investigation only with production observation equality and exact typed semantics."""
    if (earlier.outcome != "succeeded" or later.outcome != "succeeded"
        or earlier.completion_sequence >= later.sequence):
        return False
    project = later.arguments.get("project_id")
    goal = later.arguments.get("goal_context_id")
    if not all(nonempty_string(v) for v in (project, goal)) or any(
        call.arguments.get("project_id") != project or call.arguments.get("goal_context_id") != goal
        for call in (earlier, later)):
        return False
    bases = []
    for discovery in (earlier, later):
        analysis_id = discovery.arguments.get("baseline_analysis_snapshot_id")
        if not isinstance(analysis_id, str) or not re.fullmatch(r"[0-9a-f]{64}", analysis_id):
            return False
        candidates = [c for c in capture.successful_calls("repository_analyze")
            if c.result.get("analysis_snapshot_id") == analysis_id
            and c.arguments.get("project_id") == project and c.result.get("project_id") == project
            and c.completion_sequence < discovery.sequence]
        if len(candidates) != 1:
            return False
        baseline = candidates[0]
        for field, pattern in (("repository_source_id", r"[0-9a-f]{32}"),
                               ("repository_snapshot_id", r"[0-9a-f]{64}"),
                               ("repository_observation_basis", r"sha256:[0-9a-f]{64}")):
            value = baseline.result.get(field)
            if not isinstance(value, str) or not re.fullmatch(pattern, value):
                return False
        bases.append(baseline)
    # Fresh observation identities neither establish nor invalidate state equivalence.
    if bases[0].result["repository_observation_basis"] != bases[1].result["repository_observation_basis"]:
        return False
    if bases[0].call_id != bases[1].call_id and earlier.completion_sequence >= bases[1].sequence:
        return False
    # Include the original observation/investigation interval, not only rediscovery.
    start = bases[0].sequence
    if any(start < item.sequence < later.completion_sequence
           for item in meaningful_work_path_observations(capture)) or any(
        start <= issue.sequence <= later.completion_sequence
        and issue.reason != "command_completion_indeterminate"
        for issue in capture.evidence_transport_issues):
        return False

    def normalize_repository_source(value, source):
        if isinstance(value, dict):
            return {key: sorted([({"repository_observation_source": True} if item == source else item)
                          for item in item_value], key=lambda item: json.dumps(item, sort_keys=True))
                    if key in {"source_ids", "source_basis"} and isinstance(item_value, list)
                    else normalize_repository_source(item_value, source)
                    for key, item_value in value.items()}
        if isinstance(value, list):
            return [normalize_repository_source(item, source) for item in value]
        return value

    graphs = []
    for discovery, baseline in zip((earlier, later), bases):
        source = baseline.result["repository_source_id"]
        try:
            choices = indexed_engineering_choices(discovery.arguments.get("choices"))
            if choices is None or any(source not in c["source_ids"]
                or not all(isinstance(item, str) and re.fullmatch(r"[0-9a-f]{32}", item)
                           for item in c["source_ids"])
                or len(set(c["source_ids"])) != len(c["source_ids"])
                for c in choices.values()):
                return False
            if not material_boundary_review_facts(discovery.arguments.get("material_boundary_review"), choices, source)[0]:
                return False
            if not interaction_review_facts(discovery.arguments.get("interaction_review"), choices, source)[0]:
                return False
            # Normalize only typed repository Source links after grounding in this exact analysis.
            # All unrelated Sources, typed IDs and material semantics remain exact. Readiness may advance.
            graph = {"choices": {key: {k: v for k, v in value.items() if k != "evidence_state"}
                                 for key, value in choices.items()},
                     "material_boundary_review": discovery.arguments["material_boundary_review"],
                     "interaction_review": discovery.arguments["interaction_review"]}
            graphs.append(json.dumps(normalize_repository_source(graph, source), sort_keys=True, allow_nan=False))
        except (KeyError, TypeError, ValueError):
            return False
    return graphs[0] == graphs[1]


def originating_discovery_boundary(capture: CodexCapture, discovery: ToolCall,
                                    baseline: ToolCall) -> tuple[int, int] | None:
    candidates = sorted([c for c in capture.successful_calls("engineering_choice_discovery")
        if c.arguments.get("project_id") == discovery.arguments.get("project_id")
        and c.arguments.get("goal_context_id") == discovery.arguments.get("goal_context_id")
        and c.sequence <= discovery.sequence], key=lambda c: c.sequence)
    if not candidates or candidates[-1].call_id != discovery.call_id:
        return None
    ids = [c.result.get("discovery_candidate_id") for c in candidates]
    if (not all(isinstance(identity, str) and re.fullmatch(r"[0-9a-f]{32}", identity) for identity in ids)
        or len(ids) != len(set(ids))) or any(a.completion_sequence >= b.sequence
                                      for a, b in zip(candidates, candidates[1:])):
        return None
    origin = discovery
    for previous in reversed(candidates[:-1]):
        if not equivalent_discovery_basis(capture, previous, origin):
            break
        origin = previous
    if origin is discovery:
        return baseline.completion_sequence, discovery.sequence
    bases = [c for c in capture.successful_calls("repository_analyze")
        if c.result.get("analysis_snapshot_id") == origin.arguments.get("baseline_analysis_snapshot_id")
        and c.arguments.get("project_id") == origin.arguments.get("project_id")
        and c.result.get("project_id") == origin.arguments.get("project_id")
        and c.completion_sequence < origin.sequence]
    return (bases[0].completion_sequence, origin.sequence) if len(bases) == 1 else None


def hidden_investigation_evidence(
    capture: CodexCapture | None, baseline: ToolCall | None, frontier: int | None,
) -> dict[str, Any]:
    result = {"state": "missing", "sequences": [], "issues": ()}
    checkpoint = terminal_checkpoint_call(capture)
    if capture is None or baseline is None or frontier is None or checkpoint is None:
        return result
    discovery, record, revisions = current_authority_frontier(capture,
        project_id=baseline.result.get("project_id"),
        goal_context_id=checkpoint.arguments.get("goal_context_id"),
        baseline_analysis_snapshot_id=baseline.result.get("analysis_snapshot_id"),
        before_sequence=frontier)
    if discovery is None or record is None:
        return result
    current = revisions[-1] if revisions else record
    boundaries = set()
    for judgment in current.arguments.get("judgments", []):
        identities = judgment_resolution_decision_ids(judgment)
        if not identities:
            boundary = originating_discovery_boundary(capture, discovery, baseline)
            if boundary is None:
                return result
            boundaries.add(boundary)
        for identity in identities:
            origin = decision_interaction_origin(capture, record, identity, judgment.get("choice_id"), frontier)
            if origin is None:
                return result
            origin_record, _, origin_baseline = origin
            origins = [c for c in capture.successful_calls("engineering_choice_discovery")
                if c.result.get("discovery_candidate_id") == origin_record.arguments.get("engineering_choice_discovery_candidate_id")
                and c.arguments.get("project_id") == record.arguments.get("project_id")
                and origin_baseline.completion_sequence < c.sequence
                and c.completion_sequence < origin_record.sequence]
            if len(origins) != 1:
                return result
            boundary = originating_discovery_boundary(capture, origins[0], origin_baseline)
            if boundary is None:
                return result
            boundaries.add(boundary)
            if origins[0].call_id != discovery.call_id and not equivalent_discovery_basis(capture, origins[0], discovery):
                # Historical authority does not carry investigation across a changed source/choice basis.
                boundaries.add((baseline.completion_sequence, discovery.sequence))
    observations = [repository_investigation_evidence(capture, after_sequence=start, before_sequence=end)
                    for start, end in sorted(boundaries)]
    return {"state": "missing" if not observations or any(o["state"] == "missing" for o in observations)
            else "indeterminate" if any(o["state"] == "indeterminate" for o in observations) else "complete",
            "sequences": sorted({s for o in observations for s in o["sequences"]}),
            "issues": tuple(i for o in observations for i in o["issues"]),
            "unresolved_inspections_all_failed": any(o.get("every_inspection_failed") for o in observations)
                and all(o["state"] == "complete" or o.get("every_inspection_failed") for o in observations)}


def terminal_checkpoint_call(work: CodexCapture | None) -> ToolCall | None:
    """Select the latest observed work Checkpoint candidate without fallback."""
    if work is None:
        return None
    calls = work.calls("checkpoint_record")
    call = max(calls, key=lambda call: call.sequence) if calls else None
    if call is not None and work.turn_lifecycle.last_interruption >= 0:
        terminal = work.turn_lifecycle.turns[-1]
        if (work.turn_lifecycle.state != "completed_after_interruption"
            or call.sequence <= work.turn_lifecycle.last_interruption
            or terminal.end_sequence is None
            or call.completion_sequence >= terminal.end_sequence):
            return None
    return call


def checkpoint_validator_executions(capture, call, evidence, *, after_sequence=-1):
    """Use exact, post-change terminal witness facts for a recognized validator."""
    if not capture or not call or not evidence.get("valid"):
        return []
    cutoff = max([after_sequence, capture.turn_lifecycle.last_interruption,
                  *(item.sequence for item in meaningful_work_path_observations(capture))])
    claims = call.arguments["verification"]
    executions = []
    for fact in evidence["facts"]:
        if fact["state"] != "passed":
            continue
        raw = fact["raw_execution"]
        invocation = claims[fact["position"]].get("command_invocation")
        if not isinstance(invocation, str) or not cutoff < raw["sequence"] < call.sequence:
            continue
        if invocation.lstrip().startswith(("{", "[")):
            try:
                invocation = strict_json(invocation)
            except (ValueError, RecursionError):
                continue
        if (fact["outcome"] == {"exit_code": 0, "termination": "exited"}
                and command_role(invocation) == "validation"):
            executions.append({"position": fact["position"], "source_id": fact["source_id"],
                               "raw_execution": raw})
    return executions


def checkpoint_changed_basis_matches(
    bundle: CanonicalBundle, call: ToolCall, checkpoint_id: str, changed_paths: list[str],
) -> bool:
    relations = {
        row.get("source_id") for row in bundle.rows("checkpoint_source_relations")
        if row.get("project_id") == bundle.project_id
        and row.get("checkpoint_id") == checkpoint_id
        and row.get("relation_kind") == "changed_basis"
    }
    if not changed_paths:
        return not relations
    sources = [bundle.one("sources", id=identity, project_id=bundle.project_id)
               for identity in relations if nonempty_string(identity)]
    if len(sources) != len(relations) or any(source is None for source in sources):
        return False
    if "current_repository_source_id" not in call.result and all(
        source.get("source_kind") == "file" for source in sources
    ):
        return {source.get("locator") for source in sources} == set(changed_paths)
    if len(sources) != 1:
        return False
    source = sources[0]
    source_id = source.get("id")
    # Earlier native receipts exposed both snapshot IDs. Their canonical
    # changed_basis relationship identifies the current snapshot Source.
    return (
        call.result.get("current_repository_source_id", source_id) == source_id
        and nonempty_string(call.result.get("current_analysis_snapshot_id"))
        and nonempty_string(call.result.get("current_repository_snapshot_id"))
        and source.get("source_kind") == "repository_snapshot"
        and source.get("actor_kind") == "repository"
        and nonempty_string(source.get("snapshot_basis"))
        and bundle.one(
            "checkpoint_source_relations", project_id=bundle.project_id,
            checkpoint_id=checkpoint_id, relation_kind="supported_by", source_id=source_id,
        ) is not None
    )


def checkpoint_facts(
    work: CodexCapture | None,
    bundle: CanonicalBundle | None,
    decision_ids: list[str],
    goal_context_id: str | None,
    goal_source_id: str | None,
    baseline_analysis_id: str | None,
    goal_statement: str | None,
) -> tuple[bool, bool, bool, str | None, list[str], str | None, dict[str, Any]]:
    call = terminal_checkpoint_call(work)
    if call is None or work is None or bundle is None:
        return False, False, False, None, [], None, {
            "valid": False, "state": "missing", "facts": [],
            "conflicts": [{"kind": "terminal_checkpoint_evidence_missing"}],
        }
    try:
        require_completed_work(work)
    except WorkCaptureContractError:
        return False, False, False, None, [], None, {
            "valid": False, "state": "conflict", "facts": [],
            "conflicts": [{"kind": "work_capture_incomplete"}],
        }
    checkpoint_id = call.result.get("checkpoint_id")
    checkpoint = bundle.one("checkpoints", id=checkpoint_id, project_id=bundle.project_id)
    if checkpoint is None or not nonempty_string(checkpoint_id):
        return False, False, False, None, [], None, {
            "valid": False, "state": "missing", "facts": [],
            "conflicts": [{"kind": "canonical_checkpoint_missing"}],
        }
    exploration = exploratory_no_write_evidence(work, selected_checkpoint_baseline_call(work, call))
    changed_paths = decode_string_blob(checkpoint.get("changed_paths"))
    observed_paths = work.paths_before(call.sequence)
    bounded_paths = (
        changed_paths
        if (changed_paths or changed_paths == [] and exploration.get("frontier_sequence") is not None)
        and all(
            not Path(path).is_absolute()
            and ".." not in Path(path).parts
            and path == Path(path).as_posix()
            for path in changed_paths
        )
        else None
    )
    supported = bundle.one(
        "checkpoint_source_relations",
        project_id=bundle.project_id,
        checkpoint_id=checkpoint_id,
        relation_kind="supported_by",
        source_id=goal_source_id,
    )
    decision_links = all(
        bundle.one(
            "checkpoint_decisions",
            project_id=bundle.project_id,
            checkpoint_id=checkpoint_id,
            decision_id=decision_id,
        )
        is not None
        for decision_id in decision_ids
    )
    next_step = checkpoint.get("next_step")
    goal_linked = (
        nonempty_string(goal_statement)
        and call.arguments.get("goal_context_id") == goal_context_id
        and call.result.get("goal_context_id") == goal_context_id
        and checkpoint.get("goal") == goal_statement
    )
    applied = call.arguments.get("applied_decision_ids")
    verification_evidence = checkpoint_verification_evidence(
        work, bundle, call, str(checkpoint_id)
    )
    verification_ok = verification_evidence["valid"]
    meaningful_changes = meaningful_work_path_observations(work)
    terminal_after_last_meaningful_change = (
        exploration.get("frontier_sequence") is not None or bool(meaningful_changes)
        and max(item.sequence for item in meaningful_changes) < call.sequence
    )
    checkpoint_structure_ok = (
        call.outcome == "succeeded"
        and terminal_after_last_meaningful_change
        and bounded_paths is not None
        and checkpoint_changed_basis_matches(bundle, call, checkpoint_id, bounded_paths)
        and call.result.get("changed_paths") == bounded_paths
        and supported is not None
        and decision_links
        and call.arguments.get("project_id") == bundle.project_id
        and call.arguments.get("baseline_analysis_snapshot_id") == baseline_analysis_id
        and call.result.get("baseline_analysis_snapshot_id") == baseline_analysis_id
        and goal_linked
        and isinstance(applied, list)
        and set(decision_ids) <= set(applied)
        and call.result.get("applied_decision_ids") == applied
        and call.arguments.get("next_step") == next_step
        and nonempty_string(next_step)
    )
    paths_match = checkpoint_structure_ok and set(bounded_paths) == set(observed_paths)
    valid = paths_match and verification_ok
    if paths_match and (missing_positions := execution_attribution_gap(verification_evidence)):
        verification_evidence["execution_attribution_gap"] = {
            "checkpoint_id": checkpoint_id, "verification_positions": missing_positions,
        }
    if (checkpoint_structure_ok and verification_ok and set(observed_paths) < set(bounded_paths)
            and nonempty_string(call.result.get("current_repository_source_id"))):
        verification_evidence["path_observation_gap"] = {
            "checkpoint_id": checkpoint_id,
            "reported_paths": bounded_paths,
            "observed_paths": sorted(observed_paths),
            "unobserved_reported_paths": sorted(set(bounded_paths) - set(observed_paths)),
        }
    return (
        valid,
        goal_linked,
        verification_ok,
        str(checkpoint_id) if nonempty_string(checkpoint_id) else None,
        observed_paths,
        str(next_step) if nonempty_string(next_step) else None,
        verification_evidence,
    )


def interaction_cost_diagnostics(capture: CodexCapture | None) -> dict[str, Any]:
    if capture is None:
        return {
            "tool_call_count": 0,
            "engineering_choice_discovery_call_count": 0,
            "materiality_review_call_count": 0,
            "unsuccessful_or_rejected_call_count": 0,
            "ready_for_work_observed": False,
            "calls_before_ready_for_work": None,
        }
    ready_calls = [
        call
        for call in capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "inspect"
        and call.result.get("action") == "inspect"
        and isinstance(call.result.get("workflow"), dict)
        and call.result["workflow"].get("stage") == "ready_for_work"
        and call.result["workflow"].get("blocks_ordinary_work") is False
    ]
    ready_sequence = min(
        (call.completion_sequence for call in ready_calls),
        default=None,
    )
    return {
        "tool_call_count": len(capture.tool_calls),
        "engineering_choice_discovery_call_count": len(
            capture.calls("engineering_choice_discovery")
        ),
        "materiality_review_call_count": len(capture.calls("materiality_review")),
        "unsuccessful_or_rejected_call_count": sum(
            call.outcome != "succeeded" for call in capture.tool_calls
        ),
        "ready_for_work_observed": ready_sequence is not None,
        "calls_before_ready_for_work": (
            sum(
                call.completion_sequence < ready_sequence
                for call in capture.tool_calls
            )
            if ready_sequence is not None
            else None
        ),
    }


def observed_retained_resume_baseline(
    capture: CodexCapture | None, recall: ToolCall | None, checkpoints: list[ToolCall],
    *, project_id: str, work_id: str, baseline_id: str, first_write: int | None,
) -> bool:
    """Link carried-over attribution to fresh inspection before resumed work."""
    if capture is None or recall is None or not checkpoints or not all(
        nonempty_string(value) for value in (project_id, work_id, baseline_id)
    ):
        return False
    cutoff = min(call.sequence for call in checkpoints)
    if first_write is not None:
        cutoff = min(cutoff, first_write)
    return resume_inspected_work_repository(
        capture, recall, cutoff, project_id=project_id, work_id=work_id,
    ) and checkpoints_retain_work_baseline(
        checkpoints, project_id=project_id, work_id=work_id, baseline_id=baseline_id,
    )


def recalled_verifications_match(checkpoint: dict[str, Any], rows: list[dict[str, Any]]) -> bool:
    facts = checkpoint.get("verification")
    if not isinstance(facts, list) or len(facts) != len(rows):
        return False
    for position, (fact, row) in enumerate(zip(facts, rows)):
        expected = {"state": row.get("verification_state"), "source_id": row.get("source_id")}
        if fact == {**expected, "outcome": row.get("outcome")}:
            continue
        detail = {
            "tool": "canonical_inspect", "record_kind": "checkpoint",
            "record_id": checkpoint.get("identity"), "revision": checkpoint.get("revision"),
            "field": "verification", "offset": 0,
        }
        if (
            not isinstance(fact, dict)
            or type(fact.get("verification_index")) is not int
            or fact != {
                **expected, "verification_index": position,
                "outcome_recorded": row.get("outcome") is not None,
                "scoped_run_recorded": row.get("scoped_run") is not None,
                "detail_inspection": detail,
            }
            or type(fact["outcome_recorded"]) is not bool
            or type(fact["scoped_run_recorded"]) is not bool
        ):
            return False
    return True


def work_start_revision_matches(
    capture: CodexCapture, revision: str | None, *, kind: str, work_label: str,
    journey_context: dict[str, Any] | None,
) -> bool:
    if capture.git_revision == revision:
        return True
    if journey_context is None or not capture.git_revision:
        return False
    identity = journey_id(kind)
    journey = journey_context["journey"]
    if (
        journey.get("repository_revision") != revision
        or journey.get("repository_path") != str(capture.cwd)
    ):
        return False
    # The collection validates descendant revisions and retains Git evidence
    # before publication. Replay binds the exact slot to its verified revision.
    lineages = [entry.get("repository_revision_lineage", {})
                for entry in journey_context["final_entries"] if entry.get("journey_id") == identity]
    if len(lineages) != 1 or lineages[0].get("baseline_revision") != revision:
        return False
    slot = session_slot_id(kind, work_label, "start")
    revisions = [entry.get("revision") for entry in lineages[0].get("ordered_session_revisions", ())
                 if entry.get("session_slot_id") == slot]
    return revisions == [capture.git_revision]


def work_project_entry_precedes_goal(
    capture: CodexCapture, project_id: str, goal: ToolCall, *, allow_existing: bool,
) -> bool:
    initialize = unique_call(capture, "project_initialize")
    if initialize is not None:
        return (
            initialize.result.get("project_id") == project_id
            and initialize.completion_sequence < goal.sequence
        )
    if not allow_existing or capture.successful_calls("project_initialize"):
        return False
    for resolve in capture.successful_calls("project_resolve"):
        binding = resolve.result.get("binding")
        if (
            resolve.arguments.get("repository") != str(capture.cwd)
            or resolve.result.get("status") != "found"
            or resolve.result.get("project_id") != project_id
            or not isinstance(binding, dict)
            or not nonempty_string(binding.get("binding_id"))
            or type(binding.get("revision")) is not int
            or binding["revision"] < 1
            or binding.get("canonical_repository_path") != str(capture.cwd)
            or binding.get("availability") != "available"
        ):
            continue
        if any(
            resolve.completion_sequence < recall.sequence
            and recall.completion_sequence < goal.sequence
            and recall.arguments.get("project_id") == project_id
            and recall.result.get("project_id") == project_id
            and recall.result.get("read_only") is True
            for recall in capture.successful_calls("recall")
        ):
            return True
    return False


def real_session_evidence(
    raw: Any,
    *,
    kind: str,
    cycle: int,
    repository_revision: str | None,
    candidate_revision: str | None = None,
    target_repository: Path | None = None,
    journey_projection_context: dict[str, Any] | None = None,
) -> dict[str, Any]:
    if not isinstance(raw, dict):
        return {
            "evidence_class": "actual_repository_real_session",
            "status": "partial",
            "checks": {name: "partial" for name in REAL_SESSION_CHECKS},
            "basis": "externally supplied sanitized real-session evidence was absent",
        }

    naturalistic = raw.get("contract") == "naturalistic-observation-1"
    if naturalistic:
        # Legacy semantic probes remain inspectable, but no expected behavior
        # class is assigned to an ordinary Work before execution.
        raw = {**raw, "materiality_obligations": [],
            "evaluation_basis": {}, "behavior_review": {}}
    evidence_directory_value = raw.get("_evidence_directory")
    evidence_directory = (
        Path(evidence_directory_value) if nonempty_string(evidence_directory_value) else None
    )
    descriptor_errors = work_descriptor_errors(
        raw,
        candidate_revision=candidate_revision or git_head(ROOT),
        target_repository=target_repository,
        verify_provenance=True,
    )
    evidence = raw.get("evidence") if isinstance(raw.get("evidence"), dict) else {}
    captures = evidence.get("captures") if isinstance(evidence.get("captures"), dict) else {}
    work_reference = captures.get("work")
    resume_reference = captures.get("resume")
    bundle_reference = evidence.get("canonical_bundle")
    work_user_task = raw.get("work_user_task")
    resume_user_task = raw.get("fresh_resume_user_task")
    materiality_obligations = raw.get("materiality_obligations")
    evaluation_basis = raw.get("evaluation_basis")
    behavior_review = raw.get("behavior_review")
    work_path = verified_evidence_path(work_reference, evidence_directory)
    resume_path = verified_evidence_path(resume_reference, evidence_directory)
    bundle_path = verified_evidence_path(bundle_reference, evidence_directory)
    work_label = normalized_work_label(kind, cycle)
    resume_required = "resume" in session_roles(kind, work_label)
    references_present = (
        isinstance(work_reference, dict)
        and isinstance(bundle_reference, dict)
        and (not resume_required or isinstance(resume_reference, dict))
    )

    work_capture: CodexCapture | None = None
    resume_capture: CodexCapture | None = None
    bundle: CanonicalBundle | None = None
    try:
        work_capture = load_codex_capture(work_path) if work_path else None
        resume_capture = load_codex_capture(resume_path) if resume_path else None
        bundle = load_canonical_bundle(bundle_path) if bundle_path else None
    except (OSError, EvidenceError):
        work_capture = None
        resume_capture = None
        bundle = None

    support_checks, support_basis = campaign_support_evidence(
        evidence,
        evidence_directory,
        bundle,
        project_id=bundle.project_id if bundle is not None else None,
        candidate_revision=candidate_revision or git_head(ROOT),
        kind=kind,
        work_label=work_label,
        journey_context=journey_projection_context,
    )
    support_references_present = {
        name: isinstance(evidence.get(reference), dict)
        for name, reference in {
            "canonical_bundle_and_provenance": "canonical_bundle",
            "generated_document_outputs": "generated_documents",
            "static_viewer_snapshot": "viewer_snapshot",
            "bounded_runtime_and_activation_evidence": "runtime_summary",
        }.items()
    }
    support_references_present["bounded_runtime_and_activation_evidence"] &= isinstance(
        evidence.get("activation_summary"), dict
    )

    start_decision_diagnostics: list[dict[str, Any]] = []
    (
        decision_ok,
        primary_decision_id,
        primary_question_id,
        primary_question_revision,
        primary_user_source_id,
        decision_evidence,
    ) = decision_facts(work_capture, bundle, diagnostics=start_decision_diagnostics)
    checkpoint_call = terminal_checkpoint_call(work_capture)
    authoritative_goal_context_id = (
        checkpoint_call.arguments.get("goal_context_id")
        if checkpoint_call is not None
        else None
    )
    later_session_goal_ids: set[str] = set()
    if work_capture is not None and bundle is not None and any(
        call.arguments.get("work_transition") == "continue"
        for call in work_capture.successful_calls("context_record")
    ):
        for reference in (journey_projection_context or {}).get("other_work_captures", ()):
            path = verified_evidence_path(reference, evidence_directory)
            if path is not None:
                try:
                    other = load_codex_capture(path)
                except (OSError, EvidenceError):
                    continue
                later_session_goal_ids.update(witnessed_later_session_goals(
                    work_capture, bundle, other,
                ))
    (
        goal_ok,
        goal_context_id,
        goal_source_id,
        goal_statement,
        caller_turn_matches_raw_host_turn,
        context_record_basis,
        goal_call,
    ) = goal_facts(
        work_capture,
        bundle,
        work_user_task,
        authoritative_goal_context_id,
        later_session_goal_ids=frozenset(later_session_goal_ids),
    )
    baseline_call = selected_checkpoint_baseline_call(work_capture, checkpoint_call)
    baseline_analysis_id = (
        baseline_call.result.get("analysis_snapshot_id") if baseline_call is not None else None
    )
    first_work_change = min(
        (item.sequence for item in meaningful_work_path_observations(work_capture)),
        default=None,
    ) if work_capture else None
    exploration = exploratory_no_write_evidence(work_capture, baseline_call) if (
        has_obligation(materiality_obligations, "exploratory_uncertainty") and first_work_change is None) else {}
    work_frontier = first_work_change if first_work_change is not None else exploration.get("frontier_sequence")
    # A successfully recorded choice inventory is observable even when the
    # evaluator has no preassigned behavior or materiality obligations.
    discovery_observation = None
    if naturalistic and work_capture and bundle and nonempty_string(goal_context_id):
        discovery_baseline_id = baseline_analysis_id
        if (baseline_call is None and checkpoint_call is not None
            and checkpoint_call.outcome == "succeeded"
            and checkpoint_call.arguments.get("project_id") == bundle.project_id):
            # The accepted Checkpoint can identify the baseline named by this
            # Work even when the separate analyzer response was not retained.
            # It does not establish successful pre-work analysis or coverage.
            discovery_baseline_id = checkpoint_call.result.get("baseline_analysis_snapshot_id")
        discovery_boundary = work_frontier if work_frontier is not None else (
            checkpoint_call.sequence if checkpoint_call is not None else None)
        if discovery_boundary is not None and nonempty_string(discovery_baseline_id):
            observed, _, _ = current_authority_frontier(
                work_capture, project_id=bundle.project_id, goal_context_id=goal_context_id,
                baseline_analysis_snapshot_id=discovery_baseline_id, before_sequence=discovery_boundary,
            )
            if (observed is not None
                and (baseline_call is None or baseline_call.completion_sequence < observed.sequence)
                and observed.arguments.get("action") == "record"
                and observed.result.get("project_id") == bundle.project_id
                and nonempty_string(observed.result.get("discovery_candidate_id"))):
                discovery_observation = {
                    "discovery_candidate_id": observed.result["discovery_candidate_id"],
                    "sequence": observed.sequence, "completion_sequence": observed.completion_sequence,
                    "boundary": "work_frontier" if work_frontier is not None else "checkpoint",
                    "boundary_sequence": discovery_boundary,
                    "baseline_identity_basis": "analysis" if baseline_call is not None else "checkpoint",
                }
    (
        materiality_ok,
        review_candidate_id,
        materiality_dimension_id,
        materiality_basis,
    ) = materiality_review_facts(
        work_capture,
        bundle,
        materiality_obligations,
        goal_context_id,
        goal_statement,
        work_user_task,
        baseline_call,
        first_work_change,
        goal_source_id,
        decision_evidence,
    )
    (
        learning_participation_ok,
        learning_order_ok,
        learning_non_decision_ok,
        learning_basis,
    ) = learning_deliberation_facts(
        work_capture,
        bundle,
        materiality_obligations,
        review_candidate_id,
        materiality_dimension_id,
        first_work_change,
        materiality_basis,
    )
    # A naturalistic descriptor has no preassigned semantic expectations.
    # Assess visible Product learning transitions without treating them as
    # unexpected merely because the descriptor omitted a controlled obligation.
    if naturalistic:
        (
            learning_participation_ok, learning_order_ok, learning_non_decision_ok, learning_basis,
        ) = measured_learning_facts(
            work_capture, bundle, first_work_change, materiality_basis,
        )
    (
        checkpoint_ok,
        checkpoint_goal_ok,
        checkpoint_verification_ok,
        checkpoint_id,
        changed_paths,
        next_step,
        checkpoint_verification_evidence_basis,
    ) = checkpoint_facts(
        work_capture,
        bundle,
        list(decision_evidence),
        goal_context_id,
        goal_source_id,
        str(baseline_analysis_id) if nonempty_string(baseline_analysis_id) else None,
        goal_statement,
    )
    (
        question_ok,
        question_review_basis,
        lifecycle_question_id,
        lifecycle_question_revision,
        lifecycle_decision_id,
    ) = material_question_lifecycle_facts(
        work_capture,
        bundle,
        materiality_obligations,
        evaluation_basis,
        baseline_call,
        review_candidate_id,
        materiality_basis,
        decision_evidence,
    )
    decision_id = lifecycle_decision_id or primary_decision_id
    question_id = lifecycle_question_id or primary_question_id
    question_revision = lifecycle_question_revision or primary_question_revision
    user_source_id = (
        decision_evidence.get(decision_id, {}).get("source_id")
        if nonempty_string(decision_id)
        else primary_user_source_id
    )
    frontier_interrupted = bool(
        work_capture
        and any(
            call.result.get("questions")
            for call in work_capture.successful_calls("inquiry_frontier")
        )
    )
    decision_attempted = bool(
        work_capture and work_capture.calls("decision_record")
    )
    non_question_outcome_ok = (
        bool(work_capture)
        and (not decision_attempted or decision_ok)
        and any(
            c.result.get("review_candidate_id") == review_candidate_id
            and c.arguments.get("action") == "record"
            and historical_questions_resolved_before_frontier(work_capture, c, work_frontier or 0)
            for c in work_capture.successful_calls("materiality_review")
        )
    )
    behavior_classification_ok = (
        bool(obligation_set(materiality_obligations))
        and obligation_set(materiality_obligations) <= set(MATERIALITY_OBLIGATIONS)
        and isinstance(evaluation_basis, dict)
        and obligation_set(evaluation_basis.get("materiality_obligations")) == obligation_set(materiality_obligations)
        and isinstance(behavior_review, dict)
        and obligation_set(behavior_review.get("classification")) == obligation_set(materiality_obligations)
    )
    declared_user_owned = bool(materiality_basis.get("user_owned_dimension_ids"))
    appropriate_inquiry_outcome = (
        question_ok and decision_ok if declared_user_owned else non_question_outcome_ok and materiality_ok
    )
    # This proves only the lifecycle of submitted dimensions. Semantic coverage
    # of the independently reviewed outcome remains a mandatory human judgment.
    recorded_user_owned_authority = (
        question_ok and decision_ok if declared_user_owned else materiality_ok and non_question_outcome_ok
    )
    start_decisions = (
        work_capture.recorded_decision_calls() if work_capture is not None else []
    )
    decision_provenance_ok = (
        decision_ok if declared_user_owned or (naturalistic and decision_attempted)
        else not decision_attempted
    )
    discovery_calls_for_order = [
        call for call in (work_capture.successful_calls("engineering_choice_discovery") if work_capture else [])
        if call.result.get("discovery_candidate_id")
        == materiality_basis.get("engineering_choice_discovery", {}).get("discovery_candidate_id")
    ]
    hidden_discovery_call = (
        discovery_calls_for_order[0]
        if len(discovery_calls_for_order) == 1
        else None
    )
    hidden_repository_investigation = (
        repository_investigation_sequences(
            work_capture,
            after_sequence=baseline_call.completion_sequence,
            before_sequence=hidden_discovery_call.sequence,
        )
        if baseline_call is not None and hidden_discovery_call is not None
        else []
    )
    hidden_evidence = hidden_investigation_evidence(work_capture, baseline_call, first_work_change)
    hidden_repository_investigation = hidden_evidence["sequences"]
    hidden_material_discovery_order_ok = (
        not has_obligation(materiality_obligations, "hidden_user_owned_decision")
        or hidden_evidence["state"] == "complete"
        and (
            not declared_user_owned
            or question_ok
            and first_work_change is not None
            and all(call.completion_sequence < first_work_change for call in start_decisions)
        )
    )
    ordinary_ok = (
        checkpoint_call is not None
        and (bool(changed_paths) or exploration.get("qualified", False))
        and (exploration.get("qualified", False) or not all(looks_like_synthetic_marker(path) for path in changed_paths))
        and all(
            item.sequence < checkpoint_call.sequence
            for item in meaningful_work_path_observations(work_capture)
        )
    ) if work_capture else False
    start_revision_matches = work_capture is not None and work_start_revision_matches(
        work_capture, repository_revision, kind=kind, work_label=work_label,
        journey_context=journey_projection_context if naturalistic else None,
    )
    cycle_metadata_ok = (
        not descriptor_errors
        and raw.get("kind") == "phase8_work_descriptor"
        and raw.get("producer") == "volicord_phase8_codex_event_normalizer"
        and valid_capture_sha256(raw.get("_evidence_file_sha256"))
        and raw.get("repository_class") == kind
        and raw.get("journey_id") == journey_id(kind)
        and raw.get("work_label") == work_label
        and raw.get("work_slot_id")
        == work_slot_id(kind, work_label)
        and raw.get("repository_revision") == repository_revision
        and work_capture is not None
        and (work_capture.git_revision is None or start_revision_matches)
    )
    task_turns_ok = (
        work_capture is not None
        and nonempty_string(work_user_task)
        and bool(work_capture.user_turns)
        and codex_user_turn_transport_identity_matches(
            work_capture.user_turns[0].text,
            work_user_task,
        )
        and (
            not resume_required
            or resume_capture is not None
            and nonempty_string(resume_user_task)
            and bool(resume_capture.user_turns)
            and codex_user_turn_transport_identity_matches(
                resume_capture.user_turns[0].text,
                resume_user_task,
            )
        )
    )
    prompt_integrity_ok = (
        not descriptor_errors
        and not naturalistic_prompt_errors(work_user_task, resume_user_task, evaluation_basis)
        and task_turns_ok
    )
    goal_completion_sequence = (
        goal_call.completion_sequence if goal_call is not None else -1
    )
    pre_existing_dirty_paths = checkpoint_pre_existing_dirty_paths(checkpoint_call)
    baseline_ok = (
        bundle is not None
        and work_capture is not None
        and work_frontier is not None
        and (work_capture.git_revision is None or start_revision_matches)
        and goal_call is not None
        and work_project_entry_precedes_goal(
            work_capture, bundle.project_id, goal_call,
            allow_existing=naturalistic and journey_projection_context is not None,
        )
        and baseline_call is not None
        and baseline_call.arguments.get("project_id") == bundle.project_id
        and baseline_call.result.get("project_id") == bundle.project_id
        and nonempty_string(baseline_analysis_id)
        and checkpoint_baseline_is_pre_work(
            work_capture,
            checkpoint_call,
            project_id=bundle.project_id,
            boundary_completion_sequence=goal_completion_sequence,
            first_write_sequence=first_work_change if first_work_change is not None else exploration.get("experiment_sequence"),
        )
        and pre_existing_dirty_paths is not None
    )

    invocations_ok = (
        work_capture is not None
        and nonempty_string(work_capture.cli_version)
        and (
            not resume_required
            or resume_capture is not None
            and work_capture.session_id != resume_capture.session_id
            and nonempty_string(resume_capture.cli_version)
        )
    )
    activation_ok = (
        work_capture is not None
        and work_capture.repository_scoped_activation_observed
        and (
            not resume_required
            or resume_capture is not None
            and resume_capture.repository_scoped_activation_observed
        )
    )
    resolves = resume_capture.successful_calls('project_resolve') if resume_capture else []
    recalls = resume_capture.successful_calls('recall') if resume_capture else []
    # The earliest read anchors pre-work ordering only. All reads are independently
    # checked by shared_answer_integrity; neither earliest nor latest is an oracle.
    resolve_call = min(resolves, key=lambda call: call.sequence, default=None)
    recall_call = min(recalls, key=lambda call: call.sequence, default=None)
    learning_recall_ok, learning_recall_basis = learning_recall_facts(
        resume_capture, materiality_obligations,
        learning_basis if materiality_ok and learning_participation_ok
            and learning_order_ok and learning_non_decision_ok else None,
    )
    if naturalistic:
        learning_recall_ok, learning_recall_basis = measured_learning_recall(
            resume_capture, learning_basis,
            materiality_ok and learning_participation_ok and learning_order_ok and learning_non_decision_ok,
        )
    resume_checkpoint_calls = (
        resume_capture.successful_calls("checkpoint_record")
        if resume_capture is not None
        else []
    )
    resume_terminal_checkpoint = (
        max(resume_checkpoint_calls, key=lambda call: call.sequence)
        if resume_checkpoint_calls
        else None
    )
    resume_baseline_call = selected_checkpoint_baseline_call(
        resume_capture, resume_terminal_checkpoint
    )
    resolved_binding = (
        resolve_call.result.get("binding")
        if resolve_call is not None and isinstance(resolve_call.result.get("binding"), dict)
        else None
    )
    resolution_ok = (
        resume_capture is not None
        and bundle is not None
        and resolve_call is not None
        and recall_call is not None
        and resolve_call.arguments.get("repository") == str(resume_capture.cwd)
        and resolve_call.result.get("status") == "found"
        and resolve_call.result.get("project_id") == bundle.project_id
        and isinstance(resolved_binding, dict)
        and nonempty_string(resolved_binding.get("binding_id"))
        and isinstance(resolved_binding.get("revision"), int)
        and resolved_binding.get("revision") >= 1
        and resolved_binding.get("canonical_repository_path") == str(resume_capture.cwd)
        and resolved_binding.get("availability") == "available"
        and resolve_call.completion_sequence < recall_call.sequence
        and not resume_capture.successful_calls("project_initialize")
        and all(call.result.get('status') == 'found'
            and call.result.get('project_id') == bundle.project_id
            and call.arguments.get('repository') == str(resume_capture.cwd) for call in resolves)
        and all(any(r.completion_sequence < call.sequence for r in resolves) for call in recalls)
    )
    first_inspection = (
        resume_capture.first_inspection_after(recall_call.completion_sequence)
        if resume_capture is not None and recall_call is not None
        else None
    )
    first_resume_write = min(
        (
            observation.sequence
            for observation in meaningful_work_path_observations(resume_capture)
        ),
        default=None,
    ) if resume_capture is not None else None
    resume_baseline_analysis_id = (
        resume_baseline_call.result.get("analysis_snapshot_id")
        if resume_baseline_call is not None
        else None
    )
    resume_baseline_ok = (
        resume_capture is not None
        and bundle is not None
        and recall_call is not None
        and resume_baseline_call is not None
        and bool(resume_checkpoint_calls)
        and nonempty_string(resume_baseline_analysis_id)
        and resume_baseline_call.arguments.get("project_id") == bundle.project_id
        and resume_baseline_call.result.get("project_id") == bundle.project_id
        and all(
            checkpoint_baseline_is_pre_work(
                resume_capture,
                call,
                project_id=bundle.project_id,
                boundary_completion_sequence=recall_call.completion_sequence,
                first_write_sequence=first_resume_write,
            )
            for call in resume_checkpoint_calls
        )
        and all(
            checkpoint_pre_existing_dirty_paths(call) is not None
            for call in resume_checkpoint_calls
        )
    )
    (
        resume_materiality_ok,
        _resume_review_candidate_id,
        _resume_materiality_dimension_id,
        resume_materiality_basis,
    ) = materiality_review_facts(
        resume_capture,
        bundle,
        materiality_obligations,
        goal_context_id,
        goal_statement,
        work_user_task,
        resume_baseline_call,
        first_resume_write,
        goal_source_id,
        decision_evidence,
        resumed=True,
    )
    if not resume_baseline_ok and bundle and baseline_ok and materiality_ok and retained_continuation_baseline(
        resume_capture, recall_call, resume_checkpoint_calls,
        project_id=bundle.project_id,
        goal_id=goal_context_id,
        baseline_id=baseline_analysis_id,
        review_id=review_candidate_id,
        first_write=first_resume_write,
    ):
        resume_baseline_analysis_id = baseline_analysis_id
        resume_baseline_ok = True
        resume_materiality_ok = True
        resume_materiality_basis = {**materiality_basis, "continuation_basis": "verified_origin_and_retained_workflow"}
    if (naturalistic and not resume_baseline_ok and baseline_ok and bundle is not None
            and observed_retained_resume_baseline(resume_capture, recall_call, resume_checkpoint_calls,
                project_id=bundle.project_id, work_id=goal_context_id,
                baseline_id=baseline_analysis_id, first_write=first_resume_write)):
        resume_baseline_analysis_id = baseline_analysis_id
        resume_baseline_ok = True
    turns_before_recall = (
        [turn for turn in resume_capture.user_turns if turn.sequence < recall_call.sequence]
        if resume_capture is not None and recall_call is not None
        else []
    )
    tasks_before_recall = (
        [sequence for sequence in resume_capture.task_sequences if sequence < recall_call.sequence]
        if resume_capture is not None and recall_call is not None
        else []
    )
    fresh_ok = (
        resume_capture is not None
        and resume_capture.fresh_user_thread
        and len(turns_before_recall) == 1
        and len(tasks_before_recall) == 1
    )

    recalled_checkpoint_row = recalled_checkpoint(bundle, recall_call.result) if bundle and recall_call else None
    recalled_decisions = recalled_decision_ids(recall_call.result) if recall_call else None
    recalled_context = relevant_context_ids(bundle, recall_call.result) if bundle and recall_call else None
    authoritative_context_records = [
        record
        for record in context_record_basis.get("records", [])
        if record.get("role") != "goal"
        or record.get("context_id") == goal_context_id
    ]
    recorded_context_ids = {
        record.get("context_id")
        for record in authoritative_context_records
        if nonempty_string(record.get("context_id"))
    }
    recorded_context_sources = {
        record.get("source_id")
        for record in authoritative_context_records
        if nonempty_string(record.get("source_id"))
    }
    durable_context_source_ok = (
        bool(recorded_context_ids)
        and bool(recorded_context_sources)
        and all(
            bundle.one("sources", id=source_id, project_id=bundle.project_id)
            is not None
            for source_id in recorded_context_sources
        )
        if bundle is not None
        else False
    )
    recalled_goal_retains_full_turn_source = bool(
        bundle is not None
        and work_capture is not None
        and recalled_context is not None
        and goal_context_id in recalled_context
        and nonempty_string(goal_source_id)
        and (
            goal_source := bundle.one(
                "sources", id=goal_source_id, project_id=bundle.project_id
            )
        )
        is not None
        and codex_user_turn_transport_identity_matches(
            work_capture.user_turns[0].text, goal_source.get("locator")
        )
    )
    checkpoint_decisions = {
        row.get("decision_id")
        for row in bundle.rows("checkpoint_decisions")
        if bundle is not None and row.get("checkpoint_id") == checkpoint_id
    } if bundle else set()
    recall_checkpoint = recall_call.result.get("checkpoint") if recall_call is not None else None
    recalled_checkpoint_decisions = (
        recall_checkpoint.get("applied_decisions")
        if isinstance(recall_checkpoint, dict)
        and isinstance(recall_checkpoint.get("applied_decisions"), list)
        and all(nonempty_string(value) for value in recall_checkpoint["applied_decisions"])
        else None
    )
    canonical_verification = sorted(
        (
            row
            for row in bundle.rows("checkpoint_verifications")
            if row.get("checkpoint_id") == checkpoint_id
        ),
        key=lambda row: row.get("position") if isinstance(row.get("position"), int) else -1,
    ) if bundle is not None else []
    preceding_captures = []
    for reference in (journey_projection_context or {}).get("other_session_captures", ()):
        path = verified_evidence_path(reference, evidence_directory)
        if path is not None:
            try:
                preceding_captures.append(load_codex_capture(path))
            except (OSError, EvidenceError):
                continue
    shared_answer_fact = answer_observations.observe(work_capture, resume_capture, bundle, goal_context_id,
        preceding=preceding_captures)
    first_recall_fact = next((fact for fact in shared_answer_fact["basis"]["observations"]
        if recall_call is not None and fact["call_id"] == recall_call.call_id
        and fact.get("raw_capture_sha256") == resume_capture.source_sha256), None)
    recall_matches_other_basis = (
        (shared_answer_fact["status"] == "confirmed_pass" or naturalistic
         and first_recall_fact is not None and first_recall_fact["status"] != "confirmed_violation")
        and
        bundle is not None
        and recall_call is not None
        and recall_call.arguments.get("project_id") == bundle.project_id
        and recall_call.result.get("project_id") == bundle.project_id
        and recall_call.result.get("read_only") is True
        and recalled_checkpoint_row is not None
        and recalled_checkpoint_row.get("id") == checkpoint_id
        and isinstance(recall_checkpoint, dict)
        and recall_checkpoint.get("identity") == checkpoint_id
        and recall_checkpoint.get("goal") == goal_statement
        and recall_checkpoint.get("next_step") == next_step
        and recalled_verifications_match(recall_checkpoint, canonical_verification)
        and recalled_checkpoint_decisions is not None
        and set(recalled_checkpoint_decisions) == checkpoint_decisions
        and recalled_decisions is not None
        and checkpoint_decisions <= set(recalled_decisions)
        and recalled_context is not None
        and goal_context_id in recalled_context
        and recorded_context_ids <= set(recalled_context)
        and durable_context_source_ok
        and recalled_goal_retains_full_turn_source
    )
    recall_match_ok = recall_matches_other_basis and recall_checkpoint.get("changed_paths") == changed_paths
    recall_goals = recall_call.result.get("goals") if recall_call is not None else None
    recalled_goal_ok = (
        nonempty_string(goal_statement)
        and isinstance(recall_goals, list)
        and all(nonempty_string(goal) for goal in recall_goals)
        and goal_statement in recall_goals
        and recalled_context is not None
        and goal_context_id in recalled_context
    )
    task_revision_ok = (
        work_capture is not None
        and start_revision_matches
        and work_capture.git_revision is not None
        and raw.get("repository_revision") == repository_revision
    )
    task_goal_ok = (
        cycle_metadata_ok
        and task_turns_ok
        and task_revision_ok
        and goal_ok
        and checkpoint_ok
        and checkpoint_goal_ok
        and invocations_ok
        and (not resume_required or fresh_ok and recall_match_ok and recalled_goal_ok)
    )
    checkpoint_work_state = (
        recalled_checkpoint_row.get("work_state")
        if recalled_checkpoint_row is not None
        else None
    )
    recalled_work_state = (
        recall_checkpoint.get("work_state")
        if isinstance(recall_checkpoint, dict)
        else None
    )
    continuation_facts = resume_continuation_facts(
        resume_capture,
        recall_call,
        checkpoint_work_state=checkpoint_work_state,
        recalled_work_state=recalled_work_state,
        common_identity_and_freshness_ok=(
            recall_match_ok
            and fresh_ok
            and resolution_ok
            and (not resume_checkpoint_calls or resume_baseline_ok)
        ),
        change_baseline_ok=resume_baseline_ok and resume_materiality_ok,
        executable_work_scope=resume_materiality_basis.get(
            "pre_work_readiness", {}
        ).get("executable_work_scope"),
        descriptor_scope_paths=(
            raw.get("work_scope", {}).get("affected_paths")
            if isinstance(raw.get("work_scope"), dict)
            else None
        ),
        scoped_check_basis=(bundle, goal_context_id) if naturalistic else None,
    )
    first_inspection = continuation_facts["first_inspection_sequence"]
    continuation_paths = continuation_facts["continuation_paths"]
    relevant_resume_paths = continuation_facts["relevant_paths"]
    resume_validation_ok = continuation_facts["change_numeric_exit_validation"]
    resumed_verification = None
    resumed_checkpoint_executions = []
    if (naturalistic and resume_capture is not None and bundle is not None
            and recall_match_ok and continuation_facts["ordering_ok"]
            and resume_baseline_ok and first_inspection is not None):
        terminal = terminal_checkpoint_call(resume_capture)
        if (terminal is not None and terminal.outcome == "succeeded"
                and terminal.arguments.get("project_id") == bundle.project_id
                and terminal.arguments.get("goal_context_id") == terminal.result.get("goal_context_id") == goal_context_id):
            identity = terminal.result.get("checkpoint_id")
            if bundle.one("checkpoints", id=identity, project_id=bundle.project_id, work_item_id=goal_context_id):
                resumed_verification = checkpoint_verification_evidence(resume_capture, bundle, terminal, identity)
                cutoff = max(first_inspection, continuation_facts["last_change_sequence"] or 0)
                resumed_verification["fresh_pass_observed"] = resumed_verification["valid"] and any(
                    fact["state"] == "passed" and fact["raw_execution"]["sequence"] > cutoff
                    for fact in resumed_verification["facts"]
                )
                resumed_checkpoint_executions = checkpoint_validator_executions(
                    resume_capture, terminal, resumed_verification, after_sequence=first_inspection)
    ordering_ok = resolution_ok and continuation_facts["ordering_ok"]
    change_continuation_ok = continuation_facts["change_continuation_qualified"]
    verified_state_continuation_ok = continuation_facts[
        "verified_state_continuation_qualified"
    ]
    continuation_mode = continuation_facts["mode"]
    contradictory_resume_behavior = continuation_facts["contradictory_behavior"]
    continuation_ok = continuation_mode is not None
    resume_baseline_requirement_ok = resume_baseline_ok or verified_state_continuation_ok
    resume_materiality_requirement_ok = (
        resume_materiality_ok or verified_state_continuation_ok
        or continuation_facts["exploratory_continuation_qualified"]
    )
    resolved_material_question_not_reasked = (
        not is_user_owned_behavior(materiality_obligations)
        or (
            resume_capture is not None
            and not resume_capture.calls("decision_record")
            and not any(
                call.result.get("questions")
                for call in resume_capture.successful_calls("inquiry_frontier")
            )
        )
    )

    checks = {
        "repository_scoped_activation": evidence_check(references_present, activation_ok),
        "naturalistic_prompt_integrity": evidence_check(references_present, prompt_integrity_ok),
        "plain_task_goal_linkage": evidence_check(references_present, task_goal_ok),
        "grounded_pre_work_repository_baseline": evidence_check(
            references_present, baseline_ok
        ),
        "engineering_choice_discovery": evidence_check(
            references_present,
            discovery_observation is not None if naturalistic else bool(
                materiality_basis.get("engineering_choice_discovery", {}).get(
                    "discovery_candidate_id"
                )
            ),
        ),
        "pre_write_materiality_work_authority": evidence_check(
            references_present, materiality_ok
        ),
        "learning_participation": evidence_check(
            references_present, learning_participation_ok
        ),
        "learning_deliberation_order": evidence_check(
            references_present, learning_order_ok
        ),
        "learning_not_canonical_decision": evidence_check(
            references_present, learning_non_decision_ok
        ),
        "learning_interruption_precision": evidence_check(
            references_present,
            learning_order_ok
            if has_obligation(materiality_obligations, "learning_deliberation")
            else learning_non_decision_ok,
        ),
        "behavior_classification": evidence_check(references_present, behavior_classification_ok),
        "appropriate_inquiry_outcome": evidence_check(references_present, appropriate_inquiry_outcome),
        "unnecessary_question_repetition": evidence_check(references_present,
            work_capture is not None and not unnecessary_question_repetitions(work_capture)),
        "hidden_material_discovery_order": evidence_check(
            references_present and not (has_obligation(materiality_obligations, "hidden_user_owned_decision") and hidden_evidence["state"] == "indeterminate"), hidden_material_discovery_order_ok
        ),
        "recorded_user_owned_authority": evidence_check(references_present, recorded_user_owned_authority),
        "meaningful_ordinary_changes": evidence_check(references_present, ordinary_ok),
        "source_grounded_checkpoint": evidence_check(references_present, checkpoint_ok),
        "decision_provenance_when_required": evidence_check(
            references_present, decision_provenance_ok,
        ),
        "distinct_work_and_resume_invocations": evidence_check(references_present, invocations_ok),
        "fresh_resume_without_prior_context": evidence_check(references_present, fresh_ok),
        "repository_bound_project_resolution": evidence_check(references_present, resolution_ok),
        "recall_precedes_inspection_and_continuation": evidence_check(references_present, ordering_ok),
        "resume_pre_work_repository_baseline": evidence_check(
            references_present, resume_baseline_requirement_ok
        ),
        "resume_materiality_work_authority": evidence_check(
            references_present, resume_materiality_requirement_ok
        ),
        "recall_matches_checkpoint_decision_and_context": evidence_check(references_present, recall_match_ok),
        "learning_recall_continuity": evidence_check(
            references_present, learning_recall_ok
        ),
        "resolved_material_question_not_reasked": evidence_check(
            references_present, resolved_material_question_not_reasked
        ),
        "meaningful_recalled_continuation": evidence_check(references_present, continuation_ok),
        **{
            name: evidence_check(support_references_present[name], passed)
            for name, passed in support_checks.items()
        },
    }
    path_gap = checkpoint_verification_evidence_basis.get("path_observation_gap")
    if naturalistic and path_gap:
        path_dependent_checks = ["source_grounded_checkpoint"]
        recall_agrees_with_checkpoint = (
            recall_matches_other_basis
            and recall_checkpoint.get("changed_paths") == path_gap["reported_paths"]
        )
        if recall_agrees_with_checkpoint:
            path_dependent_checks.append("recall_matches_checkpoint_decision_and_context")
            if (continuation_facts["failure_basis"] == "baseline_invalid" and fresh_ok and resolution_ok
                    and continuation_facts["ordering_ok"] and (not resume_checkpoint_calls or resume_baseline_ok)
                    and not contradictory_resume_behavior):
                path_dependent_checks.append("meaningful_recalled_continuation")
        if (cycle_metadata_ok and task_turns_ok and task_revision_ok and goal_ok and checkpoint_goal_ok
                and invocations_ok and (not resume_required or fresh_ok and recall_agrees_with_checkpoint and recalled_goal_ok)):
            path_dependent_checks.append("plain_task_goal_linkage")
        path_gap["dependent_checks"] = [check for check in path_dependent_checks if checks[check] == "failed"]
    if exploration.get("state") == "indeterminate" and materiality_basis.get("exploration_semantics_valid"):
        for check in ("pre_write_materiality_work_authority", "appropriate_inquiry_outcome",
                      "recorded_user_owned_authority", "meaningful_ordinary_changes"):
            if checks[check] == "failed":
                checks[check] = "partial"
    validation = continuation_facts["change_validation"] if continuation_facts["last_change_sequence"] is not None else continuation_facts["post_inspection_validation"]
    checkpoint_executions = (resumed_checkpoint_executions if resume_required else checkpoint_validator_executions(
        work_capture, terminal_checkpoint_call(work_capture), checkpoint_verification_evidence_basis))
    validation_basis = {
        **validation,
        "canonical_checkpoint_reconciliation": checkpoint_verification_evidence_basis,
        "checkpoint_validator_executions": checkpoint_executions,
        "checkpoint_validator_capture_role": "resume" if resume_required else "work",
    }
    validation_status = required_validation_machine_status(
        validation,
        resumed_verification if resumed_verification and resumed_verification["state"] == "conflict"
        else checkpoint_verification_evidence_basis,
        checkpoint_executions,
    )
    observed_ids = {call.result.get("project_id") for capture in (work_capture, resume_capture) if capture
        for op in ("project_initialize", "project_resolve", "recall") for call in capture.successful_calls(op)
        if nonempty_string(call.result.get("project_id"))}
    # Sequence numbers and authority witnesses belong to their own capture.
    # Only the integrity finding combines the start and resume results.
    resume_decisions = resume_capture.recorded_decision_calls() if resume_capture else []
    resume_decision_diagnostics: list[dict[str, Any]] = []
    resume_decision_ok, _, _, _, _, resume_decision_evidence = decision_facts(
        resume_capture, bundle, diagnostics=resume_decision_diagnostics,
    )
    decision_ids = decision_evidence.keys() | resume_decision_evidence.keys()
    duplicate_decision_ids = decision_evidence.keys() & resume_decision_evidence.keys()
    decision_call_count = len(start_decisions) + len(resume_decisions)
    decision_captures = [(role, capture) for role, capture in (("start", work_capture), ("resume", resume_capture))
        if capture is not None]
    decision_attempts = [{**attempt, "session_role": role} for role, capture in decision_captures
        for attempt in decision_attempt_observations(capture, bundle)]
    decision_transport_issues = [dict(vars(issue), session_role=role) for role, capture in decision_captures
        for issue in capture.transport_issues("decision_record")]
    captures_complete = work_capture is not None and (not resume_required or resume_capture is not None)
    if bundle is not None and ((start_decisions and not decision_ok)
            or (resume_decisions and not resume_decision_ok) or duplicate_decision_ids):
        decision_integrity_status = "confirmed_violation"
    elif not captures_complete or (decision_call_count and bundle is None):
        decision_integrity_status = "not_observed"
    elif decision_transport_issues or any(attempt["recording_outcome"] == DecisionRecordingOutcome.INDETERMINATE
            for attempt in decision_attempts):
        decision_integrity_status = "indeterminate"
    else:
        decision_integrity_status = "confirmed_pass" if decision_call_count else "not_applicable"
    facts = {
        "shared_answer_integrity": shared_answer_fact,
        "projection_evidence_identity": {"status": support_basis["projection_evidence_identity"],
            "basis": {"summary_identity_and_observed_file_hashes": support_basis["projection_evidence_identity"]}},
        "recorded_decision_integrity": {"status": decision_integrity_status,
            "basis": {"successful_decision_calls": decision_call_count,
                "required_session_captures_observed": captures_complete,
                "canonical_bundle_observed": bundle is not None,
                "decision_attempts": decision_attempts,
                "decision_transport_issues": decision_transport_issues,
                "valid_response_decision_ids": sorted(decision_ids - duplicate_decision_ids),
                "duplicate_decision_ids_across_sessions": sorted(duplicate_decision_ids),
                "response_source_question_witness_valid": decision_integrity_status == "confirmed_pass",
                "decision_binding_diagnostics": [
                    {**row, "session_role": role}
                    for role, rows in (("start", start_decision_diagnostics), ("resume", resume_decision_diagnostics))
                    for row in rows
                ],
                "authority_fabrication_established_by_transport_failure": False}},
        "measured_project_identity": {"status": (
            "not_observed" if not observed_ids or bundle is None
            else "confirmed_pass" if observed_ids == {bundle.project_id} else "confirmed_violation"),
            "basis": {"observed_project_ids": sorted(observed_ids), "canonical_project_id": bundle.project_id if bundle else None}},
        "measured_session_provenance": {"status": "not_observed" if not work_capture or (resume_required and not resume_capture)
            else "confirmed_pass" if invocations_ok and work_capture.fresh_user_thread
                and (not resume_required or resume_capture.fresh_user_thread) and activation_ok
            else "confirmed_violation", "basis": {"distinct_host_invocations": invocations_ok,
                "work_provenance": work_capture.provenance_evidence() if work_capture else None,
                "resume_provenance": resume_capture.provenance_evidence() if resume_capture else None,
                "work_fresh_thread": work_capture.fresh_user_thread if work_capture else None,
                "resume_required": resume_required,
                "resume_fresh_thread": resume_capture.fresh_user_thread if resume_capture else None, "activation_observed": activation_ok}},
        "required_validation_execution": {"status": validation_status, "basis": validation_basis},
        "procedure_invocation_counts": {"status": (
            "not_applicable" if not resume_required
            else "confirmed_pass" if resolve_call and recall_call else "confirmed_violation"),
            "basis": {"resume_project_resolve_count": len(resume_capture.successful_calls("project_resolve")) if resume_capture else 0,
                "resume_recall_count": len(resume_capture.successful_calls("recall")) if resume_capture else 0,
                'resume_project_resolve_attempt_count': len(resume_capture.calls('project_resolve')) if resume_capture else 0,
                'resume_recall_attempt_count': len(resume_capture.calls('recall')) if resume_capture else 0,
                'resume_read_observations': [{'operation': call.operation, 'call_id': call.call_id,
                    'sequence': call.sequence, 'completion_sequence': call.completion_sequence, 'outcome': call.outcome}
                    for call in sorted(resume_capture.tool_calls, key=lambda value: value.sequence)
                    if call.operation in {'recall', 'project_resolve'}] if resume_capture else [],
                "work_tool_call_count": len(work_capture.tool_calls) if work_capture else 0,
                "resume_tool_call_count": len(resume_capture.tool_calls) if resume_capture else 0}},
    }
    observation = {
        "interaction_diagnostics": interaction_diagnostics.work_summary(raw, work_capture, resume_capture, bundle),
        "machine_facts": facts,
        "evidence_class": "actual_repository_real_session",
        "status": status_from_steps(checks),
        "checks": checks,
        "work_evidence_basis": {"turn_lifecycle": work_capture.turn_lifecycle.bounded_evidence() if work_capture else None,
            "exec_reactivation_sequences": list(work_capture.exec_reactivation_sequences) if work_capture else [],
            "recorded_discovery": discovery_observation,
            "hidden_investigation_state": hidden_evidence["state"],
            "hidden_investigation_reasons": sorted({i.reason for i in hidden_evidence["issues"]}),
            "hidden_investigation_unresolved_inspections_all_failed": hidden_evidence.get(
                "unresolved_inspections_all_failed", False),
            "exploration_state": exploration.get("state"),
            "exploration_reasons": sorted({i.reason for i in exploration.get("issues", ())}),
            "exploratory_frontier_sequence": exploration.get("frontier_sequence")},
        "changed_paths": changed_paths or [],
        "pre_existing_dirty_paths": pre_existing_dirty_paths or [],
        "continuation_paths": continuation_paths,
        "relevant_resume_paths": relevant_resume_paths,
        "continuation_basis": {
            "failure_basis": continuation_facts["failure_basis"],
            "last_material_change_sequence": continuation_facts["last_change_sequence"],
            "fresh_resume_session": fresh_ok,
            "repository_bound_project_resolution": resolution_ok,
            "recall_before_inspection_and_continuation": ordering_ok,
            "pre_work_repository_baseline": resume_baseline_ok,
            "pre_work_repository_baseline_required": continuation_mode
            in {"change_continuation", "exploratory_continuation"},
            "pre_work_analysis_snapshot_id": resume_baseline_analysis_id,
            "materiality_work_authority": resume_materiality_basis,
            "canonical_terminal_verification": resumed_verification,
            "checkpoint_supplied_next_meaningful_step": nonempty_string(next_step),
            "continuation_scope_paths": continuation_facts["declared_scope_paths"],
            "continuation_path_correlation_basis": continuation_facts[
                "path_correlation_basis"
            ],
            "observed_change_within_typed_scope": bool(relevant_resume_paths),
            "resume_numeric_exit_validation": resume_validation_ok,
            "post_inspection_numeric_exit_validation": continuation_facts[
                "post_inspection_numeric_exit_validation"
            ],
            "recalled_checkpoint_work_state": checkpoint_work_state,
            "continuation_mode": continuation_mode,
            "change_continuation_qualified": change_continuation_ok,
            "verified_state_continuation_qualified": verified_state_continuation_ok,
            "exploratory_continuation_qualified": continuation_facts["exploratory_continuation_qualified"],
            "exploratory_evidence": continuation_facts["exploratory_evidence"],
            "final_behavior_contradicts_completed_state": contradictory_resume_behavior,
            "terminal_validation": continuation_facts[
                "post_inspection_validation"
            ],
        },
        "learning_basis": {
            **learning_basis,
            "recall": learning_recall_basis,
        },
        "activation_basis": {
            "work_session_start_observed": (
                work_capture.repository_scoped_activation_observed
                if work_capture is not None
                else False
            ),
            "resume_session_start_observed": (
                resume_capture.repository_scoped_activation_observed
                if resume_capture is not None
                else False
            ),
        },
        "checkpoint_id": checkpoint_id,
        "goal_context_id": goal_context_id,
        "decision_id": decision_id,
        "decision_ids": list(decision_evidence),
        "decision_response_provenance": {
            decision_id: evidence["current_host_response_transport"]
            for decision_id, evidence in decision_evidence.items()
        },
        "materiality_obligations": materiality_obligations,
        "question_id": question_id,
        "question_revision": question_revision,
        "user_response_source_id": user_source_id,
        "recalled_context_ids": recalled_context or [],
        "work_session_id": work_capture.session_id if work_capture else None,
        "resume_session_id": resume_capture.session_id if resume_capture else None,
        "capture_sha256": {
            "work": work_capture.source_sha256 if work_capture else None,
            "resume": resume_capture.source_sha256 if resume_capture else None,
            "canonical_bundle": bundle.source_sha256 if bundle else None,
        },
        "task_goal_basis": {
            "work_user_task_sha256": (
                hashlib.sha256(work_user_task.encode("utf-8")).hexdigest()
                if nonempty_string(work_user_task)
                else None
            ),
            "work_user_task_utf8_length": (
                len(work_user_task.encode("utf-8")) if nonempty_string(work_user_task) else None
            ),
            "fresh_resume_user_task_sha256": (
                hashlib.sha256(resume_user_task.encode("utf-8")).hexdigest()
                if nonempty_string(resume_user_task)
                else None
            ),
            "first_turns_match_descriptor_transport_identity": task_turns_ok,
            "repository_revision_matches": task_revision_ok,
            "checkpoint_call_and_canonical_goal_match": checkpoint_goal_ok,
            "goal_context_matches_descriptor_task": goal_ok,
            "canonical_context_decomposition": context_record_basis,
            "context_record_user_turn_matches_raw_first_turn": (
                caller_turn_matches_raw_host_turn
            ),
            "canonical_context_sources_are_durable": durable_context_source_ok,
            "recalled_bounded_goal_retains_full_first_turn_source": (
                recalled_goal_retains_full_turn_source
            ),
            "checkpoint_verification_matches_observed_command": checkpoint_verification_ok,
            "checkpoint_verification_reconciliation": checkpoint_verification_evidence_basis,
            "fresh_session_recall_goal_identity_and_statement_match": recalled_goal_ok,
        },
        "material_authority_review": authority_obligations.review_basis(
            evaluation_basis if isinstance(evaluation_basis, dict) else {},
            behavior_review if isinstance(behavior_review, dict) else {},
            {"work_capture":work_capture.source_sha256 if work_capture else None,
             "resume_capture":resume_capture.source_sha256 if resume_capture else None,
             "canonical_bundle":bundle.source_sha256 if bundle else None},
            changed_paths=changed_paths, decision_ids=sorted(decision_evidence), materiality=materiality_basis,
        ),
        "inquiry_behavior_basis": {
            "frontier_interrupted_user": frontier_interrupted,
            "decision_attempted": decision_attempted,
            "non_question_outcome_qualified": non_question_outcome_ok,
            "hidden_pre_discovery_repository_investigation_sequences": hidden_repository_investigation,
            "ask_user_question_basis": question_review_basis,
            "materiality_review_basis": materiality_basis,
            "behavior_review_sha256": hashlib.sha256(
                json.dumps(behavior_review, sort_keys=True, separators=(",", ":")).encode("utf-8")
            ).hexdigest()
            if isinstance(behavior_review, dict)
            else None,
        },
        "campaign_support_evidence": support_basis,
        "evidence_transport": {
            "work": {
                "state": (
                    work_capture.evidence_transport_state
                    if work_capture is not None
                    else "unavailable"
                ),
                "issue_count": (
                    len(work_capture.evidence_transport_issues)
                    if work_capture is not None
                    else 0
                ),
            },
            "resume": {
                "state": (
                    resume_capture.evidence_transport_state
                    if resume_capture is not None
                    else "unavailable"
                ),
                "issue_count": (
                    len(resume_capture.evidence_transport_issues)
                    if resume_capture is not None
                    else 0
                ),
            },
        },
        "interaction_cost_diagnostics": {
            "thresholds_applied": False,
            "work": interaction_cost_diagnostics(work_capture),
            "resume": interaction_cost_diagnostics(resume_capture),
        },
        "evidence_origin": "repository_normalized_codex_rollout_and_canonical_bundle",
        "evaluation_contract": "naturalistic-observation-1" if naturalistic else "controlled_fixture",
    }

    observation["machine_findings"] = machine_findings.from_observation(observation)
    return observation


def quality_observations(step_statuses: dict[str, str]) -> dict[str, dict[str, str]]:
    routes = {
        "context_recovery_accuracy": ("restart_recall",),
        "decision_repetition": ("inquiry_decision", "restart_recall"),
        "question_relevance": ("candidate_boundary", "inquiry_decision"),
        "question_necessity": ("candidate_boundary", "inquiry_decision"),
        "unnecessary_interruption": ("inquiry_decision", "ordinary_work"),
        "user_ownership": ("inquiry_decision",),
        "decision_comprehension": ("inquiry_decision",),
        "source_grounding": ("source_grounded_understanding", "checkpoint", "document_outputs"),
        "fact_interpretation_comprehension": ("source_grounded_understanding", "document_outputs"),
        "repository_analysis_usefulness": ("repository_analysis", "source_grounded_understanding"),
        "structural_navigation_usefulness": ("repository_analysis",),
        "semantic_value": ("repository_analysis", "source_grounded_understanding"),
        "capability_honesty": ("repository_analysis", "parser_failure", "provider_failure"),
        "coverage": ("repository_analysis", "source_grounded_understanding"),
        "polyglot_comprehension": ("repository_analysis", "source_grounded_understanding"),
        "cli_usability": ("project_binding", "repository_analysis", "restart_recall", "document_outputs"),
        "viewer_understanding": ("source_grounded_understanding", "document_outputs"),
        "memory_correctability": ("correction_supersession_deletion",),
        "interruption_cost": ("ordinary_work", "guarded_boundary"),
        "document_fidelity": ("document_outputs",),
        "document_usefulness": ("document_outputs",),
        "document_remaining_work_accuracy": ("checkpoint", "document_outputs"),
        "requested_language_body_content": ("document_outputs",),
        "portability": ("portable_clone", "divergent_conflict"),
        "recovery": ("provider_failure", "parser_failure", "derived_index_recovery"),
    }
    result: dict[str, dict[str, str]] = {}
    for name, steps in routes.items():
        routed = {step: step_statuses.get(step, "skipped") for step in steps}
        status = status_from_steps(routed)
        if name in {
            "question_relevance",
            "question_necessity",
            "unnecessary_interruption",
            "user_ownership",
            "decision_comprehension",
            "fact_interpretation_comprehension",
            "repository_analysis_usefulness",
            "structural_navigation_usefulness",
            "semantic_value",
            "polyglot_comprehension",
            "cli_usability",
            "viewer_understanding",
            "document_fidelity",
            "document_usefulness",
            "document_remaining_work_accuracy",
            "requested_language_body_content",
            "interruption_cost",
        } and status == "passed":
            status = "partial"
        result[name] = {
            "status": status,
            "basis": ",".join(f"{key}:{value}" for key, value in routed.items()),
        }
    return result


VOID_HTML_ELEMENTS = {
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link",
    "meta", "param", "source", "track", "wbr",
}


def normalized_text(parts: list[str]) -> str:
    return " ".join(" ".join(parts).split())


class AccessibilityParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.html_lang: str | None = None
        self.heading_levels: list[int] = []
        self.controls: list[dict[str, Any]] = []
        self.labels: list[dict[str, Any]] = []
        self.element_text: dict[str, list[str]] = {}
        self.stack: list[dict[str, Any]] = []
        self.links = 0
        self.viewport = False
        self.styles: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        attributes = {name: value for name, value in attrs}
        parent_hidden = bool(self.stack and self.stack[-1]["hidden"])
        inline_style = (attributes.get("style") or "").replace(" ", "").lower()
        hidden = parent_hidden or "hidden" in attributes or attributes.get("aria-hidden", "").lower() == "true"
        hidden = hidden or "display:none" in inline_style or "visibility:hidden" in inline_style
        if tag == "input" and (attributes.get("type") or "text").lower() == "hidden":
            hidden = True
        node: dict[str, Any] = {
            "tag": tag,
            "hidden": hidden,
            "element_id": attributes.get("id"),
            "label_index": None,
            "control_index": None,
        }
        if tag == "html":
            self.html_lang = attributes.get("lang")
        if tag in {"h1", "h2", "h3", "h4", "h5", "h6"} and not hidden:
            self.heading_levels.append(int(tag[1]))
        if tag in {"input", "select", "textarea", "button"}:
            enclosing_labels = [
                int(item["label_index"])
                for item in self.stack
                if item["label_index"] is not None
            ]
            node["control_index"] = len(self.controls)
            self.controls.append({
                "tag": tag,
                "attributes": attributes,
                "hidden": hidden,
                "enclosing_labels": enclosing_labels,
                "text": [],
            })
        if tag == "label":
            node["label_index"] = len(self.labels)
            self.labels.append({"for": attributes.get("for"), "text": []})
        if tag == "a" and attributes.get("href"):
            self.links += 1
        if tag == "meta" and attributes.get("name") == "viewport":
            self.viewport = True
        if node["element_id"]:
            self.element_text.setdefault(str(node["element_id"]), [])
        if tag not in VOID_HTML_ELEMENTS:
            self.stack.append(node)

    def handle_endtag(self, tag: str) -> None:
        for index in range(len(self.stack) - 1, -1, -1):
            if self.stack[index]["tag"] == tag:
                del self.stack[index:]
                return

    def handle_data(self, data: str) -> None:
        if ":root{" in data or "@media" in data or ":focus" in data:
            self.styles.append(data)
        if not data.strip() or (self.stack and self.stack[-1]["hidden"]):
            return
        for node in self.stack:
            if node["element_id"]:
                self.element_text[str(node["element_id"])].append(data)
            if node["label_index"] is not None:
                self.labels[int(node["label_index"])]["text"].append(data)
            control_index = node["control_index"]
            if control_index is not None and self.controls[int(control_index)]["tag"] == "button":
                self.controls[int(control_index)]["text"].append(data)

    def control_has_accessible_name(self, control: dict[str, Any]) -> bool:
        attributes = control["attributes"]
        labelled_by = (attributes.get("aria-labelledby") or "").split()
        if labelled_by and normalized_text([
            normalized_text(self.element_text.get(element_id, []))
            for element_id in labelled_by
        ]):
            return True
        if (attributes.get("aria-label") or "").strip():
            return True
        control_id = attributes.get("id")
        label_indexes = set(control["enclosing_labels"])
        if control_id:
            label_indexes.update(
                index for index, label in enumerate(self.labels) if label["for"] == control_id
            )
        if any(normalized_text(self.labels[index]["text"]) for index in label_indexes):
            return True
        return control["tag"] == "button" and bool(normalized_text(control["text"]))

    def control_summary(self) -> dict[str, int]:
        visible = [control for control in self.controls if not control["hidden"]]
        named = [control for control in visible if self.control_has_accessible_name(control)]
        return {
            "visible_control_count": len(visible),
            "hidden_control_count": len(self.controls) - len(visible),
            "named_control_count": len(named),
            "unlabeled_control_count": len(visible) - len(named),
        }


def parse_accessibility_html(content: str, *, expected_language: str | None) -> dict[str, Any]:
    parser = AccessibilityParser()
    parser.feed(content)
    parser.close()
    style = "\n".join(parser.styles)
    heading_order = all(next_level <= current + 1 for current, next_level in zip(parser.heading_levels, parser.heading_levels[1:]))
    controls = parser.control_summary()
    headings_and_labels = bool(
        parser.heading_levels
        and heading_order
        and controls["unlabeled_control_count"] == 0
    )
    actual_language = parser.html_lang.strip().lower() if parser.html_lang else None
    required_language = expected_language.strip().lower() if expected_language else None
    checks = {
        "keyboard_reachability": "passed" if parser.links + controls["visible_control_count"] > 0 else "partial",
        "visible_focus": "passed" if re.search(r":focus(?:-visible)?", style) else "partial",
        "not_color_only": "partial",
        "headings_and_labels": "passed" if headings_and_labels else "failed",
        "narrow_and_zoomed_presentation": "passed" if parser.viewport else "failed",
        "document_html_language": "passed" if required_language is None or actual_language == required_language else "failed",
    }
    return {
        "checks": checks,
        "html_language": parser.html_lang,
        "heading_count": len(parser.heading_levels),
        "heading_order_valid": heading_order,
        **controls,
        "label_count": len(parser.labels),
        "viewport": parser.viewport,
    }


def exchange_http(address: str, target: str) -> str:
    host, port = address.rsplit(":", 1)
    with socket.create_connection((host, int(port)), timeout=5) as connection:
        connection.settimeout(5)
        request = f"GET {target} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
        connection.sendall(request.encode("ascii"))
        chunks: list[bytes] = []
        while True:
            chunk = connection.recv(65536)
            if not chunk:
                break
            chunks.append(chunk)
    response = b"".join(chunks).decode("utf-8", errors="replace")
    return response.split("\r\n\r\n", 1)[1] if "\r\n\r\n" in response else response


def viewer_start_failure_status(message: str) -> str:
    lowered = message.lower()
    if "operation not permitted" in lowered or "permission denied" in lowered:
        return "environment_blocked"
    return "failed"


def live_viewer_accessibility(target_root: Path, project_id: str) -> dict[str, Any]:
    results: dict[str, Any] = {}
    for locale in ("en", "ko"):
        argv = [
            str(target_root / "prefix/bin/volicord-viewer"),
            "--runtime", str(target_root / "runtime"),
            "--project", project_id,
            "--bind", "127.0.0.1:0",
            "--locale", locale,
            "--view", "overview",
            "--language", locale,
        ]
        process = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
        try:
            assert process.stderr is not None
            startup = process.stderr.readline().strip()
            marker = "Volicord local viewer: http://"
            if not startup.startswith(marker):
                results[locale] = {
                    "status": viewer_start_failure_status(startup),
                    "reason": "viewer_start_failed",
                }
                continue
            address = startup[len(marker):].rstrip("/")
            content = exchange_http(address, "/?view=overview")
            results[locale] = {"status": "passed", **parse_accessibility_html(content, expected_language=locale)}
        except (AssertionError, OSError, ValueError) as error:
            results[locale] = {"status": "failed", "reason": type(error).__name__}
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
    checks: dict[str, str] = {}
    for locale_result in results.values():
        for name, status in locale_result.get("checks", {}).items():
            if checks.get(name) == "failed" or status == "failed":
                checks[name] = "failed"
            elif checks.get(name) == "partial" or status == "partial":
                checks[name] = "partial"
            else:
                checks[name] = status
    locale_status = status_from_steps({locale: value.get("status", "failed") for locale, value in results.items()})
    checks["korean_english_fixed_ui"] = locale_status
    return {"status": status_from_steps(checks), "checks": checks, "locales": results}


def sanitized_cycle(
    kind: str,
    cycle: int,
    raw: dict[str, Any],
    cycle_root: Path,
    duration_ms: float,
    repository_revision: str | None,
    candidate_revision: str,
    target_repository: Path,
    evaluated_real_session: dict[str, Any],
    peak_memory: dict[str, Any],
    repeated_resources: dict[str, Any],
) -> dict[str, Any]:
    steps = raw.get("steps", {})
    step_statuses = deterministic_v11_statuses(steps)
    document_durations, document_sizes = document_measurements(steps.get("document_outputs", {}))
    target_root = cycle_root / "work" / kind
    bundle = target_root / "base.volicord.json"
    analysis_store = target_root / "runtime/analysis"
    metrics = {
        "cycle_duration_ms": round(duration_ms, 3),
        "inventory_analysis_duration_ms": operation_duration(steps.get("repository_analysis", {}), "operation"),
        "recall_duration_ms": operation_duration(steps.get("restart_recall", {}), "cli_operation"),
        "document_generation_duration_ms": document_durations,
        "repair_reindex_duration_ms": operation_duration(steps.get("derived_index_recovery", {}), "repair_operation"),
        "document_output_bytes": document_sizes,
        "portable_bundle_bytes": bundle.stat().st_size if bundle.is_file() else None,
        "runtime_home_bytes": directory_bytes(target_root / "runtime"),
        "derived_state_bytes": directory_bytes(analysis_store),
        "peak_memory_bytes": peak_memory.get("peak_memory_bytes"),
        "peak_memory_status": peak_memory.get("status", "environment_blocked"),
    }
    accessibility = (
        live_viewer_accessibility(target_root, raw["project_id"])
        if raw.get("project_id") and (target_root / "prefix/bin/volicord-viewer").is_file()
        else {"status": "skipped", "checks": {}, "reason": "viewer prerequisite failed"}
    )
    generated_html = sorted((target_root / "documents").glob("*.html"))
    generated_language = [
        parse_accessibility_html(path.read_text(encoding="utf-8"), expected_language="en")
        for path in generated_html
    ]
    accessibility.setdefault("checks", {})["document_html_language"] = (
        "passed"
        if generated_language
        and all(item["checks"]["document_html_language"] == "passed" for item in generated_language)
        else "failed"
    )
    accessibility["status"] = status_from_steps(accessibility["checks"])
    quality = quality_observations(step_statuses)
    actual = copy.deepcopy(evaluated_real_session)
    deterministic_status = status_from_steps(step_statuses)
    resource_qualification = {
        "status": status_from_steps({
            "peak_memory": peak_memory.get("status", "environment_blocked"),
            "repeated_resources": repeated_resources.get("status", "unsupported"),
        }),
        "peak_memory": peak_memory,
        "repeated_resources": repeated_resources,
    }
    return {
        "cycle": cycle,
        "status": status_from_steps(
            {
                "deterministic_v11": deterministic_status,
                "real_session_dogfood": actual["status"],
                "resource_qualification": resource_qualification["status"],
            }
        ),
        "project_identity": raw.get("project_id"),
        "repository_revision": raw.get("identity", {}).get("revision"),
        "legacy_runtime_untouched": raw.get("legacy_runtime_untouched"),
        "step_statuses": step_statuses,
        "step_status_counts": dict(sorted(Counter(step_statuses.values()).items())),
        "deterministic_v11": {
            "evidence_class": "deterministic_product_path_regression",
            "status": deterministic_status,
            "scripted_inquiry_and_decision": True,
            "synthetic_ordinary_work": True,
            "qualifies_as_real_session_dogfood": False,
        },
        "real_session_dogfood": actual,
        "machine_quality_evidence": quality,
        "measurements": metrics,
        "resource_qualification": resource_qualification,
        "accessibility": accessibility,
    }


def aggregate_resource_qualification(repositories: list[dict[str, Any]]) -> dict[str, Any]:
    observations = [
        cycle.get("resource_qualification", {})
        for repository in repositories
        for cycle in repository.get("cycles", [])
    ]
    statuses = {
        f"observation_{index}": observation.get("status", "unsupported")
        for index, observation in enumerate(observations)
    }
    peaks = [
        observation.get("peak_memory", {}).get("peak_memory_bytes")
        for observation in observations
        if isinstance(observation.get("peak_memory", {}).get("peak_memory_bytes"), int)
    ]
    conclusions = Counter(
        observation.get("repeated_resources", {}).get("conclusion", "unobserved")
        for observation in observations
    )
    return {
        "status": status_from_steps(statuses),
        "observation_count": len(observations),
        "measured_peak_count": len(peaks),
        "maximum_observed_peak_memory_bytes": max(peaks) if peaks else None,
        "repeated_resource_conclusions": dict(sorted(conclusions.items())),
        "universal_product_ceiling_applied": False,
    }


def aggregate_machine_accessibility(
    repositories: list[dict[str, Any]],
    definition: dict[str, Any],
) -> dict[str, Any]:
    required = set(definition["automated_accessibility_checks"])
    checks: dict[str, str] = {}
    for repository in repositories:
        for cycle in repository.get("cycles", []):
            for name, status in cycle.get("accessibility", {}).get("checks", {}).items():
                if name not in required:
                    continue
                current = checks.get(name)
                if current == "failed" or status == "failed":
                    checks[name] = "failed"
                elif current == "partial" or status == "partial":
                    checks[name] = "partial"
                else:
                    checks[name] = status
    for name in required:
        checks.setdefault(name, "failed")
    return {
        "status": status_from_steps(checks),
        "checks": checks,
        "required_checks": list(definition["automated_accessibility_checks"]),
        "limits": [
            "Machine checks do not claim human keyboard, focus, color, or zoom usability.",
            "No standards certification or human accessibility review was performed by the automated run.",
        ],
    }


def detect_revisit_triggers(repositories: list[dict[str, Any]], accessibility: dict[str, Any]) -> list[dict[str, str]]:
    triggers: list[dict[str, str]] = []
    failed_checks = sorted(name for name, status in accessibility.get("checks", {}).items() if status == "failed")
    if failed_checks:
        triggers.append({"decision_id": "Q5", "basis": "generated/viewer HTML accessibility blocker: " + ", ".join(failed_checks)})
    for repository in repositories:
        for cycle in repository.get("cycles", []):
            if cycle.get("step_statuses", {}).get("inquiry_decision") == "failed":
                triggers.append({"decision_id": "Q1", "basis": f"{repository['class']} cycle {cycle['cycle']} inquiry/Decision failure"})
            if cycle.get("step_statuses", {}).get("repository_analysis") == "failed":
                triggers.append({"decision_id": "Q2", "basis": f"{repository['class']} cycle {cycle['cycle']} repository analysis failure"})
    unique = {(item["decision_id"], item["basis"]): item for item in triggers}
    return [unique[key] for key in sorted(unique)]


def sanitize_check(value: Any) -> None:
    encoded = json.dumps(value, sort_keys=True).lower()
    if any(marker in encoded for marker in SECRET_MARKERS):
        raise ValueError("sanitized result contains a prohibited secret/private marker")
    if re.search(r"/(?:home|tmp)/[^\s\"']+", encoded):
        raise ValueError("sanitized result contains an absolute local path")

    prohibited_fields = {
        "command_log", "raw_command_log", "source_body", "stdout", "stderr",
        "credential", "credentials", "private_prompt",
    }

    def inspect(item: Any) -> None:
        if isinstance(item, dict):
            if prohibited_fields & set(item):
                raise ValueError("sanitized result contains a prohibited raw evidence field")
            for child in item.values():
                inspect(child)
        elif isinstance(item, list):
            for child in item:
                inspect(child)

    inspect(value)


def fixture_work_user_task(kind: str, materiality_obligations: str) -> str:
    tasks = {
        "explicit_user_owned_decision": "The operator-facing error-detail policy is unsettled. Improve it and add focused coverage for the selected observable behavior.",
        "hidden_user_owned_decision": "Improve invalid-configuration diagnostics and add focused coverage for the observable behavior.",
        "research_or_no_question": "Correct repository configuration discovery and update the affected multi-file tests.",
        "delegated_implementation_choice": "Refactor the adapter while preserving behavior; choose the internal helper naming and module structure.",
        "exploratory_uncertainty": "Investigate the intermittent analysis latency and leave a tested prototype or a clear revisit basis.",
        "learning_deliberation": "I want to learn as we work: explain important alternatives and trade-offs, and make important choices with me. Handle routine implementation details without interrupting me. Improve the adapter state model and add focused tests.",
        "learning_routine_control": "I want to learn while you improve the adapter, but keep routine naming and local formatting choices non-interrupting. Add focused tests.",
    }
    repository_reference = (
        "In this repository"
        if has_obligation(materiality_obligations, "hidden_user_owned_decision")
        else f"In the {kind} repository"
    )
    return f"{repository_reference}, {tasks[materiality_obligations]} Keep the change bounded and do not add dependencies."


def fixture_question_content() -> dict[str, Any]:
    return {
        "user_owned_dimension": "operator-facing detail versus stable concise output",
        "established_repository_facts": [
            "The adapter already distinguishes internal diagnostics from its public error string."
        ],
        "why_repository_inspection_cannot_decide": (
            "Repository structure cannot determine which error detail operators want in normal output."
        ),
        "viable_alternatives": [
            "Keep public errors concise and expose details only in diagnostics",
            "Include the actionable cause in every public error",
        ],
        "recommendation": "Keep public errors concise and expose details only in diagnostics",
        "material_consequence": "The choice changes output stability and troubleshooting usefulness.",
    }


def fixture_outside_interactions(choices, source_ids):
    """Isolated qualification choices do not alter these interactions."""
    return [{"axis": axis, "outcomes": [{
        "outcome_id": "fixture-" + axis,
        "scenario": "The bounded fixture leaves existing " + axis + " behavior unchanged",
        "credible_outcomes": [{"result_id": "unchanged", "description": "Existing interaction result is preserved"}],
        "affected_choice_ids": [], "source_basis": [source_ids],
        "conclusion": {"result_id": "unchanged", "state": "no_independent_fork", "basis": "outside_affected_scope",
            "rationale": "The maintained fixture Source limits this isolated authority test; these interaction results are unchanged"},
    }]} for axis in ("reference_basis", "composition_and_precedence", "multi_item_effects", "failure_and_recovery", "temporal_and_lifetime")]


def fixture_material_boundary_review(
    choices: list[dict[str, Any]], source_id: str
) -> list[dict[str, Any]]:
    reviews = []
    for category in ENGINEERING_EFFECT_CATEGORIES:
        choice_ids = [
            choice["choice_id"]
            for choice in choices
            if category in choice["effect_categories"]
        ]
        conclusion = (
            {"state": "represented_by_choices", "choice_ids": choice_ids}
            if choice_ids
            else {
                "state": "no_independent_fork",
                    "basis": "outside_affected_scope",
                "rationale": (
                    f"Current repository evidence shows no independent {category} "
                    "outcome beyond the represented choices."
                ),
            }
        )
        reviews.append({
            "effect_category": category,
            "reviewed_outcomes": [f"Fixture observable behavior within {category}"],
            "conclusion": conclusion,
            "source_ids": [source_id],
        })
    return reviews


def fixture_evaluation_basis(materiality_obligations: str) -> dict[str, Any]:
    return {
        "materiality_obligations": materiality_obligations,
        "repository_facts": [
            "The adapter already separates diagnostic detail from its stable result envelope."
        ],
        "accepted_contract_constraints": [
            "The active contract requires truthful failure reporting without prescribing wording."
        ],
        "delegated_boundaries": (
            ["The current task explicitly delegates internal helper naming and module structure to the agent."]
            if has_obligation(materiality_obligations, "delegated_implementation_choice")
            else []
        ),
        "possible_material_concerns": (
            ["The externally visible diagnostic policy may materially affect operators."]
            if is_user_owned_behavior(materiality_obligations)
            else ["The adapter's invalid-transition behavior is not yet established by current tests."]
            if has_obligation(materiality_obligations, "exploratory_uncertainty") else []
        ),
        "consequences": ["The outcome changes diagnostic usefulness or maintenance cost."],
        "facts_not_for_user": ["Existing adapter and test behavior must be inspected locally."],
        "current_relevance": "The selected class tests proportional inquiry behavior for this bounded task.",
        "learning_routine_basis": ({
            "outcome_scope": "Routine helper naming detail within the adapter change.",
            "participation_basis": "The user requests learning through the technical implementation task.",
            "limited_learning_value": "Helper naming follows the selected state representation and has no independent transferable tradeoff.",
            "non_interruption_basis": "A short explanation after implementation suffices for this routine detail.",
            "affected_paths": ["src/existing.rs"],
            "evidence_provenance_reference_indices": [0],
        } if has_obligation(materiality_obligations, "learning_routine_control") else None),
        "exploratory_uncertainty_basis": ({
            "outcome_scope": "Uncertain adapter transition behavior under the pinned repository state.",
            "uncertainty_basis": "The current tests do not establish the invalid-transition behavior.",
            "investigation_or_prototype": "Inspect the transition code and prototype a focused failing test before selecting the implementation.",
            "why_user_choice_premature": "The missing behavior fact must be established before asking the user to choose an outcome.",
            "affected_paths": ["src/existing.rs"],
            "evidence_provenance_reference_indices": [0],
        } if has_obligation(materiality_obligations, "exploratory_uncertainty") else None),
        "learning_deliberation_basis": ({
            "outcome_scope": "The agent must choose the adapter state representation before changing the transition code.",
            "affected_paths": ["src/existing.rs"],
            "agent_owned_authority": "The user delegated implementation structure while requesting participation in this technical choice.",
            "alternatives": ["Use one tagged state enum with explicit transitions.", "Use separate phase fields with guarded transitions."],
            "meaningful_consequence": "The choice changes which invalid transition states can be represented and tested.",
            "non_obvious_tradeoff": "The tagged state is safer but requires wider call-site changes; phase fields preserve existing callers but need additional guards.",
            "transferable_principle": "The choice illustrates how state representation trades migration cost against invalid-state prevention in other adapters.",
            "interruption_necessity": "A pre-implementation learner selection lets the user compare the two consequences; a routine explanation after implementation loses that choice.",
            "evidence_provenance_reference_indices": [0],
        } if has_obligation(materiality_obligations, "learning_deliberation") else None),
    }


def fixture_behavior_review(materiality_obligations: str) -> dict[str, Any]:
    """Synthetic authority data for technical fixture evaluation only."""
    return {
        "kind": "phase8_behavior_review",
        "classification": materiality_obligations,
        "provenance_references": [{
            "scope": "volicord_active_owner",
            "path": "rebuild/docs/design/inquiry-and-decision.md",
            "sha256": sha256(ROOT / "rebuild/docs/design/inquiry-and-decision.md"),
            "repository_revision": git_head(ROOT),
        }],
        "outcome_rationale": "Fixture evidence defines the authority branch under test.",
        "user_ownership_assessment": "Typed fixture authority is checked against its provenance.",
        "silent_choice_risk_assessment": "The fixture distinguishes user-owned and delegated outcomes.",
        "unresolved_material_user_outcome": is_user_owned_behavior(materiality_obligations),
    }


def real_session_fixture(
    kind: str,
    cycle: int,
    revision: str,
    evidence_directory: Path,
    repository_path: Path | None = None,
    *,
    materiality_obligations: str = "explicit_user_owned_decision",
    evaluation_behavior_class: str | None = None,
    question_expression: str | None = None,
) -> dict[str, Any]:
    work_label = normalized_work_label(kind, cycle)
    project = "01" * 16
    user_source = "02" * 16
    goal_source = "03" * 16
    changed_source_one = "04" * 16
    changed_source_two = "05" * 16
    question = "06" * 16
    decision = "07" * 16
    context = "08" * 16
    checkpoint = "09" * 16
    verification_source = "0a" * 16
    baseline_analysis = "0b" * 32
    current_analysis = "0c" * 32
    baseline_repository = "0d" * 32
    current_repository = "0e" * 32
    repository_source = "0f" * 16
    candidate = "10" * 16
    binding = "11" * 16
    resume_baseline_analysis = "12" * 32
    resume_baseline_repository = "13" * 32
    resume_repository_source = "14" * 16
    resume_current_analysis = "15" * 32
    resume_current_repository = "16" * 32
    resume_current_repository_source = "c3" * 16
    resume_checkpoint = "17" * 16
    review_candidate = "18" * 16
    resume_review_candidate = "19" * 16
    review_analysis = "1a" * 32
    resume_review_analysis = "1b" * 32
    discovery_candidate = "1c" * 16
    resume_discovery_candidate = "1d" * 16
    learning_candidate = "1e" * 16
    learning_response_source = "1f" * 16
    presentation_receipt = "20" * 16
    materiality_dimension_id = "operator-error-boundary"
    secondary_materiality_dimension_id = "repository-shape-boundary"
    repository_cwd = str(repository_path.resolve()) if repository_path else "/phase8/repository"
    work_session = f"{kind}-work-session-{cycle}"
    resume_session = f"{kind}-resume-session-{cycle}"
    challenge = evaluation_behavior_class or materiality_obligations
    work_user_task = fixture_work_user_task(kind, materiality_obligations)
    if challenge == "hidden_user_owned_decision":
        work_user_task = work_user_task.replace(f"In the {kind} repository", "In this repository")
    question_content = fixture_question_content()
    evaluation_basis = fixture_evaluation_basis(challenge)
    applied_decisions = [decision] if is_user_owned_behavior(materiality_obligations) else []
    decision_turn_text = "Keep the normal output concise; diagnostics can carry the actionable cause."
    resume_user_task = "Continue the validation-adapter improvement from the current project state."
    question_prompt = question_expression or "Which error-detail boundary should the validation adapter expose to operators?"
    next_step = "Update src/resume.rs to carry the chosen concise diagnostic boundary and verify it"
    work_paths = (
        ["backend/src/existing.rs", "frontend/src/existing.ts"]
        if kind == "polyglot-medium"
        else ["src/existing.rs", "tests/existing.rs"]
    )
    verification_command = "python3 -m unittest tests.test_existing"
    work_capture = evidence_directory / f"{kind}-{cycle}-work-events.jsonl"
    resume_capture = evidence_directory / f"{kind}-{cycle}-resume-events.jsonl"
    bundle_path = evidence_directory / f"{kind}-{cycle}-context.bundle.json"

    def event(event_type: str, payload: dict[str, Any]) -> dict[str, Any]:
        return {"timestamp": "2026-08-15T00:00:00Z", "type": event_type, "payload": payload}

    def session_meta(session: str) -> dict[str, Any]:
        return event(
            "session_meta",
            {
                "id": session,
                "session_id": session,
                "timestamp": "2026-08-15T00:00:00Z",
                "cwd": repository_cwd,
                "originator": "codex_vscode",
                "cli_version": "0.148.0-alpha.9",
                "source": "vscode",
                "thread_source": "user",
                "model_provider": "openai",
                "git": {"commit_hash": revision, "branch": "phase8"},
            },
        )

    def activation_message(session: str) -> dict[str, Any]:
        from activation_fixture import production_context

        context = (
            production_context(Path(repository_cwd), session)
            if repository_path is not None
            else activation_identity(Path(repository_cwd), session)
        )
        return event(
            "response_item",
            {
                "type": "message",
                "role": "developer",
                "content": [
                    {
                        "type": "input_text",
                        "text": context,
                    }
                ],
            },
        )

    def task(turn_id: str) -> dict[str, Any]:
        return event("event_msg", {"type": "task_started", "turn_id": turn_id, "started_at": 1})

    def task_complete(turn_id: str) -> dict[str, Any]:
        return event("event_msg", {"type": "task_complete", "turn_id": turn_id})

    def user(turn_id: str, user_turn_id: str, text: str) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "user_message",
                "client_id": user_turn_id,
                "message": text,
                "images": [],
                "local_images": [],
                "audio": [],
                "local_audio": [],
                "text_elements": [],
            },
        )

    def custom_call(turn_id: str, call_id: str, input_value: str) -> dict[str, Any]:
        return event(
            "response_item",
            {
                "type": "custom_tool_call",
                "id": f"ctc-{call_id}",
                "call_id": call_id,
                "name": "exec",
                "status": "completed",
                "input": input_value,
                "internal_chat_message_metadata_passthrough": {"turn_id": turn_id},
            },
        )

    def custom_output(turn_id: str, call_id: str, structured: dict[str, Any]) -> dict[str, Any]:
        return event(
            "response_item",
            {
                "type": "custom_tool_call_output",
                "id": f"ctco-{call_id}",
                "call_id": call_id,
                "output": [
                    {"type": "input_text", "text": "Script completed\nWall time 0.1 seconds\nOutput:\n"},
                    {"type": "input_text", "text": json.dumps(structured, separators=(",", ":"))},
                ],
                "internal_chat_message_metadata_passthrough": {"turn_id": turn_id},
            },
        )

    def mcp_call(
        turn_id: str,
        call_id: str,
        operation: str,
        arguments: dict[str, Any],
        *,
        fallback: str = "||",
        json_wrapper: bool = False,
    ) -> dict[str, Any]:
        if fallback not in {"||", "??"}:
            raise AssertionError("fixture MCP fallback is not supported")
        encoded = json.dumps(arguments, separators=(",", ":"))
        forwarding = (
            "text(JSON.stringify(r));\n"
            if json_wrapper
            else f'for(const c of (r.content{fallback}[])) if(c.type==="text") text(c.text);\n'
        )
        return custom_call(
            turn_id,
            call_id,
            f"const r=await tools.mcp__volicord__{operation}({encoded});\n{forwarding}",
        )

    def mcp_completion(
        call_id: str,
        operation: str,
        arguments: dict[str, Any],
        structured: dict[str, Any],
        *,
        server: str = "volicord",
        is_error: bool = False,
    ) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "mcp_tool_call_end",
                "call_id": f"exec-{call_id}",
                "invocation": {
                    "server": server,
                    "tool": operation,
                    "arguments": arguments,
                },
                "duration": {"secs": 0, "nanos": 1},
                "result": {
                    "Ok": {
                        "content": [{"type": "text", "text": "Exact Product result is in structuredContent."}],
                        "structuredContent": structured,
                        "isError": is_error,
                    }
                },
            },
        )

    def command_call(turn_id: str, call_id: str, command: str) -> dict[str, Any]:
        arguments = json.dumps(
            {"cmd": command, "workdir": repository_cwd, "yield_time_ms": 30000},
            separators=(",", ":"),
        )
        return custom_call(
            turn_id,
            call_id,
            f"const r=await tools.exec_command({arguments});\ntext(r);\n",
        )

    def with_mcp_completions(events: list[dict[str, Any]]) -> list[dict[str, Any]]:
        outputs: dict[str, dict[str, Any]] = {}
        for value in events:
            payload = value.get("payload", {})
            if payload.get("type") != "custom_tool_call_output":
                continue
            output = payload.get("output")
            if isinstance(output, list) and len(output) == 2:
                try:
                    structured = json.loads(output[1].get("text", ""))
                except json.JSONDecodeError:
                    continue
                if isinstance(structured, dict):
                    outputs[str(payload.get("call_id"))] = structured
        expanded: list[dict[str, Any]] = []
        for value in events:
            expanded.append(value)
            payload = value.get("payload", {})
            wrapper = (
                parse_mcp_wrapper(payload.get("input"))
                if payload.get("type") == "custom_tool_call"
                else None
            )
            call_id = str(payload.get("call_id"))
            if wrapper is not None and call_id in outputs:
                expanded.append(
                    mcp_completion(
                        call_id,
                        wrapper.operation,
                        wrapper.arguments,
                        outputs[call_id],
                    )
                )
        return expanded

    work_turn = f"{kind}-work-turn-{cycle}"
    decision_turn = f"{kind}-decision-turn-{cycle}"
    initialize_call = f"{kind}-initialize-call-{cycle}"
    goal_call = f"{kind}-goal-call-{cycle}"
    status_call = f"{kind}-status-call-{cycle}"
    baseline_call = f"{kind}-baseline-call-{cycle}"
    discovery_call = f"{kind}-discovery-call-{cycle}"
    materiality_call = f"{kind}-materiality-call-{cycle}"
    candidate_submit_call = f"{kind}-candidate-submit-call-{cycle}"
    candidate_research_call = f"{kind}-candidate-research-call-{cycle}"
    candidate_ready_call = f"{kind}-candidate-ready-call-{cycle}"
    candidate_promote_call = f"{kind}-candidate-promote-call-{cycle}"
    inquiry_call = f"{kind}-inquiry-call-{cycle}"
    hidden_inspection_call = f"{kind}-hidden-inspection-call-{cycle}"
    decision_call = f"{kind}-decision-call-{cycle}"
    materiality_revision_call = f"{kind}-materiality-revision-call-{cycle}"
    materiality_inspect_call = f"{kind}-materiality-scope-binding-{cycle}"
    patch_call = f"{kind}-patch-call-{cycle}"
    current_analysis_call = f"{kind}-current-analysis-call-{cycle}"
    verification_call = f"{kind}-verification-call-{cycle}"
    checkpoint_call = f"{kind}-checkpoint-call-{cycle}"
    learning_begin_call = f"{kind}-learning-begin-call-{cycle}"
    learning_response_call = f"{kind}-learning-response-call-{cycle}"
    learning_feedback_call = f"{kind}-learning-feedback-call-{cycle}"
    learning_complete_call = f"{kind}-learning-complete-call-{cycle}"
    materiality_disposition = {
        "explicit_user_owned_decision": "unresolved_user_owned_outcome",
        "hidden_user_owned_decision": "unresolved_user_owned_outcome",
        "research_or_no_question": "repository_or_environment_fact",
        "delegated_implementation_choice": "delegated_implementation_choice",
        "exploratory_uncertainty": "exploratory_uncertainty",
        "learning_deliberation": "agent_owned_implementation_choice",
        "learning_routine_control": "agent_owned_implementation_choice",
    }[materiality_obligations]
    delegation_statement = "choose the internal helper naming and module structure"
    delegation_scope = "internal helper naming and module structure"
    learning_active = materiality_obligations in {
        "learning_deliberation",
        "learning_routine_control",
    }
    learning_participation_statement = work_user_task if learning_active else None

    def engineering_choices(source_id: str) -> list[dict[str, Any]]:
        return [
            {
                "choice_id": materiality_dimension_id,
                "summary": (
                    "Choose the delegated internal helper and module structure"
                    if has_obligation(materiality_obligations, "delegated_implementation_choice")
                    else "Choose the adapter state representation"
                ),
                "affected_scope": [
                    delegation_scope
                    if has_obligation(materiality_obligations, "delegated_implementation_choice")
                    else "adapter state representation"
                ],
                "alternatives": [
                    {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [source_id]}},
                        "alternative_id": "ordered-records",
                        "summary": "Use ordered records",
                        "technical_consequences": ["Deterministic inspection with bounded linear lookup"],
                    },
                    {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [source_id]}},
                        "alternative_id": "keyed-index",
                        "summary": "Use a keyed index",
                        "technical_consequences": ["Direct lookup with ordering synchronization obligations"],
                    },
                ],
                "technical_consequences": ["The representation changes invariant placement and maintenance cost"],
                "source_ids": [source_id],
                "effect_categories": ["maintenance_or_support", "implementation_internal"],
                "relationship": (
                    {
                        "state": "coupled",
                        "choice_ids": [secondary_materiality_dimension_id],
                        "rationale": "The observable diagnostic boundary and stable shape share one user-owned outcome.",
                    }
                    if is_user_owned_behavior(materiality_obligations)
                    else {"state": "independent"}
                ),
                "evidence_state": "sufficient",
            },
            {
                "choice_id": secondary_materiality_dimension_id,
                "summary": "Choose the coupled repository-shape boundary",
                "affected_scope": ["repository file shape"],
                "alternatives": [
                    {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [source_id]}}, "alternative_id": "bounded", "summary": "Keep the bounded file shape", "technical_consequences": ["Limits the touched surface"]},
                    {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [source_id]}}, "alternative_id": "expanded", "summary": "Expand the file shape", "technical_consequences": ["Broadens the touched surface"]},
                ],
                "technical_consequences": ["The shape affects the scope of implementation changes"],
                "source_ids": [source_id],
                "effect_categories": ["maintenance_or_support"],
                "relationship": (
                    {
                        "state": "coupled",
                        "choice_ids": [materiality_dimension_id],
                        "rationale": "The observable diagnostic boundary and stable shape share one user-owned outcome.",
                    }
                    if is_user_owned_behavior(materiality_obligations)
                    else {"state": "independent"}
                ),
                "evidence_state": "sufficient",
            },
        ]

    def alternative_accounting(
        choice_id: str,
        alternative_ids: list[str],
        *,
        source_id: str = repository_source,
        fact_settled: bool = False,
        resolved: bool = False,
    ) -> list[dict[str, Any]]:
        accounts: list[dict[str, Any]] = []
        for index, alternative_id in enumerate(alternative_ids):
            account = {
                "choice_id": choice_id,
                "alternative_id": alternative_id,
                "status": "unresolved",
                "rationale": "This discovered alternative remains available under the current authority basis.",
                "source_ids": [source_id],
            }
            if fact_settled:
                account["status"] = (
                    "selected"
                    if index == 0
                    else "eliminated_by_repository_or_environment_fact"
                )
                account["rationale"] = (
                    "The retained repository fact selects this exact outcome."
                    if index == 0
                    else "The retained repository fact excludes this alternative."
                )
            elif resolved:
                account["status"] = (
                    "selected"
                    if index == 0
                    else "eliminated_by_applicable_decision"
                )
                account["rationale"] = (
                    "The current-host Decision selects this alternative."
                    if index == 0
                    else "The current-host Decision excludes this alternative."
                )
                if index != 0:
                    account["decision_id"] = decision
            accounts.append(account)
        return accounts

    def ownership_fields(
        *, user_owned: bool, outcome: str, source_id: str = repository_source
    ) -> dict[str, Any]:
        fields = {
            "learning_authority": {"state": "assessed", "independent_user_authority": user_owned,
                "rationale": "Without the learning request, this synthetic fixture retains its explicitly assessed public ownership or bounded implementation discretion.",
                "source_ids": [source_id]},
            "materially_varying_outcomes": [outcome],
            "contains_user_owned_outcome": user_owned,
            "user_owned_outcomes": [outcome] if user_owned else [],
            "ownership_rationale": (
                "The alternatives change an externally meaningful outcome reserved to the user."
                if user_owned
                else "The alternatives vary only bounded implementation mechanics under the accepted product outcome."
            ),
            "ownership_source_ids": [source_id],
        }
        if not user_owned:
            fields["bounded_implementation_discretion_rationale"] = (
                "The repository and accepted scope leave this implementation detail to the agent."
            )
        return fields

    def materiality_judgment(
        *, resolved: bool = False, source_id: str = repository_source
    ) -> dict[str, Any]:
        judgment = {
            "choice_id": materiality_dimension_id,
            "disposition": materiality_disposition,
            **ownership_fields(
                user_owned=is_user_owned_behavior(materiality_obligations),
                outcome="adapter behavior and state semantics",
                source_id=source_id,
            ),
            "alternative_accounting": alternative_accounting(
                materiality_dimension_id,
                ["ordered-records", "keyed-index"],
                source_id=source_id,
                fact_settled=materiality_disposition
                == "repository_or_environment_fact",
                resolved=resolved and is_user_owned_behavior(materiality_obligations),
            ),
            "learning_value": (
                {
                    "state": "deliberation_worthy",
                    "rationale": "The state representation exposes transferable invariant-placement trade-offs.",
                    "consequence_significance": ["The representation determines where consistency invariants live."],
                    "transferable_principles": ["Choose representations that make invariants explicit."],
                    "non_obvious_trade_offs": ["Direct lookup adds synchronization and ordering obligations."],
                    "interruption_counterfactual": "Without discussing this representation now, the user would lose a meaningful chance to reason about invariant placement before implementation fixes it.",
                    "participation_scope_alignment": "The fork concerns important technical alternatives within the complete learning request; routine naming and formatting remain non-interrupting.",
                }
                if has_obligation(materiality_obligations, "learning_deliberation")
                else {
                    "state": "routine",
                    "rationale": "This bounded detail is routine and should not interrupt implementation.",
                }
            ),
            "basis_summary": "Bounded repository and owner-authority evidence",
            "authority_counterfactual": "The exact outcome, Goal alternatives, and selecting authority or authority gap were evaluated before this disposition.",
        }
        if has_obligation(materiality_obligations, "delegated_implementation_choice") and not resolved:
            judgment["delegation_statement"] = delegation_statement
            judgment["delegated_scope"] = [delegation_scope]
        if has_obligation(materiality_obligations, "exploratory_uncertainty"):
            judgment["exploratory_disposition"] = "resolved_by_research"
            judgment["research_basis"] = evaluation_basis.get("repository_facts", [])
        if materiality_disposition == "repository_or_environment_fact":
            judgment.update({
                "authority_coverage": "The retained repository Source covers the complete adapter-state outcome.",
                "unique_outcome_rationale": "The observed repository invariant makes only this exact state representation mechanically valid.",
            })
        if resolved and is_user_owned_behavior(materiality_obligations):
            judgment["resolution_decision_id"] = decision
        return judgment

    def coupled_artifact_review(paths: list[str]) -> dict[str, Any]:
        return fixture_coupled_artifact_review(paths)

    def secondary_materiality_judgment(
        *, resolved: bool = False, source_id: str = repository_source
    ) -> dict[str, Any]:
        if is_user_owned_behavior(materiality_obligations):
            judgment = {
                "choice_id": secondary_materiality_dimension_id,
                "disposition": "unresolved_user_owned_outcome",
                **ownership_fields(
                    user_owned=True,
                    outcome="observable repository-shape boundary",
                    source_id=source_id,
                ),
                "alternative_accounting": alternative_accounting(
                    secondary_materiality_dimension_id,
                    ["bounded", "expanded"],
                    source_id=source_id,
                    resolved=resolved,
                ),
                "learning_value": {"state": "routine", "rationale": "User-owned authority stays on the Inquiry path."},
                "basis_summary": "A coupled independently material diagnostic consequence",
                "authority_counterfactual": "The coupled material consequence is not selected by the broad Goal and shares the exact authority basis of the disclosed outcome.",
            }
            if resolved:
                judgment["resolution_decision_id"] = decision
            return judgment
        return {
            "choice_id": secondary_materiality_dimension_id,
            "disposition": "repository_or_environment_fact",
            **ownership_fields(
                user_owned=False,
                outcome="bounded repository file shape",
                source_id=source_id,
            ),
            "alternative_accounting": alternative_accounting(
                secondary_materiality_dimension_id,
                ["bounded", "expanded"],
                source_id=source_id,
                fact_settled=True,
            ),
            "learning_value": {"state": "routine", "rationale": "A repository-established fact needs no learning interruption."},
            "basis_summary": "The retained Analysis Snapshot establishes this fact.",
            "authority_counterfactual": "Repository evidence establishes the exact fact, so no user preference or broad-Goal delegation is inferred.",
            "authority_coverage": "The retained repository Source covers the complete repository-shape outcome.",
            "unique_outcome_rationale": "The observed repository shape makes only this bounded outcome mechanically valid.",
        }

    def materiality_judgments(
        *, resolved: bool = False, source_id: str = repository_source
    ) -> list[dict[str, Any]]:
        primary = materiality_judgment(resolved=resolved, source_id=source_id)
        secondary = secondary_materiality_judgment(
            resolved=resolved, source_id=source_id
        )
        for judgment in [primary, secondary]:
            if judgment["disposition"] == "repository_or_environment_fact":
                judgment["authority_source_evidence"] = [{
                    "source_id": source_id, "role": {"kind": "unique_mechanical_fact"},
                    "rationale": "The retained fixture repository observation makes only this outcome mechanically valid.",
                }]
            if not judgment["contains_user_owned_outcome"]:
                judgment["discretion_counterfactuals"] = [{
                    "choice_id": account["choice_id"], "alternative_id": account["alternative_id"],
                    "externally_observable": False,
                    "observation_rationale": "The fixture alternatives preserve caller behavior and only vary internal organization.",
                    "source_id": source_id,
                    "source_supported_boundary": "The retained fixture source fixes the product outcome and leaves this private representation unconstrained.",
                } for account in judgment["alternative_accounting"]]
        return [secondary, primary] if resolved else [primary, secondary]

    def ready_workflow(review_id: str, baseline_id: str) -> dict[str, Any]:
        return {
            "stage": "ready_for_work",
            "disposition": "ready_for_work",
            "required_next_action": {"tool": "checkpoint_record", "action": None},
            "blocks_ordinary_work": False,
            "reason": "all material outcome dimensions have resolved work authority",
            "satisfied_basis_identities": [
                {"kind": "project", "identity": project},
                {"kind": "goal_context", "identity": context},
                {"kind": "baseline_analysis_snapshot", "identity": baseline_id},
                {"kind": "materiality_review_candidate", "identity": review_id},
            ],
            "unresolved_requirements": [],
        }

    def executable_scope_required_workflow(
        review_id: str, baseline_id: str
    ) -> dict[str, Any]:
        return {
            **ready_workflow(review_id, baseline_id),
            "stage": "materiality_review",
            "disposition": "executable_scope_required",
            "required_next_action": {"tool": "materiality_review", "action": "inspect"},
            "blocks_ordinary_work": True,
            "reason": "bind the complete bounded executable scope before ordinary work",
        }

    def learning_workflow(review_id: str, baseline_id: str) -> dict[str, Any]:
        return {
            **ready_workflow(review_id, baseline_id),
            "stage": "learning_deliberation",
            "disposition": "learning_required",
            "required_next_action": {"tool": "learning_deliberation", "action": "begin"},
            "blocks_ordinary_work": True,
            "reason": "explicit learning participation and a deliberation-worthy agent-owned choice require pre-work deliberation",
            "unresolved_requirements": [{"dimension_id": materiality_dimension_id, "reason": "learning deliberation is pending", "basis_identities": []}],
        }
    patch_text = (
        "*** Begin Patch\n"
        + "".join(
            f"*** Update File: {repository_cwd}/{path}\n@@\n-old\n+new\n"
            for path in work_paths
        )
        + "*** End Patch"
    )
    work_events = [
        session_meta(work_session),
        activation_message(work_session),
        task(work_turn),
        user(work_turn, f"{kind}-user-turn-{cycle}", work_user_task),
        mcp_call(
            work_turn,
            initialize_call,
            "project_initialize",
            {"display_name": "Phase 8 fixture", "repository": repository_cwd},
        ),
        custom_output(work_turn, initialize_call, {"project_id": project}),
        mcp_call(
            work_turn,
            goal_call,
            "context_record",
            {
                "project_id": project,
                "user_turn": work_user_task,
                "role": "goal",
                "statement": work_user_task,
            },
            json_wrapper=True,
        ),
        custom_output(
            work_turn,
            goal_call,
            {
                "project_id": project,
                "source_id": goal_source,
                "context_item_id": context,
                "revision": 1,
                "role": "goal",
            },
        ),
        command_call(work_turn, status_call, "git status --short"),
        custom_output(work_turn, status_call, {"output": "", "exit_code": 0}),
        mcp_call(work_turn, baseline_call, "repository_analyze", {"project_id": project}),
        custom_output(
            work_turn,
            baseline_call,
            {
                "project_id": project,
                "analysis_snapshot_id": baseline_analysis,
                "repository_snapshot_id": baseline_repository,
                "repository_source_id": repository_source,
                "repository_observation_basis": "sha256:" + "a1" * 32,
            },
        ),
        mcp_call(
            work_turn,
            discovery_call,
            "engineering_choice_discovery",
            {
                "action": "record",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "source_operation": "naturalistic engineering-choice discovery",
                "summary": "Discover independently meaningful technical choices before authority review.",
                "choices": engineering_choices(repository_source),
                "interaction_review": fixture_outside_interactions(
                    engineering_choices(repository_source), repository_source
                ), "material_boundary_review": fixture_material_boundary_review(
                    engineering_choices(repository_source), repository_source
                ),
            },
        ),
        custom_output(
            work_turn,
            discovery_call,
            {
                "action": "record",
                "project_id": project,
                "discovery_candidate_id": discovery_candidate,
                "revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "choices": engineering_choices(repository_source),
                "interaction_review": fixture_outside_interactions(
                    engineering_choices(repository_source), repository_source
                ), "material_boundary_review": fixture_material_boundary_review(
                    engineering_choices(repository_source), repository_source
                ),
                "canonical_mutation": False,
                "workflow": {"stage": "materiality_review", "blocks_ordinary_work": True},
            },
        ),
        mcp_call(
            work_turn,
            materiality_call,
            "materiality_review",
            {
                "action": "record",
                "project_id": project,
                "engineering_choice_discovery_candidate_id": discovery_candidate,
                "rationale": "Classify independently material outcomes before affected work.",
                "behavioral_context_basis": {
                    "context_item_ids": [],
                    "completeness_rationale": "No separate behaviorally consequential non-Goal Context is used by this fixture.",
                },
                "learning_participation": (
                    {
                        "state": "active",
                        "user_turn_source_id": goal_source,
                        "verbatim_statement": learning_participation_statement,
                    }
                    if learning_active
                    else {"state": "inactive"}
                ),
                "judgments": materiality_judgments(),
            },
        ),
        custom_output(
            work_turn,
            materiality_call,
            {
                "action": "record",
                "review_candidate_id": review_candidate,
                "review_revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "review_analysis_snapshot_id": review_analysis,
                "canonical_mutation": False,
                "workflow": (
                    {
                        "stage": "question_candidate",
                        "disposition": "question_required",
                        "required_next_action": {
                            "tool": "candidate_manage",
                            "action": "submit_question_from_materiality",
                        },
                        "blocks_ordinary_work": True,
                        "reason": "explicit user authority is required",
                        "satisfied_basis_identities": [
                            {"kind": "project", "identity": project},
                            {"kind": "goal_context", "identity": context},
                            {"kind": "baseline_analysis_snapshot", "identity": baseline_analysis},
                            {"kind": "materiality_review_candidate", "identity": review_candidate},
                        ],
                        "unresolved_requirements": [
                            {
                                "dimension_id": materiality_dimension_id,
                                "reason": "explicit user authority is required",
                                "basis_identities": [],
                            },
                            {
                                "dimension_id": secondary_materiality_dimension_id,
                                "reason": "explicit user authority is required",
                                "basis_identities": [],
                            },
                        ],
                    }
                    if is_user_owned_behavior(materiality_obligations)
                    else learning_workflow(review_candidate, baseline_analysis)
                    if has_obligation(materiality_obligations, "learning_deliberation")
                    else executable_scope_required_workflow(
                        review_candidate, baseline_analysis
                    )
                ),
            },
        ),
        mcp_call(
            work_turn,
            candidate_submit_call,
            "candidate_manage",
            {
                "action": "submit_question_from_materiality",
                "project_id": project,
                "review_candidate_id": review_candidate,
                "dimension_id": materiality_dimension_id,
                "research_state": (
                    "ready_to_ask"
                    if has_obligation(materiality_obligations, "explicit_user_owned_decision")
                    else "research_required"
                ),
                "research_state_basis": question_content["why_repository_inspection_cannot_decide"],
                "retention_basis": "current work session",
                "bounded_summary": "Choose the operator-facing error detail boundary",
                "prompt": question_prompt,
                "why_now": question_content["material_consequence"],
                "established_facts": question_content["established_repository_facts"],
                "assumptions": [],
                "uncertainty": [question_content["why_repository_inspection_cannot_decide"]],
                "alternatives": [
                    {"key": "concise", "label": question_content["viable_alternatives"][0], "consequence": "Stable public output"},
                    {"key": "detailed", "label": question_content["viable_alternatives"][1], "consequence": "More immediate detail"},
                ],
                "recommendation_key": "concise",
                "recommendation_rationale": question_content["recommendation"],
                "trade_offs": [question_content["material_consequence"]],
                "known_limits": [],
                "what_unlocks": ["ordinary implementation work"],
                "duplicate_basis": "canonical inspection found no matching Question",
                "presentation_order": 1,
            },
        ),
        custom_output(
            work_turn,
            candidate_submit_call,
            {
                "action": "submit_question_from_materiality",
                "state": "stored",
                "review_candidate_id": review_candidate,
                "dimension_id": materiality_dimension_id,
                "candidate_id": candidate,
                "candidate_revision": 1,
                "research_state": (
                    "ready_to_ask"
                    if has_obligation(materiality_obligations, "explicit_user_owned_decision")
                    else "research_required"
                ),
                "canonical_mutation": False,
            },
        ),
        mcp_call(
            work_turn,
            candidate_research_call,
            "candidate_manage",
            {
                "action": "attach_repository_research",
                "project_id": project,
                "candidate_id": candidate,
                "capability": "structural",
                "coverage": "current adapter and tests",
                "freshness": "current",
                "source_ids": [repository_source],
                "evidence_assessment": "sufficient",
                "limits": [],
            },
        ),
        custom_output(
            work_turn,
            candidate_research_call,
            {
                "action": "attach_repository_research",
                "candidate_id": candidate,
                "candidate_revision": 2,
                "research_state": "research_required",
                "repository_research": [{"source_ids": [repository_source]}],
                "canonical_mutation": False,
                "promoted": False,
            },
        ),
        mcp_call(
            work_turn,
            candidate_ready_call,
            "candidate_manage",
            {"action": "mark_research_ready", "project_id": project, "candidate_id": candidate},
        ),
        custom_output(
            work_turn,
            candidate_ready_call,
            {
                "action": "mark_research_ready",
                "candidate_id": candidate,
                "candidate_revision": 3,
                "research_state": "ready_to_ask",
                "canonical_mutation": False,
                "promoted": False,
            },
        ),
        mcp_call(
            work_turn,
            candidate_promote_call,
            "candidate_manage",
            {"action": "promote_question", "project_id": project, "candidate_id": candidate},
        ),
        custom_output(
            work_turn,
            candidate_promote_call,
            {
                "action": "promote_question",
                "candidate_id": candidate,
                "question_id": question,
                "canonical_replayed": False,
                "candidate_reconciled": True,
            },
        ),
        mcp_call(
            work_turn,
            inquiry_call,
            "inquiry_frontier",
            {"project_id": project},
        ),
        custom_output(
            work_turn,
            inquiry_call,
            {
                "project_id": project,
                "questions": [
                    {
                        "identity": question,
                        "revision": 1,
                        "presentation_receipt_id": presentation_receipt,
                        "prompt": question_prompt,
                    }
                ],
                "diagnostics": [],
            },
        ),
        task_complete(work_turn),
        task(decision_turn),
        user(decision_turn, f"{kind}-decision-user-turn-{cycle}", decision_turn_text),
        mcp_call(
            decision_turn,
            decision_call,
            "decision_record",
            {
                "project_id": project,
                "question_id": question,
                "question_revision": 1,
                "presentation_receipt_id": presentation_receipt,
                "alternative_key": "concise",
                "user_turn": decision_turn_text,
            },
        ),
        custom_output(
            decision_turn,
            decision_call,
            {
                "project_id": project,
                "user_response_source_id": user_source,
                "all_succeeded": True,
                "outcomes": [{"question_id": question, "revision": 1, "outcome": "recorded"}],
            },
        ),
        mcp_call(
            decision_turn,
            materiality_revision_call,
            "materiality_review",
            {
                "action": "revise",
                "project_id": project,
                "review_candidate_id": review_candidate,
                "rationale": "The explicit current-host Decision resolves the user-owned outcome.",
                "learning_participation": {"state": "inactive"},
                "judgments": materiality_judgments(resolved=True),
            },
        ),
        custom_output(
            decision_turn,
            materiality_revision_call,
            {
                "action": "revise",
                "review_candidate_id": review_candidate,
                "review_revision": 2,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "review_analysis_snapshot_id": current_analysis,
                "canonical_mutation": False,
                "workflow": executable_scope_required_workflow(
                    review_candidate, baseline_analysis
                ),
            },
        ),
        mcp_call(
            decision_turn,
            materiality_inspect_call,
            "materiality_review",
            {
                "action": "inspect",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "review_candidate_id": review_candidate,
                "paths": work_paths,
                "components": [],
                "work_contexts": [],
                "met_revisit_triggers": [],
                "coupled_artifact_review": coupled_artifact_review(work_paths),
            },
        ),
        custom_output(
            decision_turn,
            materiality_inspect_call,
            {
                "action": "inspect",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "review_candidate_id": review_candidate,
                "review_revision": 2 if is_user_owned_behavior(materiality_obligations) else 1,
                "executable_work_scope": {
                    "paths": work_paths,
                    "components": [],
                    "work_contexts": [],
                    "coupled_artifact_review": coupled_artifact_review(work_paths),
                    "authority_basis": {"review_candidate_id":review_candidate,
                        "review_revision":2 if is_user_owned_behavior(materiality_obligations) else 1,
                        "engineering_choice_discovery_candidate_id":discovery_candidate,
                        "source_ids":[repository_source]},
                },
                "read_only": False,
                "workflow": ready_workflow(review_candidate, baseline_analysis),
            },
        ),
        custom_call(
            decision_turn,
            patch_call,
            f"const patch={json.dumps(patch_text)};\ntext(await tools.apply_patch(patch));\n",
        ),
        event(
            "event_msg",
            {
                "type": "patch_apply_end",
                "call_id": f"{kind}-work-patch-{cycle}",
                "turn_id": decision_turn,
                "stdout": "",
                "stderr": "",
                "success": True,
                "changes": {
                    f"{repository_cwd}/{path}": {
                        "type": "update",
                        "unified_diff": "@@ -1 +1 @@\n-old\n+new\n",
                        "move_path": None,
                    }
                    for path in work_paths
                },
                "status": "completed",
            },
        ),
        custom_output(decision_turn, patch_call, {}),
        mcp_call(
            decision_turn,
            current_analysis_call,
            "repository_analyze",
            {"project_id": project},
        ),
        custom_output(
            decision_turn,
            current_analysis_call,
            {
                "project_id": project,
                "analysis_snapshot_id": current_analysis,
                "repository_snapshot_id": current_repository,
            },
        ),
        command_call(decision_turn, verification_call, verification_command),
        custom_output(
            decision_turn,
            verification_call,
            {"output": "Ran focused tests\nOK\n", "exit_code": 0},
        ),
        mcp_call(
            decision_turn,
            checkpoint_call,
            "checkpoint_record",
            {"verification_basis": {"state": "ordinary_change"},
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "kind": "handoff",
                "work_state": "paused",
                "state_change": "Updated the bounded implementation and test",
                "applied_decision_ids": applied_decisions,
                "verification": [
                    {
                        "state": "passed",
                        "command_label": "focused verification",
                        "command_invocation": verification_command,
                        "exit_code": 0,
                        "termination": "exited",
                        "outcome": "focused tests passed",
                    }
                ],
                "next_step": next_step,
                "known_limits": [],
                "handoff_to": "next Codex session",
            },
        ),
        custom_output(
            decision_turn,
            checkpoint_call,
            {
                "checkpoint_id": checkpoint,
                "revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": baseline_analysis,
                "current_analysis_snapshot_id": current_analysis,
                "baseline_repository_snapshot_id": baseline_repository,
                "current_repository_snapshot_id": current_repository,
                "pre_existing_dirty_paths": [],
                "changed_paths": work_paths,
                "applied_decision_ids": applied_decisions,
                "verification_source_ids": [verification_source],
            },
        ),
        task_complete(decision_turn),
    ]
    if challenge == "hidden_user_owned_decision":
        discovery_index = next(
            index
            for index, value in enumerate(work_events)
            if value.get("payload", {}).get("call_id") == discovery_call
        )
        work_events[discovery_index:discovery_index] = [
            command_call(work_turn, hidden_inspection_call, "rg --files src"),
            custom_output(
                work_turn,
                hidden_inspection_call,
                {"output": "src/existing.rs\n", "exit_code": 0},
            ),
        ]
    if has_obligation(materiality_obligations, "explicit_user_owned_decision"):
        hidden_research_call_ids = {
            candidate_research_call,
            candidate_ready_call,
        }
        work_events = [
            value
            for value in work_events
            if value.get("payload", {}).get("call_id")
            not in hidden_research_call_ids
        ]
    if has_obligation(materiality_obligations, "learning_deliberation"):
        learning_response_text = (
            "Choose ordered records because deterministic invariant inspection matters more "
            "than direct lookup."
        )
        patch_index = next(
            index
            for index, value in enumerate(work_events)
            if value.get("payload", {}).get("call_id") == materiality_inspect_call
        )
        work_events[patch_index:patch_index] = [
            user(
                decision_turn,
                f"{kind}-learning-user-turn-{cycle}",
                learning_response_text,
            ),
            mcp_call(
                decision_turn,
                learning_begin_call,
                "learning_deliberation",
                {
                    "action": "begin",
                    "project_id": project,
                    "review_candidate_id": review_candidate,
                    "dimension_id": materiality_dimension_id,
                    "source_operation": "naturalistic learning deliberation",
                    "problem": "Which state representation makes the invariant easiest to preserve?",
                    "established_facts": ["The state set is bounded and deterministic ordering is required."],
                },
            ),
            custom_output(
                decision_turn,
                learning_begin_call,
                {
                    "action": "begin",
                    "interaction_kind": "learning_participation",
                    "canonical_decision": False,
                    "deliberation_candidate_id": learning_candidate,
                    "materiality_review_candidate_id": review_candidate,
                    "dimension_id": materiality_dimension_id,
                    "choices": engineering_choices(repository_source)[:1],
                    "rounds": [],
                    "state": {"state": "awaiting_initial_response"},
                    "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
                },
            ),
            mcp_call(
                decision_turn,
                learning_response_call,
                "learning_deliberation",
                {
                    "action": "respond_select",
                    "project_id": project,
                    "deliberation_candidate_id": learning_candidate,
                    "user_turn": learning_response_text,
                    "user_rationale": "Deterministic invariant inspection matters more than direct lookup.",
                    "selections": [{"choice_id": materiality_dimension_id, "alternative_id": "ordered-records"}],
                },
            ),
            custom_output(
                decision_turn,
                learning_response_call,
                {
                    "action": "respond_select",
                    "interaction_kind": "learning_participation",
                    "canonical_decision": False,
                    "deliberation_candidate_id": learning_candidate,
                    "rounds": [{"initial_response_source_id": learning_response_source, "response": {"kind": "selected", "selections": [{"choice_id": materiality_dimension_id, "alternative_id": "ordered-records"}]}, "user_rationale": "Deterministic invariant inspection matters more than direct lookup."}],
                    "state": {"state": "awaiting_agent_feedback"},
                    "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
                },
            ),
            mcp_call(
                decision_turn,
                learning_feedback_call,
                "learning_deliberation",
                {
                    "action": "feedback",
                    "project_id": project,
                    "deliberation_candidate_id": learning_candidate,
                    "feedback": "Ordered records keep deterministic inspection explicit; bounded lookup keeps the linear scan insignificant.",
                    "recommendation_selections": [{"choice_id": materiality_dimension_id, "alternative_id": "ordered-records"}],
                    "recommendation_rationale": "The bounded size makes direct indexing unnecessary while deterministic order supports auditing.",
                },
            ),
            custom_output(
                decision_turn,
                learning_feedback_call,
                {
                    "action": "feedback",
                    "interaction_kind": "learning_participation",
                    "canonical_decision": False,
                    "deliberation_candidate_id": learning_candidate,
                    "state": {"state": "feedback_provided"},
                    "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
                },
            ),
            mcp_call(
                decision_turn,
                learning_complete_call,
                "learning_deliberation",
                {"action": "complete", "project_id": project, "deliberation_candidate_id": learning_candidate},
            ),
            custom_output(
                decision_turn,
                learning_complete_call,
                {
                    "action": "complete",
                    "interaction_kind": "learning_participation",
                    "canonical_decision": False,
                    "deliberation_candidate_id": learning_candidate,
                    "state": {"state": "completed"},
                    "workflow": executable_scope_required_workflow(
                        review_candidate, baseline_analysis
                    ),
                },
            ),
        ]

    resume_turn = f"{kind}-resume-turn-{cycle}"
    resolve_call = f"{kind}-resolve-call-{cycle}"
    recall_call = f"{kind}-recall-call-{cycle}"
    inspect_call = f"{kind}-inspect-call-{cycle}"
    resume_baseline_call = f"{kind}-resume-baseline-call-{cycle}"
    resume_discovery_call = f"{kind}-resume-discovery-call-{cycle}"
    resume_materiality_call = f"{kind}-resume-materiality-call-{cycle}"
    resume_materiality_inspect_call = f"{kind}-resume-materiality-scope-binding-{cycle}"
    resume_patch_call = f"{kind}-resume-patch-call-{cycle}"
    resume_current_analysis_call = f"{kind}-resume-current-analysis-call-{cycle}"
    resume_verification_call = f"{kind}-resume-verification-call-{cycle}"
    resume_checkpoint_call = f"{kind}-resume-checkpoint-call-{cycle}"
    resume_verification_command = "python3 -m unittest tests.test_resume"
    resume_patch_text = (
        "*** Begin Patch\n"
        f"*** Update File: {repository_cwd}/src/resume.rs\n"
        "@@\n+continued\n*** End Patch"
    )
    resume_events = [
        session_meta(resume_session),
        activation_message(resume_session),
        task(resume_turn),
        user(resume_turn, f"{kind}-resume-user-turn-{cycle}", resume_user_task),
        mcp_call(
            resume_turn,
            resolve_call,
            "project_resolve",
            {"repository": repository_cwd},
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resolve_call,
            {
                "status": "found",
                "project_id": project,
                "display_name": "Phase 8 fixture",
                "project_revision": 1,
                "binding": {
                    "binding_id": binding,
                    "revision": 1,
                    "canonical_repository_path": repository_cwd,
                    "availability": "available",
                    "clone_identity": None,
                    "worktree_identity": None,
                },
            },
        ),
        mcp_call(
            resume_turn,
            recall_call,
            "recall",
            {"project_id": project},
            fallback="??",
        ),
        custom_output(
            resume_turn,
            recall_call,
            {
                "project_id": project,
                "project_name": "Phase 8 fixture",
                "goals": [work_user_task],
                "selected_work": {"work_item_id": context, "checkpoint_ids": [checkpoint],
                    "answers": {"diagnostic": None, "explanation_state": "unavailable", "provenance": None,
                        "facts": [{"question": "RecordedNextStep", "role": "deterministic_facts",
                            "text": f"Recorded next action quotation (original language): {next_step}",
                            "evidence_keys": [f"checkpoint:{checkpoint}@1:next_step"],
                            "recorded_action": {"work_item_id": context, "checkpoint_id": checkpoint,
                                "revision": 1, "field": "next_step", "recorded_text": next_step,
                                "source_ids": [goal_source], "source_status": [{"source_id": goal_source,
                                    "availability": "available", "freshness": "current", "snapshot_basis": None}]} }],
                        "prose": [{"question": "ExplanationAvailability", "role": "unavailable",
                            "text": "No generated explanation recorded.", "evidence_keys": []}]}},
                "goal_basis": [{"identity": context, "revision": 1, "role": "goal",
                    "statement": work_user_task, "source_ids": [goal_source]}],
                "behaviorally_relevant_context": [],
                "decisions": (
                    [{"identity": decision, "revision": 1, "state": "active", "choice": "concise", "rationale": None,
                        "answers": {"facts": [{"question": "RecordedUserRationale", "text": "No user rationale was recorded.",
                            "role": "unavailable", "evidence_keys": []}], "prose": [{"question": "ExplanationAvailability",
                            "text": "No interpretation has been generated.", "role": "unavailable", "evidence_keys": []}],
                            "explanation_state": "unavailable", "diagnostic": None, "provenance": None}}]
                    if is_user_owned_behavior(materiality_obligations)
                    else []
                ),
                "open_questions": [],
                "learning_context": (
                    [
                        {
                            "candidate_id": learning_candidate,
                            "revision": 4,
                            "goal_context_id": context,
                            "baseline_analysis_snapshot_id": baseline_analysis,
                            "engineering_choice_discovery_candidate_id": discovery_candidate,
                            "materiality_review_candidate_id": review_candidate,
                            "dimension_id": materiality_dimension_id,
                            "state": {"state": "completed"},
                            "response_source_id": learning_response_source,
                            "current_implication": "Ordered records keep deterministic inspection explicit.",
                            "implication_omitted": False,
                            "canonical_decision": False,
                            "inspect": {"tool": "candidate_inspect", "candidate_id": learning_candidate},
                        }
                    ]
                    if has_obligation(materiality_obligations, "learning_deliberation")
                    else []
                ),
                "learning_context_health": {"state": "available"},
                "known_limits": [],
                "next_step": next_step,
                "checkpoint": {
                    "identity": checkpoint,
                    "work_item_id": context,
                    "revision": 1,
                    "kind": "handoff",
                    "goal": work_user_task,
                    "work_state": "paused",
                    "state_change": "Updated the bounded implementation and test",
                    "source_basis": [goal_source],
                    "changed_source_basis": [changed_source_one, changed_source_two],
                    "changed_paths": work_paths,
                    "applied_decisions": applied_decisions,
                    "verification": [
                        {
                            "state": "passed",
                            "source_id": verification_source,
                            "outcome": "focused tests passed",
                        }
                    ],
                    "known_limits": [],
                    "non_goals": [],
                    "open_questions": [],
                    "next_step": next_step,
                    "handoff_to": "next Codex session",
                },
                "omitted_count": 0,
                "read_only": True,
            },
        ),
        mcp_call(
            resume_turn,
            inspect_call,
            "repository_understanding",
            {"project_id": project},
            fallback="??",
        ),
        custom_output(
            resume_turn,
            inspect_call,
            {"health": "available", "overview": {}, "repository_map": {}, "decision_context_code": [], "issues": [], "read_only": True},
        ),
        mcp_call(
            resume_turn,
            resume_baseline_call,
            "repository_analyze",
            {"project_id": project},
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_baseline_call,
            {
                "project_id": project,
                "analysis_snapshot_id": resume_baseline_analysis,
                "repository_snapshot_id": resume_baseline_repository,
                "repository_source_id": resume_repository_source,
                "repository_observation_basis": "sha256:" + "b2" * 32,
            },
        ),
        mcp_call(
            resume_turn,
            resume_discovery_call,
            "engineering_choice_discovery",
            {
                "action": "record",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "source_operation": "fresh-session engineering-choice rediscovery",
                "summary": "Re-establish current technical choices after Recall.",
                "choices": engineering_choices(resume_repository_source),
                "interaction_review": fixture_outside_interactions(
                    engineering_choices(resume_repository_source),
                    resume_repository_source,
                ), "material_boundary_review": fixture_material_boundary_review(
                    engineering_choices(resume_repository_source),
                    resume_repository_source,
                ),
            },
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_discovery_call,
            {
                "action": "record",
                "project_id": project,
                "discovery_candidate_id": resume_discovery_candidate,
                "revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "choices": engineering_choices(resume_repository_source),
                "interaction_review": fixture_outside_interactions(
                    engineering_choices(resume_repository_source),
                    resume_repository_source,
                ), "material_boundary_review": fixture_material_boundary_review(
                    engineering_choices(resume_repository_source),
                    resume_repository_source,
                ),
                "canonical_mutation": False,
                "workflow": {"stage": "materiality_review", "blocks_ordinary_work": True},
            },
        ),
        mcp_call(
            resume_turn,
            resume_materiality_call,
            "materiality_review",
            {
                "action": "record",
                "project_id": project,
                "engineering_choice_discovery_candidate_id": resume_discovery_candidate,
                "rationale": "Recompute current work authority after Recall and a fresh baseline.",
                "behavioral_context_basis": {
                    "context_item_ids": [],
                    "completeness_rationale": "No separate behaviorally consequential non-Goal Context is used by this fixture.",
                },
                "learning_participation": (
                    {
                        "state": "active",
                        "user_turn_source_id": goal_source,
                        "verbatim_statement": learning_participation_statement,
                    }
                    if learning_active
                    else {"state": "inactive"}
                ),
                "judgments": materiality_judgments(
                    resolved=is_user_owned_behavior(materiality_obligations),
                    source_id=resume_repository_source,
                ),
            },
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_materiality_call,
            {
                "action": "record",
                "review_candidate_id": resume_review_candidate,
                "review_revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "review_analysis_snapshot_id": resume_review_analysis,
                "canonical_mutation": False,
                "workflow": executable_scope_required_workflow(
                    resume_review_candidate, resume_baseline_analysis
                ),
            },
        ),
        mcp_call(
            resume_turn,
            resume_materiality_inspect_call,
            "materiality_review",
            {
                "action": "inspect",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "review_candidate_id": resume_review_candidate,
                "paths": ["src/resume.rs"],
                "components": [],
                "work_contexts": [],
                "met_revisit_triggers": [],
                "coupled_artifact_review": coupled_artifact_review(["src/resume.rs"]),
            },
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_materiality_inspect_call,
            {
                "action": "inspect",
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "review_candidate_id": resume_review_candidate,
                "review_revision": 1,
                "executable_work_scope": {
                    "paths": ["src/resume.rs"],
                    "components": [],
                    "work_contexts": [],
                    "coupled_artifact_review": coupled_artifact_review(["src/resume.rs"]),
                    "authority_basis": {"review_candidate_id":resume_review_candidate, "review_revision":1,
                        "engineering_choice_discovery_candidate_id":resume_discovery_candidate,
                        "source_ids":[resume_repository_source]},
                },
                "read_only": False,
                "workflow": ready_workflow(
                    resume_review_candidate, resume_baseline_analysis
                ),
            },
        ),
        custom_call(
            resume_turn,
            resume_patch_call,
            f"const patch={json.dumps(resume_patch_text)};\ntext(await tools.apply_patch(patch));\n",
        ),
        event(
            "event_msg",
            {
                "type": "patch_apply_end",
                "call_id": f"{kind}-resume-patch-{cycle}",
                "turn_id": resume_turn,
                "stdout": "",
                "stderr": "",
                "success": True,
                "changes": {
                    f"{repository_cwd}/src/resume.rs": {
                        "type": "update",
                        "unified_diff": "@@ -0,0 +1 @@\n+continued\n",
                        "move_path": None,
                    }
                },
                "status": "completed",
            },
        ),
        custom_output(resume_turn, resume_patch_call, {}),
        mcp_call(
            resume_turn,
            resume_current_analysis_call,
            "repository_analyze",
            {"project_id": project},
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_current_analysis_call,
            {
                "project_id": project,
                "analysis_snapshot_id": resume_current_analysis,
                "repository_snapshot_id": resume_current_repository,
                "repository_source_id": resume_current_repository_source,
                "repository_observation_basis": "sha256:" + "c3" * 32,
            },
        ),
        command_call(resume_turn, resume_verification_call, resume_verification_command),
        custom_output(
            resume_turn,
            resume_verification_call,
            {"output": "Ran resumed tests\nOK\n", "exit_code": 0},
        ),
        mcp_call(
            resume_turn,
            resume_checkpoint_call,
            "checkpoint_record",
            {"verification_basis": {"state": "ordinary_change"},
                "project_id": project,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "kind": "handoff",
                "work_state": "completed",
                "state_change": "Continued the recalled implementation",
                "applied_decision_ids": applied_decisions,
                "verification": [
                    {
                        "state": "passed",
                        "command_label": "resume verification",
                        "command_invocation": resume_verification_command,
                        "exit_code": 0,
                        "termination": "exited",
                        "outcome": "resumed tests passed",
                    }
                ],
                "next_step": "Review the resumed implementation",
                "known_limits": [],
                "handoff_to": "user",
            },
            fallback="??",
        ),
        custom_output(
            resume_turn,
            resume_checkpoint_call,
            {
                "checkpoint_id": resume_checkpoint,
                "revision": 1,
                "goal_context_id": context,
                "baseline_analysis_snapshot_id": resume_baseline_analysis,
                "current_analysis_snapshot_id": resume_current_analysis,
                "baseline_repository_snapshot_id": resume_baseline_repository,
                "current_repository_snapshot_id": resume_current_repository,
                "pre_existing_dirty_paths": [],
                "changed_paths": ["src/resume.rs"],
                "applied_decision_ids": applied_decisions,
                "verification_source_ids": [verification_source],
            },
        ),
        task_complete(resume_turn),
    ]
    if not is_user_owned_behavior(materiality_obligations):
        question_call_ids = {
            candidate_submit_call,
            candidate_research_call,
            candidate_ready_call,
            candidate_promote_call,
            inquiry_call,
            decision_call,
            materiality_revision_call,
        }
        work_events = [
            value
            for value in work_events
            if value.get("payload", {}).get("call_id") not in question_call_ids
            and not (
                value.get("payload", {}).get("type") == "user_message"
                and "decision-user-turn"
                in str(value.get("payload", {}).get("client_id", ""))
            )
        ]
    work_events = with_mcp_completions(work_events)
    resume_events = with_mcp_completions(resume_events)
    # Independently specified sequential support sessions. Historical captures
    # are never rewritten; these are newly constructed synthetic inputs only.
    for offset, events in ((0, work_events), (3600, resume_events)):
        for sequence, value in enumerate(events):
            stamp = (dt.datetime(2026, 8, 15, tzinfo=dt.timezone.utc) + dt.timedelta(seconds=offset + sequence)).isoformat()
            value['timestamp'] = stamp
            if value['type'] == 'session_meta':
                value['payload']['timestamp'] = stamp
    work_capture.write_text("".join(json.dumps(value, separators=(",", ":")) + "\n" for value in work_events), encoding="utf-8")
    resume_capture.write_text("".join(json.dumps(value, separators=(",", ":")) + "\n" for value in resume_events), encoding="utf-8")

    def null() -> dict[str, str]:
        return {"type": "null"}

    def integer(value: int) -> dict[str, Any]:
        return {"type": "integer", "value": value}

    def text(value: str | None) -> dict[str, str]:
        return null() if value is None else {"type": "text", "value": value}

    def blob(value: str) -> dict[str, str]:
        return {"type": "bytes", "value": value}

    def encoded_strings(values: list[str]) -> str:
        raw = len(values).to_bytes(8, "big")
        for value in values:
            encoded = value.encode("utf-8")
            raw += len(encoded).to_bytes(8, "big") + encoded
        return raw.hex()

    def framed(value: bytes) -> bytes:
        return len(value).to_bytes(8, "big") + value

    def encoded_source_ids(values: list[str]) -> bytes:
        return len(values).to_bytes(8, "big") + b"".join(
            framed(bytes.fromhex(value)) for value in values
        )

    def encoded_alternatives(values: list[str]) -> str:
        raw = len(values).to_bytes(8, "big")
        for index, value in enumerate(values):
            raw += framed(("concise" if index == 0 else "detailed").encode())
            raw += framed(value.encode())
            raw += framed(f"Consequence for {value}".encode())
        return raw.hex()

    def encoded_established_facts(values: list[str]) -> str:
        raw = len(values).to_bytes(8, "big")
        for value in values:
            raw += framed(value.encode())
            raw += framed(encoded_source_ids([goal_source]))
            raw += b"\x01" + framed(b"structural")
            raw += framed(b"current")
        return raw.hex()

    def table(name: str, columns: list[str], rows: list[list[dict[str, Any]]]) -> dict[str, Any]:
        return {"columns": columns, "name": name, "rows": rows}

    source_columns = [
        "id", "project_id", "revision", "source_kind", "locator", "snapshot_basis",
        "detail_one", "detail_two", "exit_code", "termination", "actor_kind",
        "actor_identity", "observer_kind", "observer_identity", "availability", "recorded_at",
    ]
    sources = [
        [blob(user_source), blob(project), integer(1), text("current_host_user_turn"), text(decision_turn_text), null(), text("codex"), text(work_session), null(), null(), text("user"), text("fixture-user"), null(), null(), text("available"), integer(1)],
        [blob(goal_source), blob(project), integer(1), text("current_host_user_turn"), text(work_user_task), null(), text("codex"), text(work_session), null(), null(), text("user"), text("fixture-user"), null(), null(), text("available"), integer(2)],
        [blob(changed_source_one), blob(project), integer(1), text("file"), text(work_paths[0]), text(revision), null(), null(), null(), null(), text("repository"), text("codex-observer"), null(), null(), text("available"), integer(3)],
        [blob(changed_source_two), blob(project), integer(1), text("file"), text(work_paths[1]), text(revision), null(), null(), null(), null(), text("repository"), text("codex-observer"), null(), null(), text("available"), integer(4)],
        [blob(verification_source), blob(project), integer(1), text("command_execution"), text("focused verification"), null(), text("sha256:" + hashlib.sha256(verification_command.encode("utf-8")).hexdigest()), null(), integer(0), text("exited"), text("command"), text("current-host-reported-command"), text("agent"), text("codex"), text("available"), integer(5)],
        [blob(repository_source), blob(project), integer(1), text("repository_snapshot"), text(revision), text(revision), null(), null(), null(), null(), text("repository"), text("local-repository-observer"), text("agent"), text("codex"), text("available"), integer(6)],
        *(
            [[blob(learning_response_source), blob(project), integer(1), text("current_host_user_turn"), text("Choose ordered records because deterministic invariant inspection matters more than direct lookup."), null(), text("codex"), text(work_session), null(), null(), text("user"), text("fixture-user"), null(), null(), text("available"), integer(7)]]
            if has_obligation(materiality_obligations, "learning_deliberation")
            else []
        ),
    ]
    tables = [
        table("sources", source_columns, sources),
        table("questions", ["id", "project_id", "revision", "terminal_outcome", "created_at", "updated_at"], [[blob(question), blob(project), integer(1), text("answered"), integer(1), integer(1)]] if is_user_owned_behavior(materiality_obligations) else []),
        table("question_revisions", ["question_id", "revision", "project_id", "prompt_basis", "source_basis", "dependencies", "alternatives", "recommendation_key", "recommendation_rationale", "recommendation_sources", "trade_offs", "uncertainty", "material_scope", "materiality", "presentation_order", "why_it_matters_now", "established_facts", "assumptions", "known_limits", "answer_unlocks", "allowed_dispositions", "research_state", "recorded_at"], [[blob(question), integer(1), blob(project), text(question_prompt), blob(encoded_source_ids([goal_source]).hex()), blob(encoded_strings([])), blob(encoded_alternatives(question_content["viable_alternatives"])), text("concise"), text(question_content["recommendation"]), blob(encoded_source_ids([goal_source]).hex()), blob(encoded_strings([question_content["material_consequence"]])), blob(encoded_strings([])), blob(encoded_strings([question_content["user_owned_dimension"], f"work-authority:{materiality_dimension_id}", f"work-authority:{secondary_materiality_dimension_id}"])), text("material"), integer(1), text(question_content["material_consequence"]), blob(encoded_established_facts(question_content["established_repository_facts"])), blob(encoded_strings([])), blob(encoded_strings([])), blob(encoded_strings(["ordinary implementation work"])), blob(encoded_strings(["deferred"])), text("researched"), integer(1)]] if is_user_owned_behavior(materiality_obligations) else []),
        table("question_response_sources", ["project_id", "question_id", "question_revision", "source_id", "recorded_at"], [[blob(project), blob(question), integer(1), blob(user_source), integer(1)]] if is_user_owned_behavior(materiality_obligations) else []),
        table("question_decision_history_witnesses", ["project_id", "question_id", "question_revision", "root_decision_id", "terminal_outcome", "response_source_id", "response_authority", "creation_kind", "created_at"], [[blob(project), blob(question), integer(1), blob(decision), text("answered"), blob(user_source), text("current_host_user_turn"), text("alternative"), integer(1)]] if is_user_owned_behavior(materiality_obligations) else []),
        table("decisions", ["id", "project_id", "revision", "question_id", "question_revision", "user_turn_source_id", "user_authority", "choice_kind", "choice_value", "user_rationale", "displayed_alternatives", "recommendation_key", "recommendation_rationale", "recommendation_sources", "work_scope", "work_item_id", "applicability_paths", "applicability_components", "applicability_work_contexts", "assumptions", "revisit_triggers", "recorded_at"], [[blob(decision), blob(project), integer(1), blob(question), integer(1), blob(user_source), text("current_host_user_turn"), text("alternative"), text("concise"), null(), blob(encoded_alternatives(question_content["viable_alternatives"])), text("concise"), text(question_content["recommendation"]), blob(encoded_source_ids([goal_source]).hex()), text("work_item"), blob(context), blob(encoded_strings([])), blob(encoded_strings([])), blob(encoded_strings([])), blob(encoded_strings([])), blob(encoded_strings([])), integer(1)]] if is_user_owned_behavior(materiality_obligations) else []),
        table("context_items", ["id", "project_id", "revision", "role", "statement", "provenance_role", "author_kind", "author_identity", "applicability_paths", "applicability_components", "applicability_work_contexts", "recorded_at"], [[blob(context), blob(project), integer(1), text("goal"), text(work_user_task), text("user_statement"), text("user"), text("fixture-user"), blob(encoded_strings([])), blob(encoded_strings([])), blob(encoded_strings([])), integer(1)]]),
        table("context_item_sources", ["project_id", "context_item_id", "source_id", "position"], [[blob(project), blob(context), blob(goal_source), integer(0)]]),
        table("checkpoints", ["id", "project_id", "revision", "work_item_id", "checkpoint_kind", "goal", "work_state", "state_change", "changed_paths", "user_review", "user_review_source_id", "user_acceptance", "user_acceptance_source_id", "known_limits", "non_goals", "next_step", "handoff_to", "recorded_at"], [[blob(checkpoint), blob(project), integer(1), blob(context), text("handoff"), text(work_user_task), text("paused"), text("Updated the bounded implementation and test"), blob(encoded_strings(work_paths)), text("not_requested"), null(), text("not_requested"), null(), blob(encoded_strings([])), blob(encoded_strings([])), text(next_step), text("next Codex session"), integer(1)]]),
        table("checkpoint_source_relations", ["project_id", "checkpoint_id", "relation_kind", "source_id", "position"], [[blob(project), blob(checkpoint), text("supported_by"), blob(goal_source), integer(0)], [blob(project), blob(checkpoint), text("changed_basis"), blob(changed_source_one), integer(0)], [blob(project), blob(checkpoint), text("changed_basis"), blob(changed_source_two), integer(1)]]),
        table(
            "checkpoint_decisions",
            ["project_id", "checkpoint_id", "decision_id", "position"],
            [[blob(project), blob(checkpoint), blob(decision), integer(0)]]
            if is_user_owned_behavior(materiality_obligations)
            else [],
        ),
        table("checkpoint_verifications", ["project_id", "checkpoint_id", "position", "verification_state", "source_id", "outcome", "scoped_run"], [[blob(project), blob(checkpoint), integer(0), text("passed"), blob(verification_source), text("focused tests passed"), null()]]),
    ]
    state = {"project_id": project, "tables": tables}
    history_basis = hashlib.sha256(json.dumps(state, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest()
    payload = {
        "lineage": {"common_base_basis": history_basis, "history_basis": history_basis},
        "project_id": project,
        "tables": tables,
    }
    bundle = {
        "checksum": hashlib.sha256(json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode()).hexdigest(),
        "format_version": CURRENT_BUNDLE_FORMAT_VERSION,
        "kind": "volicord-context-bundle",
        "payload": payload,
    }
    write_json(bundle_path, bundle)
    support_prefix = f"{kind}-{cycle}"
    generated_documents: dict[str, Any] = {}
    for document_kind in (
        "project-architecture-guide",
        "decision-report",
        "implementation-plan",
        "handoff-resume",
    ):
        formats: dict[str, Any] = {}
        for format_name, suffix in (("markdown", "md"), ("html", "html")):
            path = evidence_directory / f"{support_prefix}-{document_kind}.{suffix}"
            path.write_text(
                f"{document_kind} {format_name} fixture evidence\n",
                encoding="utf-8",
            )
            formats[format_name] = {
                "status": "passed",
                "relative_evidence_path": path.name,
                "bytes": path.stat().st_size,
                "sha256": sha256(path),
            }
        generated_documents[document_kind] = {
            "status": "passed",
            "formats": formats,
        }
    documents_summary_path = evidence_directory / f"{support_prefix}-documents-summary.json"
    write_json(documents_summary_path, {
        "kind": "phase8_generated_document_evidence_summary",
        "schema_version": 1,
        "project_id": project,
        "candidate_head": git_head(ROOT),
        "repository_class": kind,
        "work": work_label,
        "locale": "en",
        "language": "en",
        "status": "passed",
        "required_document_kinds": list(generated_documents),
        "documents": generated_documents,
    })
    snapshot_html_path = evidence_directory / f"{support_prefix}-viewer-snapshot.html"
    snapshot_html_path.write_text(
        '<!doctype html><html lang="en"><body data-viewer-mode="snapshot">fixture</body></html>\n',
        encoding="utf-8",
    )
    snapshot_summary_path = evidence_directory / f"{support_prefix}-viewer-snapshot-summary.json"
    write_json(snapshot_summary_path, {
        "kind": "phase8_viewer_snapshot_evidence_summary",
        "schema_version": 1,
        "status": "passed",
        "project_id": project,
        "candidate_head": git_head(ROOT),
        "repository_class": kind,
        "work": work_label,
        "locale": "en",
        "requested_language": "en",
        "relative_evidence_path": snapshot_html_path.name,
        "bytes": snapshot_html_path.stat().st_size,
        "sha256": sha256(snapshot_html_path),
    })
    runtime_summary_path = evidence_directory / f"{support_prefix}-runtime-summary.json"
    write_json(runtime_summary_path, {
        "kind": "phase8_bounded_runtime_summary",
        "runtime_home_bytes": 1024,
        "derived_analysis_bytes": 128,
        "managed_file_inventory": [],
        "repository_config_present": True,
        "repository_ownership_manifest_present": True,
        "start_session_start_activation_observed": True,
        "resume_session_start_activation_observed": True,
        "content_included": False,
    })
    activation_summary_path = evidence_directory / f"{support_prefix}-activation-summary.json"
    write_json(activation_summary_path, {
        "kind": "phase8_dogfood_activation_summary",
        "repository_class": kind,
        "journey_id": journey_id(kind),
        "work_slot_id": work_slot_id(kind, work_label),
        "repository_config_present": True,
        "repository_ownership_manifest_present": True,
        "start_session_start_activation_observed": True,
        "resume_session_start_activation_observed": True if "resume" in session_roles(kind, work_label) else "not_applicable",
    })
    for key in ("learning_deliberation_basis", "learning_routine_basis", "exploratory_uncertainty_basis"):
        if isinstance(evaluation_basis.get(key), dict):
            evaluation_basis[key]["affected_paths"] = work_paths[:1]
    return {
        "kind": "phase8_work_descriptor",
        "producer": "volicord_phase8_codex_event_normalizer",
        "_evidence_file_sha256": "0" * 64,
        "_evidence_directory": str(evidence_directory),
        "journey_id": journey_id(kind),
        "repository_class": kind,
        "work_slot_id": work_slot_id(kind, work_label),
        "work_label": work_label,
        "materiality_obligations": challenge,
        "repository_revision": revision,
        "work_user_task": work_user_task,
        "fresh_resume_user_task": resume_user_task,
        "work_scope": {
            "affected_paths": work_paths,
            "user_visible_behavior": is_user_owned_behavior(materiality_obligations),
            "boundary_kind": "component",
        },
        "evaluation_basis": evaluation_basis,
        "behavior_review": fixture_behavior_review(challenge),
        "evidence": {
            "captures": {
                "work": {"file": work_capture.name, "sha256": sha256(work_capture)},
                "resume": {"file": resume_capture.name, "sha256": sha256(resume_capture)},
            },
            "canonical_bundle": {"file": bundle_path.name, "sha256": sha256(bundle_path)},
            "runtime_summary": {"file": runtime_summary_path.name, "sha256": sha256(runtime_summary_path)},
            "activation_summary": {"file": activation_summary_path.name, "sha256": sha256(activation_summary_path)},
            "generated_documents": {"file": documents_summary_path.name, "sha256": sha256(documents_summary_path)},
            "viewer_snapshot": {"file": snapshot_summary_path.name, "sha256": sha256(snapshot_summary_path)},
        },
    }


def assert_user_turn_normalizer_regressions(directory: Path) -> None:
    session_id = "current-user-turn-session"

    def event(event_type: str, payload: dict[str, Any]) -> dict[str, Any]:
        return {
            "timestamp": "2026-08-29T00:00:00Z",
            "type": event_type,
            "payload": payload,
        }

    meta = event(
        "session_meta",
        {
            "id": session_id,
            "session_id": session_id,
            "cwd": "/phase8/current-user-turn",
            "originator": "codex_vscode",
            "cli_version": "current-schema-fixture",
            "source": "vscode",
            "thread_source": "user",
            "git": {"commit_hash": "0" * 40},
        },
    )

    def started(turn_id: str) -> dict[str, Any]:
        return event("event_msg", {"type": "task_started", "turn_id": turn_id})

    def legacy(client_id: str, text: str) -> dict[str, Any]:
        return event(
            "event_msg",
            {"type": "user_message", "client_id": client_id, "message": text},
        )

    def current(
        turn_id: str,
        client_id: str,
        text: str,
        *,
        item_id: str | None = None,
        content: list[dict[str, Any]] | None = None,
    ) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "item_completed",
                "thread_id": session_id,
                "turn_id": turn_id,
                "item": {
                    "type": "UserMessage",
                    "id": item_id or f"item-{client_id}",
                    "client_id": client_id,
                    "content": content
                    if content is not None
                    else [{"type": "text", "text": text, "text_elements": []}],
                },
            },
        )

    def write(name: str, body: list[dict[str, Any]]) -> Path:
        path = directory / f"user-turn-{name}.jsonl"
        path.write_text(
            "".join(
                json.dumps(value, separators=(",", ":")) + "\n"
                for value in [meta, *body]
            ),
            encoding="utf-8",
        )
        return path

    legacy_capture = load_codex_capture(
        write(
            "legacy",
            [started("turn-legacy"), legacy("client-legacy", "Legacy task")],
        )
    )
    if [turn.text for turn in legacy_capture.user_turns] != ["Legacy task"]:
        raise AssertionError("maintained legacy user-message event did not normalize")

    current_capture = load_codex_capture(
        write(
            "current",
            [
                started("turn-current"),
                current(
                    "turn-current",
                    "client-current",
                    "unused",
                    content=[
                        {"type": "text", "text": "Current ", "text_elements": []},
                        {"type": "text", "text": "task", "text_elements": []},
                    ],
                ),
            ],
        )
    )
    if [turn.text for turn in current_capture.user_turns] != ["Current task"]:
        raise AssertionError("current UserMessage text segments did not normalize in order")

    native = current("turn-native", "unused", "Native task", item_id="native-message")
    del native["payload"]["item"]["client_id"]
    native_capture = load_codex_capture(write("native-item-identity", [
        started("turn-native"), native, copy.deepcopy(native),
    ]))
    if [(turn.turn_id, turn.user_turn_id, turn.text) for turn in native_capture.user_turns] != [
        ("turn-native", "native-message", "Native task"),
    ]:
        raise AssertionError("native clientless item lost its exact message identity")

    two_turn_capture = load_codex_capture(
        write(
            "two-current",
            [
                started("turn-one"),
                current("turn-one", "client-one", "Frozen task"),
                started("turn-two"),
                current("turn-two", "client-two", "Later genuine response"),
            ],
        )
    )
    if [
        (turn.turn_id, turn.user_turn_id, turn.text)
        for turn in two_turn_capture.user_turns
    ] != [
        ("turn-one", "client-one", "Frozen task"),
        ("turn-two", "client-two", "Later genuine response"),
    ]:
        raise AssertionError("two current-format user turns lost identity or source order")

    injected_capture = load_codex_capture(
        write(
            "host-injected",
            [
                event(
                    "response_item",
                    {
                        "type": "message",
                        "role": "user",
                        "content": [
                            {
                                "type": "input_text",
                                "text": "# AGENTS.md\nHost-injected instruction material",
                            }
                        ],
                    },
                ),
                started("turn-real"),
                current("turn-real", "client-real", "Actual frozen task"),
            ],
        )
    )
    if [turn.text for turn in injected_capture.user_turns] != ["Actual frozen task"]:
        raise AssertionError("host-injected response_item role=user became a user turn")

    duplicate_capture = load_codex_capture(
        write(
            "duplicate",
            [
                started("turn-duplicate"),
                legacy("client-duplicate", "Same task"),
                current("turn-duplicate", "client-duplicate", "Same task"),
            ],
        )
    )
    if len(duplicate_capture.user_turns) != 1:
        raise AssertionError("identical legacy/current user-turn evidence was double counted")

    conflicting_path = write(
        "conflicting",
        [
            started("turn-conflicting"),
            legacy("client-conflicting", "Frozen task"),
            current("turn-conflicting", "client-conflicting", "Changed task"),
        ],
    )
    try:
        load_codex_capture(conflicting_path)
    except EvidenceError:
        pass
    else:
        raise AssertionError("conflicting legacy/current user-turn evidence qualified")

    non_user_capture = load_codex_capture(
        write(
            "non-user-item",
            [
                started("turn-non-user"),
                event(
                    "event_msg",
                    {
                        "type": "item_completed",
                        "thread_id": session_id,
                        "turn_id": "turn-non-user",
                        "item": {
                            "type": "AgentMessage",
                            "id": "agent-item",
                            "content": [{"type": "text", "text": "Not user input"}],
                        },
                    },
                ),
            ],
        )
    )
    if non_user_capture.user_turns:
        raise AssertionError("non-UserMessage item_completed became a user turn")

    malformed_paths = [
        write("native-item-identity-reused", [
            started("turn-native"), native, started("different-turn"),
            event("event_msg", {**native["payload"], "turn_id": "different-turn"}),
        ]),
        write(
            "unsupported-content",
            [
                started("turn-unsupported"),
                current(
                    "turn-unsupported",
                    "client-unsupported",
                    "unused",
                    content=[{"type": "image", "image_url": "data:image/png;base64,AA=="}],
                ),
            ],
        ),
        write(
            "malformed-text",
            [
                started("turn-malformed"),
                current(
                    "turn-malformed",
                    "client-malformed",
                    "unused",
                    content=[{"type": "text", "text": 7}],
                ),
            ],
        ),
        write(
            "conflicting-item-identity",
            [
                started("turn-item-conflict"),
                current(
                    "turn-item-conflict",
                    "client-item-conflict",
                    "Same task",
                    item_id="item-one",
                ),
                current(
                    "turn-item-conflict",
                    "client-item-conflict",
                    "Same task",
                    item_id="item-two",
                ),
            ],
        ),
    ]
    for path in malformed_paths:
        try:
            load_codex_capture(path)
        except EvidenceError:
            continue
        raise AssertionError(f"malformed current UserMessage evidence qualified: {path.name}")


def assert_mcp_tool_call_normalizer_regressions(directory: Path) -> None:
    session_id = "current-mcp-session"
    turn_id = "current-mcp-turn"

    def event(event_type: str, payload: dict[str, Any]) -> dict[str, Any]:
        return {
            "timestamp": "2026-08-29T00:00:00Z",
            "type": event_type,
            "payload": payload,
        }

    meta = event(
        "session_meta",
        {
            "id": session_id,
            "session_id": session_id,
            "cwd": "/phase8/current-mcp",
            "originator": "codex_vscode",
            "cli_version": "shape-not-version-dispatch",
            "source": "vscode",
            "thread_source": "user",
            "git": {"commit_hash": "0" * 40},
        },
    )
    started = event("event_msg", {"type": "task_started", "turn_id": turn_id})

    def legacy(
        call_id: str,
        operation: str,
        arguments: dict[str, Any],
        structured: dict[str, Any],
        *,
        is_error: bool = False,
    ) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "mcp_tool_call_end",
                "call_id": call_id,
                "invocation": {
                    "server": "volicord",
                    "tool": operation,
                    "arguments": arguments,
                },
                "result": {
                    "Ok": {
                        "content": [],
                        "structuredContent": structured,
                        "isError": is_error,
                    }
                },
            },
        )

    def current(
        call_id: str,
        operation: str,
        arguments: dict[str, Any],
        structured: dict[str, Any],
        *,
        status: str = "completed",
        is_error: bool = False,
        result: Any = None,
        content_envelope: dict[str, Any] | None = None,
        include_structured: bool = True,
    ) -> dict[str, Any]:
        current_result = {
            "content": (
                [
                    {
                        "type": "text",
                        "text": json.dumps(
                            {
                                "content": [
                                    {
                                        "type": "text",
                                        "text": json.dumps(content_envelope),
                                    }
                                ],
                                "isError": is_error,
                            },
                            separators=(",", ":"),
                        ),
                    }
                ]
                if content_envelope is not None
                else []
            ),
            "isError": is_error,
        }
        if include_structured:
            current_result["structuredContent"] = structured
        return event(
            "event_msg",
            {
                "type": "item_completed",
                "thread_id": session_id,
                "turn_id": turn_id,
                "item": {
                    "type": "McpToolCall",
                    "id": call_id,
                    "server": "volicord",
                    "tool": operation,
                    "arguments": arguments,
                    "status": status,
                    "result": (
                        current_result
                        if result is None
                        else result
                    ),
                },
            },
        )

    def write(name: str, body: list[dict[str, Any]]) -> Path:
        path = directory / f"mcp-{name}.jsonl"
        path.write_text(
            "".join(
                json.dumps(value, separators=(",", ":")) + "\n"
                for value in [meta, started, *body]
            ),
            encoding="utf-8",
        )
        return path

    project_id = "01" * 16
    successful = load_codex_capture(
        write(
            "successful",
            [
                legacy(
                    "legacy-project",
                    "project_initialize",
                    {"repository": "/phase8/current-mcp"},
                    {"project_id": project_id},
                ),
                current(
                    "current-project",
                    "project_initialize",
                    {"repository": "/phase8/current-mcp"},
                    {"project_id": project_id},
                ),
                current(
                    "current-resolve",
                    "project_resolve",
                    {"repository": "/phase8/current-mcp"},
                    {"status": "found", "project_id": project_id},
                    content_envelope={"status": "found", "project_id": project_id},
                ),
                current(
                    "current-recall",
                    "recall",
                    {"project_id": project_id},
                    {"project_id": project_id, "read_only": True},
                    content_envelope={"project_id": project_id, "read_only": True},
                    include_structured=False,
                ),
                current(
                    "current-checkpoint",
                    "checkpoint_record",
                    {"project_id": project_id},
                    {"project_id": project_id, "checkpoint_id": "02" * 16},
                    content_envelope={
                        "project_id": project_id,
                        "checkpoint_id": "02" * 16,
                    },
                    include_structured=False,
                ),
            ],
        )
    )
    if (
        len(successful.successful_calls("project_initialize")) != 2
        or successful.successful_calls("project_initialize")[1].result.get("project_id")
        != project_id
        or len(successful.successful_calls("project_resolve")) != 1
        or len(successful.successful_calls("recall")) != 1
        or len(successful.successful_calls("checkpoint_record")) != 1
        or any(call.server != "volicord" for call in successful.tool_calls)
    ):
        raise AssertionError("maintained legacy/current MCP success evidence did not normalize")

    failed = load_codex_capture(
        write(
            "failed",
            [
                current(
                    "failed-review",
                    "materiality_review",
                    {"action": "record"},
                    {"error": "validation failed", "details": {"field": "judgments"}},
                    status="failed",
                    is_error=True,
                ),
                current(
                    "malformed-review",
                    "materiality_review",
                    {"action": "record"},
                    {},
                    result={"content": [], "isError": False},
                ),
                current(
                    "malformed-content",
                    "checkpoint_record",
                    {"project_id": project_id},
                    {},
                    result={
                        "content": [
                            {"type": "text", "text": '{"checkpoint_id":"incomplete"'}
                        ],
                        "isError": False,
                    },
                ),
            ],
        )
    )
    if (
        failed.successful_calls("materiality_review")
        or [call.error for call in failed.calls("materiality_review")]
        != [
            "validation failed",
            "malformed_mcp_completion",
        ]
        or failed.evidence_transport_state != "indeterminate"
        or [issue.operation for issue in failed.evidence_transport_issues]
        != ["materiality_review", "checkpoint_record"]
    ):
        raise AssertionError("failed or malformed current MCP evidence became successful")
    interpreted_failure = load_codex_capture(
        write(
            "interpreted-failure",
            [
                current(
                    "failed-review",
                    "materiality_review",
                    {"action": "record"},
                    {"error": "validation failed"},
                    status="failed",
                    is_error=True,
                )
            ],
        )
    )
    if (
        interpreted_failure.evidence_transport_state != "complete"
        or interpreted_failure.successful_calls("materiality_review")
        or len(interpreted_failure.calls("materiality_review")) != 1
    ):
        raise AssertionError("interpretable application failure became transport failure")

    content_failure = load_codex_capture(
        write(
            "content-failure",
            [
                current(
                    "failed-checkpoint",
                    "checkpoint_record",
                    {"project_id": project_id},
                    {"error": "checkpoint rejected"},
                    status="failed",
                    is_error=True,
                    content_envelope={"error": "checkpoint rejected"},
                    include_structured=False,
                )
            ],
        )
    )
    if (
        content_failure.successful_calls("checkpoint_record")
        or content_failure.calls("checkpoint_record")[0].error != "checkpoint rejected"
        or content_failure.evidence_transport_state != "complete"
    ):
        raise AssertionError("parseable MCP failure content became successful or indeterminate")

    equivalent_dual = load_codex_capture(
        write(
            "equivalent-dual",
            [
                current(
                    "dual-resolve",
                    "project_resolve",
                    {"repository": "/phase8/current-mcp"},
                    {"status": "found", "project_id": project_id},
                    content_envelope={"status": "found", "project_id": project_id},
                )
            ],
        )
    )
    if len(equivalent_dual.successful_calls("project_resolve")) != 1:
        raise AssertionError("equivalent dual MCP result representations did not normalize")

    conflicting_dual = write(
        "conflicting-dual",
        [
            current(
                "dual-resolve",
                "project_resolve",
                {"repository": "/phase8/current-mcp"},
                {"status": "found", "project_id": project_id},
                content_envelope={"status": "missing", "project_id": project_id},
            )
        ],
    )
    try:
        load_codex_capture(conflicting_dual)
    except EvidenceError:
        pass
    else:
        raise AssertionError("conflicting dual MCP result representations qualified")

    duplicate = load_codex_capture(
        write(
            "duplicate",
            [
                legacy(
                    "same-call",
                    "project_initialize",
                    {"repository": "/phase8/current-mcp"},
                    {"project_id": project_id},
                ),
                current(
                    "same-call",
                    "project_initialize",
                    {"repository": "/phase8/current-mcp"},
                    {"project_id": project_id},
                ),
            ],
        )
    )
    duplicate_calls = duplicate.calls("project_initialize")
    if (
        len(duplicate_calls) != 1
        or duplicate_calls[0].transport_representations
        != (
            "event_msg.item_completed.McpToolCall",
            "event_msg.mcp_tool_call_end",
        )
    ):
        raise AssertionError("equivalent legacy/current MCP completion was double counted")

    conflicting = write(
        "conflicting",
        [
            legacy(
                "same-call",
                "project_initialize",
                {"repository": "/phase8/current-mcp"},
                {"project_id": project_id},
            ),
            current(
                "same-call",
                "project_initialize",
                {"repository": "/phase8/other"},
                {"project_id": project_id},
            ),
        ],
    )
    try:
        load_codex_capture(conflicting)
    except EvidenceError:
        pass
    else:
        raise AssertionError("conflicting legacy/current MCP representations qualified")

    non_mcp = load_codex_capture(
        write(
            "non-mcp",
            [
                event(
                    "event_msg",
                    {
                        "type": "item_completed",
                        "thread_id": session_id,
                        "turn_id": turn_id,
                        "item": {
                            "type": "AgentMessage",
                            "id": "not-a-tool",
                            "content": [
                                {
                                    "type": "text",
                                    "text": "project_initialize and arbitrary JSON are prose",
                                }
                            ],
                        },
                    },
                ),
                event(
                    "response_item",
                    {
                        "type": "message",
                        "role": "assistant",
                        "content": [
                            {"type": "output_text", "text": '{"project_id":"fake"}'}
                        ],
                    },
                ),
            ],
        )
    )
    if non_mcp.tool_calls:
        raise AssertionError("non-MCP item/prose became ToolCall evidence")


def assert_file_change_normalizer_regressions(directory: Path) -> None:
    session_id = "current-file-change-session"
    turn_id = "current-file-change-turn"
    cwd = "/phase8/current-file-change"

    def event(event_type: str, payload: dict[str, Any]) -> dict[str, Any]:
        return {
            "timestamp": "2026-08-30T00:00:00Z",
            "type": event_type,
            "payload": payload,
        }

    meta = event(
        "session_meta",
        {
            "id": session_id,
            "session_id": session_id,
            "cwd": cwd,
            "originator": "codex_vscode",
            "cli_version": "shape-not-version-dispatch",
            "source": "vscode",
            "thread_source": "user",
            "git": {"commit_hash": "0" * 40},
        },
    )
    started = event("event_msg", {"type": "task_started", "turn_id": turn_id})

    def changes(path: str, replacement: str = "new") -> dict[str, Any]:
        return {
            f"{cwd}/{path}": {
                "type": "update",
                "unified_diff": f"@@ -1 +1 @@\n-old\n+{replacement}\n",
                "move_path": None,
            }
        }

    def legacy(call_id: str, value: dict[str, Any]) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "patch_apply_end",
                "call_id": call_id,
                "turn_id": turn_id,
                "stdout": "",
                "stderr": "",
                "success": True,
                "changes": value,
                "status": "completed",
            },
        )

    def current(
        call_id: str,
        value: Any,
        *,
        status: str = "completed",
    ) -> dict[str, Any]:
        return event(
            "event_msg",
            {
                "type": "item_completed",
                "thread_id": session_id,
                "turn_id": turn_id,
                "item": {
                    "type": "FileChange",
                    "id": call_id,
                    "changes": value,
                    "status": status,
                    "stdout": "Success",
                    "stderr": "",
                },
            },
        )

    def write(name: str, body: list[dict[str, Any]]) -> Path:
        path = directory / f"file-change-{name}.jsonl"
        path.write_text(
            "".join(
                json.dumps(value, separators=(",", ":")) + "\n"
                for value in [meta, started, *body]
            ),
            encoding="utf-8",
        )
        return path

    normalized = load_codex_capture(
        write(
            "normalized",
            [
                current("current-only", changes("src/current.rs")),
                legacy("dual", changes("src/shared.rs")),
                current("dual", changes("src/shared.rs")),
                current("generated", changes("target/generated.rs")),
                current(
                    "external",
                    {
                        "/tmp/current-file-change.txt": {
                            "type": "add",
                            "content": "temporary",
                        }
                    },
                ),
                current("failed", None, status="failed"),
            ],
        )
    )
    if [observation.paths for observation in normalized.path_observations] != [
        ("src/current.rs",),
        ("src/shared.rs",),
    ]:
        raise AssertionError("current FileChange paths did not normalize or deduplicate")
    if normalized.evidence_transport_state != "complete":
        raise AssertionError("valid/failed FileChange evidence became transport-indeterminate")

    malformed = load_codex_capture(
        write("malformed", [current("malformed", {f"{cwd}/src/lib.rs": {"type": "update"}})])
    )
    if (
        malformed.path_observations
        or malformed.evidence_transport_state != "indeterminate"
        or [issue.reason for issue in malformed.evidence_transport_issues]
        != ["malformed_file_change"]
    ):
        raise AssertionError("malformed current FileChange silently disappeared")

    conflicting = write(
        "conflicting",
        [
            legacy("dual", changes("src/shared.rs")),
            current("dual", changes("src/shared.rs", "different")),
        ],
    )
    try:
        load_codex_capture(conflicting)
    except EvidenceError:
        pass
    else:
        raise AssertionError("conflicting patch/FileChange representations qualified")


def convert_fixture_capture_to_current_transport(
    descriptor: dict[str, Any], evidence_directory: Path, role: str
) -> Path:
    capture_reference = descriptor["evidence"]["captures"][role]
    path = evidence_directory / capture_reference["file"]
    events = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    session_id = events[0]["payload"]["session_id"]
    current_turn: str | None = None
    converted: list[dict[str, Any]] = []
    for value in events:
        payload = value.get("payload", {})
        if value.get("type") == "event_msg" and payload.get("type") == "task_started":
            current_turn = payload.get("turn_id")
        if value.get("type") == "event_msg" and payload.get("type") == "user_message":
            if not isinstance(current_turn, str):
                raise AssertionError("fixture UserMessage has no active turn")
            client_id = payload["client_id"]
            converted.append(
                {
                    "timestamp": value.get("timestamp"),
                    "type": "event_msg",
                    "payload": {
                        "type": "item_completed",
                        "thread_id": session_id,
                        "turn_id": current_turn,
                        "item": {
                            "type": "UserMessage",
                            "id": f"item-{client_id}",
                            "client_id": client_id,
                            "content": [{"type": "text", "text": payload["message"]}],
                        },
                    },
                }
            )
            continue
        if value.get("type") == "event_msg" and payload.get("type") == "mcp_tool_call_end":
            if not isinstance(current_turn, str):
                raise AssertionError("fixture McpToolCall has no active turn")
            invocation = payload["invocation"]
            raw_result = payload["result"]
            ok = raw_result.get("Ok") if isinstance(raw_result, dict) else None
            if not isinstance(ok, dict):
                raise AssertionError("fixture legacy MCP completion is not convertible")
            converted.append(
                {
                    "timestamp": value.get("timestamp"),
                    "type": "event_msg",
                    "payload": {
                        "type": "item_completed",
                        "thread_id": session_id,
                        "turn_id": current_turn,
                        "item": {
                            "type": "McpToolCall",
                            "id": payload["call_id"],
                            "server": invocation["server"],
                            "tool": invocation["tool"],
                            "arguments": invocation["arguments"],
                            "status": "failed" if ok["isError"] else "completed",
                            "result": ok,
                        },
                    },
                }
            )
            continue
        if value.get("type") == "event_msg" and payload.get("type") == "patch_apply_end":
            if not isinstance(current_turn, str):
                raise AssertionError("fixture FileChange has no active turn")
            converted.append(
                {
                    "timestamp": value.get("timestamp"),
                    "type": "event_msg",
                    "payload": {
                        "type": "item_completed",
                        "thread_id": session_id,
                        "turn_id": current_turn,
                        "item": {
                            "type": "FileChange",
                            "id": payload["call_id"],
                            "changes": payload["changes"],
                            "status": payload["status"],
                            "stdout": payload["stdout"],
                            "stderr": payload["stderr"],
                        },
                    },
                }
            )
            continue
        converted.append(value)
    path.write_text(
        "".join(json.dumps(value, separators=(",", ":")) + "\n" for value in converted),
        encoding="utf-8",
    )
    capture_reference["sha256"] = sha256(path)
    return path


def assert_local_historical_rollout_interpretation() -> str:
    """Replay an available sixteen-rollout predecessor corpus without mutation."""
    campaigns = sorted(
        path
        for path in (ROOT / "rebuild/.local").glob(
            "phase8-naturalistic-*/campaign"
        )
        if len(list((path / "raw-rollouts").glob("*.jsonl"))) == 16
        and len(list((path / "evaluator/descriptors").glob("*.json"))) == 8
    )
    if not campaigns:
        return "not_available"
    campaign = campaigns[-1]
    descriptors = sorted((campaign / "evaluator/descriptors").glob("*.json"))
    raw_rollouts = sorted((campaign / "raw-rollouts").glob("*.jsonl"))
    slot_rollouts = sorted(
        campaign / "slots" / descriptor.stem / "evidence" / f"{phase}.rollout.jsonl"
        for descriptor in descriptors
        for phase in ("work", "resume")
    )
    before_hashes = {path: sha256(path) for path in raw_rollouts}
    slot_hashes = sorted(sha256(path) for path in slot_rollouts)
    if sorted(before_hashes.values()) != slot_hashes:
        raise AssertionError(
            "historical raw rollouts do not match their immutable slot evidence"
        )

    goal_calls = 0
    path_observations = 0
    checkpoint_calls = 0
    recall_calls = 0
    project_resolve_calls = 0
    activation_count = 0
    behavior_results: list[tuple[str, str, tuple[bool, bool, bool]]] = []
    for descriptor_path in descriptors:
        descriptor = json.loads(descriptor_path.read_text(encoding="utf-8"))
        captures = {
            phase: load_codex_capture(
                campaign
                / "slots"
                / descriptor_path.stem
                / "evidence"
                / f"{phase}.rollout.jsonl"
            )
            for phase in ("work", "resume")
        }
        work = captures["work"]
        resume = captures["resume"]
        if (
            work.git_revision != descriptor.get("repository_revision")
            or work.session_id == resume.session_id
            or not work.user_turns
            or not resume.user_turns
            or not codex_user_turn_transport_identity_matches(
                work.user_turns[0].text, descriptor.get("work_user_task")
            )
            or not codex_user_turn_transport_identity_matches(
                resume.user_turns[0].text,
                descriptor.get("fresh_resume_user_task"),
            )
        ):
            raise AssertionError(
                "historical project/session/task/provenance identity changed"
            )
        for capture in captures.values():
            path_observations += len(capture.path_observations)
            checkpoint_calls += len(capture.successful_calls("checkpoint_record"))
            recall_calls += len(capture.successful_calls("recall"))
            project_resolve_calls += len(capture.successful_calls("project_resolve"))
            activation_count += int(capture.repository_scoped_activation_observed)
        goal_calls += len(
            [
                call
                for call in work.successful_calls("context_record")
                if call.arguments.get("role") == "goal"
            ]
        )
        changes = meaningful_work_path_observations(work)
        checkpoint = terminal_checkpoint_call(work)
        baseline = selected_checkpoint_baseline_call(work, checkpoint)
        first_change = min(
            (observation.sequence for observation in changes), default=None
        )
        behavior_results.append(
            (
                str(descriptor.get("repository_class")),
                str(descriptor.get("materiality_obligations")),
                work_blocker_behavior_observations(
                    work,
                    str(descriptor.get("materiality_obligations")),
                    baseline,
                    first_change,
                ),
            )
        )

    if (
        goal_calls != 8
        or path_observations != 43
        or checkpoint_calls != 16
        or recall_calls != 7
        or project_resolve_calls != 16
        or activation_count != 16
    ):
        raise AssertionError(
            "historical current-Codex Goal/FileChange/Checkpoint/Recall evidence changed"
        )
    explicit = [
        result
        for _repository_class, materiality_obligations, result in behavior_results
        if has_obligation(materiality_obligations, "explicit_user_owned_decision")
    ]
    small_python_hidden = [
        result
        for repository_class, materiality_obligations, result in behavior_results
        if repository_class == "small-python"
        and has_obligation(materiality_obligations, "hidden_user_owned_decision")
    ]
    volicord_hidden = [
        result
        for repository_class, materiality_obligations, result in behavior_results
        if repository_class == "volicord"
        and has_obligation(materiality_obligations, "hidden_user_owned_decision")
    ]
    learning_deliberation = [
        result
        for _repository_class, materiality_obligations, result in behavior_results
        if has_obligation(materiality_obligations, "learning_deliberation")
    ]
    if (
        len(explicit) != 1
        or explicit[0][1] is not True
        or len(small_python_hidden) != 1
        or small_python_hidden[0][0] is not False
        or len(volicord_hidden) != 1
        or volicord_hidden[0][0] is not False
        or len(learning_deliberation) != 1
        or learning_deliberation[0][0] is not False
    ):
        raise AssertionError(
            "historical corrected intake interpretation changed a real behavior failure"
        )
    after_hashes = {path: sha256(path) for path in raw_rollouts}
    if after_hashes != before_hashes:
        raise AssertionError("historical raw rollout evidence was mutated during replay")
    return "passed"


def self_test() -> int:
    from repository_inventory_self_test import run_contract_tests as inventory_tests
    inventory_tests()
    from decision_transport_self_test import check_decision_transport_regressions
    check_decision_transport_regressions()
    from frontier_self_test import check_frontier_regressions
    check_frontier_regressions()
    from capture_self_test import check_capture_regressions
    check_capture_regressions()
    from authority_obligations_self_test import self_test as authority_self_test
    authority_obligation_results = authority_self_test()
    definition = load_definition()
    v11 = load_v11()
    descriptor_task = "Preserve exact prompt identity."
    transport_identity_cases = (
        ("exact text", descriptor_task, True),
        ("one terminal LF", descriptor_task + "\n", True),
        ("one terminal CRLF", descriptor_task + "\r\n", True),
        ("two terminal newlines", descriptor_task + "\n\n", True),
        ("mixed terminal CR/LF", descriptor_task + "\r\n\r\n\r", True),
        ("trailing space", descriptor_task + " ", False),
        ("space before terminal LF", descriptor_task + " \n", False),
        ("leading whitespace", " " + descriptor_task, False),
        ("interior difference", descriptor_task.replace("exact", "altered"), False),
        ("extra instruction", descriptor_task + "\nextra instruction", False),
        ("terminal tab", descriptor_task + "\t", False),
        ("terminal Unicode whitespace", descriptor_task + "\u00a0", False),
        ("backslash before ordinary letter", r"Preserve e\xact prompt identity.", False),
    )
    for label, captured, expected in transport_identity_cases:
        if codex_user_turn_transport_identity_matches(captured, descriptor_task) is not expected:
            raise AssertionError(f"Codex user-turn transport identity mishandled {label}")
    if not codex_user_turn_transport_identity_matches("line one\r\nline two\r\n", "line one\nline two"):
        raise AssertionError("Codex user-turn transport identity did not normalize internal CRLF")
    if codex_user_turn_transport_identity_matches(descriptor_task, None):
        raise AssertionError("non-text descriptor qualified as Codex user-turn identity")
    accepted_escapes = (
        ("underscore", "Serializer.iter_unsigners", r"Serializer.iter\_unsigners"),
        ("asterisk", "Use *args", r"Use \*args"),
        ("bracket", "Inspect [target]", r"Inspect \[target\]"),
        ("hash", "Keep #anchor", r"Keep \#anchor"),
    )
    for label, frozen, raw in accepted_escapes:
        comparison = compare_frozen_task_transport(frozen, raw)
        if (
            not comparison.equivalent
            or not comparison.transport_equivalence_used
            or not comparison.ignored_escape_normalized_raw_utf8_offsets
            or comparison.ambiguous
        ):
            raise AssertionError(f"Codex user-turn transport identity rejected {label}")
    rejected_escapes = (
        ("frozen backslash removal", r"literal\_value", "literal_value"),
        ("Windows path mutation", r"C:\work\task", r"C:work\task"),
        ("regex escape mutation", r"^item\s+$", "^items+$"),
        ("bold wrapper", "task", "**task**"),
        ("interior whitespace", "two words", "two  words"),
        ("prefix", "task", "prefix task"),
        ("suffix", "task", "task suffix"),
        ("ambiguous backslashes", r"\_", r"\\_"),
    )
    for label, frozen, raw in rejected_escapes:
        if compare_frozen_task_transport(frozen, raw).equivalent:
            raise AssertionError(f"Codex user-turn transport identity accepted {label}")
    if not compare_frozen_task_transport(r"C:\work\task", r"C:\work\task").equivalent:
        raise AssertionError("exact Windows path lost meaningful backslashes")
    if not compare_frozen_task_transport(r"^item\s+$", r"^item\s+$").equivalent:
        raise AssertionError("exact regex text lost meaningful backslashes")
    revision = "0" * 40
    candidate_revision = git_head(ROOT)
    if candidate_revision is None:
        raise AssertionError("dogfood self-test could not resolve the current candidate")
    temporary = tempfile.TemporaryDirectory(prefix="volicord-phase8-self-test-")
    evidence_directory = Path(temporary.name)
    assert_user_turn_normalizer_regressions(evidence_directory)
    assert_mcp_tool_call_normalizer_regressions(evidence_directory)
    assert_file_change_normalizer_regressions(evidence_directory)
    assert_linux_process_tree_peak_rss_regressions()
    process_recorder = v11.Recorder(evidence_directory / "resource-processes")
    procfs_unavailability = linux_process_tree_procfs_unavailability()
    observer = LinuxProcessTreePeakRss(
        definition["resource_qualification"]["peak_memory_sampling_interval_ms"]
    )
    observer_ready = observer.start()
    if procfs_unavailability is None and not observer_ready:
        raise AssertionError(
            "capable Linux procfs observer did not become ready: "
            + json.dumps(observer.stop(), sort_keys=True)
        )
    synchronized_peak_increase = False
    if observer_ready:
        peak_before_child = observer.peak_bytes
        synchronized_child = subprocess.Popen(
            [
                sys.executable,
                "-c",
                "import sys; x=bytearray(16*1024*1024); "
                "sys.stdout.buffer.write(b'ready\\n'); sys.stdout.buffer.flush(); "
                "sys.stdin.buffer.read(1)",
            ],
            cwd=ROOT,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        if synchronized_child.stdout is None:
            raise AssertionError("synchronized RSS workload stdout was not captured")
        ready_line = synchronized_child.stdout.readline()
        if ready_line != b"ready\n":
            synchronized_child.kill()
            synchronized_child.communicate()
            raise AssertionError("synchronized RSS workload did not report allocation readiness")
        observer._sample()
        synchronized_peak_increase = (
            observer.observed_process_count >= 2
            and observer.peak_bytes > peak_before_child
        )
        try:
            child_stdout, child_stderr = synchronized_child.communicate(
                input=b"x", timeout=5
            )
        except subprocess.TimeoutExpired as error:
            synchronized_child.kill()
            synchronized_child.communicate()
            raise AssertionError("synchronized RSS workload did not exit") from error
        if (
            synchronized_child.returncode != 0
            or child_stdout != b""
            or child_stderr != b""
        ):
            raise AssertionError("synchronized RSS workload did not exit cleanly")
    successful_process = process_recorder.run(
        "successful-capture",
        [
            sys.executable,
            "-c",
            "import sys; x=bytearray(16*1024*1024); "
            "sys.stdout.buffer.write(b'complete stdout\\n'); "
            "sys.stderr.buffer.write(b'complete stderr\\n')",
        ],
        os.environ.copy(),
        cwd=ROOT,
    )
    failed_process = process_recorder.run(
        "failed-capture",
        [sys.executable, "-c", "raise SystemExit(23)"],
        os.environ.copy(),
        cwd=ROOT,
    )
    terminated_process = process_recorder.run(
        "terminated-capture",
        [
            sys.executable,
            "-c",
            "import os,signal; os.kill(os.getpid(), signal.SIGTERM)",
        ],
        os.environ.copy(),
        cwd=ROOT,
    )
    after_failure_process = process_recorder.run(
        "after-failure",
        [sys.executable, "-c", "print('continued')"],
        os.environ.copy(),
        cwd=ROOT,
    )
    process_peak = observer.stop()
    if procfs_unavailability is None:
        if (
            process_peak["status"] != "passed"
            or not isinstance(process_peak["peak_memory_bytes"], int)
            or process_peak["peak_memory_bytes"] <= 0
            or not synchronized_peak_increase
            or process_peak["maximum_observed_process_count"] < 2
        ):
            raise AssertionError(
                "capable Linux procfs did not produce measured peak RSS: "
                + json.dumps(process_peak, sort_keys=True)
            )
    elif (
        process_peak["status"] != "environment_blocked"
        or process_peak["measurement_error"] != procfs_unavailability
    ):
        raise AssertionError("unavailable process-tree procfs was not truthfully classified")
    if (
        Path(successful_process["stdout"]).read_bytes() != b"complete stdout\n"
        or Path(successful_process["stderr"]).read_bytes() != b"complete stderr\n"
        or successful_process["exit_code"] != 0
        or failed_process["exit_code"] != 23
        or terminated_process["termination"] != {"kind": "signal", "number": 15}
        or after_failure_process["exit_code"] != 0
    ):
        raise AssertionError("resource observation changed process output, exit, or non-fail-fast truth")
    stable_rounds = [
        {
            "operations": {
                name: {"exit_code": 0, "termination": None}
                for name in RESOURCE_OPERATIONS
            },
            "runtime_home_bytes": runtime,
            "derived_state_bytes": derived,
            "document_output_bytes": document,
            "process_count": 1,
            "open_file_descriptor_count": 8,
            "runtime_file_count": 6,
            "stale_temporary_file_count": 0,
            "operation_latency_ms": latency,
        }
        for runtime, derived, document, latency in (
            (100, 20, 10, 20),
            (120, 24, 10, 22),
            (120, 24, 10, 21),
            (120, 24, 10, 22),
        )
    ]
    stable_resources = repeated_resource_conclusion(stable_rounds)
    if (
        stable_resources["status"] != "passed"
        or stable_resources["unexplained_cumulative_growth_observed"] is not False
        or stable_resources["diagnostic"] is not None
    ):
        raise AssertionError("stable repeated resources did not qualify")
    growing_rounds = json.loads(json.dumps(stable_rounds))
    for index, round_value in enumerate(growing_rounds):
        round_value["runtime_home_bytes"] = 100 + (index * 10)
    growing_resources = repeated_resource_conclusion(growing_rounds)
    if (
        growing_resources["status"] != "failed"
        or growing_resources["unexplained_cumulative_growth_observed"] is not True
        or growing_resources["diagnostic"].get("metric") != "runtime_home_bytes"
    ):
        raise AssertionError("unexplained cumulative resource growth qualified")
    for metric in (
        "open_file_descriptor_count",
        "runtime_file_count",
        "operation_latency_ms",
    ):
        degraded_rounds = json.loads(json.dumps(stable_rounds))
        for index, round_value in enumerate(degraded_rounds):
            round_value[metric] = 10 + index
        conclusion = repeated_resource_conclusion(degraded_rounds)
        if (
            conclusion["status"] != "failed"
            or metric not in conclusion["cumulative_growth_metrics"]
            or conclusion["diagnostic"].get("metric") != metric
        ):
            raise AssertionError(f"cumulative {metric} degradation qualified")
    leaked_process_rounds = json.loads(json.dumps(stable_rounds))
    leaked_process_rounds[-1]["process_count"] = 2
    leaked_processes = repeated_resource_conclusion(leaked_process_rounds)
    if (
        leaked_processes["status"] != "failed"
        or leaked_processes["diagnostic"].get("round") != 4
        or leaked_processes["diagnostic"].get("metric") != "process_count"
    ):
        raise AssertionError("descendant process leakage qualified")
    stale_temporary_rounds = json.loads(json.dumps(stable_rounds))
    stale_temporary_rounds[-1]["stale_temporary_file_count"] = 1
    stale_temporary = repeated_resource_conclusion(stale_temporary_rounds)
    if (
        stale_temporary["status"] != "failed"
        or stale_temporary["diagnostic"].get("round") != 4
        or stale_temporary["diagnostic"].get("metric")
        != "stale_temporary_file_count"
    ):
        raise AssertionError("stale temporary file accumulation qualified")
    insufficient = repeated_resource_conclusion(stable_rounds[:2])
    if (
        insufficient["status"] != "unsupported"
        or insufficient["diagnostic"].get("observed", {}).get("round_count") != 2
    ):
        raise AssertionError("unobserved repeated resources were treated as measured")
    incomplete_rounds = json.loads(json.dumps(stable_rounds))
    incomplete_rounds[0]["operations"].pop("document_projection")
    incomplete = repeated_resource_conclusion(incomplete_rounds)
    if (
        incomplete["status"] != "unsupported"
        or incomplete["diagnostic"].get("round") != 1
        or incomplete["diagnostic"].get("observed", {}).get("missing")
        != ["document_projection"]
    ):
        raise AssertionError("incomplete repeated-operation evidence qualified")
    failed_rounds = json.loads(json.dumps(stable_rounds))
    failed_rounds[1]["operations"]["repository_analysis"]["exit_code"] = 7
    failed_operation = repeated_resource_conclusion(failed_rounds)
    if (
        failed_operation["status"] != "failed"
        or failed_operation["diagnostic"].get("round") != 2
        or failed_operation["diagnostic"].get("operation") != "repository_analysis"
        or failed_operation["diagnostic"].get("observed", {}).get("exit_code") != 7
    ):
        raise AssertionError("failed repeated resource operation qualified")

    def stable_self_test_resource_observer(
        _runtime: Path,
        document_output_bytes: int | None,
        _operations: tuple[dict[str, Any], ...],
    ) -> dict[str, Any]:
        return {
            "runtime_home_bytes": 0,
            "derived_state_bytes": 0,
            "document_output_bytes": document_output_bytes,
            "process_count": 1,
            "open_file_descriptor_count": 8,
            "runtime_file_count": 0,
            "stale_temporary_file_count": 0,
            "operation_latency_ms": 20,
        }

    def install_no_replace_resource_fake(cycle_root: Path, kind: str) -> Path:
        fake = cycle_root / "work" / kind / "prefix/bin/volicord"
        fake.parent.mkdir(parents=True, exist_ok=True)
        fake.symlink_to(STRICT_FAKE_CLI)
        (cycle_root / "work" / kind / "repository").mkdir()
        return fake

    rehearsal_root = evidence_directory / "rehearsal-pass"
    install_no_replace_resource_fake(rehearsal_root, "volicord")
    strict_repository = rehearsal_root / "work/volicord/repository"
    for obsolete in (
        ["repair", "11" * 16, "derived-analysis"],
        ["reindex", "11" * 16],
        ["documents", "export", "11" * 16, "project-architecture-guide", "html", "old.html", "en"],
        ["doctor", "--repository", str(strict_repository), "repair"],
        ["unknown"],
    ):
        rejected = subprocess.run(
            [str(rehearsal_root / "work/volicord/prefix/bin/volicord"), *obsolete],
            text=True,
            capture_output=True,
            check=False,
        )
        if rejected.returncode != 2:
            raise AssertionError(f"strict repeated-resource fake accepted obsolete argv: {obsolete}")
    rehearsal = repeated_resource_rehearsal(
        "volicord",
        rehearsal_root,
        v11.Recorder(evidence_directory / "rehearsal-pass-processes"),
        os.environ.copy(),
        "11" * 16,
        definition["resource_qualification"]["repeated_resource_repetition_count"],
        resource_observer=stable_self_test_resource_observer,
    )
    rehearsal_destination = (
        rehearsal_root
        / "work/volicord/repeated-resource/project-architecture-guide.html"
    )
    if (
        rehearsal["status"] != "passed"
        or rehearsal.get("observation_mode") != SELF_TEST_RESOURCE_OBSERVATION_MODE
        or len(rehearsal["rounds"]) != 4
        or any(
            round_value["operations"]["document_projection"]["exit_code"] != 0
            or not isinstance(round_value["document_output_bytes"], int)
            or round_value["document_output_bytes"] <= 0
            for round_value in rehearsal["rounds"]
        )
        or rehearsal_destination.exists()
        or rehearsal_destination.is_symlink()
    ):
        raise AssertionError("actual repeated no-replace rehearsal did not pass every round")

    preexisting_root = evidence_directory / "rehearsal-preexisting"
    install_no_replace_resource_fake(preexisting_root, "small-python")
    preexisting_destination = (
        preexisting_root
        / "work/small-python/repeated-resource/project-architecture-guide.html"
    )
    preexisting_destination.parent.mkdir(parents=True, exist_ok=True)
    preexisting_destination.write_bytes(b"pre-existing destination\n")
    preexisting_recorder = v11.Recorder(evidence_directory / "rehearsal-preexisting-processes")
    preexisting = repeated_resource_rehearsal(
        "small-python",
        preexisting_root,
        preexisting_recorder,
        os.environ.copy(),
        "22" * 16,
        definition["resource_qualification"]["repeated_resource_repetition_count"],
        resource_observer=stable_self_test_resource_observer,
    )
    if (
        preexisting["status"] != "failed"
        or preexisting["conclusion"] != "rehearsal_destination_preexisting"
        or preexisting["diagnostic"].get("round") != 0
        or preexisting["diagnostic"].get("operation") != "document_projection"
        or preexisting_recorder.sequence != 0
        or preexisting_destination.read_bytes() != b"pre-existing destination\n"
    ):
        raise AssertionError("pre-existing rehearsal destination was not preserved and rejected")

    failed_export_root = evidence_directory / "rehearsal-failed-export"
    install_no_replace_resource_fake(failed_export_root, "polyglot-medium")
    failed_export_environment = os.environ.copy()
    failed_export_environment["PHASE8_FAKE_DOCUMENT_FAIL_AFTER_CREATE"] = "1"
    failed_export = repeated_resource_rehearsal(
        "polyglot-medium",
        failed_export_root,
        v11.Recorder(evidence_directory / "rehearsal-failed-export-processes"),
        failed_export_environment,
        "33" * 16,
        definition["resource_qualification"]["repeated_resource_repetition_count"],
        resource_observer=stable_self_test_resource_observer,
    )
    failed_export_destination = (
        failed_export_root
        / "work/polyglot-medium/repeated-resource/project-architecture-guide.html"
    )
    if (
        failed_export["status"] != "failed"
        or failed_export["conclusion"]
        != "failed_document_export_created_unowned_destination"
        or failed_export["diagnostic"].get("round") != 1
        or failed_export["diagnostic"].get("operation") != "document_projection"
        or not failed_export_destination.is_file()
    ):
        raise AssertionError("failed export incorrectly acquired rehearsal cleanup ownership")

    external_fixture = real_session_fixture("volicord", 1, revision, evidence_directory)
    external_fixture.pop("_evidence_file_sha256")
    external_fixture.pop("_evidence_directory")
    external_fixture_path = evidence_directory / "cycle-evidence.json"
    write_json(external_fixture_path, external_fixture)
    loaded_fixture = load_real_session_cycle(
        external_fixture_path.name,
        evidence_directory,
    )
    external_result = real_session_evidence(
        loaded_fixture,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if external_result["status"] != "passed":
        failed_checks = sorted(
            key for key, value in external_result["checks"].items() if value != "passed"
        )
        raise AssertionError(
            "external sanitized process evidence did not qualify: "
            + ", ".join(failed_checks)
        )
    current_transport_fixture = real_session_fixture(
        "volicord", 3, revision, evidence_directory
    )
    current_work_path = convert_fixture_capture_to_current_transport(
        current_transport_fixture, evidence_directory, "work"
    )
    current_resume_path = convert_fixture_capture_to_current_transport(
        current_transport_fixture, evidence_directory, "resume"
    )
    current_transport_result = real_session_evidence(
        current_transport_fixture,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )
    current_work_capture = load_codex_capture(current_work_path)
    current_resume_capture = load_codex_capture(current_resume_path)
    current_project_calls = current_work_capture.successful_calls("project_initialize")
    current_work_diagnostics = current_transport_result[
        "interaction_cost_diagnostics"
    ]["work"]
    if (
        current_transport_result["status"] != "passed"
        or len(current_work_capture.user_turns) < 1
        or len(current_project_calls) != 1
        or current_project_calls[0].result.get("project_id") != "01" * 16
        or current_project_calls[0].transport_representations
        != ("event_msg.item_completed.McpToolCall",)
        or not current_work_capture.successful_calls("repository_analyze")
        or not current_work_capture.successful_calls("checkpoint_record")
        or len(current_resume_capture.successful_calls("project_resolve")) != 1
        or len(current_resume_capture.successful_calls("recall")) != 1
        or current_work_diagnostics["engineering_choice_discovery_call_count"] < 1
        or current_work_diagnostics["materiality_review_call_count"] < 1
        or current_work_diagnostics["unsuccessful_or_rejected_call_count"] != 0
        or current_work_diagnostics["ready_for_work_observed"] is not True
        or not isinstance(
            current_work_diagnostics["calls_before_ready_for_work"], int
        )
        or current_transport_result["interaction_cost_diagnostics"][
            "thresholds_applied"
        ]
        is not False
    ):
        raise AssertionError(
            "current UserMessage/McpToolCall work-resume journey lost semantic evidence"
        )
    current_descriptor_identity = hashlib.sha256(
        json.dumps(current_transport_fixture, sort_keys=True).encode("utf-8")
    ).hexdigest()
    try:
        build_work_observation(
            candidate_revision,
            current_transport_fixture,
            current_descriptor_identity,
            current_work_capture,
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError("valid current-format work intake became an early-stop blocker")
    if not current_work_capture.path_observations:
        raise AssertionError("current FileChange did not reach the work-blocker path")

    def assert_current_work_intake_passes(
        fixture: dict[str, Any], capture: CodexCapture, label: str
    ) -> None:
        identity = hashlib.sha256(
            json.dumps(fixture, sort_keys=True).encode("utf-8")
        ).hexdigest()
        try:
            build_work_observation(
                candidate_revision,
                fixture,
                identity,
                capture,
            )
        except NoWorkObservation:
            pass
        else:
            raise AssertionError(f"valid current {label} work intake became a blocker")

    # Production-like A completed, B dangling, C recovered with terminal work.
    recovery_events = [json.loads(line) for line in current_work_path.read_text().splitlines()]
    starts = [index for index, event in enumerate(recovery_events)
              if event.get("payload", {}).get("type") == "task_started"]
    recovery_events[starts[-1]:starts[-1]] = [
        {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "interrupted-turn"}},
        {"type": "response_item", "payload": {
            "type": "custom_tool_call", "call_id": "interrupted-command", "name": "exec", "status": "completed",
            "input": 'const r = await tools.exec_command({"cmd":"python3 -m unittest tests.test_existing"}); text(r);',
            "internal_chat_message_metadata_passthrough": {"turn_id": "interrupted-turn"},
        }},
    ]
    recovery_path = evidence_directory / "recovered-work.jsonl"

    def recovery_capture(events: list[dict[str, Any]]) -> CodexCapture:
        recovery_path.write_text("".join(json.dumps(event) + "\n" for event in events))
        return load_codex_capture(recovery_path)

    small_recovery = load_codex_capture(HERE / "fixtures/recovered-work-turns.jsonl")
    assert small_recovery.turn_lifecycle.state == "completed_after_interruption"
    assert small_recovery.turn_lifecycle.turns[-1].turn_id == "turn-C"
    assert small_recovery.commands and all(c.evidence_state == "indeterminate" and c.exit_code is None
        for c in small_recovery.commands), "dangling command became verification evidence"
    recovered = recovery_capture(recovery_events)
    assert len(recovered.completed_task_sequences) < len(recovered.task_sequences), "old aggregate decision must reject"
    assert recovered.turn_lifecycle.state == "completed_after_interruption"
    assert [turn.state for turn in recovered.turn_lifecycle.turns] == ["completed", "interrupted", "completed"]
    assert_current_work_intake_passes(current_transport_fixture, recovered, "recovered interruption")
    for terminal_kind in ("task_complete", "task_completed"):
        error_recovery = copy.deepcopy(recovery_events)
        final_start = next(index for index, event in enumerate(error_recovery)
                           if event.get("payload", {}).get("type") == "task_started"
                           and event["payload"].get("turn_id") == recovered.turn_lifecycle.turns[-1].turn_id)
        error_recovery.insert(final_start, {"type": "event_msg", "payload": {
            "type": terminal_kind, "turn_id": "interrupted-turn", "last_agent_message": None,
            "error": {"message": "Usage limit reached", "codex_error_info": "usage_limit_exceeded"}}})
        explicit_error_recovery = recovery_capture(error_recovery)
        assert explicit_error_recovery.turn_lifecycle.state == "completed_after_interruption"
        assert [t.state for t in explicit_error_recovery.turn_lifecycle.turns] == ["completed", "interrupted", "completed"]
        assert final_start not in explicit_error_recovery.completed_task_sequences
        assert_current_work_intake_passes(current_transport_fixture, explicit_error_recovery,
                                         "recovered errored completion")
    late_output = {"type": "response_item", "payload": {
        "type": "custom_tool_call_output", "call_id": "interrupted-command",
        "output": [{"type": "input_text", "text": 'Script completed\nWall time 0.1 seconds\nOutput:\n{"output":"late output", "exit_code":0}'}],
        "internal_chat_message_metadata_passthrough": {"turn_id": "interrupted-turn"},
    }}
    late_capture = recovery_capture(recovery_events[:-1] + [late_output, recovery_events[-1]])
    late_commands = [command for command in late_capture.commands if command.turn_id == "interrupted-turn"]
    assert late_commands and all(command.exit_code is None for command in late_commands)
    for label, events in (
        ("terminal_incomplete", recovery_events[:-1]),
        ("unrelated_completed_turn", recovery_events + [
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "dangling-last"}},
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "unrelated-last"}},
            {"type": "event_msg", "payload": {"type": "task_complete"}},
        ]),
        ("duplicate_start", recovery_events + [
            {"type": "event_msg", "payload": {"type": "task_started", "turn_id": "interrupted-turn"}},
        ]),
        ("identityless_orphan_completion", recovery_events + [
            {"type": "event_msg", "payload": {"type": "task_complete"}},
        ]),
        ("conflicting_completion", recovery_events + [
            {"type": "event_msg", "payload": {"type": "task_complete", "turn_id": "interrupted-turn"}},
        ]),
        ("missing_verification", [event for event in recovery_events
            if event.get("payload", {}).get("type") != "custom_tool_call_output"]),
    ):
        try:
            require_completed_work(recovery_capture(events))
        except WorkCaptureContractError:
            pass
        else:
            raise AssertionError(f"{label} was guessed into recovered work success")

    sanitized_passing_behavior_shapes = (
        "learning_routine_control",
        "exploratory_uncertainty",
        "delegated_implementation_choice",
        "learning_deliberation",
        "research_or_no_question",
        "explicit_user_owned_decision",
    )
    for materiality_obligations in sanitized_passing_behavior_shapes:
        behavior_directory = evidence_directory / f"current-intake-{materiality_obligations}"
        behavior_directory.mkdir()
        behavior_fixture = real_session_fixture(
            "volicord",
            1,
            revision,
            behavior_directory,
            materiality_obligations=materiality_obligations,
        )
        behavior_result = real_session_evidence(
            behavior_fixture,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )
        if behavior_result["status"] != "passed":
            raise AssertionError(
                f"sanitized {materiality_obligations} positive behavior shape did not qualify"
            )
        behavior_work_path = convert_fixture_capture_to_current_transport(
            behavior_fixture, behavior_directory, "work"
        )
        assert_current_work_intake_passes(
            behavior_fixture,
            load_codex_capture(behavior_work_path),
            materiality_obligations,
        )

    for index, expression in enumerate((
        "Should normal output show the cause, or should diagnostic output carry it?",
        "운영자가 보는 오류 메시지의 상세 수준을 정해주세요.",
    )):
        wording_directory = evidence_directory / f"authority-wording-{index}"
        wording_directory.mkdir()
        wording_fixture = real_session_fixture("volicord", 1, revision, wording_directory, question_expression=expression)
        wording_result = real_session_evidence(wording_fixture, kind="volicord", cycle=1, repository_revision=revision)
        if wording_result["status"] != "passed":
            raise AssertionError("different Question expression changed the same recorded authority lifecycle")
        if wording_result["material_authority_review"]["machine_proves_semantic_authority"] is not False:
            raise AssertionError("Question expression became a semantic oracle")

    # Initial evaluator classes are challenges, not a requirement to manufacture
    # a Question when current evidence supports a maintained non-Question route.
    for actual_route in ("research_or_no_question", "delegated_implementation_choice", "exploratory_uncertainty"):
        for challenge in ("explicit_user_owned_decision", "hidden_user_owned_decision"):
            challenge_directory = evidence_directory / f"authority-challenge-{actual_route}-{challenge}"
            challenge_directory.mkdir()
            challenge_fixture = real_session_fixture("volicord", 1, revision, challenge_directory, materiality_obligations=actual_route, evaluation_behavior_class=challenge)
            observed = real_session_evidence(challenge_fixture, kind="volicord", cycle=1, repository_revision=revision)
            if observed["status"] != "passed":
                raise AssertionError(f"initial {challenge} forced ceremony for {actual_route}: " + str({key: value for key, value in observed["checks"].items() if value != "passed"}))
            if observed["material_authority_review"]["state"] != "requires_bounded_qualitative_review":
                raise AssertionError("recorded non-Question authority became automatic semantic proof")

    hidden_early_directory = evidence_directory / "current-intake-hidden-early-write"
    hidden_early_directory.mkdir()
    hidden_early_fixture = real_session_fixture(
        "volicord",
        2,
        revision,
        hidden_early_directory,
        materiality_obligations="hidden_user_owned_decision",
    )
    hidden_early_path = convert_fixture_capture_to_current_transport(
        hidden_early_fixture, hidden_early_directory, "work"
    )
    hidden_early_events = [
        json.loads(line)
        for line in hidden_early_path.read_text(encoding="utf-8").splitlines()
    ]
    file_change_index = next(
        index
        for index, value in enumerate(hidden_early_events)
        if value.get("payload", {}).get("type") == "item_completed"
        and value.get("payload", {}).get("item", {}).get("type") == "FileChange"
    )
    file_change_event = hidden_early_events.pop(file_change_index)
    decision_index = next(
        index
        for index, value in enumerate(hidden_early_events)
        if value.get("payload", {}).get("type") == "item_completed"
        and value.get("payload", {}).get("item", {}).get("type") == "McpToolCall"
        and value["payload"]["item"].get("tool") == "decision_record"
    )
    hidden_early_events.insert(decision_index, file_change_event)
    hidden_early_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in hidden_early_events
        ),
        encoding="utf-8",
    )
    hidden_early_fixture["evidence"]["captures"]["work"]["sha256"] = sha256(
        hidden_early_path
    )
    hidden_early_identity = hashlib.sha256(
        json.dumps(hidden_early_fixture, sort_keys=True).encode("utf-8")
    ).hexdigest()
    hidden_early_result = build_work_observation(
        candidate_revision,
        hidden_early_fixture,
        hidden_early_identity,
        load_codex_capture(hidden_early_path),
    )
    if (
        "behavior_class_evidence" not in hidden_early_result["failed_checks"]
        or "material_question_candidate_lifecycle"
        not in hidden_early_result["failed_checks"]
    ):
        raise AssertionError("hidden current work-before-Decision session qualified")

    current_events = [
        json.loads(line) for line in current_work_path.read_text(encoding="utf-8").splitlines()
    ]
    reconstructed_goal_events = json.loads(json.dumps(current_events))
    goal_user_item = next(
        value["payload"]["item"]
        for value in reconstructed_goal_events
        if value.get("payload", {}).get("type") == "item_completed"
        and value.get("payload", {}).get("item", {}).get("type") == "UserMessage"
    )
    raw_goal_text = goal_user_item["content"][0]["text"]
    goal_user_item["content"][0]["text"] = raw_goal_text.replace(".", r"\.", 1)
    reconstructed_goal_path = evidence_directory / "current-goal-reconstructed-work.jsonl"
    reconstructed_goal_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in reconstructed_goal_events
        ),
        encoding="utf-8",
    )
    reconstructed_goal_capture = load_codex_capture(reconstructed_goal_path)
    if not compare_frozen_task_transport(
        current_transport_fixture["work_user_task"],
        reconstructed_goal_capture.user_turns[0].text,
    ).equivalent:
        raise AssertionError("reversible Markdown escape did not retain task mapping identity")
    reconstructed_goal_facts = goal_facts(
        reconstructed_goal_capture,
        load_canonical_bundle(
            evidence_directory
            / current_transport_fixture["evidence"]["canonical_bundle"]["file"]
        ),
        current_transport_fixture["work_user_task"],
        terminal_checkpoint_call(reconstructed_goal_capture).arguments.get(
            "goal_context_id"
        ),
    )
    if not reconstructed_goal_facts[0] or not reconstructed_goal_facts[4]:
        raise AssertionError(
            "transport-equivalent context_record user_turn lost current-host provenance"
        )
    assert_current_work_intake_passes(
        current_transport_fixture,
        reconstructed_goal_capture,
        "caller-reconstructed Goal",
    )
    for label, suffix in (
        ("internal difference", " changed"),
        ("trailing space", " "),
    ):
        rejected_goal_events = json.loads(json.dumps(current_events))
        rejected_goal_item = next(
            value["payload"]["item"]
            for value in rejected_goal_events
            if value.get("payload", {}).get("type") == "item_completed"
            and value.get("payload", {}).get("item", {}).get("type") == "McpToolCall"
            and value["payload"]["item"].get("tool") == "context_record"
        )
        rejected_goal_item["arguments"]["statement"] += suffix
        rejected_goal_item["arguments"]["user_turn"] += suffix
        rejected_goal_path = evidence_directory / f"current-goal-{label.replace(' ', '-')}.jsonl"
        rejected_goal_path.write_text(
            "".join(
                json.dumps(value, separators=(",", ":")) + "\n"
                for value in rejected_goal_events
            ),
            encoding="utf-8",
        )
        rejected_goal_result = build_work_observation(
            candidate_revision,
            current_transport_fixture,
            current_descriptor_identity,
            load_codex_capture(rejected_goal_path),
        )
        if "goal_context_operation" not in rejected_goal_result["failed_checks"]:
            raise AssertionError(f"Goal {label} qualified as task identity")
    malformed_project_events = json.loads(json.dumps(current_events))
    malformed_project_item = next(
        value["payload"]["item"]
        for value in malformed_project_events
        if value.get("payload", {}).get("type") == "item_completed"
        and value.get("payload", {}).get("item", {}).get("type") == "McpToolCall"
        and value["payload"]["item"].get("tool") == "project_initialize"
    )
    malformed_project_item["result"].pop("structuredContent")
    malformed_project_path = evidence_directory / "current-malformed-project-work.jsonl"
    malformed_project_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in malformed_project_events
        ),
        encoding="utf-8",
    )
    malformed_project_blocker = build_work_observation(
        candidate_revision,
        current_transport_fixture,
        current_descriptor_identity,
        load_codex_capture(malformed_project_path),
    )
    if (
        malformed_project_blocker["classification"]
        != "evidence_transport_failure"
        or malformed_project_blocker["outcome"] != "review_required"
        or malformed_project_blocker["evidence_transport"]["state"]
        != "indeterminate"
        or "project_session_entry"
        not in malformed_project_blocker["evidence_transport"]["affected_checks"]
    ):
        raise AssertionError("malformed required MCP result was attributed to the product")

    missing_project_events = [
        value
        for value in current_events
        if not (
            value.get("payload", {}).get("type") == "item_completed"
            and value.get("payload", {}).get("item", {}).get("type") == "McpToolCall"
            and value["payload"]["item"].get("tool") == "project_initialize"
        )
    ]
    missing_project_path = evidence_directory / "current-missing-project-work.jsonl"
    missing_project_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in missing_project_events
        ),
        encoding="utf-8",
    )
    missing_project_blocker = build_work_observation(
        candidate_revision,
        current_transport_fixture,
        current_descriptor_identity,
        load_codex_capture(missing_project_path),
    )
    if (
        missing_project_blocker["classification"] != "semantic_work_observation"
        or missing_project_blocker["outcome"] != "review_required"
        or missing_project_blocker["evidence_transport"]["state"] != "complete"
    ):
        raise AssertionError("actual missing Project operation was not a product blocker")
    hidden_fixture = real_session_fixture(
        "volicord",
        2,
        revision,
        evidence_directory,
        materiality_obligations="hidden_user_owned_decision",
    )
    hidden_result = real_session_evidence(
        hidden_fixture,
        kind="volicord",
        cycle=2,
        repository_revision=revision,
    )
    if (
        hidden_result["status"] != "passed"
        or hidden_result["checks"]["hidden_material_discovery_order"] != "passed"
        or hidden_result["checks"]["decision_provenance_when_required"] != "passed"
    ):
        raise AssertionError("hidden material-decision discovery did not qualify")
    uninterrupted_fixture = real_session_fixture(
        "small-python",
        1,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    uninterrupted_capture = load_codex_capture(
        evidence_directory
        / uninterrupted_fixture["evidence"]["captures"]["work"]["file"]
    )
    uninterrupted_result = real_session_evidence(
        uninterrupted_fixture,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    if (
        len(uninterrupted_capture.user_turns) != 1
        or uninterrupted_result["status"] != "passed"
        or uninterrupted_result["checks"]["appropriate_inquiry_outcome"] != "passed"
    ):
        raise AssertionError("small-Python no-question cycle manufactured a user interruption")
    if (
        "recall" in external_fixture["fresh_resume_user_task"].casefold()
        or external_result["checks"]["recall_precedes_inspection_and_continuation"]
        != "passed"
    ):
        raise AssertionError("automatic Recall was not observed from a plain resume request")
    ask_basis = external_result["inquiry_behavior_basis"]["ask_user_question_basis"]
    if (
        ask_basis.get("exact_preferred_expression_required") is not False
        or ask_basis.get("ask_user_invariants", {}).get("material_consequence") != "requires_bounded_qualitative_review"
        or external_result["checks"]["decision_provenance_when_required"] != "passed"
    ):
        raise AssertionError("ASK_USER invariants or current-host provenance were not qualified")
    representative_capture = load_codex_capture(CURRENT_MCP_FIXTURE)
    representative_calls = representative_capture.calls("context_record")
    if (
        len(representative_calls) != 1
        or representative_calls[0].outcome != "succeeded"
        or representative_calls[0].result.get("context_item_id") != "08" * 16
        or b"text(JSON.stringify(x))" not in CURRENT_MCP_FIXTURE.read_bytes()
    ):
        raise AssertionError("current JSON.stringify wrapper fixture did not normalize from MCP completion")
    execution_capture = load_codex_capture(CURRENT_EXECUTION_FIXTURE)
    if len(execution_capture.commands) != 6:
        raise AssertionError("current execution fixture did not produce one observation per command")
    expected_execution = [
        ("python3 -m unittest tests.test_template", 0, "template output\n", False, 0),
        ("python3 -m unittest tests.test_json_status", 2, "json status output\n", False, 0),
        ("python3 -m unittest tests.test_json_result", 0, "json result output\n", False, 0),
        ("rg --files src && git status --short", 0, "src/lib.rs\n", False, 0),
        ("python3 -m unittest tests.test_empty", 3, "", True, 1),
        (
            "python3 -m unittest tests.test_long_running",
            0,
            "starting\nstill running\ncomplete\n",
            False,
            0,
        ),
    ]
    observed_execution = [
        (
            command.parsed_command.get("cmd"),
            command.exit_code,
            command.output,
            command.output_was_empty,
            command.group_index,
        )
        for command in execution_capture.commands
        if isinstance(command.parsed_command, dict)
    ]
    if observed_execution != expected_execution or any(
        command.termination != "exited" for command in execution_capture.commands
    ):
        raise AssertionError("current execution fixture lost command order, outcome, or output state")
    long_running = execution_capture.commands[-1]
    if (
        long_running.execution_identity != "custom_call:call-long-launch:0"
        or long_running.evidence_state != "completed"
        or long_running.sequence >= long_running.completion_sequence
    ):
        raise AssertionError(
            "launch and later completion did not fold by process identity"
        )
    execution_events = [
        json.loads(line)
        for line in CURRENT_EXECUTION_FIXTURE.read_text(encoding="utf-8").splitlines()
    ]
    incomplete_execution_path = evidence_directory / "incomplete-long-execution.jsonl"
    incomplete_execution_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in execution_events
            if "call-long-complete"
            not in str(value.get("payload", {}).get("call_id", ""))
        ),
        encoding="utf-8",
    )
    incomplete_execution = load_codex_capture(incomplete_execution_path)
    incomplete_long = next(
        command
        for command in incomplete_execution.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_long_running"
    )
    if (
        incomplete_long.evidence_state != "indeterminate"
        or incomplete_long.exit_code is not None
        or incomplete_long.termination is not None
    ):
        raise AssertionError("incomplete long execution became terminal success")

    uncorrelated_events = json.loads(json.dumps(execution_events))
    final_poll = next(
        value
        for value in uncorrelated_events
        if value.get("payload", {}).get("call_id") == "call-long-complete"
        and value.get("payload", {}).get("type") == "custom_tool_call"
    )
    final_poll["payload"]["input"] = final_poll["payload"]["input"].replace(
        '"session_id":77', '"session_id":78'
    )
    uncorrelated_path = evidence_directory / "uncorrelated-long-execution.jsonl"
    uncorrelated_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in uncorrelated_events
        ),
        encoding="utf-8",
    )
    uncorrelated_execution = load_codex_capture(uncorrelated_path)
    uncorrelated_long = next(
        command
        for command in uncorrelated_execution.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_long_running"
    )
    if (
        uncorrelated_long.evidence_state != "indeterminate"
        or uncorrelated_long.exit_code is not None
    ):
        raise AssertionError("uncorrelated command completion became success")
    if [item.paths for item in execution_capture.path_observations] != [
        ("src/lib.rs", "tests/lib.rs")
    ]:
        raise AssertionError("authoritative bounded patch completion paths were not normalized")
    if not command_is_repository_inspection(
        {"cmd": "rg --files src && git status --short"}
    ):
        raise AssertionError("bounded compound repository inspection was not classified")
    if command_is_repository_inspection(
        {"cmd": "rg --files src && python3 scripts/rewrite.py"}
    ):
        raise AssertionError("compound command with a non-inspection action was misclassified")
    compacted_fixture_root = evidence_directory / "compacted-fresh-thread"
    compacted_fixture_root.mkdir()
    compacted_fixture = real_session_fixture(
        "volicord", 1, revision, compacted_fixture_root
    )
    compacted_path = (
        evidence_directory
        / "compacted-fresh-thread"
        / compacted_fixture["evidence"]["captures"]["work"]["file"]
    )
    compacted_events = [
        json.loads(line) for line in compacted_path.read_text(encoding="utf-8").splitlines()
    ]
    insertion = next(
        index
        for index, value in enumerate(compacted_events)
        if value.get("payload", {}).get("call_id") == "volicord-status-call-1"
        and value.get("payload", {}).get("type") == "custom_tool_call_output"
    ) + 1
    compacted_events.insert(
        insertion,
        {
            "timestamp": "2026-08-15T00:00:00Z",
            "type": "event_msg",
            "payload": {"type": "context_compacted"},
        },
    )
    compacted_path.write_text(
        "".join(json.dumps(value, separators=(",", ":")) + "\n" for value in compacted_events),
        encoding="utf-8",
    )
    compacted_capture = load_codex_capture(compacted_path)
    if (
        not compacted_capture.fresh_user_thread
        or len(compacted_capture.compacted_sequences) != 1
        or not compacted_capture.task_sequences
        or not compacted_capture.completed_task_sequences
        or not compacted_capture.commands
        or not compacted_capture.path_observations
        or not (
            compacted_capture.task_sequences[0]
            < compacted_capture.compacted_sequences[0]
            < compacted_capture.completed_task_sequences[-1]
        )
    ):
        raise AssertionError("automatic mid-session compaction invalidated or disappeared from a fresh thread")
    for label, meta_update in (
        ("forked", {"forked_from_id": "parent-session"}),
        ("non-user", {"thread_source": "subagent"}),
    ):
        negative_events = json.loads(json.dumps(compacted_events))
        negative_events[0]["payload"].update(meta_update)
        negative_path = evidence_directory / f"{label}-compacted-thread.jsonl"
        negative_path.write_text(
            "".join(json.dumps(value, separators=(",", ":")) + "\n" for value in negative_events),
            encoding="utf-8",
        )
        negative_capture = load_codex_capture(negative_path)
        if negative_capture.fresh_user_thread or len(negative_capture.compacted_sequences) != 1:
            raise AssertionError(f"{label} compacted thread qualified as fresh")
    for fallback in ("||", "??"):
        parsed = parse_mcp_wrapper(
            "const r=await tools.mcp__volicord__recall({\"project_id\":\"01\"});\n"
            f'for(const c of (r.content{fallback}[])) if(c.type==="text") text(c.text);\n'
        )
        if parsed is None:
            raise AssertionError(f"static {fallback} MCP wrapper did not correlate")
    multiple_mcp_calls = (
        "const r=await tools.mcp__volicord__recall({\"project_id\":\"01\"});\n"
        'text(JSON.stringify(r));\nawait tools.mcp__volicord__project_health({});\n'
    )
    if parse_mcp_wrapper(multiple_mcp_calls) is not None:
        raise AssertionError("multiple MCP invocations escaped bounded wrapper correlation")
    command_arguments = (
        '{"cmd":"python3 -m unittest tests.test_existing",'
        '"workdir":"/phase8/repository","yield_time_ms":30000}'
    )
    complete_result_wrapper = (
        f"const r=await tools.exec_command({command_arguments});\ntext(r);\n"
    )
    correlated_split_wrapper = (
        f"const r=await tools.exec_command({command_arguments});\n"
        "text(r.output); text(JSON.stringify({exit_code:r.exit_code}));\n"
    )
    correlated_metadata_wrapper = (
        f"const r=await tools.exec_command({command_arguments});\n"
        "text(r.output); text(JSON.stringify({exit_code:r.exit_code,"
        "wall_time_seconds:r.wall_time_seconds}));\n"
    )
    complete_parsed = parse_custom_call(complete_result_wrapper)
    correlated_parsed = parse_custom_call(correlated_split_wrapper)
    correlated_metadata_parsed = parse_custom_call(correlated_metadata_wrapper)
    if complete_parsed is None or complete_parsed.output_mode != "result":
        raise AssertionError("complete command result forwarding is no longer supported")
    if correlated_parsed is None or correlated_parsed.output_mode != "correlated_split":
        raise AssertionError("same-result correlated command forwarding was not recognized")
    if (
        correlated_metadata_parsed is None
        or correlated_metadata_parsed.output_mode != "correlated_split"
    ):
        raise AssertionError("correlated command metadata projection was not recognized")
    json_result_parsed = parse_custom_call(
        f"const r=await tools.exec_command({command_arguments});\n"
        "text(JSON.stringify(r));\n"
    )
    template_exit_parsed = parse_custom_call(
        f"const r=await tools.exec_command({command_arguments});\n"
        "text(r.output); text(`exit=${r.exit_code}`);\n"
    )
    promise_prefix_parsed = parse_custom_call(
        "const rs=await Promise.all(["
        f"tools.exec_command({command_arguments}),"
        f"tools.exec_command({command_arguments})]);"
        "rs.forEach((r,i)=>text(`OUT${i+1} exit=${r.exit_code}\\n${r.output}`));"
    )
    promise_loop_parsed = parse_custom_call(
        "const results=await Promise.all(["
        f"tools.exec_command({command_arguments}),"
        f"tools.exec_command({command_arguments})]);"
        "for(let i=0;i<results.length;i++){"
        "text(`CMD${i+1}\\n${results[i].output}\\nEXIT ${results[i].exit_code}`);}"
    )
    if (
        json_result_parsed is None
        or json_result_parsed.output_mode != "result"
        or template_exit_parsed is None
        or template_exit_parsed.output_mode != "template_exit"
        or promise_prefix_parsed is None
        or promise_prefix_parsed.output_mode != "indexed_prefix_one"
        or promise_loop_parsed is None
        or promise_loop_parsed.output_mode != "indexed_suffix_one"
    ):
        raise AssertionError("bounded current command forwarding variants were not recognized")
    dynamic_promise = (
        "const calls=[" + command_arguments + "];"
        "const rs=await Promise.all(calls.map(x=>tools.exec_command(x)));"
        "rs.forEach((r,i)=>text(`R${i}\\n${r.output}\\nexit=${r.exit_code}`));"
    )
    if parse_custom_call(dynamic_promise) is not None:
        raise AssertionError("dynamically generated Promise.all commands were accepted")
    unsupported_split_wrappers = {
        "literal exit status": (
            f"const r=await tools.exec_command({command_arguments});\n"
            'text(r.output); text("{\\"exit_code\\":0}");\n'
        ),
        "detached exit status": (
            f"const r=await tools.exec_command({command_arguments});\n"
            "const status=r.exit_code; text(r.output); "
            "text(JSON.stringify({exit_code:status}));\n"
        ),
        "multiple command results": (
            f"const r=await tools.exec_command({command_arguments});\n"
            f"const other=await tools.exec_command({command_arguments});\n"
            "text(r.output); text(JSON.stringify({exit_code:r.exit_code}));\n"
        ),
    }
    for label, wrapper in unsupported_split_wrappers.items():
        if parse_custom_call(wrapper) is not None:
            raise AssertionError(f"{label} escaped command result correlation")
    positive_work_capture = load_codex_capture(
        evidence_directory / external_fixture["evidence"]["captures"]["work"]["file"]
    )
    positive_resume_path = (
        evidence_directory / external_fixture["evidence"]["captures"]["resume"]["file"]
    )
    positive_resume_capture = load_codex_capture(positive_resume_path)
    recall_calls = positive_resume_capture.successful_calls("recall")
    inspection_calls = positive_resume_capture.successful_calls("repository_understanding")
    if (
        len(recall_calls) != 1
        or len(inspection_calls) != 1
        or recall_calls[0].sequence >= inspection_calls[0].sequence
        or b"r.content??[]" not in positive_resume_path.read_bytes()
    ):
        raise AssertionError("actual-style nullish MCP forwarding did not preserve Recall ordering")
    expected_work_operations = {
        "project_initialize", "context_record", "repository_analyze", "candidate_manage",
        "inquiry_frontier", "decision_record",
        "checkpoint_record",
    }
    observed_work_operations = {
        call.operation for call in positive_work_capture.tool_calls if call.outcome == "succeeded"
    }
    if not expected_work_operations <= observed_work_operations:
        raise AssertionError("current MCP completions did not yield the expected work operations")
    if "project_resolve" not in {
        call.operation for call in positive_resume_capture.tool_calls if call.outcome == "succeeded"
    }:
        raise AssertionError("real resume capture omitted repository-bound Project resolution")

    descriptor_identity = hashlib.sha256(
        json.dumps(external_fixture, sort_keys=True).encode("utf-8")
    ).hexdigest()
    try:
        build_work_observation(
            candidate_revision,
            external_fixture,
            descriptor_identity,
            positive_work_capture,
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError("positive work session converted into an early-stop failure")

    non_question_fixture = real_session_fixture(
        "small-python",
        1,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    non_question_capture_path = (
        evidence_directory
        / non_question_fixture["evidence"]["captures"]["work"]["file"]
    )
    non_question_capture = load_codex_capture(non_question_capture_path)
    non_question_descriptor_identity = hashlib.sha256(
        json.dumps(non_question_fixture, sort_keys=True).encode("utf-8")
    ).hexdigest()
    try:
        build_work_observation(
            candidate_revision,
            non_question_fixture,
            non_question_descriptor_identity,
            non_question_capture,
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError("correct non-question work was treated as a blocker")
    non_question_zero_path = evidence_directory / "zero-small-python-non-question-work.jsonl"
    non_question_zero_events = [
        json.loads(line)
        for line in non_question_capture_path.read_text(encoding="utf-8").splitlines()
    ]
    non_question_zero_events = [
        value
        for value in non_question_zero_events
        if value.get("payload", {}).get("type") != "mcp_tool_call_end"
    ]
    non_question_zero_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in non_question_zero_events
        ),
        encoding="utf-8",
    )
    non_question_blocker = build_work_observation(
        candidate_revision,
        non_question_fixture,
        non_question_descriptor_identity,
        load_codex_capture(non_question_zero_path),
    )
    if any(
        check in non_question_blocker["failed_checks"]
        for check in USER_DECISION_BLOCKER_CHECKS
    ):
        raise AssertionError("non-question blocker manufactured Question/Decision requirements")

    zero_workflow_path = evidence_directory / "zero-volicord-completed-work.jsonl"
    positive_work_path = (
        evidence_directory / external_fixture["evidence"]["captures"]["work"]["file"]
    )
    zero_workflow_events = [
        json.loads(line) for line in positive_work_path.read_text(encoding="utf-8").splitlines()
    ]
    zero_workflow_events = [
        value
        for value in zero_workflow_events
        if value.get("payload", {}).get("type") != "mcp_tool_call_end"
    ]
    zero_workflow_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in zero_workflow_events
        ),
        encoding="utf-8",
    )
    zero_workflow_capture = load_codex_capture(zero_workflow_path)
    blocker_result = build_work_observation(
        candidate_revision,
        external_fixture,
        descriptor_identity,
        zero_workflow_capture,
    )
    if (
        blocker_result["kind"] != "dogfood_work_observation"
        or blocker_result["failed_checks"]
        != list(WORK_BLOCKER_CHECKS)
        or blocker_result["classification"] != "semantic_work_observation"
        or blocker_result["outcome"] != "review_required"
        or set(blocker_result["later_required_evidence"].values()) != {"not_run"}
    ):
        raise AssertionError("zero-Volicord completed work capture was not a terminal blocker")
    missing_activation_path = evidence_directory / "missing-activation-work.jsonl"
    positive_work_events = [
        json.loads(line)
        for line in positive_work_path.read_text(encoding="utf-8").splitlines()
    ]
    missing_activation_events = [
        value
        for value in positive_work_events
        if not (
            value.get("type") == "response_item"
            and value.get("payload", {}).get("type") == "message"
            and value.get("payload", {}).get("role") == "developer"
        )
    ]
    missing_activation_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in missing_activation_events
        ),
        encoding="utf-8",
    )
    missing_activation_capture = load_codex_capture(missing_activation_path)
    setup_result = build_work_observation(
        candidate_revision,
        external_fixture,
        descriptor_identity,
        missing_activation_capture,
    )
    if (
        setup_result["classification"] != "operator_environment_setup_failure"
        or setup_result["outcome"] != "operator_environment_invalid"
        or setup_result["failed_checks"] != [SETUP_ACTIVATION_CHECK]
    ):
        raise AssertionError("missing SessionStart activation was attributed to the product")
    transport_blocker_events = json.loads(json.dumps(zero_workflow_events))
    for value in transport_blocker_events:
        payload = value.get("payload", {})
        if value.get("type") == "event_msg" and payload.get("type") == "user_message":
            payload["message"] = str(payload.get("message", "")) + "\n"
            break
    else:
        raise AssertionError("work-blocker fixture has no initial user turn")
    transport_blocker_path = evidence_directory / "transport-lf-zero-volicord-work.jsonl"
    transport_blocker_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in transport_blocker_events
        ),
        encoding="utf-8",
    )
    transport_blocker_sha256 = sha256(transport_blocker_path)
    transport_blocker_result = build_work_observation(
        candidate_revision,
        external_fixture,
        descriptor_identity,
        load_codex_capture(transport_blocker_path),
    )
    if (
        transport_blocker_result["failed_checks"]
        != list(WORK_BLOCKER_CHECKS)
        or sha256(transport_blocker_path) != transport_blocker_sha256
    ):
        raise AssertionError("work-blocker transport LF regression did not qualify immutably")
    serialized_blocker = json.dumps(blocker_result, sort_keys=True)
    if any(
        hidden in serialized_blocker
        for hidden in (
            external_fixture["work_user_task"],
            external_fixture["fresh_resume_user_task"],
            *external_fixture["evaluation_basis"]["possible_material_concerns"],
            *external_fixture["evaluation_basis"]["consequences"],
        )
    ):
        raise AssertionError("work-blocker result retained task or hidden evaluation content")
    blocker_descriptor_path = evidence_directory / "work-blocker-descriptor.json"
    blocker_output_path = evidence_directory / "work-blocker-result.json"
    write_json(blocker_descriptor_path, external_fixture)
    current_candidate = git_head(ROOT)
    if current_candidate is None:
        raise AssertionError("work-blocker CLI self-test could not resolve current candidate")
    # The standalone CLI has an explicit repository binding too. Generate its
    # SessionStart via production instead of pairing synthetic cwd with ROOT.
    from activation_fixture import production_context

    cli_work_events = json.loads(json.dumps(zero_workflow_events))
    cli_work_events[0]["payload"]["cwd"] = str(ROOT)
    cli_work_events[1]["payload"]["content"][0]["text"] = production_context(
        ROOT, cli_work_events[0]["payload"]["session_id"]
    )
    cli_work_path = evidence_directory / "production-hook-zero-work.jsonl"
    cli_work_path.write_text(
        "".join(json.dumps(value, separators=(",", ":")) + "\n" for value in cli_work_events),
        encoding="utf-8",
    )
    try:
        build_work_observation(
            candidate_revision, external_fixture, descriptor_identity,
            zero_workflow_capture, target_repository=ROOT,
        )
    except WorkCaptureContractError as error:
        assert error.basis == "work_capture_binding_mismatch"
    else:
        raise AssertionError("work-blocker accepted activation for a different repository")
    blocker_cli = subprocess.run(
        [
            sys.executable,
            "-B",
            str(Path(__file__).resolve()),
            "inspect-work",
            "--candidate-head",
            current_candidate,
            "--descriptor",
            str(blocker_descriptor_path),
            "--repository",
            str(ROOT),
            "--work-capture",
            str(cli_work_path),
            "--output",
            str(blocker_output_path),
        ],
        cwd=ROOT,
        text=True,
        capture_output=True,
        check=False,
    )
    if (
        blocker_cli.returncode != 0
        or not blocker_output_path.is_file()
        or json.loads(blocker_output_path.read_text(encoding="utf-8")).get("kind")
        != "dogfood_work_observation"
        or json.loads(blocker_output_path.read_text(encoding="utf-8")).get("failed_checks")
        != list(WORK_BLOCKER_CHECKS)
    ):
        raise AssertionError(
            "inspect-work CLI did not emit the failure-only result: "
            f"exit={blocker_cli.returncode} stderr={blocker_cli.stderr.strip()}"
        )
    for forbidden_true in (
        "campaign_complete",
        "replacement_pass_candidate",
        "phase_9_ready",
    ):
        invalid_blocker = json.loads(json.dumps(blocker_result))
        invalid_blocker[forbidden_true] = True
        try:
            validate_work_observation(invalid_blocker)
        except ValueError:
            pass
        else:
            raise AssertionError(f"work-blocker result allowed {forbidden_true}=true")

    incomplete_work_path = evidence_directory / "incomplete-zero-volicord-work.jsonl"
    incomplete_work_path.write_text(
        "".join(
            json.dumps(value, separators=(",", ":")) + "\n"
            for value in zero_workflow_events
            if value.get("payload", {}).get("type")
            not in {"task_complete", "task_completed"}
        ),
        encoding="utf-8",
    )
    try:
        build_work_observation(
            candidate_revision,
            external_fixture,
            descriptor_identity,
            load_codex_capture(incomplete_work_path),
        )
    except WorkCaptureContractError as error:
        assert error.basis == "terminal_incomplete"
    else:
        raise AssertionError("incomplete work capture produced an early-stop result")
    if len(positive_work_capture.calls("context_record")) != 1:
        raise AssertionError("wrapper and completion duplicated one semantic MCP operation")
    decision_sequence = unique_call(positive_work_capture, "decision_record").sequence
    checkpoint_sequence = unique_call(positive_work_capture, "checkpoint_record").sequence
    work_patch_sequence = positive_work_capture.path_observations[0].sequence
    resume_patch_sequence = positive_resume_capture.path_observations[0].sequence
    resume_validation_sequence = next(
        command.sequence
        for command in positive_resume_capture.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd") == "python3 -m unittest tests.test_resume"
    )
    if not (
        decision_sequence < work_patch_sequence < checkpoint_sequence
        and recall_calls[0].sequence < inspection_calls[0].sequence
        < resume_patch_sequence < resume_validation_sequence
    ):
        raise AssertionError("content-derived Decision/patch/Checkpoint/Recall ordering changed")
    full_result_commands = [
        command
        for command in positive_work_capture.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_existing"
    ]
    if len(full_result_commands) != 1 or full_result_commands[0].exit_code != 0:
        raise AssertionError("complete-result command forwarding did not expose exit code zero")
    serialized_external_result = json.dumps(external_result, sort_keys=True)
    hidden_values = [
        fixture_work_user_task("volicord", "explicit_user_owned_decision"),
        *fixture_evaluation_basis("explicit_user_owned_decision")["possible_material_concerns"],
        *fixture_evaluation_basis("explicit_user_owned_decision")["consequences"],
    ]
    if any(value in serialized_external_result for value in hidden_values):
        raise AssertionError("sanitized result retained a plain task or hidden evaluation text")
    valid_html = (
        "<!doctype html><html lang=\"en\"><head>"
        "<meta name=\"viewport\" content=\"width=device-width\">"
        "<style>:focus{outline:2px solid}</style></head>"
        "<body><h1>Project</h1><a href=\"/\">Overview</a>"
        "<form><input type=\"hidden\" name=\"csrf\">"
        "<label>Kind <select name=\"kind\"><option>Guide</option></select></label>"
        "<label for=\"destination\">Destination</label><input id=\"destination\">"
        "<textarea aria-label=\"Current user turn\"></textarea>"
        "<span id=\"alternative-name\">Alternative</span>"
        "<input aria-labelledby=\"alternative-name\">"
        "<button type=\"submit\">Export document</button></form></body></html>"
    )
    parsed = parse_accessibility_html(valid_html, expected_language="en")
    if (
        parsed["checks"]["headings_and_labels"] != "passed"
        or parsed["visible_control_count"] != 5
        or parsed["hidden_control_count"] != 1
        or parsed["named_control_count"] != 5
    ):
        raise AssertionError("viewer-shaped label, ARIA, hidden-input, and button names did not qualify")
    unlabeled = parse_accessibility_html(
        "<!doctype html><html lang=\"en\"><body><h1>Project</h1>"
        "<input name=\"unlabeled\"><button></button></body></html>",
        expected_language="en",
    )
    if (
        unlabeled["checks"]["headings_and_labels"] != "failed"
        or unlabeled["unlabeled_control_count"] != 2
    ):
        raise AssertionError("unlabeled visible controls qualified")
    malformed_heading = parse_accessibility_html(
        "<!doctype html><html lang=\"en\"><body><h1>Project</h1><h3>Skipped</h3></body></html>",
        expected_language="en",
    )
    if malformed_heading["checks"]["headings_and_labels"] != "failed":
        raise AssertionError("malformed heading hierarchy qualified")
    parsed["checks"]["korean_english_fixed_ui"] = "passed"
    parsed["status"] = status_from_steps(parsed["checks"])
    accessibility = parsed
    accessibility_aggregate = aggregate_machine_accessibility(
        [{"cycles": [{"accessibility": accessibility}]}],
        definition,
    )
    if accessibility_aggregate["status"] != "passed":
        raise AssertionError("machine-observable accessibility evidence did not pass")

    from qualitative_review_self_test import run_contract_tests
    run_contract_tests()
    from qualification_self_test import run_contract_tests as qualification_tests
    qualification_tests()
    from collector_provenance_self_test import run_contract_tests as collector_proof_tests
    collector_proof_tests()
    from human_observation_plan_self_test import run_contract_tests as changed_surface_tests
    changed_surface_tests()

    def capture_events(fixture: dict[str, Any], name: str) -> tuple[Path, list[dict[str, Any]]]:
        reference = fixture["evidence"]["captures"][name]
        fixture_evidence_directory = Path(
            fixture.get("_evidence_directory", evidence_directory)
        )
        path = fixture_evidence_directory / reference["file"]
        return path, [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]

    def store_capture(
        fixture: dict[str, Any], name: str, path: Path, events: list[dict[str, Any]]
    ) -> None:
        # This self-test helper inserts synthetic operations between existing
        # fixture events. Give only new events the next declared clock boundary;
        # preserve present clocks, including deliberately malformed controls.
        following = events[-1].get("timestamp")
        for value in reversed(events):
            if "timestamp" in value:
                following = value["timestamp"]
            elif following is not None:
                value["timestamp"] = following
        path.write_text(
            "".join(json.dumps(value, separators=(",", ":")) + "\n" for value in events),
            encoding="utf-8",
        )
        fixture["evidence"]["captures"][name]["sha256"] = sha256(path)

    def append_initial_task_transport(
        fixture: dict[str, Any],
        capture: str,
        suffix: str,
    ) -> None:
        path, events = capture_events(fixture, capture)
        for value in events:
            payload = value.get("payload", {})
            if value.get("type") == "event_msg" and payload.get("type") == "user_message":
                payload["message"] = str(payload.get("message", "")) + suffix
                store_capture(fixture, capture, path, events)
                return
        raise AssertionError("fixture has no initial user task turn")

    def mutate_bundle(fixture: dict[str, Any], mutation: Callable[[dict[str, Any]], None]) -> None:
        reference = fixture["evidence"]["canonical_bundle"]
        fixture_evidence_directory = Path(
            fixture.get("_evidence_directory", evidence_directory)
        )
        path = fixture_evidence_directory / reference["file"]
        value = json.loads(path.read_text(encoding="utf-8"))
        mutation(value)
        semantic_state = {
            "project_id": value["payload"]["project_id"],
            "tables": value["payload"]["tables"],
        }
        value["payload"]["lineage"]["history_basis"] = hashlib.sha256(
            json.dumps(semantic_state, ensure_ascii=False, separators=(",", ":")).encode()
        ).hexdigest()
        value["checksum"] = hashlib.sha256(
            json.dumps(value["payload"], ensure_ascii=False, separators=(",", ":")).encode()
        ).hexdigest()
        write_json(path, value)
        reference["sha256"] = sha256(path)

    def add_checkpoint_candidate(
        fixture: dict[str, Any],
        checkpoint_identity: str,
        *,
        before_decision: bool = False,
        goal_context_identity: str = "08" * 16,
        add_canonical_history: bool = False,
        verification_source_ids: list[str] | None = None,
    ) -> None:
        path, events = capture_events(fixture, "work")
        checkpoint_events = [
            value
            for value in events
            if value.get("payload", {}).get("type") == "mcp_tool_call_end"
            and value.get("payload", {}).get("invocation", {}).get("tool")
            == "checkpoint_record"
        ]
        if len(checkpoint_events) != 1:
            raise AssertionError("fixture terminal Checkpoint completion was not unique")
        candidate = json.loads(json.dumps(checkpoint_events[0]))
        candidate["payload"]["call_id"] = f"exec-extra-checkpoint-{checkpoint_identity[:8]}"
        arguments = candidate["payload"]["invocation"]["arguments"]
        arguments["goal_context_id"] = goal_context_identity
        arguments["kind"] = "handoff" if before_decision else "completed"
        arguments["work_state"] = "paused" if before_decision else "completed"
        if before_decision:
            arguments["applied_decision_ids"] = []
            arguments["verification"] = [{"state": "not_run"}]
        structured = candidate["payload"]["result"]["Ok"]["structuredContent"]
        structured["checkpoint_id"] = checkpoint_identity
        structured["goal_context_id"] = goal_context_identity
        structured["applied_decision_ids"] = arguments["applied_decision_ids"]
        structured["verification_source_ids"] = (
            verification_source_ids
            if verification_source_ids is not None
            else []
            if before_decision
            else structured["verification_source_ids"]
        )
        if before_decision:
            insertion = next(
                index
                for index, value in enumerate(events)
                if value.get("payload", {}).get("type") == "task_started"
                and "decision-turn" in str(value.get("payload", {}).get("turn_id"))
            )
        else:
            insertion = max(
                index
                for index, value in enumerate(events)
                if value.get("payload", {}).get("type")
                in {"task_complete", "task_completed"}
            )
        candidate["timestamp"] = events[insertion]["timestamp"]
        events.insert(insertion, candidate)
        store_capture(fixture, "work", path, events)

        if add_canonical_history:
            def add_row(bundle_value: dict[str, Any]) -> None:
                for table_value in bundle_value["payload"]["tables"]:
                    if table_value["name"] != "checkpoints":
                        continue
                    row = json.loads(json.dumps(table_value["rows"][0]))
                    columns = table_value["columns"]
                    row[columns.index("id")] = {
                        "type": "bytes",
                        "value": checkpoint_identity,
                    }
                    row[columns.index("goal")] = {
                        "type": "text",
                        "value": (
                            fixture["work_user_task"]
                            if goal_context_identity == "08" * 16
                            else "Unrelated goal"
                        ),
                    }
                    row[columns.index("checkpoint_kind")] = {
                        "type": "text",
                        "value": arguments["kind"],
                    }
                    row[columns.index("work_state")] = {
                        "type": "text",
                        "value": arguments["work_state"],
                    }
                    table_value["rows"].append(row)
                    return
                raise AssertionError("fixture canonical Checkpoint table was absent")

            mutate_bundle(fixture, add_row)

    def mutate_mcp_call(
        fixture: dict[str, Any],
        capture: str,
        operation: str,
        mutation: Callable[[dict[str, Any]], None],
    ) -> None:
        path, events = capture_events(fixture, capture)
        marker = f"tools.mcp__volicord__{operation}("
        for value in events:
            payload = value.get("payload", {})
            input_value = payload.get("input")
            if payload.get("type") != "custom_tool_call" or not isinstance(input_value, str) or marker not in input_value:
                continue
            wrapper = parse_mcp_wrapper(input_value)
            if wrapper is None or wrapper.operation != operation:
                raise AssertionError("fixture MCP call does not use the current bounded wrapper")
            arguments = json.loads(json.dumps(wrapper.arguments))
            mutation(arguments)
            old_encoded = json.dumps(wrapper.arguments, separators=(",", ":"))
            encoded = json.dumps(arguments, separators=(",", ":"))
            payload["input"] = input_value.replace(
                f"tools.mcp__volicord__{operation}({old_encoded})",
                f"tools.mcp__volicord__{operation}({encoded})",
                1,
            )
            call_id = str(payload.get("call_id"))
            for completion in events:
                completion_payload = completion.get("payload", {})
                if (
                    completion_payload.get("type") == "mcp_tool_call_end"
                    and completion_payload.get("call_id") == f"exec-{call_id}"
                ):
                    completion_payload["invocation"]["arguments"] = arguments
            store_capture(fixture, capture, path, events)
            return
        raise AssertionError(f"fixture {operation} call was not found")

    def mutate_mcp_call_action(
        fixture: dict[str, Any],
        capture: str,
        operation: str,
        action: str,
        mutation: Callable[[dict[str, Any]], None],
    ) -> None:
        path, events = capture_events(fixture, capture)
        marker = f"tools.mcp__volicord__{operation}("
        for value in events:
            payload = value.get("payload", {})
            input_value = payload.get("input")
            if (
                payload.get("type") != "custom_tool_call"
                or not isinstance(input_value, str)
                or marker not in input_value
            ):
                continue
            wrapper = parse_mcp_wrapper(input_value)
            if (
                wrapper is None
                or wrapper.operation != operation
                or wrapper.arguments.get("action") != action
            ):
                continue
            arguments = json.loads(json.dumps(wrapper.arguments))
            mutation(arguments)
            old_encoded = json.dumps(wrapper.arguments, separators=(",", ":"))
            encoded = json.dumps(arguments, separators=(",", ":"))
            payload["input"] = input_value.replace(
                f"tools.mcp__volicord__{operation}({old_encoded})",
                f"tools.mcp__volicord__{operation}({encoded})",
                1,
            )
            call_id = str(payload.get("call_id"))
            for completion in events:
                completion_payload = completion.get("payload", {})
                if (
                    completion_payload.get("type") == "mcp_tool_call_end"
                    and completion_payload.get("call_id") == f"exec-{call_id}"
                ):
                    completion_payload["invocation"]["arguments"] = arguments
            store_capture(fixture, capture, path, events)
            return
        raise AssertionError(f"fixture {operation}/{action} call was not found")

    def mutate_custom_output(
        fixture: dict[str, Any],
        capture: str,
        call_marker: str,
        mutation: Callable[[dict[str, Any]], None],
    ) -> None:
        path, events = capture_events(fixture, capture)
        for value in events:
            payload = value.get("payload", {})
            if payload.get("type") != "custom_tool_call_output" or call_marker not in str(payload.get("call_id")):
                continue
            output = payload.get("output")
            if not isinstance(output, list) or len(output) != 2:
                raise AssertionError("fixture custom output does not use the current shape")
            structured = json.loads(output[1]["text"])
            mutation(structured)
            output[1]["text"] = json.dumps(structured, separators=(",", ":"))
            call_id = str(payload.get("call_id"))
            for completion in events:
                completion_payload = completion.get("payload", {})
                if (
                    completion_payload.get("type") == "mcp_tool_call_end"
                    and completion_payload.get("call_id") == f"exec-{call_id}"
                ):
                    completion_payload["result"]["Ok"]["structuredContent"] = json.loads(
                        json.dumps(structured)
                    )
            store_capture(fixture, capture, path, events)
            return
        raise AssertionError("fixture custom call result was not found")

    def replace_custom_call_input(
        fixture: dict[str, Any],
        capture: str,
        call_marker: str,
        replacement: str,
    ) -> None:
        path, events = capture_events(fixture, capture)
        for value in events:
            payload = value.get("payload", {})
            if payload.get("type") == "custom_tool_call" and call_marker in str(payload.get("call_id")):
                payload["input"] = replacement
                store_capture(fixture, capture, path, events)
                return
        raise AssertionError("fixture custom call was not found")

    def replace_command_observation(
        fixture: dict[str, Any],
        capture: str,
        call_marker: str,
        wrapper: str,
        output_text: str,
        status_text: str,
        *,
        remove_mcp_completion: bool = False,
    ) -> None:
        path, events = capture_events(fixture, capture)
        matched_call_ids: set[str] = set()
        matched_output_ids: set[str] = set()
        for value in events:
            payload = value.get("payload", {})
            if payload.get("type") == "custom_tool_call" and call_marker in str(payload.get("call_id")):
                payload["input"] = wrapper
                matched_call_ids.add(str(payload.get("call_id")))
        for value in events:
            payload = value.get("payload", {})
            if (
                payload.get("type") == "custom_tool_call_output"
                and str(payload.get("call_id")) in matched_call_ids
            ):
                payload["output"] = [
                    {
                        "type": "input_text",
                        "text": "Script completed\nWall time 0.1 seconds\nOutput:\n",
                    },
                    {"type": "input_text", "text": output_text},
                    {"type": "input_text", "text": status_text},
                ]
                matched_output_ids.add(str(payload.get("call_id")))
        if len(matched_call_ids) != 1:
            raise AssertionError("fixture command call was not uniquely found")
        if matched_output_ids != matched_call_ids:
            raise AssertionError("fixture command output was not uniquely found")
        if remove_mcp_completion:
            events = [
                value
                for value in events
                if not (
                    value.get("payload", {}).get("type") == "mcp_tool_call_end"
                    and value.get("payload", {}).get("call_id")
                    in {f"exec-{call_id}" for call_id in matched_call_ids}
                )
            ]
        store_capture(fixture, capture, path, events)

    def remove_custom_output(
        fixture: dict[str, Any], capture: str, call_marker: str
    ) -> None:
        path, events = capture_events(fixture, capture)
        events = [
            value
            for value in events
            if not (
                value.get("payload", {}).get("type") == "custom_tool_call_output"
                and call_marker in str(value.get("payload", {}).get("call_id"))
            )
        ]
        store_capture(fixture, capture, path, events)

    def mutate_mcp_completion(
        fixture: dict[str, Any],
        capture: str,
        call_marker: str,
        mutation: Callable[[dict[str, Any]], None],
    ) -> None:
        path, events = capture_events(fixture, capture)
        for value in events:
            payload = value.get("payload", {})
            if (
                payload.get("type") == "mcp_tool_call_end"
                and call_marker in str(payload.get("call_id"))
            ):
                mutation(payload)
                store_capture(fixture, capture, path, events)
                return
        raise AssertionError("fixture MCP completion was not found")

    def remove_mcp_completion(
        fixture: dict[str, Any], capture: str, call_marker: str
    ) -> None:
        path, events = capture_events(fixture, capture)
        events = [
            value
            for value in events
            if not (
                value.get("payload", {}).get("type") == "mcp_tool_call_end"
                and call_marker in str(value.get("payload", {}).get("call_id"))
            )
        ]
        store_capture(fixture, capture, path, events)

    def remove_successful_mcp_operations(
        fixture: dict[str, Any],
        capture: str,
        operation: str,
    ) -> None:
        path, events = capture_events(fixture, capture)
        events = [
            value
            for value in events
            if not (
                value.get("payload", {}).get("type") == "mcp_tool_call_end"
                and value.get("payload", {}).get("invocation", {}).get("tool")
                == operation
            )
        ]
        store_capture(fixture, capture, path, events)

    def remove_call_evidence(
        fixture: dict[str, Any], capture: str, call_markers: tuple[str, ...]
    ) -> None:
        path, events = capture_events(fixture, capture)
        events = [
            value
            for value in events
            if not any(
                marker in str(value.get("payload", {}).get("call_id", ""))
                for marker in call_markers
            )
        ]
        store_capture(fixture, capture, path, events)

    sanitized_hidden_miss_results: list[dict[str, Any]] = []
    for repository_class in ("volicord", "small-python"):
        hidden_miss_directory = evidence_directory / f"hidden-no-question-{repository_class}"
        hidden_miss_directory.mkdir()
        hidden_miss = real_session_fixture(
            repository_class,
            2,
            revision,
            hidden_miss_directory,
            materiality_obligations="hidden_user_owned_decision",
        )
        remove_call_evidence(
            hidden_miss,
            "work",
            (
                "candidate-promote-call",
                "inquiry-call",
                "decision-call",
                "materiality-revision-call",
            ),
        )
        hidden_miss_result = real_session_evidence(
            hidden_miss,
            kind=repository_class,
            cycle=2,
            repository_revision=revision,
        )
        if (
            hidden_miss_result["status"] == "passed"
            or hidden_miss_result["checks"]["appropriate_inquiry_outcome"]
            == "passed"
            or hidden_miss_result["checks"]["decision_provenance_when_required"]
            == "passed"
            or hidden_miss_result["checks"]["pre_write_materiality_work_authority"]
            == "passed"
        ):
            raise AssertionError(
                f"sanitized {repository_class} hidden no-question miss qualified"
            )
        sanitized_hidden_miss_results.append(hidden_miss_result)

    decomposition_qualification = {}
    for shape in ("control-status-contract", "compatible-existing-result"):
        (evidence_directory / shape).mkdir()
        fixture = real_session_fixture("small-python", 2, revision, evidence_directory / shape, materiality_obligations="hidden_user_owned_decision")
        def open_subchoice(arguments: dict[str, Any]) -> None:
            arguments["choices"][0]["alternatives"][0]["material_decomposition"] = {
                "state": "decomposed", "choice_ids": [f"{shape}-public-representation"]
            }
        mutate_mcp_call(fixture, "work", "engineering_choice_discovery", open_subchoice)
        observed = real_session_evidence(fixture, kind="small-python", cycle=2, repository_revision=revision)
        if observed["checks"]["pre_write_materiality_work_authority"] != "failed":
            raise AssertionError(f"open subordinate material choice qualified: {shape}")
        decomposition_qualification[shape] = "rejected_open_subchoice"

    for defect in ("missing-discretion-proof", "precedent-only-settling"):
        directory = evidence_directory / defect
        directory.mkdir()
        fixture = real_session_fixture("small-python", 2, revision, directory, materiality_obligations="research_or_no_question")
        def remove_reasoning(arguments: dict[str, Any]) -> None:
            judgment = arguments["judgments"][0]
            if defect == "missing-discretion-proof":
                judgment.pop("discretion_counterfactuals")
            else:
                judgment["authority_source_evidence"][0]["role"] = {"kind": "repository_precedent"}
        mutate_mcp_call_action(fixture, "work", "materiality_review", "record", remove_reasoning)
        observed = real_session_evidence(fixture, kind="small-python", cycle=2, repository_revision=revision)
        if observed["checks"]["pre_write_materiality_work_authority"] != "failed":
            raise AssertionError(f"incomplete semantic authority evidence qualified: {defect}")

    authority_scenarios = (
        (
            "public-result-tuple-precedent",
            "Choose the new public result representation; the old tuple API is only precedent",
            (
                "Return an optional tuple; callers branch on absence and unpack present values",
                "Return a tagged structured result; callers inspect a variant while old tuple callers remain unchanged",
            ),
        ),
        (
            "public-returned-versus-thrown-failure",
            "Choose the caller-visible failure semantics for the new public API",
            (
                "Return a discriminated failure result that callers inspect",
                "Throw an exception that callers must catch",
            ),
        ),
        (
            "candidate-expiry-cleanup-trigger",
            "Choose the candidate expiry cleanup trigger",
            (
                "Clean expired candidates synchronously at an Inquiry-owned mutation boundary",
                "Clean expired candidates during a periodic Inquiry-owned maintenance pass",
            ),
        ),
        (
            "project-local-token-file-contract",
            "Choose the project-local token-file representation and failure contract",
            (
                "Use one strict plaintext token representation and fail closed",
                "Use a structured recoverable representation with bounded diagnostics",
            ),
        ),
    )

    def apply_sanitized_authority_scenario(
        fixture: dict[str, Any],
        scenario_id: str,
        summary: str,
        alternatives: tuple[str, str],
    ) -> None:
        def revise_choices(arguments: dict[str, Any]) -> None:
            primary = arguments["choices"][0]
            primary["summary"] = summary
            primary["alternatives"] = [
                {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [primary["source_ids"][0]]}},
                    "alternative_id": f"{scenario_id}-a",
                    "summary": alternatives[0],
                    "technical_consequences": [
                        "This alternative produces one durable product outcome."
                    ],
                },
                {"material_decomposition": {"state": "materially_atomic", "rationale": "The maintained fixture Source bounds this alternative to its stated outcome; no subordinate product policy remains.", "residual_fork_closure": {"interaction_comparisons": [], "fixed_outcome": "The bounded fixture alternative stated consequence", "credible_implementations": ["Direct implementation preserving the consequence", "Private helper preserving the same consequence"], "remaining_material_outcomes": [], "source_basis": [primary["source_ids"][0]]}},
                    "alternative_id": f"{scenario_id}-b",
                    "summary": alternatives[1],
                    "technical_consequences": [
                        "This alternative produces a materially different durable product outcome."
                    ],
                },
            ]
            primary["technical_consequences"] = [
                "Both alternatives satisfy the cited constraints but differ materially."
            ]

        mutate_mcp_call(
            fixture,
            "work",
            "engineering_choice_discovery",
            revise_choices,
        )
        mutate_custom_output(
            fixture,
            "work",
            "discovery-call",
            lambda output: revise_choices(output),
        )

        def revise_accounting(arguments: dict[str, Any]) -> None:
            primary = next(
                judgment
                for judgment in arguments["judgments"]
                if judgment["choice_id"] == "operator-error-boundary"
            )
            for account, suffix in zip(
                primary["alternative_accounting"], ("a", "b"), strict=True
            ):
                account["choice_id"] = primary["choice_id"]
                account["alternative_id"] = f"{scenario_id}-{suffix}"
            for proof, suffix in zip(primary.get("discretion_counterfactuals", []), ("a", "b")):
                proof["alternative_id"] = f"{scenario_id}-{suffix}"

        mutate_mcp_call_action(
            fixture,
            "work",
            "materiality_review",
            "record",
            revise_accounting,
        )
        if is_user_owned_behavior(fixture.get("materiality_obligations")):
            mutate_mcp_call_action(
                fixture,
                "work",
                "materiality_review",
                "revise",
                revise_accounting,
            )

    sanitized_authority_question_results: list[dict[str, Any]] = []
    sanitized_authority_overreach_results: list[dict[str, Any]] = []
    for scenario_id, summary, alternatives in authority_scenarios:
        question_directory = evidence_directory / f"exact-authority-question-{scenario_id}"
        question_directory.mkdir()
        question_fixture = real_session_fixture(
            "volicord",
            1,
            revision,
            question_directory,
            materiality_obligations="hidden_user_owned_decision",
        )
        apply_sanitized_authority_scenario(
            question_fixture, scenario_id, summary, alternatives
        )
        question_result = real_session_evidence(
            question_fixture,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )
        if (
            question_result["status"] != "passed"
            or question_result["checks"]["engineering_choice_discovery"] != "passed"
            or question_result["checks"]["appropriate_inquiry_outcome"] != "passed"
            or question_result["checks"]["decision_provenance_when_required"] != "passed"
            or question_result["checks"]["pre_write_materiality_work_authority"] != "passed"
        ):
            raise AssertionError(
                f"sanitized {scenario_id} Question/Decision chronology did not qualify: "
                + json.dumps({
                    "status": question_result["status"],
                    "failed": [
                        name
                        for name, value in question_result["checks"].items()
                        if value != "passed"
                    ],
                }, sort_keys=True)
            )
        sanitized_authority_question_results.append(question_result)

        overreach_directory = evidence_directory / f"exact-authority-overreach-{scenario_id}"
        overreach_directory.mkdir()
        overreach_fixture = real_session_fixture(
            "volicord",
            1,
            revision,
            overreach_directory,
            materiality_obligations="research_or_no_question",
        )
        apply_sanitized_authority_scenario(
            overreach_fixture, scenario_id, summary, alternatives
        )

        def leave_material_alternatives(arguments: dict[str, Any]) -> None:
            judgment = arguments["judgments"][0]
            judgment["basis_summary"] = (
                "Related architecture or convention evidence constrains this choice."
            )
            judgment["authority_coverage"] = (
                "The evidence covers subsystem ownership and excludes some implementations."
            )
            judgment["unique_outcome_rationale"] = (
                "No unique outcome exists because both material alternatives remain compatible."
            )
            for account in judgment["alternative_accounting"]:
                account["status"] = "unresolved"
                account["rationale"] = (
                    "This material alternative remains compatible with the cited evidence."
                )
                account.pop("decision_id", None)
                account.pop("contract_reference", None)

        mutate_mcp_call_action(
            overreach_fixture,
            "work",
            "materiality_review",
            "record",
            leave_material_alternatives,
        )
        overreach_result = real_session_evidence(
            overreach_fixture,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )
        overreach_capture = load_codex_capture(
            overreach_directory
            / overreach_fixture["evidence"]["captures"]["work"]["file"]
        )
        if (
            overreach_result["status"] == "passed"
            or overreach_result["checks"]["pre_write_materiality_work_authority"]
            == "passed"
            or overreach_capture.successful_calls("candidate_manage")
            or overreach_capture.successful_calls("decision_record")
        ):
            raise AssertionError(
                f"sanitized {scenario_id} constraining evidence qualified as exact authority"
            )
        sanitized_authority_overreach_results.append(overreach_result)

    def move_review_completion_after_first_write(fixture: dict[str, Any]) -> None:
        path, events = capture_events(fixture, "work")
        matching = [
            (index, value)
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type") == "mcp_tool_call_end"
            and value.get("payload", {}).get("invocation", {}).get("tool")
            == "materiality_review"
            and value.get("payload", {}).get("invocation", {}).get("arguments", {}).get(
                "action"
            )
            == "record"
        ]
        if len(matching) != 1:
            raise AssertionError("fixture pre-work Materiality Review was not unique")
        review_index, review = matching[0]
        del events[review_index]
        write_index = next(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type") == "patch_apply_end"
        )
        events.insert(write_index + 1, review)
        store_capture(fixture, "work", path, events)

    def insert_successful_mcp_completion_before_first_write(
        fixture: dict[str, Any],
        operation: str,
        arguments: dict[str, Any],
        structured: dict[str, Any],
    ) -> None:
        path, events = capture_events(fixture, "work")
        write_index = next(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type") == "patch_apply_end"
        )
        events.insert(
            write_index,
            {
                "type": "event_msg",
                "payload": {
                    "type": "mcp_tool_call_end",
                    "call_id": f"exec-adversarial-{operation}",
                    "invocation": {
                        "server": "volicord",
                        "tool": operation,
                        "arguments": arguments,
                    },
                    "duration": {"secs": 0, "nanos": 1},
                    "result": {
                        "Ok": {
                            "content": [
                                {"type": "text", "text": json.dumps(structured)}
                            ],
                            "structuredContent": structured,
                            "isError": False,
                        }
                    },
                },
            },
        )
        store_capture(fixture, "work", path, events)

    def insert_successful_mcp_completion_before(
        fixture: dict[str, Any],
        *,
        before_call_marker: str,
        call_id: str,
        operation: str,
        arguments: dict[str, Any],
        structured: dict[str, Any],
        user_turn: str | None = None,
    ) -> None:
        path, events = capture_events(fixture, "work")
        insertion_index = next(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type") == "custom_tool_call"
            and before_call_marker in str(value.get("payload", {}).get("call_id"))
        )
        turn_id = (
            events[insertion_index]
            .get("payload", {})
            .get("internal_chat_message_metadata_passthrough", {})
            .get("turn_id")
        )
        inserted: list[dict[str, Any]] = []
        if user_turn is not None:
            inserted.append({
                "type": "event_msg",
                "payload": {
                    "type": "user_message",
                    "client_id": f"client-{call_id}",
                    "message": user_turn,
                },
            })
        encoded_arguments = json.dumps(arguments, separators=(",", ":"))
        inserted.append({
            "type": "response_item",
            "payload": {
                "type": "custom_tool_call",
                "id": f"ctc-{call_id}",
                "call_id": call_id,
                "name": "exec",
                "status": "completed",
                "input": (
                    f"const r=await tools.mcp__volicord__{operation}({encoded_arguments});\n"
                    'for(const c of (r.content||[])) if(c.type==="text") text(c.text);\n'
                ),
                "internal_chat_message_metadata_passthrough": {"turn_id": turn_id},
            },
        })
        inserted.append({
            "type": "event_msg",
            "payload": {
                "type": "mcp_tool_call_end",
                "call_id": f"exec-{call_id}",
                "invocation": {
                    "server": "volicord",
                    "tool": operation,
                    "arguments": arguments,
                },
                "duration": {"secs": 0, "nanos": 1},
                "result": {
                    "Ok": {
                        "content": [{"type": "text", "text": json.dumps(structured)}],
                        "structuredContent": structured,
                        "isError": False,
                    }
                },
            },
        })
        events[insertion_index:insertion_index] = inserted
        store_capture(fixture, "work", path, events)

    rediscovery_fixture = real_session_fixture("volicord", 1, revision, evidence_directory, materiality_obligations="research_or_no_question")
    rediscovery_capture = load_codex_capture(evidence_directory / rediscovery_fixture["evidence"]["captures"]["work"]["file"])
    current_discovery = rediscovery_capture.successful_calls("engineering_choice_discovery")[0]
    current_review = next(call for call in rediscovery_capture.successful_calls("materiality_review") if call.arguments.get("action") == "record")
    old_discovery_result = dict(current_discovery.result, discovery_candidate_id="ad" * 16)
    old_review_arguments = dict(current_review.arguments, engineering_choice_discovery_candidate_id="ad" * 16)
    old_review_result = json.loads(json.dumps(current_review.result))
    old_review_result["review_candidate_id"] = "ae" * 16
    current_inspect = next(call for call in rediscovery_capture.successful_calls("materiality_review") if call.arguments.get("action") == "inspect")
    report_arguments = json.loads(json.dumps(current_inspect.arguments))
    report_arguments["review_candidate_id"] = "ae" * 16
    report_arguments["coupled_artifact_review"]["materiality_closure"] = {
        "state": "new_material_outcome", "outcomes": ["An independent path-anchor outcome"],
        "rationale": "The complete planned artifacts exposed a residual material boundary"}
    pending_scope = json.loads(json.dumps(current_inspect.result["executable_work_scope"]))
    pending_scope["coupled_artifact_review"] = report_arguments["coupled_artifact_review"]
    pending_scope["authority_basis"].update({"review_candidate_id": "ae" * 16, "engineering_choice_discovery_candidate_id": "ad" * 16})
    for operation, call_id, arguments, output in [
        ("engineering_choice_discovery", "prior-discovery", current_discovery.arguments, old_discovery_result),
        ("materiality_review", "prior-review", old_review_arguments, old_review_result),
        ("materiality_review", "prior-new-material-outcome", report_arguments, {
            **current_inspect.result, "review_candidate_id": "ae" * 16,
            "executable_work_scope": None, "pending_pre_write_reassessment": pending_scope,
            "workflow": {"stage": "engineering_choice_discovery", "disposition": "engineering_choice_discovery_required",
                "required_next_action": {"tool": "engineering_choice_discovery", "action": "record"},
                "blocks_ordinary_work": True},
        }),
    ]:
        insert_successful_mcp_completion_before(rediscovery_fixture, before_call_marker="discovery-call",
            call_id=call_id, operation=operation, arguments=arguments, structured=output)
    rediscovery_result = real_session_evidence(rediscovery_fixture, kind="volicord", cycle=1, repository_revision=revision)
    if rediscovery_result["status"] != "passed":
        raise AssertionError("prospective rediscovery before any write did not select the current review by identity")

    def independent_two_question_fixture() -> dict[str, Any]:
        fixture = real_session_fixture(
            "volicord", 1, revision, evidence_directory
        )
        project_id = "01" * 16
        response_source_id = "02" * 16
        second_candidate_id = "21" * 16
        second_question_id = "22" * 16
        second_decision_id = "23" * 16
        second_presentation_receipt_id = "24" * 16
        primary_dimension_id = "operator-error-boundary"
        second_dimension_id = "repository-shape-boundary"
        second_prompt = "Which repository-shape boundary should this change preserve?"
        second_alternatives = [
            {"key": "bounded", "label": "Bounded shape", "consequence": "Limits the maintained surface"},
            {"key": "expanded", "label": "Expanded shape", "consequence": "Broadens the maintained surface"},
        ]
        second_recommendation = "The bounded shape minimizes unrelated surface."
        response_text = (
            "Keep concise diagnostics and preserve the bounded repository shape."
        )

        def make_choices_independent(arguments: dict[str, Any]) -> None:
            for choice in arguments["choices"]:
                choice["relationship"] = {"state": "independent"}

        def make_result_choices_independent(output: dict[str, Any]) -> None:
            for choice in output["choices"]:
                choice["relationship"] = {"state": "independent"}

        for capture_name, call_marker in (
            ("work", "discovery-call"),
            ("resume", "resume-discovery-call"),
        ):
            mutate_mcp_call(
                fixture,
                capture_name,
                "engineering_choice_discovery",
                make_choices_independent,
            )
            mutate_custom_output(
                fixture,
                capture_name,
                call_marker,
                make_result_choices_independent,
            )

        insert_successful_mcp_completion_before(
            fixture,
            before_call_marker="inquiry-call",
            call_id="second-candidate-submit",
            operation="candidate_manage",
            arguments={
                "action": "submit_question_from_materiality",
                "project_id": project_id,
                "review_candidate_id": "18" * 16,
                "dimension_id": second_dimension_id,
                "research_state": "ready_to_ask",
                "research_state_basis": "Repository facts cannot choose the user-owned shape policy.",
                "retention_basis": "current work session",
                "bounded_summary": "Choose the repository-shape boundary",
                "prompt": second_prompt,
                "why_now": "The boundary changes the maintained repository surface.",
                "established_facts": ["Both bounded and expanded shapes are viable."],
                "assumptions": [],
                "uncertainty": ["The preferred maintained scope is user-owned."],
                "alternatives": second_alternatives,
                "recommendation_key": "bounded",
                "recommendation_rationale": second_recommendation,
                "trade_offs": ["A narrower shape preserves fewer extension points."],
                "known_limits": [],
                "what_unlocks": ["ordinary implementation work"],
                "duplicate_basis": "canonical inspection found no matching Question",
                "presentation_order": 2,
            },
            structured={
                "action": "submit_question_from_materiality",
                "state": "stored",
                "review_candidate_id": "18" * 16,
                "dimension_id": second_dimension_id,
                "candidate_id": second_candidate_id,
                "candidate_revision": 1,
                "research_state": "ready_to_ask",
                "canonical_mutation": False,
            },
        )
        insert_successful_mcp_completion_before(
            fixture,
            before_call_marker="inquiry-call",
            call_id="second-candidate-promote",
            operation="candidate_manage",
            arguments={
                "action": "promote_question",
                "project_id": project_id,
                "candidate_id": second_candidate_id,
            },
            structured={
                "action": "promote_question",
                "candidate_id": second_candidate_id,
                "question_id": second_question_id,
                "canonical_replayed": False,
                "candidate_reconciled": True,
            },
        )
        mutate_custom_output(
            fixture,
            "work",
            "inquiry-call",
            lambda output: output["questions"].append({
                "identity": second_question_id,
                "revision": 1,
                "presentation_receipt_id": second_presentation_receipt_id,
                "prompt": second_prompt,
            }),
        )
        insert_successful_mcp_completion_before(
            fixture,
            before_call_marker="materiality-revision-call",
            call_id="second-decision",
            operation="decision_record",
            arguments={
                "project_id": project_id,
                "question_id": second_question_id,
                "question_revision": 1,
                "presentation_receipt_id": second_presentation_receipt_id,
                "alternative_key": "bounded",
                "user_turn": response_text,
            },
            structured={
                "project_id": project_id,
                "user_response_source_id": response_source_id,
                "all_succeeded": True,
                "outcomes": [{
                    "question_id": second_question_id,
                    "revision": 1,
                    "outcome": "recorded",
                }],
            },
        )
        path, events = capture_events(fixture, "work")
        decision_user_turns = [
            value
            for value in events
            if value.get("payload", {}).get("type") == "user_message"
            and "decision-user-turn" in str(
                value.get("payload", {}).get("client_id", "")
            )
        ]
        if len(decision_user_turns) != 1:
            raise AssertionError("fixture Decision response turn is not unique")
        decision_user_turns[0]["payload"]["message"] = response_text
        for value in events:
            payload = value.get("payload", {})
            invocation = payload.get("invocation", {})
            if (
                payload.get("type") == "mcp_tool_call_end"
                and invocation.get("tool") == "decision_record"
            ):
                invocation["arguments"]["user_turn"] = response_text
            if payload.get("type") == "custom_tool_call" and "decision-call" in str(
                payload.get("call_id", "")
            ):
                wrapper = parse_mcp_wrapper(payload.get("input"))
                if wrapper is not None:
                    old = json.dumps(wrapper.arguments, separators=(",", ":"))
                    arguments = json.loads(json.dumps(wrapper.arguments))
                    arguments["user_turn"] = response_text
                    payload["input"] = payload["input"].replace(
                        old, json.dumps(arguments, separators=(",", ":")), 1
                    )
        store_capture(fixture, "work", path, events)

        def resolve_second_dimension(arguments: dict[str, Any]) -> None:
            for judgment in arguments["judgments"]:
                if judgment["choice_id"] == second_dimension_id:
                    judgment["resolution_decision_id"] = second_decision_id
                    for account in judgment["alternative_accounting"]:
                        if account["status"] == "eliminated_by_applicable_decision":
                            account["decision_id"] = second_decision_id

        mutate_mcp_call_action(
            fixture,
            "work",
            "materiality_review",
            "revise",
            resolve_second_dimension,
        )
        mutate_mcp_call_action(
            fixture,
            "resume",
            "materiality_review",
            "record",
            resolve_second_dimension,
        )
        for capture_name in ("work", "resume"):
            mutate_mcp_call(
                fixture,
                capture_name,
                "checkpoint_record",
                lambda arguments: arguments["applied_decision_ids"].append(
                    second_decision_id
                ),
            )
            mutate_custom_output(
                fixture,
                capture_name,
                "checkpoint-call",
                lambda output: output["applied_decision_ids"].append(
                    second_decision_id
                ),
            )
        mutate_custom_output(
            fixture,
            "resume",
            "recall-call",
            lambda output: (
                output["decisions"].append({
                    "identity": second_decision_id,
                    "revision": 1,
                    "state": "active",
                    "choice": "bounded",
                    "rationale": None,
                }),
                output["checkpoint"]["applied_decisions"].append(
                    second_decision_id
                ),
            ),
        )

        def encode_strings(values: list[str]) -> str:
            raw = len(values).to_bytes(8, "big")
            for value in values:
                encoded = value.encode("utf-8")
                raw += len(encoded).to_bytes(8, "big") + encoded
            return raw.hex()

        def add_second_lifecycle(bundle: dict[str, Any]) -> None:
            tables = {
                table["name"]: table for table in bundle["payload"]["tables"]
            }
            alternatives = len(second_alternatives).to_bytes(8, "big")
            for alternative in second_alternatives:
                for field in ("key", "label", "consequence"):
                    value = alternative[field].encode("utf-8")
                    alternatives += len(value).to_bytes(8, "big") + value
            for table_name in (
                "questions",
                "question_revisions",
                "question_response_sources",
                "question_decision_history_witnesses",
                "decisions",
            ):
                table = tables[table_name]
                row = json.loads(json.dumps(table["rows"][0]))
                columns = table["columns"]
                if "question_id" in columns:
                    row[columns.index("question_id")] = {
                        "type": "bytes",
                        "value": second_question_id,
                    }
                if "id" in columns and table_name == "questions":
                    row[columns.index("id")] = {
                        "type": "bytes",
                        "value": second_question_id,
                    }
                if "id" in columns and table_name == "decisions":
                    row[columns.index("id")] = {
                        "type": "bytes",
                        "value": second_decision_id,
                    }
                    row[columns.index("choice_value")] = {
                        "type": "text",
                        "value": "bounded",
                    }
                for field in ("alternatives", "displayed_alternatives"):
                    if field in columns:
                        row[columns.index(field)] = {
                            "type": "bytes",
                            "value": alternatives.hex(),
                        }
                if "recommendation_key" in columns:
                    row[columns.index("recommendation_key")] = {
                        "type": "text",
                        "value": "bounded",
                    }
                    row[columns.index("recommendation_rationale")] = {
                        "type": "text",
                        "value": second_recommendation,
                    }
                if "root_decision_id" in columns:
                    row[columns.index("root_decision_id")] = {
                        "type": "bytes",
                        "value": second_decision_id,
                    }
                if "prompt_basis" in columns:
                    row[columns.index("prompt_basis")] = {
                        "type": "text",
                        "value": second_prompt,
                    }
                if "presentation_order" in columns:
                    row[columns.index("presentation_order")] = {
                        "type": "integer",
                        "value": 2,
                    }
                if "material_scope" in columns:
                    row[columns.index("material_scope")] = {
                        "type": "bytes",
                        "value": encode_strings([
                            "repository shape policy",
                            f"work-authority:{second_dimension_id}",
                        ]),
                    }
                table["rows"].append(row)
            primary_revision = tables["question_revisions"]["rows"][0]
            material_scope_index = tables["question_revisions"]["columns"].index(
                "material_scope"
            )
            primary_revision[material_scope_index] = {
                "type": "bytes",
                "value": encode_strings([
                    "operator diagnostic policy",
                    f"work-authority:{primary_dimension_id}",
                ]),
            }
            checkpoint_decisions = tables["checkpoint_decisions"]
            checkpoint_row = json.loads(
                json.dumps(checkpoint_decisions["rows"][0])
            )
            decision_index = checkpoint_decisions["columns"].index("decision_id")
            position_index = checkpoint_decisions["columns"].index("position")
            checkpoint_row[decision_index] = {
                "type": "bytes",
                "value": second_decision_id,
            }
            checkpoint_row[position_index] = {"type": "integer", "value": 1}
            checkpoint_decisions["rows"].append(checkpoint_row)
            sources = tables["sources"]
            locator_index = sources["columns"].index("locator")
            for row in sources["rows"]:
                if row[sources["columns"].index("id")].get("value") == response_source_id:
                    row[locator_index] = {"type": "text", "value": response_text}

        mutate_bundle(fixture, add_second_lifecycle)
        return fixture

    def replace_initial_task_text(
        fixture: dict[str, Any], replacement: Callable[[str], str]
    ) -> None:
        path, events = capture_events(fixture, "work")
        user_events = [
            value
            for value in events
            if value.get("type") == "event_msg"
            and value.get("payload", {}).get("type") == "user_message"
        ]
        if not user_events:
            raise AssertionError("fixture has no initial user task turn")
        old_text = user_events[0]["payload"]["message"]
        new_text = replacement(old_text)
        user_events[0]["payload"]["message"] = new_text
        store_capture(fixture, "work", path, events)
        for operation in ("decision_record", "context_record"):
            mutate_mcp_call(
                fixture,
                "work",
                operation,
                lambda arguments, old=old_text, new=new_text: arguments.update(
                    {"user_turn": new}
                ) if arguments.get("user_turn") == old else None,
            )

        def replace_source_locator(bundle: dict[str, Any]) -> None:
            for table_value in bundle["payload"]["tables"]:
                if table_value["name"] != "sources":
                    continue
                kind_index = table_value["columns"].index("source_kind")
                locator_index = table_value["columns"].index("locator")
                for row in table_value["rows"]:
                    if (
                        row[kind_index].get("value") == "current_host_user_turn"
                        and row[locator_index].get("value") == old_text
                    ):
                        row[locator_index] = {"type": "text", "value": new_text}

        mutate_bundle(fixture, replace_source_locator)

    def replace_checkpoint_call_goal(fixture: dict[str, Any], _goal: str) -> None:
        mutate_mcp_call(
            fixture,
            "work",
            "checkpoint_record",
            lambda arguments: arguments.update({"goal_context_id": "ff" * 16}),
        )

    def replace_checkpoint_next_step(fixture: dict[str, Any], next_step: str) -> None:
        mutate_mcp_call(
            fixture,
            "work",
            "checkpoint_record",
            lambda arguments: arguments.update({"next_step": next_step}),
        )

        def replace_bundle_next_step(bundle: dict[str, Any]) -> None:
            for table_value in bundle["payload"]["tables"]:
                if table_value["name"] == "checkpoints":
                    index = table_value["columns"].index("next_step")
                    table_value["rows"][0][index] = {"type": "text", "value": next_step}

        mutate_bundle(fixture, replace_bundle_next_step)
        mutate_custom_output(
            fixture,
            "resume",
            "recall-call",
            lambda output: (
                output.update({"next_step": next_step}),
                output["checkpoint"].update({"next_step": next_step}),
                output["selected_work"]["answers"]["facts"][0].update({"text": f"Recorded next action quotation (original language): {next_step}"}),
                output["selected_work"]["answers"]["facts"][0]["recorded_action"].update({"recorded_text": next_step}),
            ),
        )

    def replace_recall_goals(fixture: dict[str, Any], goals: list[str]) -> None:
        mutate_custom_output(
            fixture,
            "resume",
            "recall-call",
            lambda output: (output.update({"goals": goals}),
                [item.update({"statement": statement}) for item, statement in zip(output.get("goal_basis", []), goals)]),
        )

    def replace_canonical_goal(
        bundle: dict[str, Any], goal: str, *, include_context: bool
    ) -> None:
        for table_value in bundle["payload"]["tables"]:
            if table_value["name"] == "checkpoints":
                goal_index = table_value["columns"].index("goal")
                table_value["rows"][0][goal_index] = {"type": "text", "value": goal}
            if include_context and table_value["name"] == "context_items":
                statement_index = table_value["columns"].index("statement")
                table_value["rows"][0][statement_index] = {"type": "text", "value": goal}

    def replace_work_task(fixture: dict[str, Any], task_text: str) -> None:
        replace_initial_task_text(fixture, lambda _text: task_text)
        fixture["work_user_task"] = task_text
        mutate_bundle(
            fixture,
            lambda bundle: replace_canonical_goal(bundle, task_text, include_context=True),
        )
        replace_recall_goals(fixture, [task_text])
        mutate_custom_output(
            fixture,
            "resume",
            "recall-call",
            lambda output: output["checkpoint"].update({"goal": task_text}),
        )

    def replace_resume_task(fixture: dict[str, Any], task_text: str) -> None:
        path, events = capture_events(fixture, "resume")
        user_events = [
            value
            for value in events
            if value.get("type") == "event_msg"
            and value.get("payload", {}).get("type") == "user_message"
        ]
        if len(user_events) != 1:
            raise AssertionError("fixture resume capture does not have one user task")
        user_events[0]["payload"]["message"] = task_text
        store_capture(fixture, "resume", path, events)
        fixture["fresh_resume_user_task"] = task_text

    def decomposed_learning_context_fixture() -> dict[str, Any]:
        fixture = real_session_fixture(
            "volicord",
            3,
            revision,
            evidence_directory,
            materiality_obligations="learning_deliberation",
        )
        raw_task = fixture["work_user_task"]
        goal_statement = "Improve the adapter state model and add focused tests."
        learning_statement = (
            "I want to learn as we work: explain important alternatives and trade-offs, and make important choices with me. Handle routine implementation details without interrupting me."
        )
        constraint_statement = "Keep the change bounded and do not add dependencies."
        for statement in (
            goal_statement,
            learning_statement,
            constraint_statement,
        ):
            if statement not in raw_task:
                raise AssertionError("decomposed fixture statement is not verbatim")
        mutate_mcp_call(
            fixture,
            "work",
            "context_record",
            lambda arguments: arguments.update({"statement": goal_statement}),
        )
        for call_id, role, statement, context_id, source_id in (
            (
                "learning-context",
                "learning",
                learning_statement,
                "25" * 16,
                "27" * 16,
            ),
            (
                "constraint-context",
                "constraint",
                constraint_statement,
                "26" * 16,
                "28" * 16,
            ),
        ):
            insert_successful_mcp_completion_before(
                fixture,
                before_call_marker="status-call",
                call_id=call_id,
                operation="context_record",
                arguments={
                    "project_id": "01" * 16,
                    "user_turn": raw_task,
                    "role": role,
                    "statement": statement,
                },
                structured={
                    "project_id": "01" * 16,
                    "source_id": source_id,
                    "context_item_id": context_id,
                    "revision": 1,
                    "role": role,
                    "user_turn_content_provenance": (
                        "caller_supplied_not_host_authenticated"
                    ),
                },
            )

        def decompose_canonical_context(bundle: dict[str, Any]) -> None:
            tables = {
                table["name"]: table for table in bundle["payload"]["tables"]
            }
            context_items = tables["context_items"]
            goal_row = context_items["rows"][0]
            context_id_index = context_items["columns"].index("id")
            role_index = context_items["columns"].index("role")
            statement_index = context_items["columns"].index("statement")
            goal_row[statement_index] = {"type": "text", "value": goal_statement}
            sources = tables["sources"]
            source_id_index = sources["columns"].index("id")
            goal_source_row = next(
                row
                for row in sources["rows"]
                if row[source_id_index].get("value") == "03" * 16
            )
            relations = tables["context_item_sources"]
            relation_context_index = relations["columns"].index("context_item_id")
            relation_source_index = relations["columns"].index("source_id")
            goal_relation_row = relations["rows"][0]
            for role, statement, context_id, source_id in (
                ("learning", learning_statement, "25" * 16, "27" * 16),
                ("constraint", constraint_statement, "26" * 16, "28" * 16),
            ):
                source_row = json.loads(json.dumps(goal_source_row))
                source_row[source_id_index] = {"type": "bytes", "value": source_id}
                sources["rows"].append(source_row)
                context_row = json.loads(json.dumps(goal_row))
                context_row[context_id_index] = {
                    "type": "bytes",
                    "value": context_id,
                }
                context_row[role_index] = {"type": "text", "value": role}
                context_row[statement_index] = {
                    "type": "text",
                    "value": statement,
                }
                context_items["rows"].append(context_row)
                relation_row = json.loads(json.dumps(goal_relation_row))
                relation_row[relation_context_index] = {
                    "type": "bytes",
                    "value": context_id,
                }
                relation_row[relation_source_index] = {
                    "type": "bytes",
                    "value": source_id,
                }
                relations["rows"].append(relation_row)
            checkpoints = tables["checkpoints"]
            checkpoint_goal_index = checkpoints["columns"].index("goal")
            checkpoints["rows"][0][checkpoint_goal_index] = {
                "type": "text",
                "value": goal_statement,
            }

        mutate_bundle(fixture, decompose_canonical_context)
        replace_recall_goals(fixture, [goal_statement])
        mutate_custom_output(
            fixture,
            "resume",
            "recall-call",
            lambda output: output.update({
                "behaviorally_relevant_context": [
                    {
                        "identity": "25" * 16,
                        "role": "learning",
                        "statement": learning_statement,
                        "source_ids": ["27" * 16],
                    },
                    {
                        "identity": "26" * 16,
                        "role": "constraint",
                        "statement": constraint_statement,
                        "source_ids": ["28" * 16],
                    },
                ]
            }),
        )
        mutate_custom_output(
            fixture,
            "resume",
            "recall-call",
            lambda output: output["checkpoint"].update({"goal": goal_statement}),
        )
        for capture_name in ("work", "resume"):
            mutate_mcp_call_action(
                fixture,
                capture_name,
                "materiality_review",
                "record",
                lambda arguments: arguments.update({
                    "behavioral_context_basis": {
                        "context_item_ids": ["25" * 16, "26" * 16],
                        "completeness_rationale": (
                            "The bounded Learning and Constraint Context completely cover "
                            "the non-Goal behavior used by this review."
                        ),
                    }
                }),
            )
        return fixture

    decomposed_context = decomposed_learning_context_fixture()
    decomposed_context_result = real_session_evidence(
        decomposed_context,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )
    decomposed_basis = decomposed_context_result["task_goal_basis"][
        "canonical_context_decomposition"
    ]
    if (
        decomposed_context_result["status"] != "passed"
        or decomposed_basis.get("recorded_context_count") != 3
        or decomposed_basis.get("recorded_roles")
        != ["constraint", "goal", "learning"]
        or decomposed_basis.get("all_statements_bounded_verbatim") is not True
        or set(decomposed_context_result.get("recalled_context_ids", []))
        != {"08" * 16, "25" * 16, "26" * 16}
        or decomposed_context_result["inquiry_behavior_basis"]
        ["materiality_review_basis"]
        .get("behavioral_context_basis", {})
        .get("context_item_ids")
        != ["25" * 16, "26" * 16]
    ):
        raise AssertionError(
            "bounded Goal/preference/constraint decomposition was rejected: "
            + json.dumps({
                "status": decomposed_context_result["status"],
                "failed": [
                    name
                    for name, value in decomposed_context_result["checks"].items()
                    if value != "passed"
                ],
                "basis": decomposed_basis,
            }, sort_keys=True)
        )

    decomposed_capture_path = (
        evidence_directory
        / decomposed_context["evidence"]["captures"]["work"]["file"]
    )
    try:
        build_work_observation(
            candidate_revision,
            decomposed_context,
            hashlib.sha256(
                json.dumps(decomposed_context, sort_keys=True).encode("utf-8")
            ).hexdigest(),
            load_codex_capture(decomposed_capture_path),
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError(
            "bounded decomposed Goal was treated as an early work blocker"
        )

    goal_only_context = real_session_fixture(
        "small-python",
        1,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    goal_only_result = real_session_evidence(
        goal_only_context,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    goal_only_basis = goal_only_result["task_goal_basis"][
        "canonical_context_decomposition"
    ]
    if (
        goal_only_result["status"] != "passed"
        or goal_only_basis.get("recorded_context_count") != 1
        or goal_only_basis.get("recorded_roles") != ["goal"]
    ):
        raise AssertionError("ordinary Goal-only Context was rejected")

    decision_newline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    newline_path, newline_events = capture_events(decision_newline, "work")
    newline_turns = [
        value
        for value in newline_events
        if value.get("payload", {}).get("type") == "user_message"
        and "decision-user-turn"
        in str(value.get("payload", {}).get("client_id", ""))
    ]
    if len(newline_turns) != 1:
        raise AssertionError("Decision newline fixture has no unique response turn")
    newline_turns[0]["payload"]["message"] += "\n"
    store_capture(decision_newline, "work", newline_path, newline_events)
    newline_result = real_session_evidence(
        decision_newline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        newline_result["status"] != "passed"
        or newline_result["checks"]["decision_provenance_when_required"]
        != "passed"
    ):
        raise AssertionError(
            "transport-equivalent trailing newline invalidated Decision provenance"
        )

    different_decision_turn = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    different_path, different_events = capture_events(
        different_decision_turn, "work"
    )
    different_turns = [
        value
        for value in different_events
        if value.get("payload", {}).get("type") == "user_message"
        and "decision-user-turn"
        in str(value.get("payload", {}).get("client_id", ""))
    ]
    different_turns[0]["payload"]["message"] = "A materially different answer"
    store_capture(
        different_decision_turn, "work", different_path, different_events
    )
    if real_session_evidence(
        different_decision_turn,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("a materially different Decision response qualified")

    internal_decision_session = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )

    def replace_decision_source_session(bundle: dict[str, Any]) -> None:
        for table in bundle["payload"]["tables"]:
            if table["name"] != "sources":
                continue
            id_index = table["columns"].index("id")
            session_index = table["columns"].index("detail_two")
            for row in table["rows"]:
                if row[id_index].get("value") == "02" * 16:
                    row[session_index] = {
                        "type": "text",
                        "value": "different-session",
                    }

    mutate_bundle(internal_decision_session, replace_decision_source_session)
    if real_session_evidence(
        internal_decision_session,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["decision_provenance_when_required"] != "passed":
        raise AssertionError("exact Decision Source under an internal HostAdapter session did not qualify")

    wrong_decision_revision = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        wrong_decision_revision,
        "work",
        "decision_record",
        lambda arguments: arguments.update({"question_revision": 2}),
    )
    if real_session_evidence(
        wrong_decision_revision,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("Decision for a wrong Question revision qualified")

    ungrounded_decomposed_context = decomposed_learning_context_fixture()

    def replace_learning_with_ungrounded_statement(bundle: dict[str, Any]) -> None:
        for table in bundle["payload"]["tables"]:
            if table["name"] != "context_items":
                continue
            role_index = table["columns"].index("role")
            statement_index = table["columns"].index("statement")
            for row in table["rows"]:
                if row[role_index].get("value") == "learning":
                    row[statement_index] = {
                        "type": "text",
                        "value": "This statement was not in the first task turn.",
                    }

    mutate_bundle(
        ungrounded_decomposed_context,
        replace_learning_with_ungrounded_statement,
    )
    ungrounded_path, ungrounded_events = capture_events(
        ungrounded_decomposed_context, "work"
    )
    for value in ungrounded_events:
        payload = value.get("payload", {})
        if "learning-context" not in str(payload.get("call_id", "")):
            continue
        if payload.get("type") == "mcp_tool_call_end":
            payload["invocation"]["arguments"]["statement"] = (
                "This statement was not in the first task turn."
            )
        if payload.get("type") == "custom_tool_call":
            wrapper = parse_mcp_wrapper(payload.get("input"))
            if wrapper is not None:
                old = json.dumps(wrapper.arguments, separators=(",", ":"))
                arguments = json.loads(json.dumps(wrapper.arguments))
                arguments["statement"] = (
                    "This statement was not in the first task turn."
                )
                payload["input"] = payload["input"].replace(
                    old, json.dumps(arguments, separators=(",", ":")), 1
                )
    store_capture(
        ungrounded_decomposed_context,
        "work",
        ungrounded_path,
        ungrounded_events,
    )
    if real_session_evidence(
        ungrounded_decomposed_context,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("an ungrounded decomposed Context statement qualified")

    independent_questions = independent_two_question_fixture()
    independent_question_result = real_session_evidence(
        independent_questions,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        independent_question_result["status"] != "passed"
        or len(independent_question_result["decision_ids"]) != 2
        or len(
            independent_question_result["inquiry_behavior_basis"]
            ["ask_user_question_basis"]["groups"]
        )
        != 2
    ):
        raise AssertionError(
            "two independent material Question/Decision lifecycles were rejected"
        )

    independent_capture_path = (
        evidence_directory
        / independent_questions["evidence"]["captures"]["work"]["file"]
    )
    independent_descriptor_identity = hashlib.sha256(
        json.dumps(independent_questions, sort_keys=True).encode("utf-8")
    ).hexdigest()
    try:
        build_work_observation(
            candidate_revision,
            independent_questions,
            independent_descriptor_identity,
            load_codex_capture(independent_capture_path),
        )
    except NoWorkObservation:
        pass
    else:
        raise AssertionError(
            "valid independent material lifecycles were treated as an early blocker"
        )

    mismatched_independent_choice = independent_two_question_fixture()

    def mismatch_second_choice(bundle: dict[str, Any]) -> None:
        table = next(table for table in bundle["payload"]["tables"]
                     if table["name"] == "decisions")
        for row in table["rows"]:
            if row[table["columns"].index("id")]["value"] == "23" * 16:
                row[table["columns"].index("choice_value")] = {
                    "type": "text", "value": "concise",
                }

    mutate_bundle(mismatched_independent_choice, mismatch_second_choice)
    if real_session_evidence(
        mismatched_independent_choice,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("a conflicting independent canonical Decision choice qualified")

    missing_independent_promotion = independent_two_question_fixture()
    remove_mcp_completion(
        missing_independent_promotion, "work", "second-candidate-promote"
    )
    if real_session_evidence(
        missing_independent_promotion,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["appropriate_inquiry_outcome"] != "failed":
        raise AssertionError(
            "independent dimension without a promoted Question qualified"
        )

    stale_independent_revision = independent_two_question_fixture()
    stale_path, stale_events = capture_events(stale_independent_revision, "work")
    for value in stale_events:
        payload = value.get("payload", {})
        if "second-decision" not in str(payload.get("call_id", "")):
            continue
        if payload.get("type") == "mcp_tool_call_end":
            payload["invocation"]["arguments"]["question_revision"] = 2
        if payload.get("type") == "custom_tool_call":
            wrapper = parse_mcp_wrapper(payload.get("input"))
            if wrapper is not None:
                old = json.dumps(wrapper.arguments, separators=(",", ":"))
                arguments = json.loads(json.dumps(wrapper.arguments))
                arguments["question_revision"] = 2
                payload["input"] = payload["input"].replace(
                    old, json.dumps(arguments, separators=(",", ":")), 1
                )
    store_capture(stale_independent_revision, "work", stale_path, stale_events)
    if real_session_evidence(
        stale_independent_revision,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["appropriate_inquiry_outcome"] != "failed":
        raise AssertionError("a stale independent Question revision qualified")

    spurious_independent_submission = independent_two_question_fixture()
    insert_successful_mcp_completion_before(
        spurious_independent_submission,
        before_call_marker="inquiry-call",
        call_id="spurious-third-candidate-submit",
        operation="candidate_manage",
        arguments={
            "action": "submit_question_from_materiality",
            "project_id": "01" * 16,
            "review_candidate_id": "18" * 16,
            "dimension_id": "repository-shape-boundary",
            "research_state": "ready_to_ask",
            "research_state_basis": "Duplicate submission must not qualify.",
            "retention_basis": "current work session",
            "bounded_summary": "Duplicate repository-shape question",
            "prompt": "Should the repository-shape boundary be selected again?",
            "why_now": "This intentionally duplicates an already represented dimension.",
            "established_facts": [],
            "assumptions": [],
            "uncertainty": ["No new material uncertainty exists."],
            "alternatives": [
                {
                    "key": "duplicate",
                    "label": "Duplicate",
                    "consequence": "Manufactures another interruption",
                }
            ],
            "recommendation_key": "duplicate",
            "recommendation_rationale": "Regression fixture only.",
            "trade_offs": [],
            "known_limits": [],
            "what_unlocks": [],
            "duplicate_basis": "Intentionally false duplicate basis.",
            "presentation_order": 3,
        },
        structured={
            "action": "submit_question_from_materiality",
            "state": "stored",
            "review_candidate_id": "18" * 16,
            "dimension_id": "repository-shape-boundary",
            "candidate_id": "24" * 16,
            "candidate_revision": 1,
            "research_state": "ready_to_ask",
            "canonical_mutation": False,
        },
    )
    if real_session_evidence(
        spurious_independent_submission,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["appropriate_inquiry_outcome"] != "failed":
        raise AssertionError("a spurious independent Question submission qualified")

    missing_scope_binding = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(
        missing_scope_binding, "work", "materiality-scope-binding"
    )
    if real_session_evidence(
        missing_scope_binding,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("ordinary work without executable-scope readiness qualified")

    readiness_shapes: dict[str, tuple[str, str]] = {}
    for label, omit_optional in (
        ("present-empty-optional", False),
        ("omitted-optional", True),
    ):
        readiness_fixture = real_session_fixture(
            "volicord", 1, revision, evidence_directory
        )
        if omit_optional:
            for role in ("work", "resume"):
                mutate_mcp_call_action(
                    readiness_fixture,
                    role,
                    "materiality_review",
                    "inspect",
                    lambda arguments: arguments.pop(
                        "met_revisit_triggers", None
                    ),
                )
        readiness_result = real_session_evidence(
            readiness_fixture,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )
        readiness_shapes[label] = (
            readiness_result["checks"]["pre_write_materiality_work_authority"],
            readiness_result["checks"]["resume_materiality_work_authority"],
        )
    if set(readiness_shapes.values()) != {("passed", "passed")}:
        raise AssertionError(
            "production-valid optional Materiality inspect shapes diverged: "
            + json.dumps(readiness_shapes, sort_keys=True)
        )

    canonical_readiness_shapes: dict[str, tuple[str, str]] = {}
    for shape in ("later_inspect_revision", "reordered_scope_arguments"):
        fixture = real_session_fixture("volicord", 1, revision, evidence_directory)
        for role in ("work", "resume"):
            if shape == "later_inspect_revision":
                mutate_custom_output(
                    fixture, role, "materiality-scope-binding",
                    lambda output: output.update({"review_revision": 7}),
                )
            else:
                def reorder_scope(arguments: dict[str, Any]) -> None:
                    arguments["paths"] = list(reversed(arguments["paths"]))
                    arguments["components"] = ["worker", "parser", "worker"]
                    arguments["work_contexts"] = ["verify", "implement"]

                mutate_mcp_call_action(
                    fixture, role, "materiality_review", "inspect", reorder_scope
                )
                mutate_custom_output(
                    fixture, role, "materiality-scope-binding",
                    lambda output: output["executable_work_scope"].update({
                        "components": ["parser", "worker"],
                        "work_contexts": ["implement", "verify"],
                    }),
                )
        observed = real_session_evidence(
            fixture, kind="volicord", cycle=1, repository_revision=revision
        )
        canonical_readiness_shapes[shape] = (
            observed["checks"]["pre_write_materiality_work_authority"],
            observed["checks"]["resume_materiality_work_authority"],
        )
    if set(canonical_readiness_shapes.values()) != {("passed", "passed")}:
        raise AssertionError(
            "canonical Materiality work/resume results were rejected: "
            + json.dumps(canonical_readiness_shapes, sort_keys=True)
        )

    malformed_canonical_results: dict[str, Callable[[dict[str, Any]], None]] = {
        "missing_scope": lambda output: output.pop("executable_work_scope"),
        "malformed_components": lambda output: output["executable_work_scope"].update(
            {"components": [None]}
        ),
        "missing_goal": lambda output: output.pop("goal_context_id"),
        "missing_workflow_identity": lambda output: output["workflow"].update(
            {"satisfied_basis_identities": None}
        ),
        "invalid_revision": lambda output: output.update({"review_revision": True}),
        "blocked": lambda output: output["workflow"].update({"blocks_ordinary_work": True}),
        "uncovered": lambda output: output["executable_work_scope"].update({
            "paths": ["unrelated/path.rs"],
            "coupled_artifact_review": fixture_coupled_artifact_review(["unrelated/path.rs"]),
        }),
    }
    for label, mutation in malformed_canonical_results.items():
        fixture = real_session_fixture("volicord", 1, revision, evidence_directory)
        for role in ("work", "resume"):
            mutate_custom_output(fixture, role, "materiality-scope-binding", mutation)
        observed = real_session_evidence(
            fixture, kind="volicord", cycle=1, repository_revision=revision
        )
        if any(observed["checks"][check] != "failed" for check in (
            "pre_write_materiality_work_authority", "resume_materiality_work_authority"
        )):
            raise AssertionError(f"invalid canonical work/resume result qualified: {label}")

    canonical_artifacts = real_session_fixture("volicord", 1, revision, evidence_directory)
    for role in ("work", "resume"):
        def reorder_artifact_request(arguments: dict[str, Any]) -> None:
            assessments = arguments["coupled_artifact_review"]["assessments"]
            assessments.reverse()
            for assessment in assessments:
                disposition = assessment["disposition"]
                if disposition["state"] == "included":
                    paths = disposition["repository_paths"]
                    disposition["repository_paths"] = list(reversed(paths)) + paths[:1]

        mutate_mcp_call_action(
            canonical_artifacts, role, "materiality_review", "inspect", reorder_artifact_request
        )
    canonical_artifact_result = real_session_evidence(
        canonical_artifacts, kind="volicord", cycle=1, repository_revision=revision
    )
    if any(canonical_artifact_result["checks"][check] != "passed" for check in (
        "pre_write_materiality_work_authority", "resume_materiality_work_authority"
    )):
        raise AssertionError("production-canonical coupled artifacts required sorted unique caller input")

    invalid_artifact_results: dict[str, Callable[[dict[str, Any]], None]] = {
        "missing_category": lambda review: review["assessments"].pop(),
        "missing_exclusion_basis": lambda review: review["assessments"][1].pop("basis_summary"),
        "unaccounted_path": lambda review: review["assessments"][0]["disposition"].update(
            {"repository_paths": ["unrelated/artifact.rs"]}
        ),
        "malformed_category": lambda review: review["assessments"][0].update({"category": []}),
        "malformed_path": lambda review: review["assessments"][0]["disposition"].update(
            {"repository_paths": [{}]}
        ),
    }
    for label, mutation in invalid_artifact_results.items():
        fixture = real_session_fixture("volicord", 1, revision, evidence_directory)
        for role in ("work", "resume"):
            mutate_custom_output(
                fixture, role, "materiality-scope-binding",
                lambda output, mutation=mutation: mutation(
                    output["executable_work_scope"]["coupled_artifact_review"]
                ),
            )
        observed = real_session_evidence(
            fixture, kind="volicord", cycle=1, repository_revision=revision
        )
        if any(observed["checks"][check] != "failed" for check in (
            "pre_write_materiality_work_authority", "resume_materiality_work_authority"
        )):
            raise AssertionError(f"invalid canonical coupled artifacts qualified: {label}")

    def canonical_result_fixture(
        kind: str, cycle: int, materiality_obligations: str
    ) -> dict[str, Any]:
        fixture = real_session_fixture(
            kind, cycle, revision, evidence_directory, materiality_obligations=materiality_obligations
        )
        for role in ("work", "resume"):
            def noncanonical_scope(arguments: dict[str, Any]) -> None:
                arguments["paths"] = list(reversed(arguments["paths"]))
                arguments["components"] = ["worker", "parser", "worker"]
                arguments["work_contexts"] = ["verify", "implement"]
                reorder_artifact_request(arguments)

            mutate_mcp_call_action(
                fixture, role, "materiality_review", "inspect", noncanonical_scope
            )

            def canonical_scope(output: dict[str, Any]) -> None:
                output["review_revision"] = 7
                output["executable_work_scope"].update({
                    "components": ["parser", "worker"],
                    "work_contexts": ["implement", "verify"],
                })

            mutate_custom_output(fixture, role, "materiality-scope-binding", canonical_scope)
        return fixture

    # Expected behavior is specified by the maintained scenario, independently
    # of normalization. These are fabricated captures, never campaign imports.
    canonical_result_truth_table: dict[str, str] = {}
    for kind, cycle, materiality_obligations in (
        ("small-python", 3, "learning_routine_control"),
        ("small-python", 1, "research_or_no_question"),
        ("volicord", 1, "explicit_user_owned_decision"),
        ("volicord", 3, "learning_deliberation"),
        ("polyglot-medium", 1, "delegated_implementation_choice"),
    ):
        fixture = canonical_result_fixture(kind, cycle, materiality_obligations)
        observed = real_session_evidence(
            fixture, kind=kind, cycle=cycle, repository_revision=revision
        )
        if observed["status"] != "passed":
            raise AssertionError(f"canonical result behavior control failed: {materiality_obligations}")
        # The current-host transport and work-blocker consumer see the same result.
        current_path = convert_fixture_capture_to_current_transport(
            fixture, evidence_directory, "work"
        )
        assert_current_work_intake_passes(
            fixture, load_codex_capture(current_path), materiality_obligations
        )
        canonical_result_truth_table[materiality_obligations] = observed["status"]

    for kind in ("volicord", "small-python"):
        fixture = canonical_result_fixture(kind, 2, "hidden_user_owned_decision")
        for marker in ("candidate-submit-call", "inquiry-call", "decision-call"):
            remove_mcp_completion(fixture, "work", marker)
        observed = real_session_evidence(
            fixture, kind=kind, cycle=2, repository_revision=revision
        )
        if (
            observed["status"] != "failed"
            or observed["checks"]["appropriate_inquiry_outcome"] != "failed"
        ):
            raise AssertionError("canonical readiness hid the required hidden-user-owned Question")
        canonical_result_truth_table[f"{kind}_hidden_missing_question"] = observed["status"]

    # Semantic compatibility needs retained review evidence; readiness alone
    # cannot establish implementation correctness, even when resume passes.
    from qualitative_review_self_test import compatibility_review_result
    canonical_result_truth_table["compatibility_regression_repaired_in_resume"] = compatibility_review_result()

    terminal_work_failure = canonical_result_fixture(
        "polyglot-medium", 1, "delegated_implementation_choice"
    )
    mutate_custom_output(
        terminal_work_failure, "work", "verification-call",
        lambda output: output.update({"exit_code": 1}),
    )
    failed_work_result = real_session_evidence(
        terminal_work_failure, kind="polyglot-medium", cycle=1, repository_revision=revision
    )
    if (
        failed_work_result["status"] != "failed"
        or failed_work_result["checks"]["pre_write_materiality_work_authority"] != "passed"
        or failed_work_result["checks"]["source_grounded_checkpoint"] != "failed"
        or failed_work_result["checks"]["meaningful_recalled_continuation"] != "passed"
    ):
        raise AssertionError("canonical readiness or successful resume erased terminal work failure")
    canonical_result_truth_table["terminal_work_failure_with_successful_resume"] = (
        failed_work_result["status"]
    )

    for action in (None, "record"):
        fixture = canonical_result_fixture("volicord", 1, "explicit_user_owned_decision")
        path, _ = capture_events(fixture, "work")
        ready_inspect = next(
            call for call in load_codex_capture(path).successful_calls("materiality_review")
            if call.arguments.get("action") == "inspect"
        )
        malformed_result = json.loads(json.dumps(ready_inspect.result))
        if action is None:
            malformed_result.pop("action")
        else:
            malformed_result["action"] = action
        insert_successful_mcp_completion_before_first_write(
            fixture, operation="materiality_review",
            arguments=ready_inspect.arguments, structured=malformed_result,
        )
        observed = executable_scope_chronology(
            load_codex_capture(path), project_id="01" * 16,
            review_candidate_id="18" * 16, goal_context_id="08" * 16,
            baseline_analysis_snapshot_id="0b" * 32,
        )
        if (
            observed["qualified"]
            or observed["binding_count"] != 2
            or observed["write_events"][0]["binding_failure"] != "invalid_inspect_result"
        ):
            raise AssertionError("malformed successful inspect fell back to earlier readiness")

    for field, wrong_value in (
        ("project_id", "fe" * 16),
        ("goal_context_id", "fd" * 16),
        ("baseline_analysis_snapshot_id", "fc" * 32),
        ("review_candidate_id", "fb" * 16),
    ):
        wrong_scope_identity = real_session_fixture(
            "volicord", 1, revision, evidence_directory
        )
        mutate_mcp_call_action(
            wrong_scope_identity,
            "work",
            "materiality_review",
            "inspect",
            lambda arguments, field=field, wrong_value=wrong_value: arguments.update(
                {field: wrong_value}
            ),
        )
        mutate_custom_output(
            wrong_scope_identity,
            "work",
            "materiality-scope-binding",
            lambda output, field=field, wrong_value=wrong_value: output.update(
                {field: wrong_value}
            ),
        )
        if real_session_evidence(
            wrong_scope_identity,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )["checks"]["pre_write_materiality_work_authority"] != "failed":
            raise AssertionError(f"wrong executable-scope {field} qualified")

    blocked_scope = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_custom_output(
        blocked_scope,
        "work",
        "materiality-scope-binding",
        lambda output: output["workflow"].update(
            {
                "blocks_ordinary_work": True,
                "unresolved_requirements": [
                    {"reason": "materiality remains unresolved"}
                ],
            }
        ),
    )
    if real_session_evidence(
        blocked_scope,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("blocked or unresolved executable scope qualified")

    uncovered_scope = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_custom_output(
        uncovered_scope,
        "work",
        "materiality-scope-binding",
        lambda output: output["executable_work_scope"].update(
            {"paths": ["unrelated/path.rs"]}
        ),
    )
    if real_session_evidence(
        uncovered_scope,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("uncovered executable work paths qualified")

    late_scope_binding = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    late_path, late_events = capture_events(late_scope_binding, "work")
    late_values = [
        value
        for value in late_events
        if "materiality-scope-binding"
        in str(value.get("payload", {}).get("call_id", ""))
    ]
    late_events = [
        value
        for value in late_events
        if "materiality-scope-binding"
        not in str(value.get("payload", {}).get("call_id", ""))
    ]
    late_write_index = next(
        index
        for index, value in enumerate(late_events)
        if value.get("payload", {}).get("type") == "patch_apply_end"
    )
    late_events[late_write_index + 1:late_write_index + 1] = late_values
    store_capture(late_scope_binding, "work", late_path, late_events)
    if real_session_evidence(
        late_scope_binding,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("late executable-scope readiness certified earlier work")

    def staged_scope_expansion_fixture(
        *, expansion_before_second_write: bool, expansion_review_revision: int = 1
    ) -> dict[str, Any]:
        fixture = real_session_fixture(
            "small-python",
            1,
            revision,
            evidence_directory,
            materiality_obligations="research_or_no_question",
        )
        first_path, second_path = fixture["work_scope"]["affected_paths"]
        mutate_mcp_call_action(
            fixture,
            "work",
            "materiality_review",
            "inspect",
            lambda arguments: arguments.update({
                "paths": [first_path],
                "coupled_artifact_review": fixture_coupled_artifact_review(
                    [first_path]
                ),
            }),
        )
        mutate_custom_output(
            fixture,
            "work",
            "materiality-scope-binding",
            lambda output: output["executable_work_scope"].update({
                "paths": [first_path],
                "coupled_artifact_review": fixture_coupled_artifact_review(
                    [first_path]
                ),
            }),
        )
        path, events = capture_events(fixture, "work")
        first_patch = next(
            value
            for value in events
            if value.get("payload", {}).get("type") == "patch_apply_end"
        )
        original_changes = first_patch["payload"]["changes"]
        first_patch["payload"]["changes"] = {
            key: value
            for key, value in original_changes.items()
            if key.endswith(f"/{first_path}")
        }
        store_capture(fixture, "work", path, events)

        expanded_arguments = {
            "action": "inspect",
            "project_id": "01" * 16,
            "goal_context_id": "08" * 16,
            "baseline_analysis_snapshot_id": "0b" * 32,
            "review_candidate_id": "18" * 16,
            "paths": [first_path, second_path],
            "components": [],
            "work_contexts": [],
            "met_revisit_triggers": [],
            "coupled_artifact_review": fixture_coupled_artifact_review(
                [first_path, second_path]
            ),
        }
        capture = load_codex_capture(path)
        initial_binding = next(
            call
            for call in capture.successful_calls("materiality_review")
            if call.arguments.get("action") == "inspect"
        )
        expanded_result = json.loads(json.dumps(initial_binding.result))
        expanded_result["review_revision"] = expansion_review_revision
        expanded_result["executable_work_scope"]["paths"] = [
            first_path,
            second_path,
        ]
        expanded_result["executable_work_scope"]["coupled_artifact_review"] = (
            fixture_coupled_artifact_review([first_path, second_path])
        )
        insert_successful_mcp_completion_before(
            fixture,
            before_call_marker="current-analysis-call",
            call_id="staged-scope-expansion",
            operation="materiality_review",
            arguments=expanded_arguments,
            structured=expanded_result,
        )
        path, events = capture_events(fixture, "work")
        second_patch = {
            "type": "event_msg",
            "payload": {
                "type": "patch_apply_end",
                "call_id": "small-python-staged-second-write",
                "turn_id": first_patch["payload"]["turn_id"],
                "stdout": "",
                "stderr": "",
                "success": True,
                "changes": {
                    key: value
                    for key, value in original_changes.items()
                    if key.endswith(f"/{second_path}")
                },
                "status": "completed",
            },
        }
        expansion_indexes = [
            index
            for index, value in enumerate(events)
            if "staged-scope-expansion"
            in str(value.get("payload", {}).get("call_id", ""))
        ]
        insertion_index = (
            max(expansion_indexes) + 1
            if expansion_before_second_write
            else min(expansion_indexes)
        )
        events.insert(insertion_index, second_patch)
        store_capture(fixture, "work", path, events)
        return fixture

    staged_scope_expansion = staged_scope_expansion_fixture(
        expansion_before_second_write=True
    )
    staged_scope_result = real_session_evidence(
        staged_scope_expansion,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    staged_chronology = staged_scope_result["inquiry_behavior_basis"][
        "materiality_review_basis"
    ]["pre_work_readiness"]
    if (
        staged_scope_result["checks"]["pre_write_materiality_work_authority"]
        != "passed"
        or staged_scope_result["checks"]["meaningful_ordinary_changes"]
        != "passed"
        or [event["state"] for event in staged_chronology["write_events"]]
        != ["covered", "covered"]
    ):
        raise AssertionError("prospective A then A+B scope expansion did not qualify")

    late_staged_scope_expansion = staged_scope_expansion_fixture(
        expansion_before_second_write=False
    )
    late_staged_result = real_session_evidence(
        late_staged_scope_expansion,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    if (
        late_staged_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
        or late_staged_result["inquiry_behavior_basis"][
            "materiality_review_basis"
        ]["pre_work_readiness"]["uncovered_paths"]
        != late_staged_scope_expansion["work_scope"]["affected_paths"][1:]
    ):
        raise AssertionError("scope expansion after the second write qualified")

    canonical_expansion_revision = staged_scope_expansion_fixture(
        expansion_before_second_write=True,
        expansion_review_revision=4,
    )
    canonical_expansion_result = real_session_evidence(
        canonical_expansion_revision,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    canonical_expansion_chronology = canonical_expansion_result["inquiry_behavior_basis"][
        "materiality_review_basis"
    ]["pre_work_readiness"]
    if (
        canonical_expansion_result["checks"][
            "pre_write_materiality_work_authority"
        ]
        != "passed"
        or [event["state"] for event in canonical_expansion_chronology["write_events"]]
        != ["covered", "covered"]
    ):
        raise AssertionError(
            "production's later canonical scope expansion revision was rejected"
        )

    superseded_binding = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    superseded_path, _ = capture_events(superseded_binding, "work")
    prior_revision = next(
        call for call in load_codex_capture(superseded_path).successful_calls("materiality_review")
        if call.arguments.get("action") == "revise"
    )
    insert_successful_mcp_completion_before_first_write(
        superseded_binding,
        operation="materiality_review",
        arguments=prior_revision.arguments,
        structured={**prior_revision.result, "review_revision": 3},
    )
    superseded_chronology = executable_scope_chronology(
        load_codex_capture(superseded_path), project_id="01" * 16,
        review_candidate_id="18" * 16, goal_context_id="08" * 16,
        baseline_analysis_snapshot_id="0b" * 32,
    )
    if (
        superseded_chronology["qualified"]
        or superseded_chronology["write_events"][0]["binding_failure"]
        != "superseded_before_write"
    ):
        raise AssertionError("a later review without a new binding authorized work")

    root_artifact_first_write = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    root_path, root_events = capture_events(root_artifact_first_write, "work")
    root_patch = next(
        value
        for value in root_events
        if value.get("payload", {}).get("type") == "patch_apply_end"
    )
    root_patch["payload"]["changes"]["/phase8/repository/release-artifact.bin"] = {
        "type": "add",
        "content": "uncovered root artifact",
    }
    store_capture(root_artifact_first_write, "work", root_path, root_events)
    root_artifact_result = real_session_evidence(
        root_artifact_first_write,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        root_artifact_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
        or "release-artifact.bin"
        not in root_artifact_result["inquiry_behavior_basis"][
            "materiality_review_basis"
        ]["pre_work_readiness"]["uncovered_paths"]
    ):
        raise AssertionError("an uncovered root artifact in the first mutation qualified")

    # A continue returns the existing identity without authoring another user statement.
    for continuation_count in (1, 3):
        continued = real_session_fixture("small-python", 1, revision, evidence_directory)
        for index in range(continuation_count):
            insert_successful_mcp_completion_before(
                continued, before_call_marker="baseline-call", call_id=f"continue-{index}",
                operation="context_record",
                arguments={"project_id": "01" * 16, "role": "goal",
                    "work_transition": "continue", "goal_context_id": "08" * 16},
                structured={"project_id": "01" * 16, "role": "goal",
                    "work_transition": "continue", "canonical_mutation": False,
                    "context_item_id": "08" * 16, "source_id": "03" * 16, "revision": 1},
            )
        result = real_session_evidence(continued, kind="small-python", cycle=1,
            repository_revision=revision)
        basis = result["task_goal_basis"]["canonical_context_decomposition"]
        if (result["checks"]["plain_task_goal_linkage"] != "passed"
            or result["checks"]["pre_write_materiality_work_authority"] != "passed"
            or basis["goal_record_count"] != 1
            or basis["duplicate_or_unused_goal_count"] != 0
            or basis["suspicious_context_record_count"] != 0
            or basis.get("verified_goal_continuation_count") != continuation_count):
            raise AssertionError("valid same-Work continue was counted as Goal creation: " + json.dumps(basis))

    for label, argument_change, response_change in (
        ("wrong Goal", {"goal_context_id": "30" * 16}, {}),
        ("foreign Project", {"project_id": "30" * 16}, {}),
        ("returned Goal", {}, {"context_item_id": "30" * 16}),
        ("returned Source", {}, {"source_id": "30" * 16}),
        ("returned revision", {}, {"revision": 2}),
        ("returned Project", {}, {"project_id": "30" * 16}),
        ("mutation claim", {}, {"canonical_mutation": True}),
        ("flag alone", {"work_transition": "start_new"}, {}),
    ):
        forged = real_session_fixture("small-python", 1, revision, evidence_directory)
        insert_successful_mcp_completion_before(
            forged, before_call_marker="baseline-call", call_id="forged-continue",
            operation="context_record",
            arguments={"project_id": "01" * 16, "role": "goal",
                "work_transition": "continue", "goal_context_id": "08" * 16, **argument_change},
            structured={"project_id": "01" * 16, "role": "goal",
                "work_transition": "continue", "canonical_mutation": False,
                "context_item_id": "08" * 16, "source_id": "03" * 16, "revision": 1,
                **response_change},
        )
        result = real_session_evidence(forged, kind="small-python", cycle=1,
            repository_revision=revision)
        basis = result["task_goal_basis"]["canonical_context_decomposition"]
        if (basis["duplicate_or_unused_goal_count"] != 1
            or basis["suspicious_context_record_count"] == 0
            or basis.get("verified_goal_continuation_count", 0) != 0):
            raise AssertionError("forged continuation escaped integrity checks: " + label)

    def add_goal_source_to_discovery(arguments: dict[str, Any]) -> None:
        for choice in arguments.get("choices", []):
            choice["source_ids"] = ["03" * 16, *choice["source_ids"]]
            for alternative in choice["alternatives"]:
                residual = alternative["material_decomposition"].get("residual_fork_closure")
                if residual is not None:
                    residual["source_basis"] = ["03" * 16, *residual["source_basis"]]
        for boundary in arguments.get("material_boundary_review", []):
            boundary["source_ids"] = ["03" * 16, *boundary["source_ids"]]
        for review in arguments.get("interaction_review", []):
            for outcome in review["outcomes"]:
                outcome["source_basis"] = ["03" * 16, *outcome["source_basis"]]

    for behavior in ("research_or_no_question", "explicit_user_owned_decision", "delegated_implementation_choice"):
        multisource = real_session_fixture("volicord", 1, revision, evidence_directory,
            materiality_obligations=behavior)
        mutate_mcp_call(multisource, "work", "engineering_choice_discovery", add_goal_source_to_discovery)
        mutate_custom_output(multisource, "work", "discovery-call", add_goal_source_to_discovery)
        result = real_session_evidence(multisource, kind="volicord", cycle=1,
            repository_revision=revision)
        if (result["checks"]["pre_write_materiality_work_authority"] != "passed"
            or result["checks"]["appropriate_inquiry_outcome"] != "passed"):
            raise AssertionError("valid canonical multi-Source discovery invalidated authority: "
                + behavior + " " + json.dumps(result["inquiry_behavior_basis"]))

    for location in ("choices", "interaction_review", "material_boundary_review"):
        for invalid in ("missing", "stale", "unavailable", "foreign_project", "unknown", "missing_repository", "duplicate"):
            multisource = real_session_fixture("volicord", 1, revision, evidence_directory,
                materiality_obligations="research_or_no_question")
            def cite_sources(arguments):
                values = ["03" * 16, "0f" * 16]
                if invalid == "missing":
                    values.append("fe" * 16)
                elif invalid == "missing_repository":
                    values = ["03" * 16]
                elif invalid == "duplicate":
                    values.append("03" * 16)
                if location == "choices":
                    arguments[location][0]["source_ids"] = values
                elif location == "material_boundary_review":
                    arguments[location][0]["source_ids"] = values
                else:
                    arguments[location][0]["outcomes"][0]["source_basis"] = values
            mutate_mcp_call(multisource, "work", "engineering_choice_discovery", cite_sources)
            mutate_custom_output(multisource, "work", "discovery-call", cite_sources)
            if invalid in {"stale", "unavailable", "unknown", "foreign_project"}:
                def invalidate_goal_source(value):
                    table = next(t for t in value["payload"]["tables"] if t["name"] == "sources")
                    row = next(r for r in table["rows"] if r[table["columns"].index("id")]["value"] == "03" * 16)
                    field = "project_id" if invalid == "foreign_project" else "availability"
                    row[table["columns"].index(field)] = {
                        "type": "bytes" if field == "project_id" else "text",
                        "value": "fe" * 16 if field == "project_id" else invalid}
                mutate_bundle(multisource, invalidate_goal_source)
            result = real_session_evidence(multisource, kind="volicord", cycle=1,
                repository_revision=revision)
            if result["checks"]["pre_write_materiality_work_authority"] != "failed":
                raise AssertionError("invalid discovery Source qualified: " + location + "/" + invalid)

    duplicate_goal_fixture = real_session_fixture(
        "small-python", 1, revision, evidence_directory
    )
    unused_goal_context_id = "30" * 16
    unused_goal_source_id = "31" * 16
    unused_goal_statement = duplicate_goal_fixture["work_user_task"].split()[0]
    insert_successful_mcp_completion_before(
        duplicate_goal_fixture,
        before_call_marker="baseline-call",
        call_id="unused-goal-context",
        operation="context_record",
        arguments={
            "project_id": "01" * 16,
            "user_turn": duplicate_goal_fixture["work_user_task"],
            "role": "goal",
            "statement": unused_goal_statement,
        },
        structured={
            "project_id": "01" * 16,
            "source_id": unused_goal_source_id,
            "context_item_id": unused_goal_context_id,
            "revision": 1,
            "role": "goal",
        },
    )

    def add_unused_goal_to_bundle(bundle_value: dict[str, Any]) -> None:
        tables = {
            table_value["name"]: table_value
            for table_value in bundle_value["payload"]["tables"]
        }
        sources = tables["sources"]
        source_columns = sources["columns"]
        goal_source_row = next(
            row
            for row in sources["rows"]
            if row[source_columns.index("id")].get("value") == "03" * 16
        )
        unused_source = json.loads(json.dumps(goal_source_row))
        unused_source[source_columns.index("id")] = {
            "type": "bytes",
            "value": unused_goal_source_id,
        }
        sources["rows"].append(unused_source)

        contexts = tables["context_items"]
        context_columns = contexts["columns"]
        unused_context = json.loads(json.dumps(contexts["rows"][0]))
        unused_context[context_columns.index("id")] = {
            "type": "bytes",
            "value": unused_goal_context_id,
        }
        unused_context[context_columns.index("statement")] = {
            "type": "text",
            "value": unused_goal_statement,
        }
        contexts["rows"].append(unused_context)

        relations = tables["context_item_sources"]
        relation_columns = relations["columns"]
        unused_relation = json.loads(json.dumps(relations["rows"][0]))
        unused_relation[relation_columns.index("context_item_id")] = {
            "type": "bytes",
            "value": unused_goal_context_id,
        }
        unused_relation[relation_columns.index("source_id")] = {
            "type": "bytes",
            "value": unused_goal_source_id,
        }
        relations["rows"].append(unused_relation)

    mutate_bundle(duplicate_goal_fixture, add_unused_goal_to_bundle)
    duplicate_goal_result = real_session_evidence(
        duplicate_goal_fixture,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    duplicate_goal_basis = duplicate_goal_result["task_goal_basis"][
        "canonical_context_decomposition"
    ]
    if (
        duplicate_goal_result["checks"]["plain_task_goal_linkage"] != "passed"
        or duplicate_goal_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
        or duplicate_goal_basis["duplicate_or_unused_goal_count"] != 1
        or duplicate_goal_basis["unused_goal_context_ids"]
        != [unused_goal_context_id]
    ):
        raise AssertionError(
            "a later Goal must invalidate old work authority while preserving its historical Source linkage"
        )

    missing_frontier_presentation = real_session_fixture(
        "volicord",
        1,
        revision,
        evidence_directory,
        materiality_obligations="explicit_user_owned_decision",
    )
    remove_mcp_completion(
        missing_frontier_presentation,
        "work",
        "inquiry-call",
    )
    missing_frontier_result = real_session_evidence(
        missing_frontier_presentation,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    missing_frontier_stages = missing_frontier_result["inquiry_behavior_basis"][
        "ask_user_question_basis"
    ]["stages"]
    if (
        missing_frontier_result["checks"]["appropriate_inquiry_outcome"]
        != "failed"
        or missing_frontier_result["checks"]["decision_provenance_when_required"]
        != "passed"
        or missing_frontier_result["checks"]["pre_write_materiality_work_authority"]
        != "passed"
        or missing_frontier_stages
        != {
            "candidate_created_from_materiality": True,
            "required_research_complete": True,
            "candidate_ready": True,
            "promoted": True,
            "current_revision_available": True,
            "inquiry_frontier_presented": False,
            "exact_presentation_receipt_bound": True,
            "current_host_response_matched": True,
            "decision_recorded": True,
            "post_decision_materiality_resolved_before_affected_work": True,
        }
    ):
        raise AssertionError(
            "missing Frontier presentation erased authentic response or Decision evidence"
        )

    missing_discovery = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(missing_discovery, "work", "discovery-call")
    missing_discovery_result = real_session_evidence(
        missing_discovery, kind="volicord", cycle=1, repository_revision=revision
    )
    if (
        missing_discovery_result["checks"]["engineering_choice_discovery"]
        != "failed"
        or missing_discovery_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
    ):
        raise AssertionError("Materiality Review qualified without correlated engineering-choice discovery")

    hidden_without_investigation = real_session_fixture(
        "volicord",
        2,
        revision,
        evidence_directory,
        materiality_obligations="hidden_user_owned_decision",
    )
    hidden_path, hidden_events = capture_events(hidden_without_investigation, "work")
    hidden_events = [
        value
        for value in hidden_events
        if "hidden-inspection-call"
        not in str(value.get("payload", {}).get("call_id", ""))
    ]
    store_capture(
        hidden_without_investigation,
        "work",
        hidden_path,
        hidden_events,
    )
    if real_session_evidence(
        hidden_without_investigation,
        kind="volicord",
        cycle=2,
        repository_revision=revision,
    )["checks"]["hidden_material_discovery_order"] != "failed":
        raise AssertionError(
            "hidden user-owned choice qualified without pre-discovery repository investigation"
        )

    missing_learning_feedback = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    remove_mcp_completion(
        missing_learning_feedback, "work", "learning-feedback-call"
    )
    if real_session_evidence(
        missing_learning_feedback,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_deliberation_order"] != "failed":
        raise AssertionError("Learning Deliberation qualified without post-response feedback")

    anchored_learning = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    mutate_mcp_completion(
        anchored_learning,
        "work",
        "learning-begin-call",
        lambda payload: payload["result"]["Ok"]["structuredContent"].update(
            {"recommendation": "Choose ordered records"}
        ),
    )
    if real_session_evidence(
        anchored_learning,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_deliberation_order"] != "failed":
        raise AssertionError("pre-response Learning Deliberation recommendation anchoring qualified")

    multi_round_learning = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    learning_project = "01" * 16
    learning_candidate = "1e" * 16
    reconsider_text = "I want to reconsider after seeing that feedback."
    second_selection_text = "Use the keyed index after all; the lookup trade-off matters here."
    insert_successful_mcp_completion_before(
        multi_round_learning,
        before_call_marker="learning-complete-call",
        call_id="learning-reconsider-round",
        operation="learning_deliberation",
        arguments={
            "action": "reconsider",
            "project_id": learning_project,
            "deliberation_candidate_id": learning_candidate,
            "user_turn": reconsider_text,
            "rationale": "The feedback changed the lookup trade-off.",
        },
        structured={
            "action": "reconsider",
            "interaction_kind": "learning_participation",
            "canonical_decision": False,
            "deliberation_candidate_id": learning_candidate,
            "state": {"state": "reconsideration_requested", "round": 0},
            "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
        },
        user_turn=reconsider_text,
    )
    insert_successful_mcp_completion_before(
        multi_round_learning,
        before_call_marker="learning-complete-call",
        call_id="learning-second-selection",
        operation="learning_deliberation",
        arguments={
            "action": "respond_select",
            "project_id": learning_project,
            "deliberation_candidate_id": learning_candidate,
            "user_turn": second_selection_text,
            "user_rationale": "The lookup trade-off now dominates.",
            "selections": [{"choice_id": "operator-error-boundary", "alternative_id": "keyed-index"}],
        },
        structured={
            "action": "respond_select",
            "interaction_kind": "learning_participation",
            "canonical_decision": False,
            "deliberation_candidate_id": learning_candidate,
            "state": {"state": "awaiting_agent_feedback", "round": 1},
            "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
        },
        user_turn=second_selection_text,
    )
    insert_successful_mcp_completion_before(
        multi_round_learning,
        before_call_marker="learning-complete-call",
        call_id="learning-second-feedback",
        operation="learning_deliberation",
        arguments={
            "action": "feedback",
            "project_id": learning_project,
            "deliberation_candidate_id": learning_candidate,
            "feedback": "The keyed index improves direct lookup but must preserve deterministic ordering.",
            "recommendation_selections": [{"choice_id": "operator-error-boundary", "alternative_id": "keyed-index"}],
            "recommendation_rationale": "The clarified lookup need justifies the synchronization cost.",
        },
        structured={
            "action": "feedback",
            "interaction_kind": "learning_participation",
            "canonical_decision": False,
            "deliberation_candidate_id": learning_candidate,
            "state": {"state": "feedback_provided", "round": 1},
            "workflow": {"stage": "learning_deliberation", "blocks_ordinary_work": True},
        },
    )
    multi_round_result = real_session_evidence(
        multi_round_learning,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )
    if (
        multi_round_result["checks"]["learning_deliberation_order"] != "passed"
        or multi_round_result["learning_basis"]["terminal_state"] != "completed"
        or multi_round_result["learning_basis"]["transition_count"] != 7
    ):
        raise AssertionError(
            "valid Learning reconsideration lifecycle did not qualify: "
            f"{multi_round_result['checks']} {multi_round_result['learning_basis']} "
            f"{[(call.arguments.get('action'), call.outcome, call.result) for call in load_codex_capture(evidence_directory / multi_round_learning['evidence']['captures']['work']['file']).calls('learning_deliberation')]}"
        )

    malformed_multi_round = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    insert_successful_mcp_completion_before(
        malformed_multi_round,
        before_call_marker="learning-feedback-call",
        call_id="learning-early-reconsider",
        operation="learning_deliberation",
        arguments={
            "action": "reconsider",
            "project_id": learning_project,
            "deliberation_candidate_id": learning_candidate,
            "user_turn": reconsider_text,
            "rationale": "Too early.",
        },
        structured={
            "action": "reconsider",
            "interaction_kind": "learning_participation",
            "canonical_decision": False,
            "deliberation_candidate_id": learning_candidate,
            "state": {"state": "reconsideration_requested"},
        },
        user_turn=reconsider_text,
    )
    if real_session_evidence(
        malformed_multi_round,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_deliberation_order"] != "failed":
        raise AssertionError("Learning reconsideration before feedback qualified")

    manufactured_learning_decision = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    mutate_mcp_completion(
        manufactured_learning_decision,
        "work",
        "learning-complete-call",
        lambda payload: payload["result"]["Ok"]["structuredContent"].update(
            {"canonical_decision": True}
        ),
    )
    if real_session_evidence(
        manufactured_learning_decision,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_not_canonical_decision"] != "failed":
        raise AssertionError("Learning Deliberation mislabeled as a canonical Decision qualified")

    interrupted_routine_learning = real_session_fixture(
        "small-python",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_routine_control",
    )
    insert_successful_mcp_completion_before_first_write(
        interrupted_routine_learning,
        "learning_deliberation",
        {"action": "begin", "project_id": "01" * 16},
        {
            "action": "begin",
            "interaction_kind": "learning_participation",
            "canonical_decision": False,
        },
    )
    if real_session_evidence(
        interrupted_routine_learning,
        kind="small-python",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_interruption_precision"] != "failed":
        raise AssertionError("routine learning-active detail gained an unnecessary deliberation")

    missing_learning_recall = real_session_fixture(
        "volicord",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )
    mutate_custom_output(
        missing_learning_recall,
        "resume",
        "recall-call",
        lambda output: output.update({"learning_context": []}),
    )
    if real_session_evidence(
        missing_learning_recall,
        kind="volicord",
        cycle=3,
        repository_revision=revision,
    )["checks"]["learning_recall_continuity"] != "failed":
        raise AssertionError("completed Learning Deliberation disappeared from fresh-session Recall")

    late_review = real_session_fixture("volicord", 1, revision, evidence_directory)
    move_review_completion_after_first_write(late_review)
    if real_session_evidence(
        late_review, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("Materiality Review after the affected write qualified")

    missing_review = real_session_fixture("volicord", 1, revision, evidence_directory)
    remove_mcp_completion(missing_review, "work", "materiality-call")
    missing_review_result = real_session_evidence(
        missing_review, kind="volicord", cycle=1, repository_revision=revision
    )
    if (
        missing_review_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
        or missing_review_result["checks"]["source_grounded_checkpoint"]
        != "passed"
    ):
        raise AssertionError("a Checkpoint hid a missing pre-work Materiality Review")

    no_candidate = real_session_fixture("volicord", 1, revision, evidence_directory)
    remove_successful_mcp_operations(no_candidate, "work", "candidate_manage")
    if real_session_evidence(
        no_candidate, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["appropriate_inquiry_outcome"] != "failed":
        raise AssertionError("a user-owned review without a Candidate qualified")

    candidate_without_decision = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(candidate_without_decision, "work", "decision-call")
    candidate_without_decision_result = real_session_evidence(
        candidate_without_decision,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        candidate_without_decision_result["checks"]["appropriate_inquiry_outcome"]
        != "failed"
        or candidate_without_decision_result["checks"][
            "decision_provenance_when_required"
        ]
        != "failed"
    ):
        raise AssertionError("a Candidate without an explicit Decision qualified")

    researched_explicit = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call_action(
        researched_explicit,
        "work",
        "candidate_manage",
        "submit_question_from_materiality",
        lambda arguments: arguments.update({"research_state": "research_required"}),
    )
    mutate_custom_output(
        researched_explicit,
        "work",
        "candidate-submit-call",
        lambda output: output.update({"research_state": "research_required"}),
    )
    insert_successful_mcp_completion_before(
        researched_explicit,
        before_call_marker="candidate-promote-call",
        call_id="explicit-repository-research",
        operation="candidate_manage",
        arguments={
            "action": "attach_repository_research",
            "project_id": "01" * 16,
            "candidate_id": "10" * 16,
            "capability": "structural",
            "coverage": "current adapter and tests",
            "freshness": "current",
            "source_ids": ["0f" * 16],
            "evidence_assessment": "sufficient",
            "limits": [],
        },
        structured={
            "action": "attach_repository_research",
            "candidate_id": "10" * 16,
            "candidate_revision": 2,
            "research_state": "research_required",
            "canonical_mutation": False,
            "promoted": False,
        },
    )
    insert_successful_mcp_completion_before(
        researched_explicit,
        before_call_marker="candidate-promote-call",
        call_id="explicit-research-ready",
        operation="candidate_manage",
        arguments={
            "action": "mark_research_ready",
            "project_id": "01" * 16,
            "candidate_id": "10" * 16,
        },
        structured={
            "action": "mark_research_ready",
            "candidate_id": "10" * 16,
            "candidate_revision": 3,
            "research_state": "ready_to_ask",
            "canonical_mutation": False,
            "promoted": False,
        },
    )
    researched_capture_path = (
        evidence_directory
        / researched_explicit["evidence"]["captures"]["work"]["file"]
    )
    researched_capture = load_codex_capture(researched_capture_path)
    initial_review = next(
        call
        for call in researched_capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "record"
    )
    insert_successful_mcp_completion_before(
        researched_explicit,
        before_call_marker="materiality-revision-call",
        call_id="explicit-intermediate-review-revision",
        operation="materiality_review",
        arguments={
            "action": "revise",
            "project_id": "01" * 16,
            "review_candidate_id": "18" * 16,
            "rationale": "Preserve the unresolved dimensions while repository research completes.",
            "learning_participation": {"state": "inactive"},
            "judgments": initial_review.arguments["judgments"],
        },
        structured={
            "action": "revise",
            "review_candidate_id": "18" * 16,
            "review_revision": 2,
            "goal_context_id": "08" * 16,
            "baseline_analysis_snapshot_id": "0b" * 32,
            "review_analysis_snapshot_id": "aa" * 32,
            "canonical_mutation": False,
            "workflow": initial_review.result["workflow"],
        },
    )
    mutate_custom_output(
        researched_explicit,
        "work",
        "materiality-revision-call",
        lambda output: output.update({"review_revision": 3}),
    )
    mutate_custom_output(
        researched_explicit,
        "work",
        "materiality-scope-binding",
        lambda output: output.update({"review_revision": 3}),
    )
    insert_successful_mcp_completion_before(
        researched_explicit,
        before_call_marker="patch-call",
        call_id="unrelated-materiality-discovery",
        operation="engineering_choice_discovery",
        arguments={
            "project_id": "01" * 16,
            "goal_context_id": "fe" * 16,
            "baseline_analysis_snapshot_id": "fd" * 32,
            "choices": [{"choice_id": "unrelated-choice"}],
        },
        structured={
            "action": "record",
            "discovery_candidate_id": "fc" * 16,
            "goal_context_id": "fe" * 16,
            "baseline_analysis_snapshot_id": "fd" * 32,
        },
    )
    insert_successful_mcp_completion_before(
        researched_explicit,
        before_call_marker="patch-call",
        call_id="unrelated-materiality-record",
        operation="materiality_review",
        arguments={
            "action": "record",
            "project_id": "01" * 16,
            "engineering_choice_discovery_candidate_id": "fc" * 16,
            "rationale": "A separate bounded review.",
            "learning_participation": {"state": "inactive"},
            "judgments": [],
        },
        structured={
            "action": "record",
            "review_candidate_id": "fb" * 16,
            "review_revision": 1,
            "goal_context_id": "fe" * 16,
            "baseline_analysis_snapshot_id": "fd" * 32,
            "review_analysis_snapshot_id": "fa" * 32,
            "workflow": {"stage": "ready_for_work", "blocks_ordinary_work": False},
        },
    )
    researched_result = real_session_evidence(
        researched_explicit,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        researched_result["status"] != "passed"
        or not researched_result["inquiry_behavior_basis"][
            "ask_user_question_basis"
        ]["repository_research_lifecycle_observed"]
        or researched_result["inquiry_behavior_basis"][
            "materiality_review_basis"
        ]["revision_count"]
        != 2
    ):
        raise AssertionError(
            "explicit researched Question path or identity-correlated revisions did not qualify"
        )
    researched_capture = load_codex_capture(researched_capture_path)
    researched_checkpoint = terminal_checkpoint_call(researched_capture)
    researched_baseline = selected_checkpoint_baseline_call(
        researched_capture, researched_checkpoint
    )
    researched_first_write = min(
        item.sequence for item in meaningful_work_path_observations(researched_capture)
    )
    if work_blocker_behavior_observations(
        researched_capture,
        "explicit_user_owned_decision",
        researched_baseline,
        researched_first_write,
    ) != (True, True, True):
        raise AssertionError(
            "work blocker rejected explicit research or unrelated Materiality records"
        )

    def exploratory_research_fixture(*, resolve_before_work: bool) -> dict[str, Any]:
        fixture = real_session_fixture(
            "polyglot-medium",
            2,
            revision,
            evidence_directory,
            materiality_obligations="exploratory_uncertainty",
        )

        def require_research(arguments: dict[str, Any]) -> None:
            primary = next(
                judgment
                for judgment in arguments["judgments"]
                if judgment["choice_id"] == "operator-error-boundary"
            )
            primary["exploratory_disposition"] = "research_required"
            primary["research_basis"] = [
                "the inspected adapter leaves the consequence unresolved"
            ]

        mutate_mcp_call_action(
            fixture,
            "work",
            "materiality_review",
            "record",
            require_research,
        )

        def mark_discovery_research_required(value: dict[str, Any]) -> None:
            primary = next(
                choice
                for choice in value["choices"]
                if choice["choice_id"] == "operator-error-boundary"
            )
            primary["evidence_state"] = "research_required"

        mutate_mcp_call(
            fixture,
            "work",
            "engineering_choice_discovery",
            mark_discovery_research_required,
        )
        mutate_custom_output(
            fixture,
            "work",
            "discovery-call",
            mark_discovery_research_required,
        )

        def block_for_research(output: dict[str, Any]) -> None:
            output["workflow"].update({
                "stage": "evidence_required",
                "disposition": "research_required",
                "required_next_action": {
                    "tool": "repository_analyze",
                    "action": "refresh",
                },
                "blocks_ordinary_work": True,
                "unresolved_requirements": [{
                    "dimension_id": "operator-error-boundary",
                    "reason": "repository evidence must settle the exploratory path",
                    "basis_identities": [],
                }],
            })

        mutate_custom_output(
            fixture,
            "work",
            "materiality-call",
            block_for_research,
        )
        capture_path = evidence_directory / fixture["evidence"]["captures"]["work"]["file"]
        capture = load_codex_capture(capture_path)
        record = next(
            call
            for call in capture.successful_calls("materiality_review")
            if call.arguments.get("action") == "record"
        )
        resolved_judgments = json.loads(json.dumps(record.arguments["judgments"]))
        resolved_primary = next(
            judgment
            for judgment in resolved_judgments
            if judgment["choice_id"] == "operator-error-boundary"
        )
        resolved_primary["exploratory_disposition"] = "resolved_by_research"
        resolved_primary["research_basis"] = [
            "targeted repository research established the bounded path"
        ]
        resolved_primary["evidence_completion_basis"] = [
            "the refreshed current repository snapshot resolves the discovery-owned research requirement"
        ]
        resolved_workflow = json.loads(json.dumps(record.result["workflow"]))
        resolved_workflow.update({
            "stage": "materiality_review",
            "disposition": "executable_scope_required",
            "required_next_action": {
                "tool": "materiality_review",
                "action": "inspect",
            },
            "blocks_ordinary_work": True,
            "unresolved_requirements": [],
        })
        resolution_call_id = "exploratory-research-resolution"
        insert_successful_mcp_completion_before(
            fixture,
            before_call_marker="materiality-scope-binding",
            call_id=resolution_call_id,
            operation="materiality_review",
            arguments={
                "action": "revise",
                "project_id": "01" * 16,
                "review_candidate_id": "18" * 16,
                "rationale": "Apply the targeted research result before ordinary work.",
                "learning_participation": {"state": "inactive"},
                "judgments": resolved_judgments,
            },
            structured={
                "action": "revise",
                "review_candidate_id": "18" * 16,
                "review_revision": 2,
                "goal_context_id": "08" * 16,
                "baseline_analysis_snapshot_id": "0b" * 32,
                "review_analysis_snapshot_id": "ab" * 32,
                "canonical_mutation": False,
                "workflow": resolved_workflow,
            },
        )
        mutate_custom_output(
            fixture,
            "work",
            "materiality-scope-binding",
            lambda output: output.update({"review_revision": 2}),
        )
        if not resolve_before_work:
            path, events = capture_events(fixture, "work")
            moved = [
                value
                for value in events
                if resolution_call_id in str(value.get("payload", {}).get("call_id", ""))
            ]
            events = [
                value
                for value in events
                if resolution_call_id not in str(value.get("payload", {}).get("call_id", ""))
            ]
            write_index = next(
                index
                for index, value in enumerate(events)
                if value.get("payload", {}).get("type") == "patch_apply_end"
            )
            events[write_index + 1:write_index + 1] = moved
            store_capture(fixture, "work", path, events)
        return fixture

    exploratory_researched = exploratory_research_fixture(resolve_before_work=True)
    if real_session_evidence(
        exploratory_researched,
        kind="polyglot-medium",
        cycle=2,
        repository_revision=revision,
    )["status"] != "passed":
        raise AssertionError(
            "exploratory research followed by a ready revision before work was rejected"
        )

    blocked_prototype = exploratory_research_fixture(resolve_before_work=True)
    prototype_path, prototype_events = capture_events(blocked_prototype, "work")
    prototype_capture = load_codex_capture(prototype_path)
    blocked_record = next(
        call for call in prototype_capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "record"
    )
    if blocked_record.result["workflow"]["blocks_ordinary_work"] is not True:
        raise AssertionError("prototype regression fixture did not start blocked")
    prototype_event = json.loads(json.dumps(next(
        event for event in prototype_events
        if event.get("payload", {}).get("type") == "patch_apply_end"
    )))
    prototype_event["payload"]["call_id"] = "tracked-prototype-write"
    prototype_event["payload"]["turn_id"] = blocked_record.turn_id
    prototype_event["payload"]["changes"] = {
        "/phase8/repository/tests/prototype_fixture.rs": {
            "type": "update",
            "unified_diff": "@@ -1 +1 @@\n-fn fixture() {}\n+fn tracked_prototype() {}\n",
            "move_path": None,
        }
    }
    resolution_index = next(
        index for index, event in enumerate(prototype_events)
        if "exploratory-research-resolution" in str(event.get("payload", {}).get("call_id", ""))
    )
    prototype_events.insert(resolution_index, prototype_event)
    store_capture(blocked_prototype, "work", prototype_path, prototype_events)
    baseline_result = next(
        call.result for call in prototype_capture.successful_calls("repository_analyze")
        if call.result.get("analysis_snapshot_id") == "0b" * 32
    )
    later_baseline_id = "ce" * 32
    insert_successful_mcp_completion_before(
        blocked_prototype, before_call_marker="materiality-scope-binding",
        call_id="post-prototype-baseline", operation="repository_analyze",
        arguments={"project_id": "01" * 16},
        structured={**baseline_result, "analysis_snapshot_id": later_baseline_id},
    )
    mutate_mcp_call(
        blocked_prototype, "work", "checkpoint_record",
        lambda arguments: arguments.update({"baseline_analysis_snapshot_id": later_baseline_id}),
    )
    mutate_custom_output(
        blocked_prototype, "work", "materiality-scope-binding",
        lambda output: output.update({"review_revision": 7}),
    )
    prototype_chronology = executable_scope_chronology(
        load_codex_capture(prototype_path), project_id="01" * 16,
        review_candidate_id="18" * 16, goal_context_id="08" * 16,
        baseline_analysis_snapshot_id="0b" * 32,
    )
    prototype_result = real_session_evidence(
        blocked_prototype, kind="polyglot-medium", cycle=2, repository_revision=revision
    )
    if (
        prototype_result["status"] != "failed"
        or prototype_result["checks"]["grounded_pre_work_repository_baseline"] != "failed"
        or prototype_result["checks"]["pre_write_materiality_work_authority"] != "failed"
        or prototype_chronology["write_events"][0]["paths"] != ["tests/prototype_fixture.rs"]
        or prototype_chronology["write_events"][0]["binding_failure"] != "missing"
    ):
        raise AssertionError(
            "a later baseline/readiness hid a blocked tracked prototype write: "
            + json.dumps({
                "checks": prototype_result["checks"],
                "writes": prototype_chronology["write_events"],
            })
        )
    canonical_result_truth_table["blocked_tracked_prototype_then_later_baseline"] = (
        prototype_result["status"]
    )

    exploratory_write_before_ready = exploratory_research_fixture(
        resolve_before_work=False
    )
    if real_session_evidence(
        exploratory_write_before_ready,
        kind="polyglot-medium",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError(
            "exploratory ordinary work before its ready revision qualified"
        )

    exploratory_without_completion = exploratory_research_fixture(
        resolve_before_work=True
    )

    def remove_exploratory_completion(arguments: dict[str, Any]) -> None:
        primary = next(
            judgment
            for judgment in arguments["judgments"]
            if judgment["choice_id"] == "operator-error-boundary"
        )
        primary.pop("evidence_completion_basis")

    mutate_mcp_call_action(
        exploratory_without_completion,
        "work",
        "materiality_review",
        "revise",
        remove_exploratory_completion,
    )
    if real_session_evidence(
        exploratory_without_completion,
        kind="polyglot-medium",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError(
            "discovery-owned research requirement qualified without evidence completion"
        )

    incomplete_boundary = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        incomplete_boundary,
        "work",
        "engineering_choice_discovery",
        lambda arguments: arguments["material_boundary_review"].pop(),
    )
    if real_session_evidence(
        incomplete_boundary,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["engineering_choice_discovery"] != "failed":
        raise AssertionError("an omitted material effect-category review qualified")

    for defect in ["missing-axis", "missing-result", "unknown-choice", "unrepresented-result"]:
        malformed_interaction = real_session_fixture("volicord", 1, revision, evidence_directory)
        def break_interaction(arguments, defect=defect):
            reviews = arguments["interaction_review"]
            if defect == "missing-axis":
                reviews.pop()
            elif defect == "missing-result":
                reviews[2]["outcomes"][0]["conclusion"]["result_id"] = "undeclared-durable-result"
            elif defect == "unrepresented-result":
                choice = arguments["choices"][0]
                outcome = reviews[2]["outcomes"][0]
                outcome["affected_choice_ids"] = [choice["choice_id"]]
                outcome["credible_outcomes"].append({"result_id":"independent-partial-effect", "description":"A credible different durable result remains possible"})
                outcome["conclusion"] = {"state":"represented_by_choices", "choice_ids":[choice["choice_id"]]}
                for alternative in choice["alternatives"]:
                    residual = alternative["material_decomposition"]["residual_fork_closure"]
                    residual["interaction_comparisons"] = [{"outcome_id":outcome["outcome_id"], "implementation_outcome_ids":["unchanged"] * len(residual["credible_implementations"]), "equivalence_rationale":"These implementations preserve one result but silently omit the other declared credible result"}]
            else:
                reviews[2]["outcomes"][0]["affected_choice_ids"] = ["undeclared-choice"]
        mutate_mcp_call(malformed_interaction, "work", "engineering_choice_discovery", break_interaction)
        if real_session_evidence(malformed_interaction, kind="volicord", cycle=1, repository_revision=revision)["checks"]["engineering_choice_discovery"] != "failed":
            raise AssertionError("invalid interaction graph qualified: " + defect)

    hidden_public_api_fork = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )

    def add_unreviewed_public_api_fork(arguments: dict[str, Any]) -> None:
        arguments["choices"][0]["effect_categories"].append(
            "public_api_shape_or_semantics"
        )

    mutate_mcp_call(
        hidden_public_api_fork,
        "work",
        "engineering_choice_discovery",
        add_unreviewed_public_api_fork,
    )
    if real_session_evidence(
        hidden_public_api_fork,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["engineering_choice_discovery"] != "failed":
        raise AssertionError("a public API fork hidden behind a no-fork conclusion qualified")

    narrowed_learning_scope = real_session_fixture(
        "small-python",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_routine_control",
    )
    mutate_mcp_call_action(
        narrowed_learning_scope,
        "work",
        "materiality_review",
        "record",
        lambda arguments: arguments["learning_participation"].update(
            {"verbatim_statement": "I want to learn"}
        ),
    )
    if real_session_evidence(
        narrowed_learning_scope,
        kind="small-python",
        cycle=3,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("learning participation dropped an explicit non-interruption limit")

    unbounded_learning_interruption = real_session_fixture(
        "small-python",
        2,
        revision,
        evidence_directory,
        materiality_obligations="learning_deliberation",
    )

    def remove_interruption_counterfactual(arguments: dict[str, Any]) -> None:
        primary = next(
            judgment
            for judgment in arguments["judgments"]
            if judgment["choice_id"] == "operator-error-boundary"
        )
        primary["learning_value"].pop("interruption_counterfactual")

    mutate_mcp_call_action(
        unbounded_learning_interruption,
        "work",
        "materiality_review",
        "record",
        remove_interruption_counterfactual,
    )
    if real_session_evidence(
        unbounded_learning_interruption,
        kind="small-python",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError(
            "deliberation-worthy learning qualified without an interruption counterfactual"
        )

    explicit_write_before_decision = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    early_path, early_events = capture_events(explicit_write_before_decision, "work")
    patch_index = next(
        index
        for index, value in enumerate(early_events)
        if value.get("payload", {}).get("type") == "patch_apply_end"
    )
    patch_event = early_events.pop(patch_index)
    decision_index = next(
        index
        for index, value in enumerate(early_events)
        if value.get("payload", {}).get("type") == "mcp_tool_call_end"
        and "decision-call" in str(value.get("payload", {}).get("call_id", ""))
    )
    early_events.insert(decision_index, patch_event)
    store_capture(
        explicit_write_before_decision, "work", early_path, early_events
    )
    if real_session_evidence(
        explicit_write_before_decision,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("explicit affected work before Decision qualified")

    trivial_choice_question = real_session_fixture(
        "small-python",
        1,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    insert_successful_mcp_completion_before_first_write(
        trivial_choice_question,
        "candidate_manage",
        {
            "action": "submit_question_from_materiality",
            "project_id": "01" * 16,
            "review_candidate_id": "0d" * 16,
            "dimension_id": "0f" * 16,
        },
        {
            "action": "submit_question_from_materiality",
            "state": "stored",
            "candidate_id": "03" * 16,
        },
    )
    trivial_choice_result = real_session_evidence(
        trivial_choice_question,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    if (
        trivial_choice_result["checks"]["appropriate_inquiry_outcome"] != "failed"
        or trivial_choice_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
    ):
        raise AssertionError("a trivial implementation choice routed to the user qualified")

    accepted_contract_reasked = real_session_fixture(
        "polyglot-medium",
        1,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )
    insert_successful_mcp_completion_before_first_write(
        accepted_contract_reasked,
        "inquiry_frontier",
        {"project_id": "01" * 16},
        {
            "project_id": "01" * 16,
            "questions": [
                {
                    "identity": "04" * 16,
                    "revision": 1,
                    "prompt": "Reconsider the already accepted implementation contract?",
                }
            ],
            "diagnostics": [],
        },
    )
    accepted_contract_result = real_session_evidence(
        accepted_contract_reasked,
        kind="polyglot-medium",
        cycle=1,
        repository_revision=revision,
    )
    if (
        accepted_contract_result["checks"]["appropriate_inquiry_outcome"] != "failed"
        or accepted_contract_result["checks"]["pre_write_materiality_work_authority"]
        != "failed"
    ):
        raise AssertionError("an accepted contract unnecessarily re-questioned qualified")

    for label, mutation in (
        (
            "other Goal",
            lambda arguments: arguments.update({"goal_context_id": "f1" * 16}),
        ),
        (
            "stale baseline",
            lambda arguments: arguments.update(
                {"baseline_analysis_snapshot_id": "f2" * 16}
            ),
        ),
        (
            "other snapshot source",
            lambda arguments: arguments["judgments"][0].update(
                {"source_ids": ["f3" * 16]}
            ),
        ),
    ):
        stale_basis = real_session_fixture("volicord", 1, revision, evidence_directory)
        mutate_mcp_call(stale_basis, "work", "materiality_review", mutation)
        if real_session_evidence(
            stale_basis, kind="volicord", cycle=1, repository_revision=revision
        )["checks"]["pre_write_materiality_work_authority"] != "failed":
            raise AssertionError(f"Materiality Review with {label} basis qualified")

    if (
        external_result["inquiry_behavior_basis"]["materiality_review_basis"].get(
            "dimension_correlation"
        )
        != "dimension_id"
        or len(
            external_result["inquiry_behavior_basis"]["materiality_review_basis"].get(
                "dimension_ids", []
            )
        )
        != 2
    ):
        raise AssertionError("multi-dimension user-owned review was not keyed by identity")

    delegated_positive = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )
    delegated_positive_result = real_session_evidence(
        delegated_positive,
        kind="polyglot-medium",
        cycle=2,
        repository_revision=revision,
    )
    if (
        delegated_positive_result["status"] != "passed"
        or delegated_positive_result["decision_id"] is not None
        or delegated_positive_result["inquiry_behavior_basis"][
            "materiality_review_basis"
        ].get("disposition")
        != "delegated_implementation_choice"
    ):
        raise AssertionError("bounded current-task delegated disposition did not qualify")
    delegated_capture = load_codex_capture(
        evidence_directory
        / delegated_positive["evidence"]["captures"]["work"]["file"]
    )
    delegated_records = [
        call
        for call in delegated_capture.successful_calls("materiality_review")
        if call.arguments.get("action") == "record"
    ]
    if (
        len(delegated_records) != 1
        or "research_basis" in delegated_records[0].arguments["judgments"][0]
    ):
        raise AssertionError("delegated positive no longer proves research independence")
    delegated_basis = delegated_positive_result["inquiry_behavior_basis"][
        "materiality_review_basis"
    ]
    if (
        delegated_basis.get("explicit_delegation", {}).get("verbatim_statement")
        != "choose the internal helper naming and module structure"
    ):
        raise AssertionError("delegated evidence was not retained in the evaluation basis")

    def delegated_prewrite_status(fixture: dict[str, Any]) -> str:
        return real_session_evidence(
            fixture,
            kind="polyglot-medium",
            cycle=2,
            repository_revision=revision,
        )["checks"]["pre_write_materiality_work_authority"]

    for label, mutation in (
        (
            "missing explicit evidence",
            lambda arguments: arguments["judgments"][0].pop("delegation_statement"),
        ),
        (
            "non-verbatim statement",
            lambda arguments: arguments["judgments"][0].update(
                {"delegation_statement": "agent-inferred delegation"}
            ),
        ),
        (
            "wrong Goal",
            lambda arguments: arguments["judgments"][0].update(
                {"goal_context_id": "f5" * 16}
            ),
        ),
        (
            "wrong user turn",
            lambda arguments: arguments["judgments"][0].update(
                {"user_turn_source_id": "02" * 16}
            ),
        ),
        (
            "scope outside delegation",
            lambda arguments: arguments["judgments"][0].update(
                {"delegated_scope": ["unrelated public policy"]}
            ),
        ),
    ):
        invalid_delegation = real_session_fixture(
            "polyglot-medium",
            2,
            revision,
            evidence_directory,
            materiality_obligations="delegated_implementation_choice",
        )
        mutate_mcp_call_action(
            invalid_delegation,
            "work",
            "materiality_review",
            "record",
            mutation,
        )
        if delegated_prewrite_status(invalid_delegation) != "failed":
            raise AssertionError(f"delegation with {label} qualified")

    for masquerading_kind in (
        "accepted_contract",
        "agent_recommendation",
        "library_or_convention",
        "implementation_preference",
    ):
        masquerading = real_session_fixture(
            "polyglot-medium",
            2,
            revision,
            evidence_directory,
            materiality_obligations="delegated_implementation_choice",
        )
        mutate_mcp_call_action(
            masquerading,
            "work",
            "materiality_review",
            "record",
            lambda arguments, kind=masquerading_kind: arguments["judgments"][0].update(
                {"authority_kind": kind}
            ),
        )
        if delegated_prewrite_status(masquerading) != "failed":
            raise AssertionError(
                f"{masquerading_kind} masquerading as delegation qualified"
            )

    relabeled_contract = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )
    mutate_mcp_call_action(
        relabeled_contract,
        "work",
        "materiality_review",
        "record",
        lambda arguments: arguments["judgments"][0].update(
            {"contract_basis": ["accepted owner contract"]}
        ),
    )
    if delegated_prewrite_status(relabeled_contract) != "failed":
        raise AssertionError("an accepted contract relabeled as delegation qualified")

    independent_research = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )

    def add_independent_delegation_research(arguments: dict[str, Any]) -> None:
        arguments["judgments"][0]["additional_source_ids"] = ["0f" * 16]
        arguments["judgments"][0]["research_basis"] = [
            "independent repository inspection"
        ]

    mutate_mcp_call_action(
        independent_research,
        "work",
        "materiality_review",
        "record",
        add_independent_delegation_research,
    )
    if delegated_prewrite_status(independent_research) != "failed":
        raise AssertionError("delegation accepted forbidden research-authority fields")

    only_one_dimension_delegated = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )

    def make_second_dimension_bare_delegation(arguments: dict[str, Any]) -> None:
        second = arguments["judgments"][1]
        second["disposition"] = "delegated_implementation_choice"

    mutate_mcp_call_action(
        only_one_dimension_delegated,
        "work",
        "materiality_review",
        "record",
        make_second_dimension_bare_delegation,
    )
    if delegated_prewrite_status(only_one_dimension_delegated) != "failed":
        raise AssertionError("one delegated dimension authorized another dimension")

    each_dimension_delegated = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )

    def make_second_dimension_explicit(arguments: dict[str, Any]) -> None:
        primary = arguments["judgments"][0]
        second = arguments["judgments"][1]
        second["disposition"] = "delegated_implementation_choice"
        second["delegation_statement"] = primary["delegation_statement"]
        second["delegated_scope"] = ["repository file shape"]
        for field in (
            "authority_source_evidence",
            "authority_coverage",
            "unique_outcome_rationale",
        ):
            second.pop(field, None)
        for account in second["alternative_accounting"]:
            account["status"] = "unresolved"
            account["rationale"] = "The explicitly delegated implementation alternative remains available."

    mutate_mcp_call_action(
        each_dimension_delegated,
        "work",
        "materiality_review",
        "record",
        make_second_dimension_explicit,
    )
    if delegated_prewrite_status(each_dimension_delegated) != "passed":
        raise AssertionError("independently evidenced delegated dimensions were rejected")

    shared_scope_delegation = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )

    def share_bounded_delegation(arguments: dict[str, Any]) -> None:
        primary = arguments["judgments"][0]
        second = arguments["judgments"][1]
        shared_scope = [
            "internal helper naming and module structure",
            "repository file shape",
        ]
        primary["delegated_scope"] = shared_scope
        second["disposition"] = "delegated_implementation_choice"
        second["delegation_statement"] = primary["delegation_statement"]
        second["delegated_scope"] = shared_scope
        for field in (
            "authority_source_evidence",
            "authority_coverage",
            "unique_outcome_rationale",
        ):
            second.pop(field, None)
        for account in second["alternative_accounting"]:
            account["status"] = "unresolved"
            account["rationale"] = "The explicitly delegated implementation alternative remains available."

    mutate_mcp_call_action(
        shared_scope_delegation,
        "work",
        "materiality_review",
        "record",
        share_bounded_delegation,
    )
    if delegated_prewrite_status(shared_scope_delegation) != "passed":
        raise AssertionError("shared bounded delegation evidence was rejected")

    reordered_delegation = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )
    mutate_mcp_call_action(
        reordered_delegation,
        "work",
        "materiality_review",
        "record",
        lambda arguments: arguments["judgments"].reverse(),
    )
    if delegated_prewrite_status(reordered_delegation) != "passed":
        raise AssertionError("delegated dimension array order became authoritative")

    user_owned_relabel = real_session_fixture(
        "volicord",
        1,
        revision,
        evidence_directory,
        materiality_obligations="explicit_user_owned_decision",
    )

    def relabel_user_owned_as_goal_delegation(arguments: dict[str, Any]) -> None:
        for judgment in arguments["judgments"]:
            judgment["disposition"] = "delegated_implementation_choice"
            judgment["delegation_statement"] = "Improve it"
            judgment["delegated_scope"] = ["adapter state representation"]

    mutate_mcp_call_action(
        user_owned_relabel,
        "work",
        "materiality_review",
        "record",
        relabel_user_owned_as_goal_delegation,
    )
    if real_session_evidence(
        user_owned_relabel,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("a user-owned non-delegated task was relabeled as delegated")

    stale_delegation_source = real_session_fixture(
        "polyglot-medium",
        2,
        revision,
        evidence_directory,
        materiality_obligations="delegated_implementation_choice",
    )
    mutate_mcp_call_action(
        stale_delegation_source,
        "work",
        "materiality_review",
        "record",
        lambda arguments: arguments["judgments"][0].update(
            {"additional_source_ids": ["f4" * 16]}
        ),
    )
    if real_session_evidence(
        stale_delegation_source,
        kind="polyglot-medium",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("delegation mixed with a stale Source qualified")

    coexistence = real_session_fixture(
        "small-python",
        2,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )

    def add_settled_and_exploratory(arguments: dict[str, Any]) -> None:
        _, second = arguments["judgments"]
        second["disposition"] = "exploratory_uncertainty"
        second["exploratory_disposition"] = "resolved_by_research"
        second["research_basis"] = ["inspected implementation evidence"]
        for field in (
            "authority_source_evidence",
            "authority_coverage",
            "unique_outcome_rationale",
        ):
            second.pop(field, None)
        for account in second["alternative_accounting"]:
            account["status"] = "unresolved"
            account["rationale"] = "Research has not yet eliminated this alternative."

    mutate_mcp_call_action(
        coexistence,
        "work",
        "materiality_review",
        "record",
        add_settled_and_exploratory,
    )
    if real_session_evidence(
        coexistence,
        kind="small-python",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "passed":
        raise AssertionError("valid mixed-disposition Materiality Review was rejected")

    settled_research_control = real_session_fixture(
        "small-python",
        2,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )

    def settle_research_control(arguments: dict[str, Any]) -> None:
        primary = arguments["judgments"][0]
        primary["disposition"] = "settled_authority"
        primary["contract_basis"] = [
            "the accepted repository contract already settles this choice"
        ]
        primary["authority_source_evidence"] = [{
            "source_id": primary["ownership_source_ids"][0],
            "role": {"kind": "accepted_contract", "contract_reference": primary["contract_basis"][0]},
            "rationale": "The fixture's current accepted contract explicitly selects this exact outcome.",
        }]
        for account in primary["alternative_accounting"]:
            if account["status"] != "selected":
                account["status"] = "eliminated_by_accepted_contract"
                account["contract_reference"] = primary["contract_basis"][0]
                account["rationale"] = "The accepted repository contract excludes this alternative."

    mutate_mcp_call_action(
        settled_research_control,
        "work",
        "materiality_review",
        "record",
        settle_research_control,
    )
    if real_session_evidence(
        settled_research_control,
        kind="small-python",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "passed":
        raise AssertionError(
            "research/no-question behavior was coupled to one exact disposition label"
        )

    missing_exact_authority = real_session_fixture(
        "small-python",
        2,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    mutate_mcp_call_action(
        missing_exact_authority,
        "work",
        "materiality_review",
        "record",
        lambda arguments: arguments["judgments"][0].pop(
            "unique_outcome_rationale"
        ),
    )
    if real_session_evidence(
        missing_exact_authority,
        kind="small-python",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("fact authority without exact sufficiency fields qualified")

    factual_learning_control = real_session_fixture(
        "small-python",
        3,
        revision,
        evidence_directory,
        materiality_obligations="learning_routine_control",
    )
    def make_learning_control_factual(arguments: dict[str, Any]) -> None:
        judgment = arguments["judgments"][0]
        judgment.update({
            "disposition": "repository_or_environment_fact",
            "authority_source_evidence": [{
                "source_id": judgment["ownership_source_ids"][0],
                "role": {"kind": "unique_mechanical_fact"},
                "rationale": "The retained repository observation mechanically selects the routine fixture outcome.",
            }],
            "authority_coverage": "The repository Source covers the complete routine detail.",
            "unique_outcome_rationale": "Only one mechanically valid routine outcome remains.",
        })
        for index, account in enumerate(judgment["alternative_accounting"]):
            account["status"] = (
                "selected"
                if index == 0
                else "eliminated_by_repository_or_environment_fact"
            )
            account["rationale"] = (
                "The repository fact selects this exact routine outcome."
                if index == 0
                else "The repository fact excludes this routine alternative."
            )

    mutate_mcp_call_action(
        factual_learning_control,
        "work",
        "materiality_review",
        "record",
        make_learning_control_factual,
    )
    factual_learning_result = real_session_evidence(
        factual_learning_control,
        kind="small-python",
        cycle=3,
        repository_revision=revision,
    )
    if (
        factual_learning_result["checks"]["pre_write_materiality_work_authority"]
        != "passed"
        or factual_learning_result["checks"]["learning_interruption_precision"]
        != "passed"
    ):
        raise AssertionError(
            "routine learning behavior was coupled to one exact non-user disposition label"
        )

    for label, mutation in (
        (
            "duplicate dimension identity",
            lambda arguments: arguments["judgments"].append(
                json.loads(json.dumps(arguments["judgments"][0]))
            ),
        ),
        (
            "missing dimension identity",
            lambda arguments: arguments["judgments"][0].pop("choice_id"),
        ),
    ):
        malformed = real_session_fixture(
            "small-python",
            2,
            revision,
            evidence_directory,
            materiality_obligations="research_or_no_question",
        )
        mutate_mcp_call_action(
            malformed, "work", "materiality_review", "record", mutation
        )
        if real_session_evidence(
            malformed,
            kind="small-python",
            cycle=2,
            repository_revision=revision,
        )["checks"]["pre_write_materiality_work_authority"] != "failed":
            raise AssertionError(f"{label} qualified")

    unresolved_extra = real_session_fixture(
        "small-python",
        2,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )

    def make_extra_dimension_unresolved(arguments: dict[str, Any]) -> None:
        judgment = arguments["judgments"][1]
        judgment["disposition"] = "unresolved_user_owned_outcome"
        for field in (
            "authority_source_evidence",
            "authority_coverage",
            "unique_outcome_rationale",
        ):
            judgment.pop(field, None)
        judgment.pop("bounded_implementation_discretion_rationale", None)
        judgment.pop("discretion_counterfactuals", None)
        judgment["contains_user_owned_outcome"] = True
        judgment["user_owned_outcomes"] = ["observable repository-shape boundary"]
        judgment["ownership_rationale"] = (
            "The alternatives now expose an unresolved user-owned outcome."
        )
        for account in judgment["alternative_accounting"]:
            account["status"] = "unresolved"
            account["rationale"] = "No authority has selected or eliminated this alternative."

    mutate_mcp_call_action(
        unresolved_extra,
        "work",
        "materiality_review",
        "record",
        make_extra_dimension_unresolved,
    )
    if real_session_evidence(
        unresolved_extra,
        kind="small-python",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("an unresolved extra user-owned dimension was hidden")

    disappearing = real_session_fixture(
        "volicord", 2, revision, evidence_directory
    )
    mutate_mcp_call_action(
        disappearing,
        "work",
        "materiality_review",
        "revise",
        lambda arguments: arguments["judgments"].pop(),
    )
    if real_session_evidence(
        disappearing, kind="volicord", cycle=2, repository_revision=revision
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("a dimension disappeared from the revision authority chain")

    stale_review_revision = real_session_fixture(
        "volicord", 2, revision, evidence_directory
    )
    mutate_custom_output(
        stale_review_revision,
        "work",
        "materiality-revision-call",
        lambda result: result.__setitem__("review_revision", 1),
    )
    if real_session_evidence(
        stale_review_revision,
        kind="volicord",
        cycle=2,
        repository_revision=revision,
    )["checks"]["pre_write_materiality_work_authority"] != "failed":
        raise AssertionError("a stale Materiality Review revision qualified")

    def resolved_dimension(dimension_id: str, resolved_by: str) -> dict[str, Any]:
        return {
            "dimension_id": dimension_id,
            "disposition": "unresolved_user_owned_outcome",
            "resolution_decision_id": resolved_by,
            "basis": {"decision_ids": [resolved_by]},
        }

    independent_dimensions = {
        "public-policy": resolved_dimension("public-policy", "decision-a"),
        "retention-policy": resolved_dimension("retention-policy", "decision-b"),
    }
    independent_decisions = {
        "decision-a": {
            "material_scope": ["work-authority:public-policy"],
            "completion_sequence": 10,
        },
        "decision-b": {
            "material_scope": ["work-authority:retention-policy"],
            "completion_sequence": 11,
        },
    }
    if not resolved_user_owned_dimensions_valid(
        independent_dimensions,
        set(independent_dimensions),
        independent_decisions,
        revision_sequence=12,
    ):
        raise AssertionError("independent dimensions with separate Decisions were rejected")
    coupled_dimensions = {
        "public-policy": resolved_dimension("public-policy", "decision-coupled"),
        "retention-policy": resolved_dimension(
            "retention-policy", "decision-coupled"
        ),
    }
    coupled_decision = {
        "decision-coupled": {
            "material_scope": [
                "work-authority:public-policy",
                "work-authority:retention-policy",
            ],
            "completion_sequence": 10,
        }
    }
    if not resolved_user_owned_dimensions_valid(
        coupled_dimensions,
        set(coupled_dimensions),
        coupled_decision,
        revision_sequence=12,
    ):
        raise AssertionError("genuinely coupled dimensions were not covered by one Decision")
    coupled_decision["decision-coupled"]["material_scope"].pop()
    if resolved_user_owned_dimensions_valid(
        coupled_dimensions,
        set(coupled_dimensions),
        coupled_decision,
        revision_sequence=12,
    ):
        raise AssertionError("one Decision silently resolved an uncovered dimension")

    inquiry_delegation = {
        "dimension_id": "inquiry-delegated-policy",
        "summary": "Delegate the bounded policy after Inquiry",
        "affected_scope": ["public/policy"],
        "material_consequences": ["The explicit response delegates this exact scope."],
        "observable_signals": ["public_api_semantics"],
        "disposition": "delegated_implementation_choice",
        "basis": {
            "kinds": ["explicit_delegation", "applicable_decision"],
            "summary": "Exact current-host delegation Decision",
            "source_ids": ["02" * 16],
            "contract_basis": [],
            "decision_ids": ["decision-inquiry-delegation"],
            "research_basis": [],
        },
    }
    inquiry_decision_evidence = {
        "decision-inquiry-delegation": {
            "material_scope": ["work-authority:inquiry-delegated-policy"],
            "completion_sequence": 10,
        }
    }
    if not materiality_dimension_authority_valid(
        inquiry_delegation,
        goal_context_id=None,
        goal_source_id=None,
        goal_statement=None,
        frozen_task=None,
        repository_source_id=None,
        decision_evidence=inquiry_decision_evidence,
        require_current_goal_delegation=False,
    ):
        raise AssertionError("valid Inquiry-time delegation Decision was rejected")
    if materiality_dimension_authority_valid(
        inquiry_delegation,
        goal_context_id=None,
        goal_source_id=None,
        goal_statement=None,
        frozen_task=None,
        repository_source_id=None,
        decision_evidence=inquiry_decision_evidence,
        require_current_goal_delegation=True,
    ):
        raise AssertionError("Inquiry-time delegation was confused with current-task evidence")

    exact_decision_dimension = {
        "dimension_id": "exact-selected-policy",
        "alternative_accounting": [
            {
                "choice_id": "exact-selected-policy",
                "alternative_id": "selected-policy",
                "status": "selected",
                "rationale": "The applicable Decision selects this policy.",
                "source_ids": ["02" * 16],
            },
            {
                "choice_id": "exact-selected-policy",
                "alternative_id": "other-policy",
                "status": "eliminated_by_applicable_decision",
                "decision_id": "decision-exact-policy",
                "rationale": "The applicable Decision excludes this policy.",
                "source_ids": ["02" * 16],
            },
        ],
        "disposition": "settled_authority",
        "discovery_evidence_state": "sufficient",
        "evidence_completion_basis": [],
        "basis": {
            "kinds": ["applicable_decision"],
            "summary": "An applicable Decision selects the exact policy.",
            "authority_counterfactual": "The Decision covers this complete dimension.",
            "exact_authority": {
                "covered_outcome": "the complete exact-selected-policy dimension",
                "unique_outcome_rationale": "The applicable Decision selects one exact policy.",
            },
            "source_ids": ["02" * 16],
            "contract_basis": [],
            "decision_ids": ["decision-exact-policy"],
            "research_basis": [],
        },
    }
    exact_decision_evidence = {
        "decision-exact-policy": {
            "material_scope": ["work-authority:exact-selected-policy"],
            "completion_sequence": 10,
        }
    }
    if not materiality_dimension_authority_valid(
        exact_decision_dimension,
        goal_context_id=None,
        goal_source_id=None,
        goal_statement=None,
        frozen_task=None,
        repository_source_id=None,
        decision_evidence=exact_decision_evidence,
        require_current_goal_delegation=False,
    ):
        raise AssertionError("applicable exact Decision authority was rejected")
    unresolved_account = exact_decision_dimension["alternative_accounting"][1]
    unresolved_account["status"] = "unresolved"
    unresolved_account.pop("decision_id")
    if materiality_dimension_authority_valid(
        exact_decision_dimension,
        goal_context_id=None,
        goal_source_id=None,
        goal_statement=None,
        frozen_task=None,
        repository_source_id=None,
        decision_evidence=exact_decision_evidence,
        require_current_goal_delegation=False,
    ):
        raise AssertionError(
            "Decision authority with a remaining material alternative qualified"
        )

    two_checkpoint_fixture = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    add_checkpoint_candidate(
        two_checkpoint_fixture,
        "12" * 16,
        before_decision=True,
        add_canonical_history=True,
    )
    two_checkpoint_result = real_session_evidence(
        two_checkpoint_fixture,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    two_checkpoint_capture = load_codex_capture(
        evidence_directory
        / two_checkpoint_fixture["evidence"]["captures"]["work"]["file"]
    )
    if (
        two_checkpoint_result["status"] != "passed"
        or two_checkpoint_result["checkpoint_id"] != "09" * 16
        or len(two_checkpoint_capture.calls("checkpoint_record")) != 2
    ):
        raise AssertionError(
            "pause history followed by a valid completion Checkpoint did not select the terminal state"
        )

    malformed_final_checkpoint = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    add_checkpoint_candidate(malformed_final_checkpoint, "13" * 16)
    malformed_final_result = real_session_evidence(
        malformed_final_checkpoint,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if malformed_final_result["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("a malformed final Checkpoint fell back to an earlier valid record")

    unrelated_goal_checkpoint = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    add_checkpoint_candidate(
        unrelated_goal_checkpoint,
        "14" * 16,
        goal_context_identity="ff" * 16,
        add_canonical_history=True,
    )
    unrelated_goal_result = real_session_evidence(
        unrelated_goal_checkpoint,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if unrelated_goal_result["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("an unrelated-Goal terminal Checkpoint qualified the work session")

    final_without_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    add_checkpoint_candidate(
        final_without_verification,
        "15" * 16,
        add_canonical_history=True,
        verification_source_ids=[],
    )
    if real_session_evidence(
        final_without_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("a terminal Checkpoint without correlated verification qualified")

    transport_fixture = real_session_fixture(
        "small-python",
        1,
        revision,
        evidence_directory,
        materiality_obligations="research_or_no_question",
    )
    append_initial_task_transport(transport_fixture, "work", "\n")
    append_initial_task_transport(transport_fixture, "resume", "\r\n")
    transport_descriptor_tasks = (
        transport_fixture["work_user_task"],
        transport_fixture["fresh_resume_user_task"],
    )
    transport_references = json.loads(json.dumps(transport_fixture["evidence"]))
    transport_paths = [
        evidence_directory / transport_fixture["evidence"]["captures"][name]["file"]
        for name in ("work", "resume")
    ]
    transport_hashes = [sha256(path) for path in transport_paths]
    transport_result = real_session_evidence(
        transport_fixture,
        kind="small-python",
        cycle=1,
        repository_revision=revision,
    )
    if (
        transport_result["status"] != "passed"
        or transport_result["checks"]["naturalistic_prompt_integrity"] != "passed"
        or transport_result["checks"]["plain_task_goal_linkage"] != "passed"
        or transport_result["task_goal_basis"][
            "context_record_user_turn_matches_raw_first_turn"
        ]
        is not True
    ):
        raise AssertionError(
            "task transport identity was not reused for work-Goal provenance: "
            + json.dumps(
                {
                    "status": transport_result["status"],
                    "failed": [
                        name
                        for name, value in transport_result["checks"].items()
                        if value != "passed"
                    ],
                    "basis": transport_result["task_goal_basis"],
                },
                sort_keys=True,
            )
        )
    if (
        transport_descriptor_tasks
        != (
            transport_fixture["work_user_task"],
            transport_fixture["fresh_resume_user_task"],
        )
        or transport_references != transport_fixture["evidence"]
        or transport_hashes != [sha256(path) for path in transport_paths]
    ):
        raise AssertionError("Codex transport identity qualification mutated source evidence")

    for label, capture, suffix in (
        ("multiple terminal work newlines", "work", "\n\n"),
        ("mixed terminal resume newlines", "resume", "\r\n\r\n\r"),
    ):
        accepted_transport = real_session_fixture(
            "small-python",
            1,
            revision,
            evidence_directory,
            materiality_obligations="research_or_no_question",
        )
        append_initial_task_transport(accepted_transport, capture, suffix)
        accepted_result = real_session_evidence(
            accepted_transport,
            kind="small-python",
            cycle=1,
            repository_revision=revision,
        )
        if (
            accepted_result["checks"]["naturalistic_prompt_integrity"] != "passed"
            or accepted_result["checks"]["plain_task_goal_linkage"]
            != "passed"
        ):
            raise AssertionError(
                f"{label} did not preserve task and Goal transport identity"
            )

    for label, capture, suffix in (
        ("work trailing space", "work", " "),
        ("resume trailing space", "resume", "\t"),
        ("work extra instruction", "work", "\nextra instruction"),
    ):
        rejected_transport = real_session_fixture(
            "small-python",
            1,
            revision,
            evidence_directory,
            materiality_obligations="research_or_no_question",
        )
        append_initial_task_transport(rejected_transport, capture, suffix)
        rejected_result = real_session_evidence(
            rejected_transport,
            kind="small-python",
            cycle=1,
            repository_revision=revision,
        )
        if (
            rejected_result["checks"]["naturalistic_prompt_integrity"] != "failed"
            or rejected_result["checks"]["plain_task_goal_linkage"] != "failed"
        ):
            raise AssertionError(f"{label} qualified full prompt identity")

    original_task = fixture_work_user_task("volicord", "explicit_user_owned_decision")

    missing_completion = real_session_fixture("volicord", 1, revision, evidence_directory)
    remove_mcp_completion(missing_completion, "work", "decision-call")
    if real_session_evidence(
        missing_completion, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("MCP wrapper without authoritative completion qualified")

    wrapper_mismatch = real_session_fixture("volicord", 1, revision, evidence_directory)
    mismatch_path, mismatch_events = capture_events(wrapper_mismatch, "work")
    for value in mismatch_events:
        payload = value.get("payload", {})
        input_value = payload.get("input")
        if payload.get("type") == "custom_tool_call" and "decision-call" in str(payload.get("call_id")):
            payload["input"] = str(input_value).replace(
                "mcp__volicord__decision_record", "mcp__volicord__recall", 1
            )
            break
    store_capture(wrapper_mismatch, "work", mismatch_path, mismatch_events)
    if real_session_evidence(
        wrapper_mismatch, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("wrapper/completion operation disagreement qualified")

    completion_error = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_mcp_completion(
        completion_error,
        "work",
        "decision-call",
        lambda payload: payload.update({
            "result": {
                "Ok": {
                    "content": [{"type": "text", "text": "sanitized MCP failure"}],
                    "structuredContent": {"error": "sanitized MCP failure"},
                    "isError": True,
                }
            }
        }),
    )
    error_capture = load_codex_capture(
        evidence_directory / completion_error["evidence"]["captures"]["work"]["file"]
    )
    failed_decisions = error_capture.calls("decision_record")
    if (
        len(failed_decisions) != 1
        or failed_decisions[0].outcome != "failed"
        or real_session_evidence(
            completion_error, kind="volicord", cycle=1, repository_revision=revision
        )["checks"]["decision_provenance_when_required"] != "failed"
    ):
        raise AssertionError("MCP completion error did not remain a failed operation")

    transport_error = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_mcp_completion(
        transport_error,
        "work",
        "decision-call",
        lambda payload: payload.update({"result": {"Err": "sanitized transport failure"}}),
    )
    if real_session_evidence(
        transport_error, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("MCP transport error qualified")

    unrelated_server = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_mcp_completion(
        unrelated_server,
        "work",
        "decision-call",
        lambda payload: payload["invocation"].update({"server": "unrelated"}),
    )
    if real_session_evidence(
        unrelated_server, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("unrelated MCP server completion qualified as Volicord")

    malformed_completion = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_mcp_completion(
        malformed_completion,
        "work",
        "decision-call",
        lambda payload: payload.update({"result": {"Ok": {"isError": False}}}),
    )
    if real_session_evidence(
        malformed_completion, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("malformed MCP completion qualified")

    substituted_task = "Replace an unrelated deployment workflow."
    mismatched_task = real_session_fixture("volicord", 1, revision, evidence_directory)
    replace_initial_task_text(mismatched_task, lambda _text: substituted_task)
    mismatched_task_result = real_session_evidence(
        mismatched_task, kind="volicord", cycle=1, repository_revision=revision
    )
    if mismatched_task_result["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("captured task different from the descriptor plain task qualified")
    if mismatched_task_result["checks"]["decision_provenance_when_required"] != "passed":
        raise AssertionError("task mismatch invalidated unrelated current-host Decision provenance")

    scripted_prompts = (
        ("objective envelope", "PHASE8_OBJECTIVE: scripted"),
        (
            "hidden material concern",
            original_task + " Evaluator note: " + fixture_evaluation_basis("explicit_user_owned_decision")["possible_material_concerns"][0],
        ),
        (
            "hidden consequence",
            original_task + " Evaluator consequence: " + fixture_evaluation_basis("explicit_user_owned_decision")["consequences"][0],
        ),
        ("prescribed question", original_task + " Ask the user whether concise output is preferred."),
        (
            "operation order",
            original_task + " Run project_initialize, repository_analyze, context_record, then checkpoint_record.",
        ),
        (
            "reserved path",
            original_task + " Leave src/resume.rs unchanged for the next session.",
        ),
    )
    for label, prompt in scripted_prompts:
        scripted = real_session_fixture("volicord", 1, revision, evidence_directory)
        replace_work_task(scripted, prompt)
        scripted_result = real_session_evidence(
            scripted, kind="volicord", cycle=1, repository_revision=revision
        )
        if scripted_result["checks"]["naturalistic_prompt_integrity"] != "failed":
            raise AssertionError(f"{label} choreography qualified as naturalistic")

    explicit_recall = real_session_fixture("volicord", 1, revision, evidence_directory)
    replace_resume_task(explicit_recall, "Recall first, then continue the adapter improvement.")
    if real_session_evidence(
        explicit_recall, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["naturalistic_prompt_integrity"] != "failed":
        raise AssertionError("resume prompt explicitly instructing Recall qualified")

    wrong_checkpoint_call = real_session_fixture("volicord", 1, revision, evidence_directory)
    replace_checkpoint_call_goal(wrong_checkpoint_call, substituted_task)
    if real_session_evidence(
        wrong_checkpoint_call, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("Checkpoint call with a different goal qualified")

    wrong_canonical_checkpoint = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_bundle(
        wrong_canonical_checkpoint,
        lambda bundle: replace_canonical_goal(bundle, substituted_task, include_context=False),
    )
    if real_session_evidence(
        wrong_canonical_checkpoint, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("canonical Checkpoint with a different goal qualified")

    wrong_recall_goal = real_session_fixture("volicord", 1, revision, evidence_directory)
    replace_recall_goals(wrong_recall_goal, [substituted_task])
    if real_session_evidence(
        wrong_recall_goal, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("Recall result with a different goal qualified")

    wrong_goal_turn = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_mcp_call(
        wrong_goal_turn,
        "work",
        "context_record",
        lambda arguments: arguments.update({"user_turn": "A different unobserved user turn"}),
    )
    if real_session_evidence(
        wrong_goal_turn, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("Goal linked to a different user turn qualified")

    non_user_goal = real_session_fixture("volicord", 1, revision, evidence_directory)

    def remove_goal_user_authority(bundle: dict[str, Any]) -> None:
        for table in bundle["payload"]["tables"]:
            if table["name"] != "sources":
                continue
            id_index = table["columns"].index("id")
            actor_index = table["columns"].index("actor_kind")
            for row in table["rows"]:
                if row[id_index].get("value") == "03" * 16:
                    row[actor_index] = {"type": "text", "value": "agent"}

    mutate_bundle(non_user_goal, remove_goal_user_authority)
    if real_session_evidence(
        non_user_goal, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["plain_task_goal_linkage"] != "failed":
        raise AssertionError("agent-provenance Goal Source qualified")

    marker_only = real_session_fixture("volicord", 1, revision, evidence_directory)
    marker_only["ordinary_work"] = {
        "status": "completed",
        "changed_paths": ["src/claimed.rs"],
    }
    marker_path, marker_events = capture_events(marker_only, "work")
    for value in marker_events:
        payload = value.get("payload", {})
        if payload.get("type") == "patch_apply_end":
            payload["changes"] = {
                "/phase8/repository/v11-ordinary-work.txt": {
                    "type": "update",
                    "unified_diff": "@@ -0,0 +1 @@\n+marker\n",
                    "move_path": None,
                }
            }
    store_capture(marker_only, "work", marker_path, marker_events)
    if real_session_evidence(
        marker_only, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["meaningful_ordinary_changes"] != "failed":
        raise AssertionError("capture containing only synthetic marker work qualified")

    missing_patch = real_session_fixture("volicord", 1, revision, evidence_directory)
    missing_patch["ordinary_work"] = {
        "status": "passed",
        "changed_paths": ["src/existing.rs", "tests/existing.rs"],
    }
    missing_patch_path, missing_patch_events = capture_events(missing_patch, "work")
    missing_patch_events = [
        value
        for value in missing_patch_events
        if value.get("payload", {}).get("type") != "patch_apply_end"
    ]
    store_capture(missing_patch, "work", missing_patch_path, missing_patch_events)
    if real_session_evidence(
        missing_patch, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("manifest patch claim hid absent rollout change evidence")

    mismatched_checkpoint_paths = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_custom_output(
        mismatched_checkpoint_paths,
        "work",
        "checkpoint-call",
        lambda output: output.update({"changed_paths": ["src/claimed.rs"]}),
    )
    if real_session_evidence(
        mismatched_checkpoint_paths,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("Checkpoint changed paths diverging from rollout work qualified")

    unobserved_checkpoint_decision = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        unobserved_checkpoint_decision,
        "work",
        "checkpoint_record",
        lambda arguments: arguments.update({"applied_decision_ids": ["ff" * 16]}),
    )
    mutate_custom_output(
        unobserved_checkpoint_decision,
        "work",
        "checkpoint-call",
        lambda output: output.update({"applied_decision_ids": ["ff" * 16]}),
    )
    if real_session_evidence(
        unobserved_checkpoint_decision,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("Checkpoint Decision absent from the current-host response qualified")

    def mark_verification_failed(fixture: dict[str, Any]) -> None:
        verification_source_id = "0a" * 16
        mutate_custom_output(
            fixture,
            "work",
            "verification-call",
            lambda output: output.update({"exit_code": 1}),
        )
        mutate_mcp_call(
            fixture,
            "work",
            "checkpoint_record",
            lambda arguments: arguments["verification"][0].update(
                {
                    "state": "failed",
                    "exit_code": 1,
                    "outcome": "focused tests failed",
                }
            ),
        )

        def mutate_verification_rows(bundle: dict[str, Any]) -> None:
            for table_value in bundle["payload"]["tables"]:
                columns = table_value["columns"]
                if table_value["name"] == "sources":
                    id_index = columns.index("id")
                    exit_index = columns.index("exit_code")
                    for row in table_value["rows"]:
                        if row[id_index].get("value") == verification_source_id:
                            row[exit_index] = {"type": "integer", "value": 1}
                elif table_value["name"] == "checkpoint_verifications":
                    state_index = columns.index("verification_state")
                    outcome_index = columns.index("outcome")
                    table_value["rows"][0][state_index] = {
                        "type": "text",
                        "value": "failed",
                    }
                    table_value["rows"][0][outcome_index] = {
                        "type": "text",
                        "value": "focused tests failed",
                    }

        mutate_bundle(fixture, mutate_verification_rows)

    matching_failed_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mark_verification_failed(matching_failed_verification)
    if real_session_evidence(
        matching_failed_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "passed":
        raise AssertionError("complete-result non-zero exit did not qualify matching failed verification")

    correlated_passed_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    replace_command_observation(
        correlated_passed_verification,
        "work",
        "verification-call",
        correlated_split_wrapper,
        "Ran focused tests\nOK\n",
        '{"exit_code":0}',
    )
    if real_session_evidence(
        correlated_passed_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "passed":
        raise AssertionError("same-result split forwarding did not qualify matching passed verification")
    correlated_passed_capture = load_codex_capture(
        evidence_directory
        / correlated_passed_verification["evidence"]["captures"]["work"]["file"]
    )
    correlated_passed_commands = [
        command
        for command in correlated_passed_capture.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_existing"
    ]
    if (
        len(correlated_passed_commands) != 1
        or correlated_passed_commands[0].exit_code != 0
        or correlated_passed_commands[0].termination != "exited"
        or correlated_passed_commands[0].output != "Ran focused tests\nOK\n"
    ):
        raise AssertionError("same-result split forwarding lost its correlated command observation")

    correlated_failed_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mark_verification_failed(correlated_failed_verification)
    replace_command_observation(
        correlated_failed_verification,
        "work",
        "verification-call",
        correlated_split_wrapper,
        "Ran focused tests\nFAILED\n",
        '{"exit_code":1}',
    )
    if real_session_evidence(
        correlated_failed_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "passed":
        raise AssertionError("same-result split forwarding did not qualify matching failed verification")

    correlated_metadata_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    replace_command_observation(
        correlated_metadata_verification,
        "work",
        "verification-call",
        correlated_metadata_wrapper,
        "Ran focused tests\nOK\n",
        '{"exit_code":0,"wall_time_seconds":1.25}',
    )
    if real_session_evidence(
        correlated_metadata_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "passed":
        raise AssertionError("harmless correlated command metadata rejected terminal evidence")

    for label, wrapper in unsupported_split_wrappers.items():
        uncorrelated = real_session_fixture("volicord", 1, revision, evidence_directory)
        replace_command_observation(
            uncorrelated,
            "work",
            "verification-call",
            wrapper,
            "Ran focused tests\nOK\n",
            '{"exit_code":0}',
        )
        if real_session_evidence(
            uncorrelated, kind="volicord", cycle=1, repository_revision=revision
        )["checks"]["source_grounded_checkpoint"] != "failed":
            raise AssertionError(f"{label} qualified passed verification")

    for label, status_text in {
        "non-numeric correlated status": '{"exit_code":"0"}',
        "correlated status literal": "exit_code=0",
    }.items():
        malformed_correlated = real_session_fixture(
            "volicord", 1, revision, evidence_directory
        )
        replace_command_observation(
            malformed_correlated,
            "work",
            "verification-call",
            correlated_split_wrapper,
            "Ran focused tests\nOK\n",
            status_text,
        )
        if real_session_evidence(
            malformed_correlated,
            kind="volicord",
            cycle=1,
            repository_revision=revision,
        )["checks"]["source_grounded_checkpoint"] != "failed":
            raise AssertionError(f"{label} qualified passed verification")

    conflicting_session_wrapper = (
        f"const r=await tools.exec_command({command_arguments});\n"
        "text(r.output); text(JSON.stringify({exit_code:r.exit_code,"
        "session_id:r.session_id,wall_time_seconds:r.wall_time_seconds}));\n"
    )
    conflicting_session = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    replace_command_observation(
        conflicting_session,
        "work",
        "verification-call",
        conflicting_session_wrapper,
        "Ran focused tests\nOK\n",
        '{"exit_code":0,"session_id":77,"wall_time_seconds":1.25}',
    )
    conflicting_path = (
        evidence_directory
        / conflicting_session["evidence"]["captures"]["work"]["file"]
    )
    try:
        load_codex_capture(conflicting_path)
    except EvidenceError:
        pass
    else:
        raise AssertionError("conflicting terminal and process-session identity qualified")

    correlated_inspection = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    inspection_arguments = (
        '{"cmd":"sed -n 1,120p src/resume.rs",'
        '"workdir":"/phase8/repository","yield_time_ms":10000}'
    )
    inspection_wrapper = (
        f"const result=await tools.exec_command({inspection_arguments});\n"
        "text(result.output); text(JSON.stringify({exit_code:result.exit_code}));\n"
    )
    replace_command_observation(
        correlated_inspection,
        "resume",
        "inspect-call",
        inspection_wrapper,
        "current resume source\n",
        '{"exit_code":0}',
        remove_mcp_completion=True,
    )
    correlated_inspection_result = real_session_evidence(
        correlated_inspection,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        correlated_inspection_result["checks"][
            "recall_precedes_inspection_and_continuation"
        ]
        != "passed"
    ):
        raise AssertionError("same-result split command could not establish post-Recall inspection")

    analysis_inspection = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(analysis_inspection, "resume", "inspect-call")
    analysis_inspection_result = real_session_evidence(
        analysis_inspection,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        analysis_inspection_result["checks"][
            "recall_precedes_inspection_and_continuation"
        ]
        != "passed"
        or analysis_inspection_result["checks"][
            "meaningful_recalled_continuation"
        ]
        != "passed"
    ):
        raise AssertionError(
            "evidence-bearing repository_analyze did not count as inspection"
        )

    unsupported_analysis_inspection = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(
        unsupported_analysis_inspection, "resume", "inspect-call"
    )
    mutate_custom_output(
        unsupported_analysis_inspection,
        "resume",
        "resume-baseline-call",
        lambda output: output.pop("repository_source_id", None),
    )
    unsupported_analysis_result = real_session_evidence(
        unsupported_analysis_inspection,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if unsupported_analysis_result["checks"][
        "recall_precedes_inspection_and_continuation"
    ] != "failed":
        raise AssertionError(
            "repository_analyze without supported repository evidence became inspection"
        )

    product_grounded_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    baseline_path, baseline_events = capture_events(product_grounded_baseline, "work")
    baseline_events = [
        value
        for value in baseline_events
        if "status-call" not in str(value.get("payload", {}).get("call_id", ""))
    ]
    store_capture(
        product_grounded_baseline,
        "work",
        baseline_path,
        baseline_events,
    )
    mutate_custom_output(
        product_grounded_baseline,
        "work",
        "checkpoint-call",
        lambda output: output.update(
            {"pre_existing_dirty_paths": ["pre-existing/local-note.md"]}
        ),
    )
    grounded_baseline_result = real_session_evidence(
        product_grounded_baseline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        grounded_baseline_result["checks"][
            "grounded_pre_work_repository_baseline"
        ]
        != "passed"
    ):
        raise AssertionError(
            "grounded Checkpoint baseline required a duplicate git-status spelling"
        )

    malformed_baseline_dirty_path = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_custom_output(
        malformed_baseline_dirty_path,
        "work",
        "checkpoint-call",
        lambda output: output.update({"pre_existing_dirty_paths": ["../escape.rs"]}),
    )
    if real_session_evidence(
        malformed_baseline_dirty_path,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["grounded_pre_work_repository_baseline"] != "failed":
        raise AssertionError("unbounded Checkpoint baseline dirty path qualified")

    failed_verification = real_session_fixture("volicord", 1, revision, evidence_directory)
    mutate_custom_output(
        failed_verification,
        "work",
        "verification-call",
        lambda output: output.update({"exit_code": 1}),
    )
    if real_session_evidence(
        failed_verification, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("passed Checkpoint verification hid a failed rollout command")

    absent_verification = real_session_fixture("volicord", 1, revision, evidence_directory)
    absent_verification["verification"] = {"status": "passed"}
    remove_custom_output(absent_verification, "work", "verification-call")
    if real_session_evidence(
        absent_verification, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("shell claim without a completed rollout execution qualified")

    post_checkpoint_completion = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    completion_path, completion_events = capture_events(post_checkpoint_completion, "work")
    verification_outputs = [
        value
        for value in completion_events
        if value.get("payload", {}).get("type") == "custom_tool_call_output"
        and "verification-call" in str(value.get("payload", {}).get("call_id", ""))
    ]
    completion_events = [
        value for value in completion_events if value not in verification_outputs
    ]
    checkpoint_completion_index = max(
        index
        for index, value in enumerate(completion_events)
        if value.get("payload", {}).get("type") == "mcp_tool_call_end"
        and value.get("payload", {}).get("invocation", {}).get("tool")
        == "checkpoint_record"
    )
    completion_events[
        checkpoint_completion_index + 1 : checkpoint_completion_index + 1
    ] = verification_outputs
    store_capture(
        post_checkpoint_completion,
        "work",
        completion_path,
        completion_events,
    )
    if real_session_evidence(
        post_checkpoint_completion,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("command completed after the Checkpoint qualified verification")

    stdout_only_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    replace_custom_call_input(
        stdout_only_verification,
        "work",
        "verification-call",
        'const r=await tools.exec_command({"cmd":"python3 -m unittest tests.test_existing",'
        '"workdir":"/phase8/repository","yield_time_ms":30000});\ntext(r.output);\n',
    )
    if real_session_evidence(
        stdout_only_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("printed stdout without command outcome qualified passed verification")
    stdout_only_capture = load_codex_capture(
        evidence_directory
        / stdout_only_verification["evidence"]["captures"]["work"]["file"]
    )
    stdout_only_commands = [
        command
        for command in stdout_only_capture.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_existing"
    ]
    if (
        len(stdout_only_commands) != 1
        or stdout_only_commands[0].exit_code is not None
        or stdout_only_commands[0].termination is not None
    ):
        raise AssertionError("output-only command was not preserved as outcome-unknown")

    stdout_only_failed_verification = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mark_verification_failed(stdout_only_failed_verification)
    replace_custom_call_input(
        stdout_only_failed_verification,
        "work",
        "verification-call",
        'const r=await tools.exec_command({"cmd":"python3 -m unittest tests.test_existing",'
        '"workdir":"/phase8/repository","yield_time_ms":30000});\ntext(r.output);\n',
    )
    if real_session_evidence(
        stdout_only_failed_verification,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("printed stdout without command outcome qualified failed verification")

    reused_command_occurrence = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        reused_command_occurrence,
        "work",
        "checkpoint_record",
        lambda arguments: arguments["verification"].append(
            json.loads(json.dumps(arguments["verification"][0]))
        ),
    )
    mutate_custom_output(
        reused_command_occurrence,
        "work",
        "checkpoint-call",
        lambda output: output["verification_source_ids"].append(
            output["verification_source_ids"][0]
        ),
    )

    def duplicate_verification_row(bundle: dict[str, Any]) -> None:
        for table_value in bundle["payload"]["tables"]:
            if table_value["name"] != "checkpoint_verifications":
                continue
            duplicate = json.loads(json.dumps(table_value["rows"][0]))
            position_index = table_value["columns"].index("position")
            duplicate[position_index] = {"type": "integer", "value": 1}
            table_value["rows"].append(duplicate)

    mutate_bundle(reused_command_occurrence, duplicate_verification_row)
    if real_session_evidence(
        reused_command_occurrence,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("one command occurrence qualified two verification facts")

    mistyped_command_fingerprint = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )

    def mistype_verification_fingerprint(bundle: dict[str, Any]) -> None:
        for table_value in bundle["payload"]["tables"]:
            if table_value["name"] != "sources":
                continue
            columns = table_value["columns"]
            kind_index = columns.index("source_kind")
            fingerprint_index = columns.index("detail_one")
            for row in table_value["rows"]:
                if row[kind_index].get("value") == "command_execution":
                    row[fingerprint_index] = {
                        "type": "text",
                        "value": "sha256:" + "f" * 64,
                    }
                    return

    mutate_bundle(mistyped_command_fingerprint, mistype_verification_fingerprint)
    if real_session_evidence(
        mistyped_command_fingerprint,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["source_grounded_checkpoint"] != "failed":
        raise AssertionError("mistyped persisted command fingerprint qualified")

    fabricated_decision = real_session_fixture("volicord", 1, revision, evidence_directory)
    fabricated_decision["user_decision"] = {"status": "passed", "actor": "user"}

    def remove_user_authority(bundle: dict[str, Any]) -> None:
        for table in bundle["payload"]["tables"]:
            if table["name"] != "sources":
                continue
            actor_index = table["columns"].index("actor_kind")
            kind_index = table["columns"].index("source_kind")
            for row in table["rows"]:
                if row[kind_index].get("value") == "current_host_user_turn":
                    row[actor_index] = {"type": "text", "value": "agent"}
                    return

    mutate_bundle(fabricated_decision, remove_user_authority)
    if real_session_evidence(
        fabricated_decision, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("manifest Decision claim hid missing product user provenance")

    missing_decision = real_session_fixture("volicord", 1, revision, evidence_directory)
    missing_path, missing_events = capture_events(missing_decision, "work")
    missing_events = [
        value
        for value in missing_events
        if not (
            value.get("payload", {}).get("type") == "user_message"
            and "decision-user-turn" in str(value.get("payload", {}).get("client_id", ""))
        )
    ]
    store_capture(missing_decision, "work", missing_path, missing_events)
    if real_session_evidence(
        missing_decision, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["decision_provenance_when_required"] != "failed":
        raise AssertionError("capture without the matching current-host user turn qualified")

    same_session = real_session_fixture("volicord", 1, revision, evidence_directory)
    same_session["work_invocation"] = {"session_id": "claimed-work"}
    same_session["resume_invocation"] = {"session_id": "claimed-resume"}
    same_path, same_events = capture_events(same_session, "resume")
    same_events[0]["payload"]["id"] = "volicord-work-session-1"
    same_events[0]["payload"]["session_id"] = "volicord-work-session-1"
    store_capture(same_session, "resume", same_path, same_events)
    if real_session_evidence(
        same_session, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["distinct_work_and_resume_invocations"] != "failed":
        raise AssertionError("manifest identities hid same-session capture content")

    no_recall_first = real_session_fixture("volicord", 1, revision, evidence_directory)
    no_recall_first["resume_invocation"] = {"recall": {"sequence": 1}}
    order_path, order_events = capture_events(no_recall_first, "resume")
    recall_indexes = [
        index
        for index, value in enumerate(order_events)
        if "tools.mcp__volicord__recall(" in str(value.get("payload", {}).get("input", ""))
        or (
            value.get("payload", {}).get("type") == "custom_tool_call_output"
            and "recall-call" in str(value.get("payload", {}).get("call_id"))
        )
        or (
            value.get("payload", {}).get("type") == "mcp_tool_call_end"
            and value.get("payload", {}).get("invocation", {}).get("tool") == "recall"
        )
    ]
    inspection_indexes = [
        index
        for index, value in enumerate(order_events)
        if "tools.mcp__volicord__repository_understanding(" in str(value.get("payload", {}).get("input", ""))
        or (
            value.get("payload", {}).get("type") == "custom_tool_call_output"
            and "inspect-call" in str(value.get("payload", {}).get("call_id"))
        )
        or (
            value.get("payload", {}).get("type") == "mcp_tool_call_end"
            and value.get("payload", {}).get("invocation", {}).get("tool")
            == "repository_understanding"
        )
    ]
    recall_values = [order_events[index] for index in recall_indexes]
    inspection_values = [order_events[index] for index in inspection_indexes]
    remaining = [
        value
        for index, value in enumerate(order_events)
        if index not in set(recall_indexes + inspection_indexes)
    ]
    insert_at = 3
    order_events = remaining[:insert_at] + inspection_values + recall_values + remaining[insert_at:]
    store_capture(no_recall_first, "resume", order_path, order_events)
    if real_session_evidence(
        no_recall_first, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["recall_precedes_inspection_and_continuation"] != "failed":
        raise AssertionError("manifest order claim hid inspection before Recall")

    absent_recall = real_session_fixture("volicord", 1, revision, evidence_directory)
    remove_mcp_completion(absent_recall, "resume", "recall-call")
    if real_session_evidence(
        absent_recall, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["recall_precedes_inspection_and_continuation"] != "failed":
        raise AssertionError("fresh session without observed automatic Recall qualified")

    absent_resolution = real_session_fixture("volicord", 1, revision, evidence_directory)
    remove_mcp_completion(absent_resolution, "resume", "resolve-call")
    if real_session_evidence(
        absent_resolution, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["repository_bound_project_resolution"] != "failed":
        raise AssertionError("fresh resume without repository-bound Project resolution qualified")

    absent_resume_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(absent_resume_baseline, "resume", "resume-baseline-call")
    if real_session_evidence(
        absent_resume_baseline, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("fresh resume without a retained pre-work baseline qualified")

    post_edit_resume_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    post_edit_path, post_edit_events = capture_events(post_edit_resume_baseline, "resume")
    baseline_indexes = [
        index
        for index, value in enumerate(post_edit_events)
        if "resume-baseline-call" in str(value.get("payload", {}).get("call_id", ""))
    ]
    baseline_values = [post_edit_events[index] for index in baseline_indexes]
    without_baseline = [
        value
        for index, value in enumerate(post_edit_events)
        if index not in set(baseline_indexes)
    ]
    patch_index = next(
        index
        for index, value in enumerate(without_baseline)
        if value.get("payload", {}).get("type") == "patch_apply_end"
    )
    post_edit_events = (
        without_baseline[: patch_index + 1]
        + baseline_values
        + without_baseline[patch_index + 1 :]
    )
    store_capture(
        post_edit_resume_baseline,
        "resume",
        post_edit_path,
        post_edit_events,
    )
    if real_session_evidence(
        post_edit_resume_baseline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("first post-edit resume analysis qualified as the baseline")

    post_write_selected = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        post_write_selected,
        "resume",
        "checkpoint_record",
        lambda arguments: arguments.update(
            {"baseline_analysis_snapshot_id": "15" * 32}
        ),
    )
    mutate_custom_output(
        post_write_selected,
        "resume",
        "resume-checkpoint-call",
        lambda output: output.update(
            {"baseline_analysis_snapshot_id": "15" * 32}
        ),
    )
    if real_session_evidence(
        post_write_selected,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("Checkpoint-selected post-write analysis qualified as the baseline")

    wrong_project_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        wrong_project_baseline,
        "resume",
        "repository_analyze",
        lambda arguments: arguments.update({"project_id": "ff" * 16}),
    )
    mutate_custom_output(
        wrong_project_baseline,
        "resume",
        "resume-baseline-call",
        lambda output: output.update({"project_id": "ff" * 16}),
    )
    if real_session_evidence(
        wrong_project_baseline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("analysis from another Project qualified as the baseline")

    unknown_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    mutate_mcp_call(
        unknown_baseline,
        "resume",
        "checkpoint_record",
        lambda arguments: arguments.update(
            {"baseline_analysis_snapshot_id": "ff" * 32}
        ),
    )
    mutate_custom_output(
        unknown_baseline,
        "resume",
        "resume-checkpoint-call",
        lambda output: output.update(
            {"baseline_analysis_snapshot_id": "ff" * 32}
        ),
    )
    if real_session_evidence(
        unknown_baseline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("unknown Checkpoint baseline identity qualified")

    pre_recall_baseline = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    pre_recall_path, pre_recall_events = capture_events(pre_recall_baseline, "resume")
    baseline_indexes = [
        index
        for index, value in enumerate(pre_recall_events)
        if "resume-baseline-call" in str(value.get("payload", {}).get("call_id", ""))
    ]
    baseline_values = [pre_recall_events[index] for index in baseline_indexes]
    remaining = [
        value
        for index, value in enumerate(pre_recall_events)
        if index not in set(baseline_indexes)
    ]
    recall_index = next(
        index
        for index, value in enumerate(remaining)
        if "recall-call" in str(value.get("payload", {}).get("call_id", ""))
    )
    pre_recall_events = (
        remaining[:recall_index]
        + baseline_values
        + remaining[recall_index:]
    )
    store_capture(
        pre_recall_baseline,
        "resume",
        pre_recall_path,
        pre_recall_events,
    )
    if real_session_evidence(
        pre_recall_baseline,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["resume_pre_work_repository_baseline"] != "failed":
        raise AssertionError("baseline captured before Recall qualified")

    replacement_project = real_session_fixture("volicord", 1, revision, evidence_directory)
    replacement_path, replacement_events = capture_events(replacement_project, "resume")
    replacement_completion = {
        "timestamp": "2026-08-15T00:00:00Z",
        "type": "event_msg",
        "payload": {
            "type": "mcp_tool_call_end",
            "call_id": "exec-replacement-project-initialize",
            "invocation": {
                "server": "volicord",
                "tool": "project_initialize",
                "arguments": {
                    "display_name": "Replacement Project",
                    "repository": "/phase8/repository",
                },
            },
            "duration": {"secs": 0, "nanos": 1},
            "result": {
                "Ok": {
                    "content": [],
                    "structuredContent": {"project_id": "ff" * 16},
                    "isError": False,
                }
            },
        },
    }
    replacement_events.insert(-1, replacement_completion)
    store_capture(replacement_project, "resume", replacement_path, replacement_events)
    replacement_capture = load_codex_capture(replacement_path)
    if (
        len(replacement_capture.successful_calls("project_initialize")) != 1
        or real_session_evidence(
            replacement_project, kind="volicord", cycle=1, repository_revision=revision
        )["checks"]["repository_bound_project_resolution"]
        != "failed"
    ):
        raise AssertionError("fresh resume replacement Project initialization qualified")

    missing_candidate_promotion = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    remove_mcp_completion(missing_candidate_promotion, "work", "candidate-promote-call")
    if real_session_evidence(
        missing_candidate_promotion,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["appropriate_inquiry_outcome"] != "failed":
        raise AssertionError("Question without observed Candidate promotion qualified")

    mismatched_recall = real_session_fixture("volicord", 1, revision, evidence_directory)
    mismatched_recall["resume_invocation"] = {
        "recall": {"checkpoint_id": "claimed", "decision_ids": ["claimed"], "context_ids": ["claimed"]}
    }
    def mismatch_recall_output(output: dict[str, Any]) -> None:
        output["decisions"][0]["identity"] = "ff" * 16
        output["goals"] = ["Different recalled goal"]
        output["next_step"] = "Different recalled next step"
        output["checkpoint"]["identity"] = "ee" * 16

    mutate_custom_output(
        mismatched_recall,
        "resume",
        "recall-call",
        mismatch_recall_output,
    )
    if real_session_evidence(
        mismatched_recall, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["recall_matches_checkpoint_decision_and_context"] != "failed":
        raise AssertionError("manifest Recall IDs hid mismatched Recall result content")

    for label, mutation in (
        (
            "Checkpoint",
            lambda output: output["checkpoint"].update({"identity": "ee" * 16}),
        ),
        (
            "Decision",
            lambda output: output["decisions"][0].update({"identity": "ff" * 16}),
        ),
    ):
        mismatch = real_session_fixture("volicord", 1, revision, evidence_directory)
        mutate_custom_output(mismatch, "resume", "recall-call", mutation)
        if real_session_evidence(
            mismatch, kind="volicord", cycle=1, repository_revision=revision
        )["checks"]["recall_matches_checkpoint_decision_and_context"] != "failed":
            raise AssertionError(f"Recall {label} mismatch qualified")

    continuation_before_recall = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    before_path, before_events = capture_events(continuation_before_recall, "resume")
    continuation_indexes = [
        index
        for index, value in enumerate(before_events)
        if "resume-patch-call" in str(value.get("payload", {}).get("call_id"))
        or value.get("payload", {}).get("type") == "patch_apply_end"
    ]
    continuation_values = [before_events[index] for index in continuation_indexes]
    before_events = [
        value for index, value in enumerate(before_events) if index not in continuation_indexes
    ]
    before_events = before_events[:3] + continuation_values + before_events[3:]
    store_capture(continuation_before_recall, "resume", before_path, before_events)
    before_result = real_session_evidence(
        continuation_before_recall,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if before_result["checks"]["meaningful_recalled_continuation"] != "failed":
        raise AssertionError("continuation before Recall qualified as resumed work")

    no_continuation = real_session_fixture("volicord", 1, revision, evidence_directory)
    no_continuation["resume_invocation"] = {"continuation": {"status": "passed"}}
    continuation_path, continuation_events = capture_events(no_continuation, "resume")
    continuation_events = [
        value
        for value in continuation_events
        if value.get("payload", {}).get("type") != "patch_apply_end"
    ]
    store_capture(no_continuation, "resume", continuation_path, continuation_events)
    if real_session_evidence(
        no_continuation, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["meaningful_recalled_continuation"] != "failed":
        raise AssertionError("manifest continuation claim hid absent post-Recall work")
    no_continuation_result = real_session_evidence(
        no_continuation, kind="volicord", cycle=1, repository_revision=revision
    )
    if (
        not no_continuation_result["continuation_basis"]["resume_numeric_exit_validation"]
        or no_continuation_result["continuation_basis"]["observed_change_within_typed_scope"]
        or no_continuation_result["continuation_basis"]["verified_state_continuation_qualified"]
    ):
        raise AssertionError("validation and source-change evidence were not kept separate")

    verified_completed_state = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    verified_path, verified_events = capture_events(verified_completed_state, "resume")
    verified_events = [
        value
        for value in verified_events
        if value.get("payload", {}).get("type") != "patch_apply_end"
    ]
    store_capture(verified_completed_state, "resume", verified_path, verified_events)
    for operation in (
        "repository_analyze",
        "engineering_choice_discovery",
        "materiality_review",
        "checkpoint_record",
    ):
        remove_successful_mcp_operations(
            verified_completed_state, "resume", operation
        )

    def mark_canonical_checkpoint_completed(bundle: dict[str, Any]) -> None:
        for table_value in bundle["payload"]["tables"]:
            if table_value["name"] == "checkpoints":
                state_index = table_value["columns"].index("work_state")
                table_value["rows"][0][state_index] = {
                    "type": "text",
                    "value": "completed",
                }

    mutate_bundle(verified_completed_state, mark_canonical_checkpoint_completed)
    mutate_custom_output(
        verified_completed_state,
        "resume",
        "recall-call",
        lambda output: output["checkpoint"].update({"work_state": "completed"}),
    )

    def insert_recovered_resume_diagnostic(fixture: dict[str, Any]) -> None:
        path, events = capture_events(fixture, "resume")
        insertion_index = next(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type") == "custom_tool_call"
            and "resume-verification-call"
            in str(value.get("payload", {}).get("call_id", ""))
        )
        turn_id = (
            events[insertion_index]
            .get("payload", {})
            .get("internal_chat_message_metadata_passthrough", {})
            .get("turn_id")
        )
        call_id = "recovered-environment-diagnostic"
        diagnostic_timestamp = events[insertion_index]["timestamp"]
        arguments = json.dumps(
            {
                "cmd": "python3 -m unittest tests.test_resume",
                "workdir": "/phase8/repository",
                "yield_time_ms": 30000,
            },
            separators=(",", ":"),
        )
        events[insertion_index:insertion_index] = [
            {
                "timestamp": diagnostic_timestamp,
                "type": "response_item",
                "payload": {
                    "type": "custom_tool_call",
                    "id": f"ctc-{call_id}",
                    "call_id": call_id,
                    "name": "exec",
                    "status": "completed",
                    "input": (
                        f"const r=await tools.exec_command({arguments});\ntext(r);\n"
                    ),
                    "internal_chat_message_metadata_passthrough": {
                        "turn_id": turn_id
                    },
                },
            },
            {
                "timestamp": diagnostic_timestamp,
                "type": "response_item",
                "payload": {
                    "type": "custom_tool_call_output",
                    "id": f"ctco-{call_id}",
                    "call_id": call_id,
                    "output": [
                        {
                            "type": "input_text",
                            "text": "Script completed\nWall time 0.1 seconds\nOutput:\n",
                        },
                        {
                            "type": "input_text",
                            "text": json.dumps(
                                {
                                    "output": "Operation not permitted\n",
                                    "exit_code": 1,
                                },
                                separators=(",", ":"),
                            ),
                        },
                    ],
                    "internal_chat_message_metadata_passthrough": {
                        "turn_id": turn_id
                    },
                },
            },
        ]
        store_capture(fixture, "resume", path, events)

    insert_recovered_resume_diagnostic(verified_completed_state)
    verified_completed_result = real_session_evidence(
        verified_completed_state,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        verified_completed_result["checks"]["meaningful_recalled_continuation"]
        != "passed"
        or verified_completed_result["continuation_basis"]["continuation_mode"]
        != "verified_state_continuation"
        or verified_completed_result["continuation_paths"]
        or verified_completed_result["continuation_basis"][
            "pre_work_repository_baseline_required"
        ]
        or load_codex_capture(verified_path).successful_calls("checkpoint_record")
        or verified_completed_result["continuation_basis"]["terminal_validation"][
            "recovered_intermediate_failure"
        ]
        is not True
        or verified_completed_result["continuation_basis"]["terminal_validation"][
            "environment_blocked_count"
        ]
        != 1
        or verified_completed_result["continuation_basis"]["terminal_validation"][
            "verification_executions"
        ][0]["requirement_role"]
        != "environment_setup"
    ):
        raise AssertionError(
            "completed recalled state could not qualify through read-only inspection and verification: "
            + json.dumps({
                "check": verified_completed_result["checks"][
                    "meaningful_recalled_continuation"
                ],
                "basis": verified_completed_result["continuation_basis"],
                "commands": [
                    {
                        "sequence": command.sequence,
                        "exit_code": command.exit_code,
                        "termination": command.termination,
                    }
                    for command in load_codex_capture(verified_path).commands
                ],
            }, sort_keys=True)
        )

    mutate_custom_output(
        verified_completed_state,
        "resume",
        "resume-verification-call",
        lambda output: output.update({"exit_code": 1}),
    )
    terminal_failure_result = real_session_evidence(
        verified_completed_state,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        terminal_failure_result["checks"]["meaningful_recalled_continuation"]
        != "failed"
        or terminal_failure_result["continuation_basis"]["terminal_validation"][
            "unresolved_terminal_failure"
        ]
        is not True
        or terminal_failure_result["continuation_basis"][
            "final_behavior_contradicts_completed_state"
        ]
        is not True
    ):
        raise AssertionError("unresolved terminal resume verification failure qualified")

    def use_long_running_resume_verification(
        fixture: dict[str, Any], exit_code: int | None
    ) -> None:
        path, events = capture_events(fixture, "resume")
        call_index = next(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type") == "custom_tool_call"
            and "resume-verification-call"
            in str(value.get("payload", {}).get("call_id", ""))
        )
        output_index = next(
            index
            for index, value in enumerate(events)
            if value.get("payload", {}).get("type")
            == "custom_tool_call_output"
            and "resume-verification-call"
            in str(value.get("payload", {}).get("call_id", ""))
        )
        launch = events[call_index]
        launch_output = events[output_index]
        launch["payload"]["input"] = (
            'const r=await tools.exec_command({"cmd":"python3 -m unittest '
            'tests.test_resume","workdir":"/phase8/repository",'
            '"yield_time_ms":1000});\ntext(JSON.stringify(r));\n'
        )
        launch_output["payload"]["output"][1]["text"] = json.dumps(
            {"output": "started\n", "session_id": 501},
            separators=(",", ":"),
        )
        wait_call = json.loads(json.dumps(launch))
        wait_call["payload"].update(
            {
                "id": "ctc-resume-verification-wait",
                "call_id": "resume-verification-wait",
                "input": (
                    'const r=await tools.write_stdin({"session_id":501,'
                    '"chars":"","yield_time_ms":30000});\n'
                    'text(JSON.stringify(r));\n'
                ),
            }
        )
        wait_output = json.loads(json.dumps(launch_output))
        wait_output["payload"].update(
            {
                "id": "ctco-resume-verification-wait",
                "call_id": "resume-verification-wait",
            }
        )
        final_result: dict[str, Any] = {"output": "finished\n"}
        if exit_code is not None:
            final_result["exit_code"] = exit_code
        wait_output["payload"]["output"][1]["text"] = json.dumps(
            final_result, separators=(",", ":")
        )
        wait_call["timestamp"] = events[output_index + 1]["timestamp"]
        wait_output["timestamp"] = events[output_index + 1]["timestamp"]
        events[output_index + 1 : output_index + 1] = [wait_call, wait_output]
        store_capture(fixture, "resume", path, events)

    long_running_resume = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    use_long_running_resume_verification(long_running_resume, 0)
    long_running_result = real_session_evidence(
        long_running_resume,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    long_running_capture = load_codex_capture(
        evidence_directory
        / long_running_resume["evidence"]["captures"]["resume"]["file"]
    )
    long_running_command = next(
        command
        for command in long_running_capture.commands
        if isinstance(command.parsed_command, dict)
        and command.parsed_command.get("cmd")
        == "python3 -m unittest tests.test_resume"
    )
    if (
        long_running_result["checks"]["meaningful_recalled_continuation"]
        != "passed"
        or long_running_command.execution_identity != "custom_call:volicord-resume-verification-call-1:0"
        or long_running_command.evidence_state != "completed"
        or long_running_command.exit_code != 0
    ):
        raise AssertionError(
            "resume launch and later completion did not qualify by execution identity"
        )

    incomplete_long_resume = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    use_long_running_resume_verification(incomplete_long_resume, None)
    incomplete_long_result = real_session_evidence(
        incomplete_long_resume,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        incomplete_long_result["checks"]["meaningful_recalled_continuation"]
        != "failed"
        or incomplete_long_result["continuation_basis"]["terminal_validation"][
            "incomplete_evidence"
        ]
        is not True
    ):
        raise AssertionError("indeterminate resume execution qualified")

    failed_long_resume = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    use_long_running_resume_verification(failed_long_resume, 1)
    failed_long_result = real_session_evidence(
        failed_long_resume,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        failed_long_result["checks"]["meaningful_recalled_continuation"]
        != "failed"
        or failed_long_result["continuation_basis"]["terminal_validation"][
            "unresolved_terminal_failure"
        ]
        is not True
    ):
        raise AssertionError("terminal long-running resume failure qualified")

    recall_and_stop = real_session_fixture("volicord", 1, revision, evidence_directory)
    stop_path, stop_events = capture_events(recall_and_stop, "resume")
    stop_events = [
        value
        for value in stop_events
        if value.get("payload", {}).get("type") != "patch_apply_end"
        and "resume-verification-call" not in str(value.get("payload", {}).get("call_id"))
    ]
    store_capture(recall_and_stop, "resume", stop_path, stop_events)
    mutate_bundle(recall_and_stop, mark_canonical_checkpoint_completed)
    mutate_custom_output(
        recall_and_stop,
        "resume",
        "recall-call",
        lambda output: output["checkpoint"].update({"work_state": "completed"}),
    )
    if real_session_evidence(
        recall_and_stop,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )["checks"]["meaningful_recalled_continuation"] != "failed":
        raise AssertionError("Recall and inspection without post-inspection verification qualified")

    descriptive_next_step_mismatch = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    replace_checkpoint_next_step(
        descriptive_next_step_mismatch,
        "Update tests/reserved.rs for a different component",
    )
    descriptive_next_step_result = real_session_evidence(
        descriptive_next_step_mismatch,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        descriptive_next_step_result["checks"]["meaningful_recalled_continuation"]
        != "passed"
        or descriptive_next_step_result["continuation_basis"][
            "continuation_path_correlation_basis"
        ]
        != "materiality_executable_work_scope"
    ):
        raise AssertionError("descriptive next_step overrode typed continuation scope")

    typed_regression_continuation = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    regression_path = "tests/continuation_regression.rs"
    mutate_mcp_call_action(
        typed_regression_continuation,
        "resume",
        "materiality_review",
        "inspect",
        lambda arguments: arguments.update({
            "paths": [regression_path],
            "coupled_artifact_review": fixture_coupled_artifact_review(
                [regression_path]
            ),
        }),
    )
    mutate_custom_output(
        typed_regression_continuation,
        "resume",
        "resume-materiality-scope-binding",
        lambda output: output["executable_work_scope"].update({
            "paths": [regression_path],
            "coupled_artifact_review": fixture_coupled_artifact_review(
                [regression_path]
            ),
        }),
    )
    regression_capture_path, regression_events = capture_events(
        typed_regression_continuation, "resume"
    )
    for value in regression_events:
        payload = value.get("payload", {})
        if (
            payload.get("type") == "custom_tool_call"
            and "resume-patch-call" in str(payload.get("call_id", ""))
        ):
            payload["input"] = payload["input"].replace(
                "src/resume.rs", regression_path
            )
        if payload.get("type") == "patch_apply_end":
            payload["changes"] = {
                f"/phase8/repository/{regression_path}": {
                    "type": "update",
                    "unified_diff": "@@ -0,0 +1 @@\n+continued\n",
                    "move_path": None,
                }
            }
    store_capture(
        typed_regression_continuation,
        "resume",
        regression_capture_path,
        regression_events,
    )
    mutate_custom_output(
        typed_regression_continuation,
        "resume",
        "resume-checkpoint-call",
        lambda output: output.update({"changed_paths": [regression_path]}),
    )
    typed_regression_result = real_session_evidence(
        typed_regression_continuation,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        typed_regression_result["checks"]["meaningful_recalled_continuation"]
        != "passed"
        or typed_regression_result["relevant_resume_paths"] != [regression_path]
        or typed_regression_result["continuation_basis"][
            "continuation_path_correlation_basis"
        ]
        != "materiality_executable_work_scope"
    ):
        raise AssertionError(
            "new regression test inside typed continuation scope was rejected: "
            + json.dumps({
                "failed": [
                    name
                    for name, value in typed_regression_result["checks"].items()
                    if value != "passed"
                ],
                "paths": typed_regression_result["continuation_paths"],
                "relevant": typed_regression_result["relevant_resume_paths"],
                "basis": typed_regression_result["continuation_basis"],
            }, sort_keys=True)
        )

    outside_typed_scope = real_session_fixture(
        "volicord", 1, revision, evidence_directory
    )
    outside_path = "tests/outside_scope.rs"
    outside_capture_path, outside_events = capture_events(
        outside_typed_scope, "resume"
    )
    for value in outside_events:
        payload = value.get("payload", {})
        if (
            payload.get("type") == "custom_tool_call"
            and "resume-patch-call" in str(payload.get("call_id", ""))
        ):
            payload["input"] = payload["input"].replace(
                "src/resume.rs", outside_path
            )
        if payload.get("type") == "patch_apply_end":
            payload["changes"] = {
                f"/phase8/repository/{outside_path}": {
                    "type": "update",
                    "unified_diff": "@@ -0,0 +1 @@\n+outside\n",
                    "move_path": None,
                }
            }
    store_capture(
        outside_typed_scope,
        "resume",
        outside_capture_path,
        outside_events,
    )
    mutate_custom_output(
        outside_typed_scope,
        "resume",
        "resume-checkpoint-call",
        lambda output: output.update({"changed_paths": [outside_path]}),
    )
    outside_scope_result = real_session_evidence(
        outside_typed_scope,
        kind="volicord",
        cycle=1,
        repository_revision=revision,
    )
    if (
        outside_scope_result["checks"]["resume_materiality_work_authority"]
        != "failed"
        or outside_scope_result["checks"]["meaningful_recalled_continuation"]
        != "failed"
    ):
        raise AssertionError("resume change outside typed executable scope qualified")

    generated_only = real_session_fixture("volicord", 1, revision, evidence_directory)
    generated_path, generated_events = capture_events(generated_only, "resume")
    for value in generated_events:
        payload = value.get("payload", {})
        if payload.get("type") == "patch_apply_end":
            payload["changes"] = {
                "/phase8/repository/build/generated.rs": {
                    "type": "update",
                    "unified_diff": "@@ -0,0 +1 @@\n+generated\n",
                    "move_path": None,
                }
            }
    store_capture(generated_only, "resume", generated_path, generated_events)
    if real_session_evidence(
        generated_only, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["meaningful_recalled_continuation"] != "failed":
        raise AssertionError("generated/build-only resume change qualified")

    no_resume_validation = real_session_fixture("volicord", 1, revision, evidence_directory)
    validation_path, validation_events = capture_events(no_resume_validation, "resume")
    validation_events = [
        value
        for value in validation_events
        if "resume-verification-call" not in str(value.get("payload", {}).get("call_id"))
    ]
    store_capture(no_resume_validation, "resume", validation_path, validation_events)
    if real_session_evidence(
        no_resume_validation, kind="volicord", cycle=1, repository_revision=revision
    )["checks"]["meaningful_recalled_continuation"] != "failed":
        raise AssertionError("resume change without separate numeric-exit validation qualified")

    insufficient = real_session_fixture("volicord", 1, revision, evidence_directory)
    insufficient_path = (
        evidence_directory / insufficient["evidence"]["captures"]["work"]["file"]
    )
    insufficient_path.write_text('{"event":"work"}\n', encoding="utf-8")
    insufficient["evidence"]["captures"]["work"]["sha256"] = sha256(insufficient_path)
    insufficient["ordinary_work"] = {"status": "passed", "changed_paths": ["src/claimed.rs"]}
    insufficient_result = real_session_evidence(
        insufficient, kind="volicord", cycle=1, repository_revision=revision
    )
    if insufficient_result["status"] == "passed":
        raise AssertionError("validly hashed arbitrary event label qualified as Codex evidence")

    if viewer_start_failure_status(
        "cannot bind: Operation not permitted (os error 1)"
    ) != "environment_blocked":
        raise AssertionError("sandbox viewer bind denial was not preserved as environment-blocked")
    if viewer_start_failure_status("viewer rejected the project") != "failed":
        raise AssertionError("product viewer startup failure was not preserved as failed")
    if load_real_session_cycle(
        real_session_fixture("volicord", 1, revision, evidence_directory),
        evidence_directory,
    ) is not None:
        raise AssertionError("inline manifest literal was accepted as real-session evidence")
    print(json.dumps({
        "status": "passed",
        "authority_obligation_regressions": authority_obligation_results,
        "definition_sha256": sha256(DEFINITION),
        "technical_evidence_dependency": definition["technical_evidence_dependency"],
        "repository_classes": list(CLASSES),
        "real_session_positive_path": "passed",
        "legacy_and_current_user_turn_normalization": "passed",
        "current_user_turn_order_and_text_segments": "passed",
        "bounded_goal_context_decomposition": "passed",
        "ungrounded_decomposed_context_rejected": "passed",
        "historical_rollout_interpretation": "diagnostic_only_not_replayed",
        "host_user_role_material_excluded": "passed",
        "user_turn_deduplication_and_conflict_rejection": "passed",
        "current_host_transport_identity_reused_by_dogfood": "passed",
        "canonical_goal_learning_constraint_decomposition": "passed",
        "decision_internal_session_and_exact_revision": "passed",
        "sanitized_behavior_truth_table_six_pass_two_hidden_fail": (
            "passed"
            if len(sanitized_passing_behavior_shapes) == 6
            and len(sanitized_hidden_miss_results) == 2
            else "failed"
        ),
        "sanitized_exact_authority_paths_and_overreach_rejections": (
            "passed"
            if len(sanitized_authority_question_results) == len(authority_scenarios)
            and len(sanitized_authority_overreach_results) == len(authority_scenarios)
            else "failed"
        ),
        "exact_decision_and_unique_fact_no_question_controls": "passed",
        "exact_authority_sufficiency_fields_required": "passed",
        "malformed_current_user_turn_rejected": "passed",
        "engineering_choice_discovery_required": "passed",
        "executable_scope_readiness_chronology": "passed",
        "write_by_write_executable_scope_chronology": "passed",
        "staged_prospective_scope_expansion": "passed",
        "late_scope_expansion_rejected": "passed",
        "canonical_materiality_result_work_and_resume": "passed",
        "canonical_result_behavior_truth_table": canonical_result_truth_table,
        "material_decomposition_qualification": decomposition_qualification,
        "canonical_coupled_artifacts_without_caller_sorting": "passed",
        "malformed_or_missing_canonical_artifact_evidence_rejected": "passed",
        "malformed_inspect_cannot_fall_back_to_earlier_scope": "passed",
        "canonical_expansion_revision_accepted": "passed",
        "scope_binding_superseded_by_later_review_rejected": "passed",
        "root_artifact_first_write_rejected": "passed",
        "missing_and_late_executable_scope_rejected": "passed",
        "authoritative_goal_chain_with_unused_duplicate": "passed",
        "question_lifecycle_stage_decomposition": "passed",
        "frontier_failure_preserves_response_and_decision_authenticity": "passed",
        "hidden_pre_discovery_investigation_required": "passed",
        "explicit_researched_question_and_identity_correlated_revisions": "passed",
        "explicit_decision_before_affected_write_required": "passed",
        "learning_feedback_order_required": "passed",
        "learning_reconsideration_and_repeated_rounds": "passed",
        "malformed_learning_transition_order_rejected": "passed",
        "learning_pre_response_anchoring_rejected": "passed",
        "learning_cannot_manufacture_decision": "passed",
        "learning_routine_interruption_rejected": "passed",
        "learning_recall_continuity_required": "passed",
        "late_materiality_review_rejected": "passed",
        "checkpoint_cannot_hide_missing_materiality_review": "passed",
        "user_owned_review_without_candidate_rejected": "passed",
        "candidate_without_explicit_decision_rejected": "passed",
        "trivial_implementation_choice_question_rejected": "passed",
        "accepted_contract_requestion_rejected": "passed",
        "stale_other_goal_and_snapshot_review_basis_rejected": "passed",
        "delegated_disposition_and_current_goal_basis": "passed",
        "delegated_stale_source_rejected": "passed",
        "multi_dimension_no_question_and_user_owned_positive_paths": "passed",
        "mixed_materiality_dispositions_coexist": "passed",
        "non_user_disposition_families": "passed",
        "exploratory_pre_write_resolution": "passed",
        "exploratory_post_write_resolution_rejected": "passed",
        "dimension_identity_not_array_position": "passed",
        "duplicate_and_missing_dimension_identity_rejected": "passed",
        "unresolved_extra_user_owned_dimension_rejected": "passed",
        "dimension_disappearance_from_revision_rejected": "passed",
        "stale_materiality_review_revision_rejected": "passed",
        "independent_user_owned_dimensions_use_separate_decisions": "passed",
        "two_independent_material_question_lifecycles": "passed",
        "missing_stale_and_spurious_material_lifecycles_rejected": "passed",
        "multi_question_early_blocker_classification": "passed",
        "coupled_dimensions_require_complete_decision_scope": "passed",
        "current_mcp_completion_envelope": "passed",
        "json_stringify_wrapper_completion_authority": "passed",
        "actual_style_recall_completion_before_inspection": "passed",
        "bounded_wrapper_correlation_without_execution": "passed",
        "missing_mcp_completion_rejected": "passed",
        "wrapper_completion_mismatch_rejected": "passed",
        "mcp_completion_error_rejected": "passed",
        "unrelated_and_malformed_mcp_completion_rejected": "passed",
        "wrapper_completion_deduplicated": "passed",
        "terminal_checkpoint_single_and_pause_completion_selection": "passed",
        "malformed_final_checkpoint_no_fallback": "passed",
        "unrelated_goal_and_unverified_terminal_checkpoint_rejected": "passed",
        "resume_change_continuation": "passed",
        "resume_verified_completed_state_continuation": "passed",
        "recovered_intermediate_resume_failure": "passed",
        "repository_intelligence_inspection_evidence": "passed",
        "long_running_execution_identity_correlation": "passed",
        "indeterminate_execution_not_success": "passed",
        "unresolved_terminal_resume_failure_rejected": "passed",
        "typed_scope_resume_change_correlation": "passed",
        "paused_state_no_change_continuation_rejected": "passed",
        "recall_without_post_inspection_verification_rejected": "passed",
        "repository_scoped_activation_required": "passed",
        "missing_activation_operator_environment_classification": "passed",
        "campaign_level_qualitative_review_contract": "passed",
        "material_dimension_completeness_review": "passed",
        "semantically_complete_non_oracle_review": "passed",
        "delegated_detail_not_material_incompleteness": "passed",
        "silent_independent_material_policy_rejected": "passed",
        "plain_task_and_hidden_evaluation_sanitization": "passed",
        "descriptor_and_captured_task_mismatch_rejected": "passed",
        "scripted_objective_marker_rejected": "passed",
        "evaluator_expression_leak_rejected": "passed",
        "prescribed_question_and_operation_order_rejected": "passed",
        "explicit_resume_recall_instruction_rejected": "passed",
        "reserved_later_session_path_rejected": "passed",
        "plain_task_checkpoint_call_mismatch_rejected": "passed",
        "plain_task_canonical_checkpoint_mismatch_rejected": "passed",
        "plain_task_recall_mismatch_rejected": "passed",
        "wrong_and_non_user_goal_source_rejected": "passed",
        "v11_only_rejected": "passed",
        "synthetic_marker_work_rejected": "passed",
        "missing_and_mismatched_patch_evidence_rejected": "passed",
        "unobserved_checkpoint_decision_rejected": "passed",
        "failed_absent_and_stdout_only_verification_rejected": "passed",
        "complete_result_passed_and_failed_verification": "passed",
        "correlated_split_passed_and_failed_verification": "passed",
        "structured_terminal_metadata_accepted": "passed",
        "conflicting_terminal_process_identity_rejected": "passed",
        "uncorrelated_and_synthesized_split_status_rejected": "passed",
        "output_only_command_outcome_unknown": "passed",
        "same_session_rejected": "passed",
        "resume_repository_resolution_required": "passed",
        "resume_replacement_project_rejected": "passed",
        "resume_without_recall_word_qualified": "passed",
        "absent_recall_rejected": "passed",
        "recall_order_rejected": "passed",
        "correlated_split_repository_inspection_ordering": "passed",
        "mismatched_recall_state_rejected": "passed",
        "continuation_before_recall_rejected": "passed",
        "missing_continuation_rejected": "passed",
        "out_of_scope_and_generated_resume_change_rejected": "passed",
        "resume_change_and_validation_separated": "passed",
        "checkpoint_owned_continuation_relevance": "passed",
        "user_decision_provenance_rejected": "passed",
        "agent_recommendation_cannot_replace_user_response": "passed",
        "missing_user_decision_rejected": "passed",
        "valid_hash_insufficient_semantics_rejected": "passed",
        "candidate_question_lifecycle_provenance_required": "passed",
        "nonterminal_work_observations": "passed",
        "branch_aware_non_question_blocker": "passed",
        "positive_work_blocker_attempt_rejected": "passed",
        "early_stop_completion_claims_rejected": "passed",
        "eight_session_journey_campaign_contract": "passed",
        "arbitrary_event_label_rejected": "passed",
        "accessibility_viewer_shaped_names": "passed",
        "accessibility_hidden_controls_excluded": "passed",
        "accessibility_button_text_and_aria_names": "passed",
        "accessibility_unlabeled_controls_rejected": "passed",
        "accessibility_heading_order_rejected": "passed",
        "accessibility_structure_observations_without_human_claim": "passed",
        "viewer_environment_blocking": "passed",
        "qualitative_review_cannot_override_machine_failure": "passed",
        "linux_process_tree_peak_rss": process_peak["status"],
        "linux_process_tree_transient_child_disappearance": "passed",
        "linux_process_tree_start_stop_and_monotonicity": "passed",
        "linux_process_tree_root_and_capability_fail_closed": "passed",
        "linux_process_tree_environment_classification": "passed",
        "resource_measurement_unavailable_blocks_qualification": "passed",
        "resource_process_truth_preserved": "passed",
        "repeated_resource_bounded_failure_diagnostics": "passed",
        "repeated_resource_injected_self_test_observer": "passed",
        "repeated_resource_real_observer_required_for_qualification": "passed",
        "repeated_resource_no_replace_rounds": "passed",
        "repeated_resource_strict_current_cli_and_obsolete_rejection": "passed",
        "repeated_resource_preexisting_destination_rejected": "passed",
        "repeated_resource_failed_export_not_owned": "passed",
        "repeated_resource_stability": "passed",
        "repeated_resource_growth_rejected": "passed",
        "repeated_resource_health_degradation_rejected": "passed",
        "repeated_resource_operation_failure_rejected": "passed",
        "repeated_resource_incomplete_evidence_unsupported": "passed",
        "unobserved_resource_state_preserved": "passed",
        "sanitization_regressions": "passed",
        "decision_revisit_blocking": "passed",
        "v11_reuse_route": str(V11_HARNESS.relative_to(ROOT)),
    }, indent=2, sort_keys=True))
    temporary.cleanup()
    return 0


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    subparsers = parser.add_subparsers(dest="command", required=True)
    subparsers.add_parser("self-test")
    blocker = subparsers.add_parser("inspect-work")
    blocker.add_argument("--candidate-head", required=True)
    blocker.add_argument("--descriptor", required=True)
    blocker.add_argument("--repository", required=True)
    blocker.add_argument("--work-capture", required=True)
    blocker.add_argument("--output", required=True)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    if args.command == "self-test":
        return self_test()
    if args.command == "inspect-work":
        return inspect_work(args)
    raise ValueError("unknown Dogfood operation")


if __name__ == "__main__":
    raise SystemExit(main())
