"""File formats and integrity of campaign artifacts, independent of commands."""
import json
from pathlib import Path
import shutil
from typing import Any

from evidence_paths import bounded_read, digest, safe_path, sha256, strict_json, valid_capture_sha256

ROOT = Path(__file__).resolve().parents[2]
INVENTORY_KIND = "phase8_dogfood_evidence_inventory"
INVENTORY_SCHEMA_VERSION = 1
_NO_EXPECTED_HASH = object()


class CampaignError(ValueError):
    """A bounded campaign input or state is invalid."""

    def __init__(self, message: str, *, diagnostic: dict[str, Any] | None = None):
        super().__init__(message)
        self.diagnostic = diagnostic


def publication_repair_required(message: str, *, effect: str | None = None) -> CampaignError:
    diagnostic = {"kind": "phase8_dogfood_batch_publication_failure",
                  "domain": "evidence", "basis": "batch_publication_incomplete",
                  "qualification_state": "not_run", "outcome": "repair_required"}
    if effect is not None:
        diagnostic["publication_effect"] = effect
    return CampaignError(message, diagnostic=diagnostic)


def require_publication_clear(root: Path) -> None:
    if (root / "batch-publication.json").exists():
        raise publication_repair_required(
            "batch publication is incomplete; preserve its journal and create a new campaign identity")


def read_json(path: Path) -> Any:
    try:
        return strict_json(path.read_bytes())
    except (OSError, ValueError) as error:
        raise CampaignError(f"cannot read JSON: {path}: {error}") from error


def read_json_object(path: Path) -> dict[str, Any]:
    value = read_json(path)
    if not isinstance(value, dict):
        raise CampaignError(f"expected a JSON metadata object: {path}")
    return value


def write_json(path: Path, value: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(json_bytes(value))


def json_bytes(value: Any) -> bytes:
    return (json.dumps(value, indent=2, sort_keys=True) + "\n").encode("utf-8")


def relative(root: Path, path: Path) -> str:
    try:
        return path.resolve().relative_to(root.resolve()).as_posix()
    except ValueError as error:
        raise CampaignError("campaign artifact escaped the campaign root") from error


def inventory_path(root: Path) -> Path:
    return root / "evidence-inventory.json"


def load_inventory(root: Path) -> dict[str, Any]:
    path = inventory_path(root)
    if not path.exists():
        return {"kind": INVENTORY_KIND, "schema_version": INVENTORY_SCHEMA_VERSION, "artifacts": {}}
    return validate_inventory(read_json_object(path))


def validate_inventory(value: dict[str, Any]) -> dict[str, Any]:
    if value.get("kind") != INVENTORY_KIND:
        raise CampaignError("unexpected evidence inventory")
    version = value.get("schema_version")
    if type(version) is not int or version != INVENTORY_SCHEMA_VERSION:
        raise CampaignError("unsupported evidence inventory schema version")
    artifacts = value.get("artifacts")
    if (not isinstance(artifacts, dict)
        or any(not isinstance(binding, dict) or type(binding.get("bytes")) is not int
               or binding["bytes"] < 0 or not valid_capture_sha256(binding.get("sha256"))
               for binding in artifacts.values())):
        raise CampaignError("unexpected evidence inventory")
    return value


def verify_inventory(root: Path, inventory: dict[str, Any] | None = None) -> None:
    inventory = load_inventory(root) if inventory is None else validate_inventory(inventory)
    for name, expected in sorted(inventory.get("artifacts", {}).items()):
        path = root / name
        if (
            relative(root, path) != name
            or not path.is_file()
            or path.stat().st_size != expected.get("bytes")
            or sha256(path) != expected.get("sha256")
        ):
            raise CampaignError(f"evidence hash mismatch: {name}")


def verify_evidence_set_artifacts(root: Path, manifest: dict[str, Any], inventory: dict[str, Any] | None = None) -> None:
    inventory = load_inventory(root) if inventory is None else validate_inventory(inventory)
    artifacts = manifest.get("artifacts")
    if not isinstance(artifacts, dict):
        raise CampaignError("immutable evidence set has no artifact bindings")
    for name, binding in artifacts.items():
        if (not isinstance(binding, dict) or set(binding) != {"bytes", "sha256"}
            or type(binding["bytes"]) is not int or binding != inventory["artifacts"].get(name)):
            raise CampaignError(f"immutable evidence-set artifact changed: {name}")
    verify_inventory(root, inventory)


def read_evidence_set_artifact(
    root: Path, manifest: dict[str, Any], name: str, *,
    expected_sha256=_NO_EXPECTED_HASH, expected_size: int | None = None,
    read_member=bounded_read,
) -> bytes:
    """Return the exact sealed bytes that a consumer is about to interpret."""
    binding = manifest["artifacts"].get(name) if isinstance(name, str) else None
    if (not isinstance(binding, dict) or not valid_capture_sha256(binding.get("sha256"))
        or (expected_sha256 is not _NO_EXPECTED_HASH and binding["sha256"] != expected_sha256)
        or type(binding.get("bytes")) is not int or binding["bytes"] < 0
        or (expected_size is not None and (
            type(expected_size) is not int or expected_size != binding["bytes"]))):
        raise CampaignError(f"immutable evidence-set artifact binding changed: {name}")
    try:
        data = read_member(safe_path(root, name), binding["bytes"])
    except (ValueError, OSError) as error:
        raise CampaignError(f"cannot read immutable evidence-set artifact: {name}") from error
    if len(data) != binding["bytes"] or digest(data) != binding["sha256"]:
        raise CampaignError(f"immutable evidence-set artifact changed: {name}")
    return data


def register_artifact(root: Path, path: Path, *, replace: bool = False) -> None:
    name = relative(root, path)
    inventory = load_inventory(root)
    artifacts = inventory.setdefault("artifacts", {})
    if name in artifacts and not replace:
        raise CampaignError(f"evidence artifact is already sealed: {name}")
    artifacts[name] = {"bytes": path.stat().st_size, "sha256": sha256(path)}
    write_json(inventory_path(root), inventory)


def copy_exact(source: Path, destination: Path) -> None:
    if destination.exists():
        raise CampaignError(f"capture destination already exists: {destination}")
    destination.parent.mkdir(parents=True, exist_ok=True)
    with source.open("rb") as incoming, destination.open("xb") as outgoing:
        shutil.copyfileobj(incoming, outgoing)
    if sha256(source) != sha256(destination):
        raise CampaignError("raw capture copy did not preserve source bytes")
