"""File formats and integrity of campaign artifacts, independent of commands."""
import json
from pathlib import Path
import shutil
from typing import Any

from evidence_paths import sha256, valid_capture_sha256

ROOT = Path(__file__).resolve().parents[3]


class CampaignError(ValueError):
    """A bounded campaign input or state is invalid."""

    def __init__(self, message: str, *, diagnostic: dict[str, Any] | None = None):
        super().__init__(message)
        self.diagnostic = diagnostic


def read_json(path: Path) -> Any:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise CampaignError(f"cannot read JSON: {path}") from error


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
        return {"kind": "phase8_dogfood_evidence_inventory", "schema_version": 1, "artifacts": {}}
    return validate_inventory(read_json_object(path))


def validate_inventory(value: dict[str, Any]) -> dict[str, Any]:
    artifacts = value.get("artifacts")
    if (value.get("kind") != "phase8_dogfood_evidence_inventory" or not isinstance(artifacts, dict)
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
