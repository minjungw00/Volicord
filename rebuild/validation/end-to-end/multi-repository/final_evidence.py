"""Exact Final leaf evidence and its current gate-parent binding for official V11."""
from __future__ import annotations

import hashlib
import importlib.util
from importlib.machinery import SourceFileLoader
import json
import os
from pathlib import Path
from typing import Any, Sequence

from gate_evidence import (FINAL_SUMMARY_SCHEMA, STREAM_NAMES, bounded_artifact_bytes, decode_json_object,
                           final_progress_errors, read_bound_stream)
from process_capture import cooperative_cleanup

BINDING_PATH_ENV = "VOLICORD_GATE_FINAL_BINDING"
BINDING_HASH_ENV = "VOLICORD_GATE_FINAL_BINDING_SHA256"


def valid_final_progress(summary: Any, final_commands: Sequence[Sequence[str]]) -> bool:
    return (isinstance(summary, dict) and type(summary.get("schema_version")) is int
            and summary["schema_version"] == FINAL_SUMMARY_SCHEMA
            and not final_progress_errors(summary, final_commands))


def exact_final_passed(summary: dict[str, Any], final_commands: Sequence[Sequence[str]]) -> bool:
    return bool(
        valid_final_progress(summary, final_commands)
        and summary["outcome"] == "succeeded"
        and all(type(value.get("exit_code")) is int and value["exit_code"] == 0
                and value.get("stop_cause") is None
                and ("cleanup" not in value or cooperative_cleanup(value["cleanup"]))
                and "termination" in value and value["termination"] is None
                and "spawn_error" in value and value["spawn_error"] is None
                for value in summary["commands"])
    )


def maintained_final_commands(root: Path) -> tuple[tuple[str, ...], ...]:
    # The runner remains the sole owner of the ordered command vector.
    path = root / "rebuild/scripts/validate"
    spec = importlib.util.spec_from_loader("v11_final_owner", SourceFileLoader("v11_final_owner", str(path)))
    assert spec is not None and spec.loader is not None
    runner = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(runner)
    return runner.FINAL_COMMANDS


def issue_gate_binding(gate_directory: Path, candidate_head: str, final_path: Path,
                       *, expected_final_sha256: str | None = None) -> dict[str, str]:
    final_sha256 = hashlib.sha256(bounded_artifact_bytes(final_path)).hexdigest()
    if expected_final_sha256 is not None and expected_final_sha256 != final_sha256:
        raise ValueError("Final artifact changed before binding")
    binding = {
        "kind": "current_gate_final_binding",
        "gate_invocation": gate_directory.name,
        "gate_directory": str(gate_directory.resolve()),
        "parent_pid": os.getpid(),
        "candidate_head": candidate_head,
        "final_artifact": str(final_path.resolve()),
        "final_sha256": final_sha256,
    }
    path = gate_directory / "final-binding.json"
    path.write_text(json.dumps(binding, sort_keys=True) + "\n", encoding="utf-8")
    return {BINDING_PATH_ENV: str(path.resolve()),
            BINDING_HASH_ENV: hashlib.sha256(path.read_bytes()).hexdigest()}


def read_gate_final(root: Path, candidate_head: str, final_path: Path, *,
                    environment=None, owner_pid: int | None = None) -> dict[str, Any]:
    env = os.environ if environment is None else environment
    path_value = env.get(BINDING_PATH_ENV)
    if not path_value:
        raise ValueError("official V11 requires the current gate parent's Final binding")
    path = Path(path_value).resolve()
    body = bounded_artifact_bytes(path)
    if hashlib.sha256(body).hexdigest() != env.get(BINDING_HASH_ENV):
        raise ValueError("current gate Final binding bytes changed")
    binding = decode_json_object(body)
    if (binding.get("kind") != "current_gate_final_binding"
        or binding.get("parent_pid") != (os.getppid() if owner_pid is None else owner_pid)
        or binding.get("candidate_head") != candidate_head
        or binding.get("final_artifact") != str(final_path.resolve())
        or Path(binding.get("gate_directory", "")).resolve() != path.parent
        or binding.get("gate_invocation") != path.parent.name
        or not path.is_relative_to(root / "rebuild/.local/validation")):
        raise ValueError("Final evidence does not belong to this gate parent and exact candidate")
    verify_bound_final(root, final_path, binding.get("final_sha256"))
    return binding


def verify_bound_final(root: Path, final_path: Path, expected_sha256: str) -> None:
    if not final_path.resolve().is_relative_to(root / "rebuild/.local/validation"):
        raise ValueError("Final artifact must be retained by the maintained validation runner")
    final_body = bounded_artifact_bytes(final_path)
    if hashlib.sha256(final_body).hexdigest() != expected_sha256:
        raise ValueError("current gate Final artifact bytes changed")
    summary = decode_json_object(final_body)
    if (summary.get("working_directory") != str(root.resolve())
        or not exact_final_passed(summary, maintained_final_commands(root))):
        raise ValueError("current gate Final artifact has invalid command evidence")
    for command in summary["commands"]:
        if not all(isinstance(command.get(key), str) and command[key]
                   for key in ("artifact_directory", *STREAM_NAMES)):
            raise ValueError("Final leaf paths are missing or invalid")
        directory = Path(command["artifact_directory"])
        if (directory.resolve().parent != final_path.resolve().parent
            or Path(command["stdout"]).resolve() != directory.resolve() / "stdout.log"
            or Path(command["stderr"]).resolve() != directory.resolve() / "stderr.log"):
            raise ValueError("Final leaf paths do not belong to the bound aggregate")
        persisted = decode_json_object(bounded_artifact_bytes(directory / "result.json"))
        if persisted != {key: value for key, value in command.items() if key != "artifact_directory"}:
            raise ValueError("Final command evidence does not match preserved runner leaves")
        for name in STREAM_NAMES:
            read_bound_stream(command, name)
