"""Local evidence path and content identity checks."""
import hashlib
from pathlib import Path
import re
from typing import Any


def sha256(path: Path) -> str:
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def nonempty_string(value: Any) -> bool:
    return isinstance(value, str) and bool(value.strip())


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
