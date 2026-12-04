"""Generate maintained activation evidence through the production CLI hook."""

from functools import lru_cache
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "shared"))
from session_start_assertions import checked_session_start, guidance_bytes


@lru_cache(maxsize=1)
def production_binary() -> Path:
    root = Path(__file__).resolve().parents[2]
    built = subprocess.run(
        ["cargo", "build", "--manifest-path", "Cargo.toml", "-p",
         "volicord-operations", "--bin", "volicord", "--message-format=json"],
        cwd=root, text=True, stdout=subprocess.PIPE, check=True,
    )
    artifacts = [json.loads(line) for line in built.stdout.splitlines()]
    return Path(next(
        item["executable"] for item in artifacts
        if item.get("reason") == "compiler-artifact"
        and item.get("target", {}).get("name") == "volicord"
        and item.get("executable")
    ))


def production_context(repository: Path, session_id: str, source: str = "startup") -> str:
    repository = repository.resolve()
    binary = production_binary()
    runtime = repository / ".local/activation-fixture-runtime"
    result = subprocess.run(
        [str(binary), "--runtime", str(runtime), "--repository", str(repository), "codex", "hook"],
        input=json.dumps({
            "hook_event_name": "SessionStart", "session_id": session_id,
            "cwd": str(repository), "source": source, "model": "fixture",
            "permission_mode": "default", "transcript_path": None,
        }), text=True, capture_output=True, check=True,
    )
    return checked_session_start(result.stdout, binary=binary, runtime=runtime, repository=repository)


class ProductionHookTests(unittest.TestCase):
    """Exercise the installed hook route; guidance itself grants no Runtime access."""

    def setUp(self):
        root = Path(__file__).resolve().parents[2]
        local = root / ".local"
        local.mkdir(parents=True, exist_ok=True)
        self.temporary = tempfile.TemporaryDirectory(prefix="activation-", dir=local)
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.repository = self.root / "authorized-저장소"
        self.repository.mkdir()
        subprocess.run(["git", "init", "-q", str(self.repository)], check=True)

    def test_normal_sources_are_bounded_without_creating_runtime(self):
        for source in ("startup", "resume", "clear", "compact"):
            with self.subTest(source=source):
                context = production_context(self.repository, "session-학습", source)
                size = guidance_bytes(context)
                print(f"production SessionStart {source}: {size} UTF-8 bytes (<4096)")
                self.assertFalse((self.repository / ".local").exists())

    def test_wrong_repository_and_absent_runtime_access(self):
        child = self.repository / "src"
        child.mkdir()
        # A lexical prefix is not an authorized descendant.
        foreign = self.root / (self.repository.name + "-foreign")
        foreign.mkdir()
        inaccessible = self.root / "runtime-is-a-file"
        inaccessible.write_bytes(b"foreign-runtime-sentinel")
        missing = self.root / "missing-runtime"
        for runtime in (inaccessible, missing):
            for cwd, expected in ((child, True), (foreign, False), (self.root / "absent", False)):
                with self.subTest(runtime=runtime.name, cwd=cwd.name):
                    result = subprocess.run(
                        [str(production_binary()), "--runtime", str(runtime), "--repository",
                         str(self.repository), "codex", "hook"],
                        input=json.dumps({"hook_event_name": "SessionStart", "session_id": "negative",
                                          "cwd": str(cwd), "source": "startup", "model": "fixture",
                                          "permission_mode": "default", "transcript_path": None}),
                        text=True, capture_output=True, check=True,
                    )
                    self.assertEqual(bool(result.stdout), expected)
                    self.assertEqual(result.stderr, "")
                    if expected:
                        context = json.loads(result.stdout)["hookSpecificOutput"]["additionalContext"]
                        self.assertIn(str(runtime), context)
                        self.assertIn("Missing host access/authority blocks", context)
                    self.assertEqual(inaccessible.read_bytes(), b"foreign-runtime-sentinel")
                    self.assertFalse(missing.exists())


def check_activation_regressions():
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(ProductionHookTests)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    if not result.wasSuccessful():
        raise AssertionError("production SessionStart regressions failed")


if __name__ == "__main__":
    unittest.main()
