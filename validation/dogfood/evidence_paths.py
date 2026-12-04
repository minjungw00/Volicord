"""Local evidence path and content identity checks."""
import hashlib
import json
import os
import stat
from pathlib import Path
import re
from typing import Any, NamedTuple


def sha256(path: Path) -> str:
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def nonempty_string(value: Any) -> bool:
    return isinstance(value, str) and bool(value.strip())


def valid_capture_sha256(value: Any) -> bool:
    return isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value) is not None


def valid_producer_name(name: Any) -> bool:
    if not isinstance(name, str):
        return False
    # The Git witness still verifies the full, repository-relative recorded name.
    name = name.removeprefix('rebuild/')
    return ('\\' not in name and '\x00' not in name
        and (name == 'install.sh' or name.startswith(('validation/', 'scripts/', 'docs/design/', 'crates/')))
        and all(part not in {'', '.', '..'} for part in name.split('/')))


def _reference_path(reference: Any, evidence_directory: Path | None) -> Path | None:
    if not isinstance(reference, dict) or evidence_directory is None:
        return None
    relative_value = reference.get("file")
    expected_hash = reference.get("sha256")
    if not nonempty_string(relative_value) or not valid_capture_sha256(expected_hash):
        return None
    relative = Path(relative_value)
    if relative.is_absolute() or ".." in relative.parts:
        return None
    return evidence_directory / relative


MAX_FILE_BYTES = 32 << 20
MAX_CAPTURE_BYTES = 64 << 20


class VerifiedEvidence(NamedTuple):
    path: Path
    data: bytes


def read_verified_evidence(reference, directory, *, maximum=MAX_FILE_BYTES, read_member=None):
    """Check a reference against the exact bounded bytes its consumer receives."""
    path = _reference_path(reference, directory)
    if path is None:
        return None
    if read_member is None:
        try:
            path = path.resolve()
            if not path.is_relative_to(directory.resolve()):
                return None
            data = bounded_read(path, maximum)
        except (OSError, ValueError):
            return None
    else:
        # Preserve the referenced name so the receipt reader can reject aliases.
        try:
            data = read_member(path, maximum)
        except OSError as error:
            raise ValueError(f"cannot read referenced lineage member: {path}") from error
    if digest(data) != reference['sha256']:
        return None
    return VerifiedEvidence(path, data)


def _require_artifact(condition, message):
    if not condition:
        raise ValueError(message)


class ArtifactSizeError(ValueError):
    """A regular artifact exceeds the allowed byte size."""


def check_regular(path, maximum):
    try:
        metadata = path.lstat()
    except FileNotFoundError as error:
        raise ValueError("missing, symlink or oversized review artifact") from error
    _require_artifact(stat.S_ISREG(metadata.st_mode), "missing, symlink or oversized review artifact")
    if metadata.st_size > maximum:
        raise ArtifactSizeError("missing, symlink or oversized review artifact")


def _open_artifact(path, flags):
    return os.open(path, flags | os.O_NOFOLLOW | os.O_NONBLOCK)


def verify_file_binding(path, expected, maximum=MAX_FILE_BYTES, *, output=None):
    """Verify file identity while optionally copying it to an unpublished file."""
    _require_artifact(isinstance(expected, dict) and set(expected) >= {"bytes", "sha256"}
                      and valid_capture_sha256(expected["sha256"]), "invalid artifact binding")
    size = expected['bytes']
    _require_artifact(type(size) is int and 0 <= size <= maximum, "invalid artifact byte bound")
    check_regular(path, size)
    with open(path, "rb", opener=_open_artifact) as source:
        metadata = os.fstat(source.fileno())
        _require_artifact(stat.S_ISREG(metadata.st_mode) and metadata.st_size == size,
                          "artifact size changed")
        digest = hashlib.sha256()
        remaining = size
        while remaining:
            chunk = source.read(min(remaining, 64 * 1024))
            _require_artifact(bool(chunk), "artifact size changed")
            digest.update(chunk)
            if output is not None:
                output.write(chunk)
            remaining -= len(chunk)
        _require_artifact(not source.read(1), "artifact size changed")
        _require_artifact(digest.hexdigest() == expected['sha256'], "artifact hash changed")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encoded(value):
    text = json.dumps(value, sort_keys=True, indent=2, ensure_ascii=False) + "\n"
    # Git path bytes carried by surrogateescape need JSON escapes. Keep ordinary
    # Unicode text readable and preserve the existing bytes of such evidence.
    return text.encode("utf-8", errors="backslashreplace")


def strict_json(value: str | bytes) -> Any:
    """Decode UTF-8 evidence without choosing between duplicate JSON members."""
    def object_pairs(pairs):
        result = {}
        for key, item in pairs:
            if key in result:
                raise ValueError("duplicate JSON member")
            result[key] = item
        return result

    def invalid_constant(_value):
        raise ValueError("non-JSON constant")

    if isinstance(value, bytes):
        value = value.decode("utf-8")
    try:
        return json.loads(value, object_pairs_hook=object_pairs, parse_constant=invalid_constant)
    except RecursionError as error:
        raise ValueError("JSON exceeds the decoder's nesting limit") from error


def decode_json_object(data, label):
    try:
        value = strict_json(data)
    except (UnicodeError, json.JSONDecodeError) as error:
        raise ValueError(f"cannot read JSON: {label}") from error
    _require_artifact(isinstance(value, dict), f"expected a JSON metadata object: {label}")
    return value


def require_artifact_name(name):
    _require_artifact(isinstance(name, str) and name and not Path(name).is_absolute()
        and all(part and part not in {".", ".."} for part in name.split("/")), "unsafe review artifact path")


def safe_path(root, name):
    require_artifact_name(name)
    path = root / name
    _require_artifact(path.resolve().is_relative_to(root.resolve()), "review artifact escaped package")
    current = path
    while current != root:
        _require_artifact(not current.is_symlink(), "symlink review evidence is unsupported")
        current = current.parent
    return path


def bounded_read(path, maximum=MAX_FILE_BYTES):
    check_regular(path, maximum)
    with open(path, "rb", opener=_open_artifact) as source:
        metadata = os.fstat(source.fileno())
        _require_artifact(stat.S_ISREG(metadata.st_mode), "expected a regular review artifact")
        if metadata.st_size > maximum:
            raise ArtifactSizeError("oversized review artifact")
        data = source.read(maximum + 1)
    if len(data) > maximum:
        raise ArtifactSizeError("review artifact exceeds bound")
    return data
