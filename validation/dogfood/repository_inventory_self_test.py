"""Exercise campaign eligibility against the actual Git objects and clones."""
import hashlib
from pathlib import Path, PurePosixPath
import tempfile
import unittest
from unittest.mock import patch

import campaign
import harness
from repository_state import git


def write_files(root, names):
    for name in names:
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("fixture\n")


def make_repository(root, kind, names, *, ignore=None):
    root.mkdir()
    git(root, "init", "-q")
    origin = "file:///nonexistent-repository-fixture/" + root.name
    git(root, "remote", "add", "origin", origin)
    write_files(root, names)
    if ignore:
        (root / ".gitignore").write_text(ignore)
    commit(root)
    return {"class": kind, "path": str(root), "origin": origin,
        "revision": harness.git_head(root), "license_file": "LICENSE", "license_spdx": "MIT"}


def commit(root):
    git(root, "add", ".")
    git(root, "-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
        "commit", "-qm", "repository fixture")


class RepositoryInventoryTests(unittest.TestCase):
    def test_git_path_round_trips_whitespace_through_qualification_and_replay(self):
        import repository_replay
        import repository_state

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            names = {"LICENSE", "README.md", "pyproject.toml", "src/app/a.py", "src/app/b.py",
                "src/app/c.py", "tests/test_a.py", "tests/test_b.py"}
            for label, name in (("space", "repo "), ("newline", "repo\n")):
                with self.subTest(name=label):
                    checkout = root / name
                    spec = make_repository(checkout, "small-python", names)
                    qualified = harness.repository_identity(
                        "small-python", spec, harness.load_definition(), require_materialized=True)
                    self.assertEqual(qualified["status"], "passed", qualified)
                    observed, patches = repository_state.observe(checkout)
                    self.assertTrue(observed["workspace_clean"])
                    retained = root / (label + "-attestation")
                    retained.mkdir()
                    (retained / "repository-state.json").write_bytes(repository_state.encoded(observed))
                    for key, patch in patches.items():
                        (retained / (key + ".patch")).write_bytes(patch)
                    result = repository_replay.export(retained, checkout, root / (label + ".zip"), [])
                    self.assertEqual(result["head"], qualified["revision"])

    def test_pinned_regular_files_and_license_are_read_from_git(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / "target"
            names = {"LICENSE", "README.md", ".visible/config.json", "src/a.rs", "src/a.py",
                "src/a.js", "src/a.ts", "src/a.java", "src/a.c", "src/a.cpp", "src/name with space.txt"}
            spec = make_repository(root, "volicord", names | {"vendor/ignored.rs"}, ignore="local-generated/\n")
            committed_license = b"committed license\n"
            (root / "LICENSE").write_bytes(committed_license)
            (root / "link.py").symlink_to("src/a.py")
            commit(root)
            spec["revision"] = harness.git_head(root)
            write_files(root, {"local-generated/cache.py", "local-generated/cache.md"})
            self.assertTrue(harness.git_clean(root))
            with patch.object(harness, "ROOT", root):
                identity = harness.repository_identity("volicord", spec, harness.load_definition())
                files = harness.repository_files(root, spec["revision"])
                self.assertEqual(set(files), {PurePosixPath(name) for name in names | {".gitignore"}})
                self.assertEqual(identity["status"], "passed")
                self.assertEqual(identity["documentation_file_count"], 1)
                self.assertEqual(identity["official_structural_languages"],
                    ["C", "C++", "Java", "JavaScript", "Python", "Rust", "TypeScript"])
                (root / "LICENSE").write_text("working tree replacement")
                dirty = harness.repository_identity("volicord", spec, harness.load_definition())
                license_blob = files[PurePosixPath("LICENSE")]
                object_path = root / ".git/objects" / license_blob[:2] / license_blob[2:]
                object_path.unlink()
                missing = harness.repository_identity("volicord", spec, harness.load_definition())
            self.assertEqual(dirty["license"]["sha256"], hashlib.sha256(committed_license).hexdigest())
            self.assertEqual(dirty["status"], "environment_blocked")
            self.assertEqual(missing["status"], "environment_blocked")
            self.assertIn("source repository commit contents are unavailable", missing["blockers"])

    def test_preparation_and_activation_share_the_pinned_repository_identity(self):
        import campaign_self_test as fixtures

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            binary = root / "bin/volicord"
            fixtures.write_fake_binary(binary)
            fixtures.prepare(root / "tasks-source", root / "fixture-sources", binary)
            tasks = root / "tasks-source-tasks.json"
            app_files = {"README.md", "pyproject.toml", "src/app/a.py", "src/app/b.py", "src/app/c.py",
                "tests/test_a.py", "tests/test_b.py"}
            volicord = make_repository(root / "volicord", "volicord", {"README.md", "LICENSE"})
            admitted = make_repository(root / "python", "small-python", app_files | {"LICENSE"})
            sparse = make_repository(root / "sparse", "small-python",
                {"README.md", "LICENSE", "entry.py"}, ignore="local-generated/\n")
            write_files(root / "sparse/local-generated", app_files)
            unlicensed = make_repository(root / "unlicensed", "small-python", app_files, ignore="LICENSE\n")
            write_files(root / "unlicensed", {"LICENSE"})
            polyglot = make_repository(root / "polyglot", "polyglot-medium",
                {"LICENSE", "README.md", "Cargo.toml", "package.json", "src/a.rs", "src/b.js"}
                | {f"src/module_{index}.py" for index in range(100)})
            input_path = root / "repository-input.json"
            candidate = volicord["revision"]

            def select(spec):
                campaign.write_json(input_path, {"repositories": [volicord, spec, polyglot]})

            def prepare(name, **kwargs):
                return campaign.prepare_campaign(root / name, name, candidate, input_path, tasks,
                    candidate_binary=binary, **kwargs)

            def fail_activation(target, diagnostic):
                with patch.object(campaign, "run_checked", side_effect=AssertionError("started activation")):
                    with self.assertRaisesRegex(campaign.CampaignError, diagnostic):
                        campaign.activate_all(target)

            with patch.object(campaign, "ROOT", root / "volicord"), patch.object(harness, "ROOT", root / "volicord"):
                frozen_tasks = campaign.frozen_tasks

                def replace_input(path):
                    select(sparse)
                    return frozen_tasks(path)

                select(admitted)
                with patch.object(campaign, "frozen_tasks", side_effect=replace_input):
                    prepared = prepare("snapshot-campaign")
                target = root / "snapshot-campaign"
                retained = campaign.read_prepared_repository_input(target, campaign.load_inventory(target))
                self.assertEqual(retained["repositories"][1], admitted)
                self.assertEqual(prepared["repository_identities"][1]["revision"], admitted["revision"])
                repository = target / "journeys/journey-small-python/repository"
                self.assertEqual(harness.git_head(repository), admitted["revision"])

                for name, rejected in (("ignored-files", sparse), ("ignored-license", unlicensed)):
                    with self.subTest(name=name):
                        self.assertTrue(harness.git_clean(Path(rejected["path"])))
                        select(rejected)
                        with self.assertRaisesRegex(campaign.CampaignError, "do not qualify"):
                            prepare(name)
                        self.assertFalse((root / name).exists())

                select(admitted)

                def wrong_clone(source, destination, revision):
                    if source == Path(admitted["path"]):
                        source, revision = Path(sparse["path"]), sparse["revision"]
                    campaign.clone_repository(source, destination, revision)

                with self.assertRaisesRegex(campaign.CampaignError, "differs from qualified"):
                    prepare("wrong-clone", cloner=wrong_clone)
                self.assertFalse((root / "wrong-clone/preparation.json").exists())

                def sparse_clone(source, destination, revision):
                    campaign.clone_repository(source, destination, revision)
                    if source == Path(admitted["path"]):
                        git(destination, "sparse-checkout", "set", "--cone", "tests")

                with self.assertRaisesRegex(campaign.CampaignError, "differs from qualified"):
                    prepare("sparse-clone", cloner=sparse_clone)
                self.assertFalse((root / "sparse-clone/preparation.json").exists())

                def interrupted_clone(*args):
                    campaign.clone_repository(*args)
                    raise KeyboardInterrupt

                with self.assertRaises(KeyboardInterrupt):
                    prepare("interrupted", cloner=interrupted_clone)
                self.assertFalse((root / "interrupted/campaign.json").exists())
                self.assertFalse((root / "interrupted/preparation.json").exists())

                preparation = target / "preparation.json"
                value = campaign.read_json(preparation)
                value["repository_identities"][1]["license"]["sha256"] = "a" * 64
                campaign.write_json(preparation, value)
                campaign.register_artifact(target, preparation, replace=True)
                fail_activation(target, "differs from qualified")
                campaign.write_json(preparation, prepared)
                campaign.register_artifact(target, preparation, replace=True)

                retained_path = target / "repository-input.json"
                original_verify = campaign.verify_inventory

                def replace_after_verification(*args, **kwargs):
                    original_verify(*args, **kwargs)
                    campaign.write_json(retained_path, {"repositories": [volicord, sparse, polyglot]})

                with patch.object(campaign, "verify_inventory", side_effect=replace_after_verification):
                    fail_activation(target, "immutable evidence-set artifact changed")
                campaign.write_json(retained_path, retained)

                dotgit = repository / ".git"
                dotgit.rename(repository / ".git-withheld")
                fail_activation(target, "differs from qualified")
                (repository / ".git-withheld").rename(dotgit)
                git(repository, "sparse-checkout", "set", "--cone", "tests")
                self.assertEqual(git(repository, "status", "--porcelain=v1"), b"")
                self.assertFalse((repository / "src/app/a.py").exists())
                fail_activation(target, "differs from qualified")
                git(repository, "sparse-checkout", "disable")
                source = repository / "src/app/a.py"
                original_bytes = source.read_bytes()
                for flag in ("assume-unchanged", "skip-worktree"):
                    with self.subTest(flag=flag):
                        git(repository, "update-index", "--" + flag, "--", "src/app/a.py")
                        self.assertTrue(harness.git_clean(repository))
                        source.write_bytes(original_bytes + b"\nchanged\n")
                        self.assertEqual(git(repository, "status", "--porcelain=v1"), b"")
                        fail_activation(target, "differs from qualified")
                        source.write_bytes(original_bytes)
                        git(repository, "update-index", "--no-" + flag, "--", "src/app/a.py")
                git(repository, "config", "core.filemode", "false")
                original_mode = source.stat().st_mode
                source.chmod(original_mode ^ 0o100)
                self.assertEqual(git(repository, "-c", "core.filemode=false", "status", "--porcelain=v1"), b"")
                fail_activation(target, "differs from qualified")
                source.chmod(original_mode)
                git(repository, "remote", "set-url", "origin", sparse["path"])
                fail_activation(target, "differs from qualified")
                git(repository, "remote", "set-url", "origin", admitted["path"])
                with patch.object(campaign, "run_checked", side_effect=fixtures.fake_enable_command):
                    self.assertEqual(campaign.activate_all(target)["journey_count"], 3)

    def test_finalization_uses_the_sealed_repository_selection(self):
        import campaign_self_test as fixtures

        with tempfile.TemporaryDirectory() as directory, patch.object(harness, "git_clean", return_value=True):
            parent = Path(directory)
            binary = parent / "bin/volicord"
            fixtures.write_fake_binary(binary)
            root, raw, bundles = fixtures.prepared_batch(parent, "finalized-campaign", binary)
            collected = campaign.collect_batch(root, raw, exporter=fixtures.batch_exporter(bundles),
                documenter=fixtures.documenter, snapshotter=fixtures.snapshotter)
            self.assertEqual(collected["outcome"], "evidence_collected")
            self.assertEqual({work["state"] for work in campaign.load_campaign(root)["works"].values()},
                {"evidence_collected"})
            finalized = campaign.finalize_manifest(root)
            inventory = campaign.load_inventory(root)
            expected = campaign.read_prepared_repository_input(root, inventory)["repositories"]
            for source, recorded in zip(expected, campaign.read_json(finalized)["repositories"], strict=True):
                self.assertEqual(recorded["revision"], source["revision"])
                self.assertEqual(recorded["path"], source["path"])
            self.assertEqual(campaign.finalize_manifest(root), finalized)

            interrupted = root / "interrupted-repositories.json"
            with patch.object(campaign, "atomic_write_bytes", side_effect=KeyboardInterrupt):
                with self.assertRaises(KeyboardInterrupt):
                    campaign.finalize_manifest(root, interrupted)
            self.assertNotIn(interrupted.name, campaign.load_inventory(root)["artifacts"])
            original = interrupted.read_bytes()
            interrupted.write_bytes(original + b"\n")
            with self.assertRaisesRegex(campaign.CampaignError, "immutable evidence-set artifact"):
                campaign.finalize_manifest(root, interrupted)
            interrupted.write_bytes(original)
            self.assertEqual(campaign.finalize_manifest(root, interrupted), interrupted)
            binding = campaign.load_inventory(root)["artifacts"][interrupted.name]
            self.assertEqual(binding, {"bytes": len(original), "sha256": hashlib.sha256(original).hexdigest()})
            self.assertEqual(campaign.finalize_manifest(root, interrupted), interrupted)
            interrupted.unlink()
            with self.assertRaisesRegex(campaign.CampaignError, "evidence hash mismatch"):
                campaign.finalize_manifest(root, interrupted)


def run_contract_tests():
    result = unittest.TextTestRunner().run(unittest.defaultTestLoader.loadTestsFromTestCase(RepositoryInventoryTests))
    if not result.wasSuccessful():
        raise AssertionError("pinned repository eligibility controls failed")
    return {"tests_run": result.testsRun, "status": "passed"}


if __name__ == "__main__":
    run_contract_tests()
