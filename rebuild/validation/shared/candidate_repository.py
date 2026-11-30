"""One Git observation of a candidate HEAD and its worktree."""

from pathlib import Path
import re
import subprocess
from typing import NamedTuple


class CandidateObservation(NamedTuple):
    head: str | None
    dirty_entries: list[str] | None

    @property
    def clean(self) -> bool:
        return self.dirty_entries == []


def dirty_entry_summary(line: str) -> str:
    """Keep the short status and path in admission diagnostics."""
    kind, _, path = line.partition(" ")
    if kind in ("?", "!"):
        return kind * 2 + " " + path
    path_index = {"1": 8, "2": 9, "u": 10}.get(kind)
    if path_index is None:
        return line
    fields = line.split(" ", path_index)
    if len(fields) != path_index + 1:
        return line
    path = fields[path_index]
    if kind == "2":
        destination, separator, source = path.partition("\t")
        if not separator:
            return line
        path = f"{source} -> {destination}"
    return f"{fields[1].replace('.', ' ')} {path}"


def observe(root: Path) -> CandidateObservation:
    try:
        result = subprocess.run(
            ("git", "--no-optional-locks", "-c", "core.fsmonitor=false", "-c", "core.quotePath=true",
             "status", "--porcelain=v2", "--branch", "--untracked-files=all"),
            cwd=root, encoding="utf-8", errors="replace", capture_output=True, check=False,
        )
    except OSError:
        return CandidateObservation(None, None)
    if result.returncode != 0:
        return CandidateObservation(None, None)
    lines = result.stdout.split("\n")
    heads = [line.removeprefix("# branch.oid ") for line in lines if line.startswith("# branch.oid ")]
    head = heads[0] if len(heads) == 1 and re.fullmatch(r"[0-9a-f]{40}", heads[0]) else None
    dirty_entries = [dirty_entry_summary(line) for line in lines if line and not line.startswith("# ")]
    return CandidateObservation(head, dirty_entries)
