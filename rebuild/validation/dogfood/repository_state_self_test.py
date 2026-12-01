"""Deterministic real-Git collection regressions, never naturalistic evidence."""
import copy
from dataclasses import replace
from hashlib import file_digest
import json
import os
import socket
from pathlib import Path
from types import SimpleNamespace
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import zipfile

import campaign
import harness
import repository_state as state
from codex_events import CommandObservation, command_role, normalized_file_changes


class RepositoryStateTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.repo = self.root / "repository"
        self.create_repository(self.repo)
        self.baseline = self.git("rev-parse", "HEAD").strip().decode()

    def create_repository(self, repository):
        repository.mkdir()
        self.git("init", "-q", repository=repository)
        self.git("config", "user.name", "Fixture", repository=repository)
        self.git("config", "user.email", "fixture@example.invalid", repository=repository)
        (repository / "tracked.txt").write_bytes(b"baseline\n")
        (repository / ".gitignore").write_bytes(b"ignored\n")
        self.git("add", ".", repository=repository)
        self.git("commit", "-qm", "baseline", repository=repository)

    def git(self, *args, repository=None):
        return subprocess.run(["git", *args], cwd=repository or self.repo, check=True,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout

    def file_state(self, name, **options):
        with state.worktree_directory(self.repo) as root_fd:
            return state.read_worktree_entry(self.repo, name, root_fd, **options)

    def mapping(self):
        journeys, mapped = {}, {}
        for kind in harness.CLASSES:
            journeys[campaign.journey_id(kind)] = {"repository_path": str(self.repo),
                "repository_revision": self.baseline}
        for slot in harness.current_session_slots():
            mapped[slot] = SimpleNamespace(capture=SimpleNamespace(git_revision=self.baseline,
                path_observations=(), commands=(), cwd=self.repo, session_id=str(slot),
                source_sha256=state.digest(str(slot).encode())))
        return {"journeys": journeys}, mapped

    def worktree_bytes(self):
        return {str(path.relative_to(self.repo)): path.read_bytes()
            for path in self.repo.rglob("*") if path.is_file() and ".git" not in path.relative_to(self.repo).parts}

    def assert_replacement(self, historical, replacements, *, staged, excluded=()):
        head_before = self.git("rev-parse", "HEAD")
        index_before = (self.repo / ".git/index").read_bytes()
        status_before = self.git("status", "--porcelain=v1", "-z", "--untracked-files=all")
        files_before = self.worktree_bytes()
        read = state.regular_file_record
        def boundary_read(directory, leaf, observed, name, **options):
            self.assertNotIn(name, excluded,
                "ignored replacement bytes must not be read by attestation")
            return read(directory, leaf, observed, name, **options)
        with mock.patch.object(state, "regular_file_record", side_effect=boundary_read):
            captured, patches = state.observe(self.repo)
            state.verify(self.repo, captured)
        tracked = {item["path"]: item for item in captured["tracked"]}
        untracked = {item["path"]: item for item in captured["untracked"]}
        statuses = {item["path"]: item for item in captured["status"]}
        indexed = {item["path"] for item in captured["index"]}
        for name in historical:
            self.assertEqual(tracked[name], {"path": name, "state": "deleted"})
            self.assertEqual(statuses[name], {"path": name,
                "index": "D" if staged else " ", "worktree": " " if staged else "D"})
            self.assertEqual(name in indexed, not staged)
        for name, content in replacements.items():
            self.assertEqual((tracked if staged else untracked)[name],
                {"path": name, "state": "file", "bytes": len(content), "sha256": state.digest(content)})
            self.assertEqual(statuses[name], {"path": name,
                "index": "A" if staged else "?", "worktree": " " if staged else "?"})
            self.assertEqual(name in indexed, staged)
        for name in excluded:
            self.assertNotIn(name, untracked)
            self.assertNotIn(name, indexed)
            if name not in historical:
                self.assertNotIn(name, tracked)
                self.assertNotIn(name, statuses)
            self.assertNotIn(files_before[name], patches["staged"] + patches["unstaged"])
        self.assertFalse(captured["workspace_clean"])
        self.assertEqual(captured["schema_version"], 1)
        self.assertIn(b"deleted file mode 100644", patches["staged" if staged else "unstaged"])
        if staged:
            if replacements:
                self.assertIn(b"new file mode 100644", patches["staged"])
            self.assertEqual(patches["unstaged"], b"")
        else:
            self.assertEqual(patches["staged"], b"")
        self.assertEqual(state.observe(self.repo), (captured, patches))
        state.verify(self.repo, captured)
        retained = json.loads(state.encoded(captured))
        state.verify_retained(retained, patches)
        c, mapped = self.mapping()
        self.assertFalse(campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]["workspace_clean"])
        lineage = {"repository_state": captured, "final_revision": captured["final_head"],
            "workspace_clean": captured["workspace_clean"]}
        evidence = self.root / "retained"
        evidence.mkdir()
        binding = {"state": "repository-state.json", "staged": "staged.patch", "unstaged": "unstaged.patch",
            "git_observations": "git-observations.json"}
        (evidence / binding["git_observations"]).write_bytes(state.encoded(
            state.journey_git_projection("journey-volicord", lineage)))
        (evidence / binding["state"]).write_bytes(state.encoded(retained))
        for key, patch in patches.items():
            (evidence / binding[key]).write_bytes(patch)
        manifest = {"artifacts": {name: {"bytes": (evidence / name).stat().st_size,
            "sha256": harness.sha256(evidence / name)} for name in binding.values()},
            "journeys": {"journey-volicord": {"repository_path": str(self.repo)}},
            "journey_final_evidence": [{"journey_id": "journey-volicord",
                "repository_revision_lineage": {**lineage, "attestation_artifacts": binding}}]}
        (evidence / "evidence-set.json").write_bytes(state.encoded(manifest))
        campaign.verify_final_repository_states_for_publication(evidence)
        self.assertEqual(self.git("rev-parse", "HEAD"), head_before)
        self.assertEqual((self.repo / ".git/index").read_bytes(), index_before)
        self.assertEqual(self.git("status", "--porcelain=v1", "-z", "--untracked-files=all"), status_before)
        self.assertEqual(self.worktree_bytes(), files_before)
        for name in excluded:
            original = (self.repo / name).read_bytes()
            (self.repo / name).write_bytes(original + b"ignored change")
            self.assertEqual(state.observe(self.repo), (captured, patches))
            state.verify(self.repo, captured)
            campaign.verify_final_repository_states_for_publication(evidence)
            (self.repo / name).write_bytes(original)
        name, original = next(iter(replacements.items()), (".gitignore", b"ignored\n"))
        (self.repo / name).write_bytes(original + b"tampered")
        with self.assertRaisesRegex(state.StateError, "changed before publication"):
            state.verify(self.repo, captured)
        with self.assertRaisesRegex(state.StateError, "changed before publication"):
            campaign.verify_final_repository_states_for_publication(evidence)
        # Historical verification remains independent of the mutated live target.
        state.verify_retained(retained, patches)
        state.verify_final_repository_states(evidence, manifest, live=False)
        (self.repo / name).write_bytes(original)
        damaged = copy.deepcopy(retained)
        next(item for item in damaged["tracked"] if item["path"] in historical)["state"] = "file"
        with self.assertRaisesRegex(state.StateError, "fingerprint"):
            state.verify_retained(damaged, patches)
        key = "staged" if staged else "unstaged"
        with self.assertRaisesRegex(state.StateError, "diff"):
            state.verify_retained(retained, {**patches, key: patches[key] + b"tampered"})

    def replace_file_with_directory(self, *, staged):
        (self.repo / "tracked.txt").unlink()
        (self.repo / "tracked.txt/nested").mkdir(parents=True)
        replacements = {"tracked.txt/first.bin": b"replacement\x00\xff\n",
            "tracked.txt/nested/second.txt": b"another replacement\n"}
        for name, content in replacements.items():
            (self.repo / name).write_bytes(content)
        if staged:
            self.git("add", "-A")
        self.assert_replacement(["tracked.txt"], replacements, staged=staged)

    def replace_directory_with_file(self, *, staged):
        (self.repo / "config/nested").mkdir(parents=True)
        historical = ["config/settings.json", "config/nested/other.json"]
        for name in historical:
            (self.repo / name).write_bytes(b'{"baseline": true}\n')
        self.git("add", "config")
        self.git("commit", "-qm", "tracked directory")
        for name in historical:
            (self.repo / name).unlink()
        (self.repo / "config/nested").rmdir()
        (self.repo / "config").rmdir()
        replacements = {"config": b"replacement\x00\xff\n"}
        (self.repo / "config").write_bytes(replacements["config"])
        if staged:
            self.git("add", "-A")
        self.assert_replacement(historical, replacements, staged=staged)

    def test_unstaged_file_to_directory(self):
        self.replace_file_with_directory(staged=False)

    def test_staged_file_to_directory(self):
        self.replace_file_with_directory(staged=True)

    def test_unstaged_directory_to_file(self):
        self.replace_directory_with_file(staged=False)

    def test_staged_directory_to_file(self):
        self.replace_directory_with_file(staged=True)

    def replace_file_with_excluded_directory(self, *, staged, ignored):
        (self.repo / "tracked.txt").unlink()
        (self.repo / "tracked.txt").mkdir()
        excluded = []
        if ignored:
            (self.repo / "tracked.txt/ignored/nested").mkdir(parents=True)
            excluded = ["tracked.txt/ignored/first.bin", "tracked.txt/ignored/nested/second.txt"]
            for name in excluded:
                (self.repo / name).write_bytes(b"ignored replacement\x00\xff\n")
        if staged:
            self.git("add", "-u")
        self.assert_replacement(["tracked.txt"], {}, staged=staged, excluded=excluded)

    def test_unstaged_file_to_empty_directory(self):
        self.replace_file_with_excluded_directory(staged=False, ignored=False)

    def test_staged_file_to_empty_directory(self):
        self.replace_file_with_excluded_directory(staged=True, ignored=False)

    def test_unstaged_file_to_ignored_directory(self):
        self.replace_file_with_excluded_directory(staged=False, ignored=True)

    def test_staged_file_to_ignored_directory(self):
        self.replace_file_with_excluded_directory(staged=True, ignored=True)

    def replace_directory_with_ignored_file(self, *, staged):
        (self.repo / "config/nested").mkdir(parents=True)
        historical = ["config/settings.json", "config/nested/other.json"]
        for name in historical:
            (self.repo / name).write_bytes(b"historical settings\n")
        self.git("add", "config")
        self.git("commit", "-qm", "tracked directory")
        (self.repo / ".git/info/exclude").write_text("/config\n")
        for name in historical:
            (self.repo / name).unlink()
        (self.repo / "config/nested").rmdir()
        (self.repo / "config").rmdir()
        (self.repo / "config").write_bytes(b"ignored replacement\x00\xff\n")
        if staged:
            self.git("add", "-u")
        self.assert_replacement(historical, {}, staged=staged, excluded=["config"])

    def test_unstaged_directory_to_ignored_file(self):
        self.replace_directory_with_ignored_file(staged=False)

    def test_staged_directory_to_ignored_file(self):
        self.replace_directory_with_ignored_file(staged=True)

    def test_staged_deletion_with_ignored_recreated_leaf(self):
        self.git("rm", "-q", "tracked.txt")
        (self.repo / ".git/info/exclude").write_text("/tracked.txt\n")
        (self.repo / "tracked.txt").write_bytes(b"ignored recreated leaf\n")
        self.assert_replacement(["tracked.txt"], {}, staged=True, excluded=["tracked.txt"])

    def replace_leaf_with_symlink(self, *, staged, ignored):
        targets = ("ignored/first", "ignored/second-longer-target")
        (self.repo / "ignored").mkdir()
        for target in targets:
            (self.repo / target).write_bytes(b"excluded target content\n")
        if staged:
            self.git("rm", "-q", "tracked.txt")
        else:
            (self.repo / "tracked.txt").unlink()
        if ignored:
            (self.repo / ".git/info/exclude").write_text("/tracked.txt\n")
        (self.repo / "tracked.txt").symlink_to(targets[0])
        return targets

    def test_staged_deletion_with_ignored_internal_symlink(self):
        targets = self.replace_leaf_with_symlink(staged=True, ignored=True)
        head_before = self.git("rev-parse", "HEAD")
        index_before = (self.repo / ".git/index").read_bytes()
        status_before = self.git("status", "--porcelain=v1", "-z", "--untracked-files=all")
        files_before = self.worktree_bytes()
        captured, patches = state.observe(self.repo)
        self.assertEqual(next(item for item in captured["tracked"] if item["path"] == "tracked.txt"),
            {"path": "tracked.txt", "state": "deleted"})
        self.assertEqual(captured["untracked"], [])
        self.assertNotIn("tracked.txt", {item["path"] for item in captured["index"]})
        self.assertEqual(captured["status"], [{"path": "tracked.txt", "index": "D", "worktree": " "}])
        self.assertEqual(captured["boundary"],
            "HEAD_index_tracked_and_nonignored_untracked; ignored_content_excluded")
        self.assertIn(b"deleted file mode 100644", patches["staged"])
        self.assertEqual(patches["unstaged"], b"")
        read, digest = state.regular_file_record, state.digest
        def boundary_read(directory, leaf, observed, name, **options):
            self.assertNotIn(name, ("tracked.txt", *targets))
            return read(directory, leaf, observed, name, **options)
        def boundary_digest(content):
            self.assertNotIn(content, [os.fsencode(target) for target in targets] + [b"excluded target content\n"])
            return digest(content)
        with mock.patch.object(state, "regular_file_record", side_effect=boundary_read), \
                mock.patch.object(state, "digest", side_effect=boundary_digest):
            self.assertEqual(state.observe(self.repo), (captured, patches))
            state.verify(self.repo, captured)
        state.verify_retained(json.loads(state.encoded(captured)), patches)
        c, mapped = self.mapping()
        self.assertFalse(campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]["workspace_clean"])
        self.assertEqual(self.git("rev-parse", "HEAD"), head_before)
        self.assertEqual((self.repo / ".git/index").read_bytes(), index_before)
        self.assertEqual(self.git("status", "--porcelain=v1", "-z", "--untracked-files=all"), status_before)
        self.assertEqual(self.worktree_bytes(), files_before)
        self.assertEqual(os.readlink(self.repo / "tracked.txt"), targets[0])

    def test_ignored_symlink_target_change_preserves_fingerprint_and_dirty_collection(self):
        targets = self.replace_leaf_with_symlink(staged=True, ignored=True)
        captured, patches = state.observe(self.repo)
        lineage = {"repository_state": captured, "final_revision": captured["final_head"],
            "workspace_clean": captured["workspace_clean"]}
        evidence = self.root / "retained"
        evidence.mkdir()
        binding = {"state": "repository-state.json", "staged": "staged.patch", "unstaged": "unstaged.patch",
            "git_observations": "git-observations.json"}
        (evidence / binding["git_observations"]).write_bytes(state.encoded(
            state.journey_git_projection("journey-volicord", lineage)))
        (evidence / binding["state"]).write_bytes(state.encoded(captured))
        for key, patch in patches.items():
            (evidence / binding[key]).write_bytes(patch)
        manifest = {"artifacts": {name: {"bytes": (evidence / name).stat().st_size,
            "sha256": harness.sha256(evidence / name)} for name in binding.values()},
            "journeys": {"journey-volicord": {"repository_path": str(self.repo)}},
            "journey_final_evidence": [{"journey_id": "journey-volicord",
                "repository_revision_lineage": {**lineage, "attestation_artifacts": binding}}]}
        (evidence / "evidence-set.json").write_bytes(state.encoded(manifest))
        for target in (targets[1], targets[0]):
            with self.subTest(target=target):
                (self.repo / "tracked.txt").unlink()
                (self.repo / "tracked.txt").symlink_to(target)
                observed, observed_patches = state.observe(self.repo)
                self.assertEqual(observed["fingerprint"], captured["fingerprint"])
                self.assertEqual((observed, observed_patches), (captured, patches))
                state.verify(self.repo, captured)
                state.verify_retained(captured, patches)
                campaign.verify_final_repository_states_for_publication(evidence)
                state.verify_final_repository_states(evidence, manifest, live=False)

    def test_nonignored_same_path_symlink_is_still_attested(self):
        targets = self.replace_leaf_with_symlink(staged=True, ignored=False)
        captured, patches = state.observe(self.repo)
        expected = {"path": "tracked.txt", "state": "symlink", "bytes": len(os.fsencode(targets[0])),
            "sha256": state.digest(os.fsencode(targets[0]))}
        self.assertIn(expected, captured["tracked"])
        self.assertEqual(captured["untracked"], [expected])
        state.verify(self.repo, captured)
        state.verify_retained(captured, patches)
        (self.repo / "tracked.txt").unlink()
        (self.repo / "tracked.txt").symlink_to(targets[1])
        with self.assertRaisesRegex(state.StateError, "changed before publication"):
            state.verify(self.repo, captured)

    def test_ignored_unstaged_symlink_is_type_change_not_deleted_leaf(self):
        # Git still owns the index leaf: an ignore rule does not turn its
        # unstaged file-to-symlink type change into a historical deletion.
        targets = self.replace_leaf_with_symlink(staged=False, ignored=True)
        self.assertEqual(self.git("status", "--porcelain=v1", "-z"), b" T tracked.txt\0")
        captured, patches = state.observe(self.repo)
        self.assertIn({"path": "tracked.txt", "state": "symlink", "bytes": len(os.fsencode(targets[0])),
            "sha256": state.digest(os.fsencode(targets[0]))}, captured["tracked"])
        self.assertEqual(captured["untracked"], [])
        state.verify(self.repo, captured)
        state.verify_retained(captured, patches)

    def test_ignored_current_index_leaf_is_still_attested(self):
        (self.repo / ".git/info/exclude").write_text("/tracked.txt\n")
        content = b"current tracked content\n"
        (self.repo / "tracked.txt").write_bytes(content)
        captured, patches = state.observe(self.repo)
        self.assertIn({"path": "tracked.txt", "state": "file", "bytes": len(content),
            "sha256": state.digest(content)}, captured["tracked"])
        state.verify(self.repo, captured)
        state.verify_retained(captured, patches)

    def test_ordinary_add_delete_and_rename(self):
        (self.repo / "deleted.txt").write_bytes(b"deleted later\n")
        self.git("add", "deleted.txt")
        self.git("commit", "-qm", "deletion fixture")
        (self.repo / "deleted.txt").unlink()
        self.git("mv", "tracked.txt", "renamed.txt")
        (self.repo / "added.txt").write_bytes(b"addition\n")
        self.git("add", "-A")
        self.assert_replacement(["deleted.txt", "tracked.txt"],
            {"renamed.txt": b"baseline\n", "added.txt": b"addition\n"}, staged=True)

    def test_staged_deletion_with_recreated_current_leaf(self):
        self.git("rm", "-q", "tracked.txt")
        content = b"recreated current file\n"
        (self.repo / "tracked.txt").write_bytes(content)
        captured, patches = state.observe(self.repo)
        expected = {"path": "tracked.txt", "state": "file", "bytes": len(content),
            "sha256": state.digest(content)}
        self.assertIn(expected, captured["tracked"])
        self.assertEqual(captured["untracked"], [expected])
        state.verify(self.repo, captured)
        state.verify_retained(captured, patches)

    def test_current_symlink_and_executable_exact_bytes(self):
        (self.repo / "link").symlink_to("tracked.txt")
        (self.repo / "tracked.txt").chmod(0o755)
        self.git("add", "link", "tracked.txt")
        (self.repo / "untracked-link").symlink_to("tracked.txt")
        captured, patches = state.observe(self.repo)
        tracked = {item["path"]: item for item in captured["tracked"]}
        self.assertEqual(tracked["link"], {"path": "link", "state": "symlink",
            "bytes": len(b"tracked.txt"), "sha256": state.digest(b"tracked.txt")})
        self.assertEqual(tracked["tracked.txt"], {"path": "tracked.txt", "state": "executable",
            "bytes": len(b"baseline\n"), "sha256": state.digest(b"baseline\n")})
        self.assertEqual(captured["untracked"], [{**tracked["link"], "path": "untracked-link"}])
        state.verify(self.repo, captured)
        state.verify_retained(captured, patches)

    def test_directories_need_git_proven_deletion(self):
        (self.repo / "tracked.txt").unlink()
        (self.repo / "tracked.txt").mkdir()
        real_git = state.git
        def without_deletion(repository, *arguments, **options):
            if "status" in arguments:
                return b""
            return real_git(repository, *arguments, **options)
        with mock.patch.object(state, "git", side_effect=without_deletion):
            with self.assertRaisesRegex(state.StateError, "unsupported"):
                state.observe(self.repo)
        (self.repo / "tracked.txt/child").write_bytes(b"child")
        with self.assertRaisesRegex(state.StateError, "unsupported"):
            self.file_state("tracked.txt", missing_allowed=True)
        with self.assertRaisesRegex(state.StateError, "unsupported"):
            self.file_state("tracked.txt", replacement_leaves={"tracked.txt/child"})
        with self.assertRaisesRegex(state.StateError, "unsupported"):
            self.file_state("tracked.txt", missing_allowed=True, replacement_leaves={"elsewhere"})

    def test_non_directory_parent_requires_deleted_git_leaf_and_attestation(self):
        with self.assertRaisesRegex(state.StateError, "unsupported"):
            self.file_state("tracked.txt/child", missing_allowed=True)
        with self.assertRaisesRegex(state.StateError, "unsupported"):
            self.file_state("tracked.txt/child", replacement_leaves={"tracked.txt"})

    def test_historical_directory_symlink_is_not_traversed(self):
        (self.repo / "config").mkdir()
        (self.repo / "config/settings.json").write_bytes(b"settings")
        self.git("add", "config")
        self.git("commit", "-qm", "directory fixture")
        (self.repo / "config/settings.json").unlink()
        (self.repo / "config").rmdir()
        (self.repo / "inside").mkdir()
        (self.repo / "inside/settings.json").write_bytes(b"replacement")
        for target in (self.repo / "inside", self.root / "outside"):
            with self.subTest(target=target):
                (self.repo / "config").symlink_to(target)
                with self.assertRaisesRegex(state.StateError, "escape"):
                    state.observe(self.repo)
                (self.repo / "config").unlink()

    def test_special_entry_is_not_a_deleted_leaf_or_replacement(self):
        (self.repo / "tracked.txt").unlink()
        os.mkfifo(self.repo / "tracked.txt")
        with self.assertRaisesRegex(state.StateError, "unsupported"):
            state.observe(self.repo)
        with self.assertRaisesRegex(state.StateError, "unsupported"):
            self.file_state("tracked.txt/child", missing_allowed=True,
                replacement_leaves={"tracked.txt"})
        (self.repo / "tracked.txt").unlink()
        (self.repo / "tracked.txt").mkdir()
        os.mkfifo(self.repo / "tracked.txt/child")
        with self.assertRaisesRegex(state.StateError, "unsupported"):
            state.observe(self.repo)

    def assert_ignored_special_replacement_rejected(self, repository, *, ancestor, staged, special):
        self.create_repository(repository)
        replacement = repository / "tracked.txt"
        historical = "tracked.txt"
        if ancestor:
            replacement.unlink()
            replacement.mkdir()
            historical = "tracked.txt/child"
            (repository / historical).write_bytes(b"baseline\n")
            self.git("add", "-A", repository=repository)
            self.git("commit", "-qm", "tracked descendant", repository=repository)
        (repository / ".git/info/exclude").write_text("/tracked.txt\n")
        (repository / historical).unlink()
        if ancestor:
            replacement.rmdir()
        if staged:
            self.git("update-index", "--force-remove", historical, repository=repository)
        if special == "fifo":
            os.mkfifo(replacement)
        else:
            with socket.socket(socket.AF_UNIX) as endpoint:
                endpoint.bind(str(replacement))
        # A special object at the exact index leaf is a Git modification.
        # A special ancestor blocks the historical path.
        worktree_status = " D " if ancestor else " M "
        status = ("D  " if staged else worktree_status) + historical + "\0"
        self.assertIn(status.encode(), self.git("status", "--porcelain=v1", "-z", repository=repository))
        with self.assertRaisesRegex(state.StateError, "unsupported"):
            state.observe(repository)

    def check_ignored_special_replacements(self, *, ancestor):
        for staged in (False, True):
            for special in ("fifo", "socket"):
                with self.subTest(staged=staged, special=special, ancestor=ancestor):
                    with tempfile.TemporaryDirectory(dir=self.root) as temporary:
                        self.assert_ignored_special_replacement_rejected(Path(temporary) / "fixture",
                            ancestor=ancestor, staged=staged, special=special)

    def test_ignored_special_leaf_is_not_deletion(self):
        self.check_ignored_special_replacements(ancestor=False)

    def test_ignored_special_ancestor_is_not_deletion(self):
        self.check_ignored_special_replacements(ancestor=True)

    def test_ignored_external_symlink_is_still_rejected(self):
        self.git("rm", "-q", "tracked.txt")
        (self.repo / ".git/info/exclude").write_text("/tracked.txt\n")
        outside = self.root / "outside"
        outside.write_bytes(b"external content")
        for target in (outside, "../outside", "../missing-outside"):
            with self.subTest(target=target):
                (self.repo / "tracked.txt").symlink_to(target)
                with self.assertRaisesRegex(state.StateError, "escape"):
                    state.observe(self.repo)
                (self.repo / "tracked.txt").unlink()

    def test_replacement_directory_with_nonignored_special_and_current_file_fails(self):
        (self.repo / "tracked.txt").unlink()
        (self.repo / "tracked.txt/nested").mkdir(parents=True)
        (self.repo / "tracked.txt/current").write_bytes(b"current replacement\n")
        os.mkfifo(self.repo / "tracked.txt/nested/fifo")
        with self.assertRaisesRegex(state.StateError, "unsupported"):
            state.observe(self.repo)

    def test_unmerged_index_is_rejected(self):
        object_id = self.git("rev-parse", "HEAD:tracked.txt").strip().decode()
        subprocess.run(["git", "update-index", "--index-info"], cwd=self.repo, check=True,
            input=f"100644 {object_id} 1\tconflict.txt\n100644 {object_id} 2\tconflict.txt\n".encode(),
            stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        with self.assertRaisesRegex(state.StateError, "unmerged index"):
            state.observe(self.repo)

    def test_submodule_index_is_rejected(self):
        self.git("update-index", "--add", "--cacheinfo", "160000", self.baseline, "module")
        with self.assertRaisesRegex(state.StateError, "submodule"):
            state.observe(self.repo)

    def test_deleted_head_submodule_is_not_a_directory_replacement(self):
        self.git("update-index", "--add", "--cacheinfo", "160000", self.baseline, "module")
        self.git("commit", "-qm", "submodule fixture")
        self.git("update-index", "--force-remove", "module")
        (self.repo / "module").mkdir()
        (self.repo / "module/current.txt").write_bytes(b"replacement")
        with self.assertRaisesRegex(state.StateError, "submodule"):
            state.observe(self.repo)

    def test_concurrent_status_or_head_mutation_is_rejected(self):
        real_git = state.git
        for commit in (False, True):
            with self.subTest(commit=commit):
                fired = False

                def mutate(repository, *arguments, **options):
                    nonlocal fired
                    output = real_git(repository, *arguments, **options)
                    if not fired and arguments[0] == "diff" and "--cached" not in arguments:
                        fired = True
                        (self.repo / "concurrent").write_bytes(b"concurrent change")
                        if commit:
                            self.git("add", "concurrent")
                            self.git("commit", "-qm", "concurrent commit")
                    return output
                with mock.patch.object(state, "git", side_effect=mutate):
                    with self.assertRaisesRegex(state.StateError, "changed during attestation"):
                        state.observe(self.repo)
                self.assertTrue(fired)
                if not commit:
                    (self.repo / "concurrent").unlink()

    def test_same_status_file_and_patch_mutations_are_rejected(self):
        tracked = self.repo / "tracked.txt"
        untracked = self.repo / "notes.txt"
        tracked.write_bytes(b"first\n")
        untracked.write_bytes(b"first\n")
        status = self.git("status", "--porcelain=v1", "-z")
        real_git = state.git
        for case in ("tracked", "untracked", "untracked_mode", "transient_patch"):
            with self.subTest(case=case):
                path = untracked if case.startswith("untracked") else tracked
                original_mode = path.stat().st_mode
                fired = False

                def mutate(repository, *arguments, **options):
                    nonlocal fired
                    if not fired and arguments[0] == "diff" and "--cached" not in arguments:
                        fired = True
                        if case == "untracked_mode":
                            path.chmod(original_mode ^ 0o100)
                        else:
                            path.write_bytes(b"later\n")
                        result = real_git(repository, *arguments, **options)
                        if case == "transient_patch":
                            path.write_bytes(b"first\n")
                        return result
                    return real_git(repository, *arguments, **options)

                with mock.patch.object(state, "git", side_effect=mutate):
                    with self.assertRaisesRegex(state.StateError, "changed during attestation"):
                        state.observe(self.repo)
                self.assertTrue(fired)
                self.assertEqual(self.git("status", "--porcelain=v1", "-z"), status)
                path.chmod(original_mode)
                path.write_bytes(b"first\n")
        captured, patches = state.observe(self.repo)
        state.verify_retained(captured, patches)
        self.assertIn(b"+first", patches["unstaged"])

    def test_missing_leaf_in_second_read_is_attestation_failure(self):
        note = self.repo / "notes.txt"
        note.write_bytes(b"present\n")
        original = state.worktree_files
        call_count = 0

        def observe_files(repository, **scope):
            nonlocal call_count
            call_count += 1
            if call_count == 2:
                note.unlink()
            return original(repository, **scope)

        with mock.patch.object(state, "worktree_files", side_effect=observe_files):
            with self.assertRaisesRegex(state.StateError, "changed during attestation") as failure:
                state.observe(self.repo)
        self.assertIn("missing attested repository file", str(failure.exception.__cause__))

    def test_checkout_in_searchable_ancestor_needs_no_directory_listing(self):
        if not hasattr(os, "O_PATH") or os.geteuid() == 0:
            self.skipTest("requires Linux path descriptors and a non-root user")
        expected = state.observe(self.repo)
        mode = self.root.stat().st_mode
        try:
            self.root.chmod(0o100)
            self.assertEqual(state.observe(self.repo), expected)
        finally:
            self.root.chmod(mode)

    def test_regular_file_change_between_metadata_and_open_rejects_capture(self):
        note = self.repo / "notes.txt"
        note.write_bytes(b"original\n")
        real_stat = state.entry_stat
        fired = False

        def replace_after_stat(directory, leaf):
            nonlocal fired
            observed = real_stat(directory, leaf)
            if leaf == note.name and not fired:
                fired = True
                replacement = self.repo / "replacement"
                replacement.write_bytes(b"original\n")
                replacement.replace(note)
            return observed

        with mock.patch.object(state, "entry_stat", side_effect=replace_after_stat):
            with self.assertRaisesRegex(state.StateError, "repository entry changed during attestation"):
                state.observe(self.repo)
        self.assertTrue(fired)
        captured, patches = state.observe(self.repo)
        state.verify_retained(captured, patches)
        self.assertEqual(captured["untracked"][0]["sha256"], state.digest(b"original\n"))

    def test_dirty_exact_bytes_determinism_and_no_git_mutation(self):
        (self.repo / "tracked.txt").write_bytes(b"staged\x00bytes\n")
        self.git("add", "tracked.txt")
        (self.repo / "tracked.txt").write_bytes(b"unstaged\x00bytes\n")
        (self.repo / "untracked space.txt").write_bytes(b"untracked\xff\n")
        index_before = (self.repo / ".git/index").read_bytes()
        status_before = self.git("status", "--porcelain=v1", "-z")
        captured, patches = state.observe(self.repo)
        self.assertEqual(state.observe(self.repo), (captured, patches))
        self.assertEqual(captured["tracked"][-1]["sha256"], state.digest(b"unstaged\x00bytes\n"))
        self.assertEqual(captured["untracked"][0]["sha256"], state.digest(b"untracked\xff\n"))
        self.assertEqual(captured["status"][-2], {"path": "tracked.txt", "index": "M", "worktree": "M"})
        state.verify_retained(captured, patches)
        c, mapped = self.mapping()
        self.assertFalse(campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]["workspace_clean"])
        self.assertEqual(self.git("rev-parse", "HEAD").strip().decode(), self.baseline)
        self.assertEqual((self.repo / ".git/index").read_bytes(), index_before)
        self.assertEqual(self.git("status", "--porcelain=v1", "-z"), status_before)

    def test_hidden_index_flags_preserve_clean_dirty_and_unknown_observations(self):
        from repository_replay import export

        source = self.repo / "tracked.txt"
        for flag in ("assume-unchanged", "skip-worktree"):
            with self.subTest(flag=flag):
                self.git("update-index", "--" + flag, "--", source.name)
                original_index = (self.repo / ".git/index").read_bytes()
                clean, clean_patches = state.observe(self.repo)
                self.assertTrue(harness.git_clean(self.repo))
                self.assertTrue(clean["workspace_clean"])
                self.assertEqual(clean["index_checks"][0]["outcome"], "matches")
                state.verify_retained(clean, clean_patches)

                source.write_bytes(b"changed behind Git's status\n")
                self.assertEqual(self.git("status", "--porcelain=v1"), b"")
                captured, patches = state.observe(self.repo)
                self.assertFalse(harness.git_clean(self.repo))
                self.assertIs(captured["workspace_clean"], False)
                self.assertEqual(captured["index_checks"][0]["outcome"], "different")
                self.assertEqual(patches["unstaged"], b"")
                state.verify_retained(captured, patches)
                c, mapped = self.mapping()
                lineage = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]
                self.assertIs(lineage["workspace_clean"], False)
                report = state.journey_git_projection("journey-volicord", lineage)
                self.assertEqual(report["observation"]["index_checks"], captured["index_checks"])

                retained = self.root / ("attestation-" + flag)
                retained.mkdir()
                (retained / "repository-state.json").write_bytes(state.encoded(captured))
                for name, content in patches.items():
                    (retained / (name + ".patch")).write_bytes(content)
                with self.assertRaisesRegex(ValueError, "patches do not attest"):
                    export(retained, self.repo, self.root / (flag + ".zip"), [])
                damaged = copy.deepcopy(captured)
                damaged["workspace_clean"] = True
                damaged["fingerprint"] = state.digest(b"dogfood-journey-repository-state\0"
                    + state.encoded({key: value for key, value in damaged.items() if key != "fingerprint"}))
                with self.assertRaisesRegex(state.StateError, "cleanliness contradicts"):
                    state.verify_retained(damaged, patches)

                source.unlink()
                hidden, hidden_patches = state.observe(self.repo)
                self.assertIsNone(hidden["workspace_clean"])
                self.assertFalse(harness.git_clean(self.repo))
                self.assertIn({"path": source.name, "state": "unavailable"}, hidden["tracked"])
                state.verify_retained(hidden, hidden_patches)
                self.assertEqual((self.repo / ".git/index").read_bytes(), original_index)
                source.write_bytes(b"baseline\n")
                self.git("update-index", "--no-" + flag, "--", source.name)

    def replay_inputs(self, captured, patches):
        retained = self.root / "replay-input"
        retained.mkdir(exist_ok=True)
        (retained / "repository-state.json").write_bytes(state.encoded(captured))
        for name, data in patches.items():
            (retained / (name + ".patch")).write_bytes(data)
        return retained, self.root / "replay.zip"

    def replay_cli(self, retained, output):
        return ["-B", str(Path(__file__).with_name("repository_replay.py")),
            "--attestation", str(retained), "--repository", str(self.repo), "--output", str(output)]

    def test_replay_recovers_hidden_executable_change_and_both_patch_stages(self):
        from repository_replay import export

        tracked = self.repo / "tracked.txt"
        self.git("config", "core.filemode", "false")
        tracked.chmod(0o755)
        self.assertEqual(self.git("status", "--porcelain=v1"), b"")
        self.assertFalse(harness.git_clean(self.repo))
        mode_state, mode_patches = state.observe(self.repo)
        self.assertFalse(mode_state["workspace_clean"])
        self.assertIn(b"new mode 100755", mode_patches["unstaged"])
        state.verify_retained(mode_state, mode_patches)
        retained, output = self.replay_inputs(mode_state, mode_patches)
        export(retained, self.repo, output, [])
        output.unlink()

        tracked.write_bytes(b"staged\x00bytes\n")
        self.git("add", "tracked.txt")
        tracked.write_bytes(b"unstaged\x00bytes\n")
        (self.repo / "untracked.txt").write_bytes(b"extra\n")
        captured, patches = state.observe(self.repo)
        retained, output = self.replay_inputs(captured, patches)
        original_index = (self.repo / ".git/index").read_bytes()
        export(retained, self.repo, output, ["untracked.txt"])
        self.assertEqual(output.stat().st_mode & 0o777, 0o600)
        with zipfile.ZipFile(output) as archive:
            self.assertIsNone(archive.testzip())
            self.assertEqual(json.loads(archive.read("repository-state.json")), captured)
            self.assertEqual(archive.read("untracked/untracked.txt"), b"extra\n")
            recreated = self.root / "recreated"
            self.git("clone", "-q", self.repo, recreated)
            for name, flags in (("staged", ["--index"]), ("unstaged", [])):
                subprocess.run(["git", "apply", *flags, "-"], cwd=recreated, check=True,
                    input=archive.read(name + ".patch"))
            self.assertEqual((recreated / tracked.name).read_bytes(), tracked.read_bytes())
            self.assertEqual((recreated / tracked.name).stat().st_mode & 0o100, 0o100)
        self.assertEqual((self.repo / ".git/index").read_bytes(), original_index)

    def test_replay_refuses_normalized_bytes_omitted_from_valid_patches(self):
        from repository_replay import export

        (self.repo / ".gitattributes").write_bytes(b"tracked.txt text eol=crlf\n")
        self.git("add", ".gitattributes")
        self.git("commit", "-qm", "set checkout conversion")
        (self.repo / "tracked.txt").write_bytes(b"baseline\r\n")
        captured, patches = state.observe(self.repo)
        self.assertEqual(patches["unstaged"], b"")
        retained, output = self.replay_inputs(captured, patches)
        with self.assertRaisesRegex(ValueError, "patches do not attest tracked file bytes"):
            export(retained, self.repo, output, [])
        self.assertFalse(output.exists())

    def test_replay_preserves_staged_deletion_with_an_untracked_replacement(self):
        from repository_replay import export

        self.git("rm", "--cached", "tracked.txt")
        (self.repo / "tracked.txt").write_bytes(b"untracked replacement\n")
        captured, patches = state.observe(self.repo)
        retained, output = self.replay_inputs(captured, patches)
        self.assertNotIn("tracked.txt", {item["path"] for item in captured["index"]})
        self.assertEqual(captured["untracked"][0]["path"], "tracked.txt")
        export(retained, self.repo, output, ["tracked.txt"])
        with zipfile.ZipFile(output) as archive:
            self.assertIn(b"deleted file mode", archive.read("staged.patch"))
            self.assertEqual(archive.read("untracked/tracked.txt"), b"untracked replacement\n")

    def test_replay_and_clean_checkout_see_link_replaced_by_regular_file(self):
        from repository_replay import export

        link = self.repo / "alias.txt"
        link.symlink_to("tracked.txt")
        self.git("add", "alias.txt")
        self.git("commit", "-qm", "add link")
        self.git("config", "core.symlinks", "false")
        self.assertTrue(harness.git_clean(self.repo))
        link.unlink()
        link.write_bytes(b"tracked.txt")
        self.assertEqual(self.git("status", "--porcelain=v1"), b"")
        self.assertFalse(harness.git_clean(self.repo))
        captured, patches = state.observe(self.repo)
        self.assertFalse(captured["workspace_clean"])
        self.assertEqual(captured["status"], [{"path": link.name, "index": " ", "worktree": "T"}])
        state.verify_retained(captured, patches)
        retained, output = self.replay_inputs(captured, patches)
        export(retained, self.repo, output, [])
        with zipfile.ZipFile(output) as archive:
            self.assertIn(b"deleted file mode 120000", archive.read("unstaged.patch"))

    def test_replay_publishes_only_complete_stable_zip_and_allows_retry(self):
        import publication
        from repository_replay import export

        tracked = self.repo / "tracked.txt"
        tracked.write_bytes(b"changed\n")
        captured, patches = state.observe(self.repo)
        retained, output = self.replay_inputs(captured, patches)
        write = zipfile.ZipFile.writestr

        def unfinished(archive, name, *args, **kwargs):
            if name == "unstaged.patch":
                raise KeyboardInterrupt
            return write(archive, name, *args, **kwargs)

        def missing(archive, name, *args, **kwargs):
            if name != "unstaged.patch":
                return write(archive, name, *args, **kwargs)

        def wrong(archive, name, content, **kwargs):
            if name == "unstaged.patch":
                content = bytes(len(content))
            return write(archive, name, content, **kwargs)

        def changed(archive, name, *args, **kwargs):
            if name == "unstaged.patch":
                tracked.write_bytes(b"changed during publication\n")
            return write(archive, name, *args, **kwargs)

        for fault, error in ((unfinished, KeyboardInterrupt), (missing, ValueError), (wrong, ValueError),
                (changed, state.StateError)):
            with self.subTest(fault=fault.__name__), mock.patch.object(zipfile.ZipFile, "writestr", fault):
                with self.assertRaises(error):
                    export(retained, self.repo, output, [])
                self.assertFalse(output.exists())
                self.assertEqual(list(self.root.glob(".publication-*")), [])
        tracked.write_bytes(b"changed\n")
        export(retained, self.repo, output, [])
        original = output.read_bytes()
        with self.assertRaises(FileExistsError):
            export(retained, self.repo, output, [])
        self.assertEqual(output.read_bytes(), original)
        output.unlink()
        with mock.patch.object(publication, "_confirm_publication_directory", side_effect=OSError):
            with self.assertRaises(publication.PublicationDurabilityError) as failure:
                export(retained, self.repo, output, [])
        self.assertEqual(failure.exception.publication["effect"], "published")
        with zipfile.ZipFile(output) as archive:
            self.assertIsNone(archive.testzip())
            self.assertEqual(archive.read("unstaged.patch"), patches["unstaged"])

    def test_replay_inside_worktree_excludes_only_its_staged_zip(self):
        from repository_replay import export

        captured, patches = state.observe(self.repo)
        retained, _ = self.replay_inputs(captured, patches)
        output = self.repo / "inside.zip"
        write = zipfile.ZipFile.writestr
        sibling = None

        def add_other_file(archive, name, *args, **kwargs):
            nonlocal sibling
            if name == "unstaged.patch":
                sibling = Path(archive.filename).parent / "unrelated.txt"
                sibling.write_bytes(b"not created by the archive writer")
            return write(archive, name, *args, **kwargs)

        with mock.patch.object(zipfile.ZipFile, "writestr", add_other_file):
            with self.assertRaisesRegex(state.StateError, "changed before publication"):
                export(retained, self.repo, output, [])
        self.assertFalse(output.exists())
        self.assertIsNotNone(sibling)
        self.assertEqual(state.observe(self.repo), (captured, patches))
        export(retained, self.repo, output, [])
        with zipfile.ZipFile(output) as archive:
            self.assertEqual(json.loads(archive.read("repository-state.json")), captured)
            self.assertIsNone(archive.testzip())
        self.assertEqual([item["path"] for item in state.observe(self.repo)[0]["untracked"]], [output.name])

    def test_replay_cli_preserves_utf8_name_bytes_and_executable_mode(self):
        note = self.repo / "한글.txt"
        content = b"exact ZIP content\x00\n"
        note.write_bytes(content)
        note.chmod(0o755)
        captured, patches = state.observe(self.repo)
        retained, output = self.replay_inputs(captured, patches)
        command = [sys.executable, *self.replay_cli(retained, output)]
        missing = subprocess.run(command, capture_output=True, text=True)
        self.assertEqual(missing.returncode, 1)
        self.assertIn("requires explicit inclusion", missing.stderr)
        self.assertFalse(output.exists())

        result = subprocess.run([*command, "--include-untracked", note.name], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(result.stdout)["fingerprint"], captured["fingerprint"])
        with zipfile.ZipFile(output) as archive:
            member = archive.getinfo(f"untracked/{note.name}")
            self.assertEqual(member.external_attr >> 16, 0o100755)
            self.assertEqual(archive.read(member), content)
            self.assertIsNone(archive.testzip())
            state.verify_retained(json.loads(archive.read("repository-state.json")),
                {name: archive.read(f"{name}.patch") for name in patches})

    def test_replay_cli_streams_large_files_under_fixed_memory_limit(self):
        sizes_mib = [24, 24, 24, 24, 104]
        included = []
        for index, size in enumerate(sizes_mib):
            name = f"payload-{index}.bin"
            with (self.repo / name).open("wb") as payload:
                payload.truncate(size * 1024 * 1024)
            included.extend(["--include-untracked", name])
        captured, patches = state.observe(self.repo)
        retained, output = self.replay_inputs(captured, patches)
        bounded = """import os, resource, sys
bound = 96 * 1024 * 1024
resource.setrlimit(resource.RLIMIT_AS, (bound, bound))
os.execv(sys.executable, [sys.executable, *sys.argv[1:]])"""
        result = subprocess.run([sys.executable, "-B", "-c", bounded, *self.replay_cli(retained, output),
            *included], capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(json.loads(result.stdout)["fingerprint"], captured["fingerprint"])
        with zipfile.ZipFile(output) as archive:
            for entry in captured["untracked"]:
                member = archive.getinfo(f"untracked/{entry['path']}")
                self.assertEqual(member.file_size, entry["bytes"])
                with archive.open(member) as content:
                    self.assertEqual(file_digest(content, "sha256").hexdigest(), entry["sha256"])

    def test_replay_refuses_interruption_truncation_and_wrong_archived_bytes(self):
        from repository_replay import export

        note = self.repo / "notes.txt"
        original = b"x" * (2 * state.FILE_CHUNK_BYTES)
        note.write_bytes(original)
        captured, patches = state.observe(self.repo)
        retained, output = self.replay_inputs(captured, patches)
        read = state.regular_file_record

        def interruption(stream, chunk):
            stream.write(chunk)
            raise KeyboardInterrupt

        def truncate(stream, chunk):
            stream.write(chunk)
            note.write_bytes(chunk)

        def wrong_bytes(stream, chunk):
            stream.write(bytes(len(chunk)))

        for fault, error, message in (
            (interruption, KeyboardInterrupt, ""),
            (truncate, state.StateError, "entry changed during attestation"),
            (wrong_bytes, ValueError, "ZIP member bytes changed"),
        ):
            with self.subTest(fault=fault.__name__):
                writes = 0

                def read_file(directory, leaf, observed, name, *, output, expected_size):
                    def write_chunk(chunk):
                        nonlocal writes
                        writes += 1
                        if writes == 1:
                            fault(output, chunk)
                        else:
                            output.write(chunk)

                    destination = output if output is None else SimpleNamespace(write=write_chunk)
                    return read(directory, leaf, observed, name, output=destination, expected_size=expected_size)

                try:
                    with mock.patch.object(state, "regular_file_record", side_effect=read_file):
                        with self.assertRaisesRegex(error, message):
                            export(retained, self.repo, output, [note.name])
                    self.assertGreaterEqual(writes, 1)
                    self.assertFalse(output.exists())
                    self.assertEqual(list(self.root.glob(".publication-*")), [])
                finally:
                    note.write_bytes(original)

        export(retained, self.repo, output, [note.name])
        with zipfile.ZipFile(output) as archive:
            self.assertEqual(archive.read(f"untracked/{note.name}"), original)

    def test_replay_checks_exact_bytes_of_included_file_after_live_verification(self):
        from repository_replay import export

        note = self.repo / "notes.txt"
        note.write_bytes(b"original\n")
        captured, patches = state.observe(self.repo)
        retained, output = self.replay_inputs(captured, patches)
        read = state.read_worktree_entry
        included_reads = 0

        def read_included_file(repository, name, root_fd, **options):
            nonlocal included_reads
            if name == note.name and options.get("output") is not None:
                included_reads += 1
                note.write_bytes(b"modified\n")
            return read(repository, name, root_fd, **options)

        with mock.patch.object(state, "read_worktree_entry", side_effect=read_included_file):
            with self.assertRaisesRegex(ValueError, "untracked file changed"):
                export(retained, self.repo, output, [note.name])
        self.assertEqual(included_reads, 1)
        self.assertFalse(output.exists())
        self.assertEqual(list(self.root.glob(".publication-*")), [])
        note.write_bytes(b"original\n")
        export(retained, self.repo, output, [note.name])
        with zipfile.ZipFile(output) as archive:
            self.assertEqual(archive.read("untracked/" + note.name), b"original\n")

    def test_replay_rechecks_existing_untracked_bytes_and_allows_same_path_retry(self):
        from repository_replay import export

        notes = self.repo / "notes.txt"
        notes.write_bytes(b"original\n")
        captured, patches = state.observe(self.repo)
        retained, _ = self.replay_inputs(captured, patches)
        output = self.repo / "replay.zip"
        real_git = state.git
        fired = False

        def mutate(repository, *arguments, **options):
            nonlocal fired
            if (not fired and arguments[0] == "diff" and "--cached" not in arguments
                    and list(self.repo.glob(".publication-*"))):
                fired = True
                notes.write_bytes(b"modified\n")
            return real_git(repository, *arguments, **options)

        with mock.patch.object(state, "git", side_effect=mutate):
            with self.assertRaisesRegex(state.StateError, "changed during attestation"):
                export(retained, self.repo, output, [notes.name])
        self.assertTrue(fired)
        self.assertFalse(output.exists())
        self.assertEqual(list(self.repo.glob(".publication-*")), [])
        notes.write_bytes(b"original\n")
        export(retained, self.repo, output, [notes.name])
        with zipfile.ZipFile(output) as archive:
            self.assertEqual(archive.read("untracked/" + notes.name), b"original\n")

    def test_replay_rechecks_paths_after_final_leaf_scan(self):
        from repository_replay import export

        notes = self.repo / "notes.txt"
        added = self.repo / "new.txt"
        notes.write_bytes(b"original\n")
        captured, patches = state.observe(self.repo)
        retained, _ = self.replay_inputs(captured, patches)
        output = self.repo / "replay.zip"
        real_files = state.worktree_files

        for change in ("addition", "removal"):
            with self.subTest(change=change):
                reads_while_staged = 0

                def mutate(repository, **scope):
                    nonlocal reads_while_staged
                    files = real_files(repository, **scope)
                    if scope["staged_path"] is not None:
                        reads_while_staged += 1
                        if reads_while_staged == 2:
                            if change == "addition":
                                added.write_bytes(b"new member\n")
                            else:
                                notes.unlink()
                    return files

                with mock.patch.object(state, "worktree_files", side_effect=mutate):
                    with self.assertRaisesRegex(state.StateError, "changed during attestation"):
                        export(retained, self.repo, output, [notes.name])
                self.assertEqual(reads_while_staged, 2)
                self.assertFalse(output.exists())
                self.assertEqual(list(self.repo.glob(".publication-*")), [])
                added.unlink(missing_ok=True)
                notes.write_bytes(b"original\n")

        export(retained, self.repo, output, [notes.name])
        with zipfile.ZipFile(output) as archive:
            evidence = json.loads(archive.read("repository-state.json"))
            self.assertEqual(evidence, captured)
            self.assertEqual(archive.read("untracked/" + notes.name), b"original\n")

    def test_replay_distinguishes_unchanged_untracked_link_from_changed_file(self):
        from repository_replay import export

        link = self.repo / "internal-link"
        link.symlink_to("tracked.txt")
        captured, patches = state.observe(self.repo)
        self.assertEqual(captured["untracked"][0]["state"], "symlink")
        state.verify_retained(captured, patches)
        retained, output = self.replay_inputs(captured, patches)
        with self.assertRaisesRegex(ValueError, r"unsupported untracked file type for replay: 'internal-link' \(symlink\)"):
            export(retained, self.repo, output, [link.name])
        self.assertFalse(output.exists())
        self.assertEqual(state.observe(self.repo), (captured, patches))

        link.unlink()
        link.write_bytes(b"replacement\n")
        with self.assertRaisesRegex(state.StateError, "changed before publication"):
            export(retained, self.repo, output, [link.name])
        self.assertFalse(output.exists())

    def test_hidden_path_with_conversion_is_unverified_without_invoking_filter(self):
        source = self.repo / "tracked.txt"
        (self.repo / ".gitattributes").write_text("tracked.txt text eol=crlf filter=fixture\n")
        self.git("add", ".gitattributes")
        self.git("commit", "-qm", "set checkout conversion")
        self.git("update-index", "--assume-unchanged", "--", source.name)
        self.git("config", "filter.fixture.clean", "touch filter-was-run; cat")
        source.write_bytes(b"baseline\r\n")
        observed, patches = state.observe(self.repo)
        self.assertIsNone(observed["workspace_clean"])
        self.assertFalse(harness.git_clean(self.repo))
        self.assertTrue(observed["index_checks"][0]["normalization_possible"])
        self.assertFalse((self.repo / "filter-was-run").exists())
        state.verify_retained(observed, patches)

    def test_hidden_file_and_index_flags_are_rechecked_after_git_diffs(self):
        self.git("update-index", "--assume-unchanged", "--", "tracked.txt")
        real_git = state.git
        for flag_change in (False, True):
            with self.subTest(flag_change=flag_change):
                def mutate(repository, *args, **options):
                    output = real_git(repository, *args, **options)
                    if args[0] == "diff" and "--cached" not in args:
                        if flag_change:
                            self.git("update-index", "--no-assume-unchanged", "tracked.txt")
                        else:
                            (self.repo / "tracked.txt").write_bytes(b"changed during observation\n")
                    return output
                with mock.patch.object(state, "git", side_effect=mutate):
                    with self.assertRaisesRegex(state.StateError, "changed during attestation"):
                        state.observe(self.repo)
                (self.repo / "tracked.txt").write_bytes(b"baseline\n")
                self.git("update-index", "--assume-unchanged", "--", "tracked.txt")

    def mark_change(self, mapped, kind, work, role, *, completed=False, paths=("tracked.txt",)):
        capture = mapped[(kind, work, role)].capture
        capture.path_observations = (SimpleNamespace(sequence=1, paths=paths),)
        capture.successful_calls = lambda operation: ([SimpleNamespace(
            arguments={"work_state": "completed" if completed else "paused"},
            outcome="succeeded", result={"pre_existing_dirty_paths": []})]
            if operation == "checkpoint_record" else [])

    def boundary_check(self, mapped, kind, work, role, *, sequence=10):
        capture = mapped[(kind, work, role)].capture
        result = subprocess.run(campaign.GIT_STATE_CHECK, shell=True, cwd=self.repo,
            check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        capture.commands = (CommandObservation(sequence, sequence + 1, "fixture-turn", 0,
            {"cmd": campaign.GIT_STATE_CHECK, "workdir": str(self.repo)},
            result.returncode, "exited", result.stdout.decode(), False,
            "fixture-boundary-check", "completed"),)

    def commit_change(self, content):
        (self.repo / "tracked.txt").write_bytes(content)
        self.git("commit", "-qam", "fixture Work")
        return self.git("rev-parse", "HEAD").strip().decode()

    def test_zero_commits_dirty_cross_work_and_final_state_are_observations(self):
        c, mapped = self.mapping()
        for work, role in (("A", "start"), ("A", "resume"), ("B", "start"), ("C", "start")):
            self.mark_change(mapped, "volicord", work, role, completed=True)
        (self.repo / "tracked.txt").write_bytes(b"A B C remain dirty\n")
        result = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]
        self.assertFalse(result["workspace_clean"])
        self.assertEqual(result["commits"]["commits"], [])
        self.assertFalse(result["work_identity_basis"])
        sessions = result["session_git_observations"]
        self.assertEqual([item["work_label"] for item in sessions], ["A", "A", "B", "C"])
        self.assertEqual(len({item["session_id"] for item in sessions}), 4)
        for item in sessions:
            self.assertEqual(item["start_head"], self.baseline)
            self.assertIsNone(item["end_head"])
            self.assertIsNone(item["end_status"])
            self.assertEqual(item["path_correlation_to_final"]["uncorrelated_paths"], ["tracked.txt"])

    def test_multiple_commits_inside_one_work(self):
        c, mapped = self.mapping()
        self.mark_change(mapped, "volicord", "A", "start", completed=True)
        first = self.commit_change(b"first change\n")
        second = self.commit_change(b"second change\n")
        for slot in mapped:
            if slot != ("volicord", "A", "start"):
                mapped[slot].capture.git_revision = second
        result = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]
        self.assertEqual([item["revision"] for item in result["commits"]["commits"]], [first, second])
        session = result["session_git_observations"][0]
        self.assertEqual(len(session["commits_to_next_observation"]["commits"]), 2)
        self.assertEqual(session["path_correlation_to_next_observation"]["correlated_paths"], ["tracked.txt"])
        self.assertIsNone(session["end_status"])

    def test_later_combined_commit_preserves_separate_works_and_path_correlation(self):
        c, mapped = self.mapping()
        for work in ("A", "B", "C"):
            self.mark_change(mapped, "volicord", work, "start", completed=True)
        combined = self.commit_change(b"combined A B C\n")
        result = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]
        self.assertEqual([item["revision"] for item in result["commits"]["commits"]], [combined])
        starts = [item for item in result["session_git_observations"] if item["role"] == "start"]
        self.assertEqual([item["work_label"] for item in starts], ["A", "B", "C"])
        for item in starts:
            self.assertEqual(item["path_correlation_to_final"]["correlated_paths"], ["tracked.txt"])
        self.assertEqual(starts[0]["commits_to_next_observation"]["commits"], [])

    def test_partial_unrelated_or_reverted_commits_are_factual_path_correlation(self):
        c, mapped = self.mapping()
        self.mark_change(mapped, "volicord", "B", "start", completed=True,
                         paths=("tracked.txt", "Z.txt"))
        (self.repo / "Z.txt").write_bytes(b"dirty across Works\n")
        self.commit_change(b"committed hunk\n")
        (self.repo / "tracked.txt").write_bytes(b"committed hunk\nresidual hunk\n")
        result = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]
        observation = result["session_git_observations"][2]
        self.assertFalse(result["workspace_clean"])
        self.assertEqual(observation["path_correlation_to_final"]["correlated_paths"], ["tracked.txt"])
        self.assertEqual(observation["path_correlation_to_final"]["uncorrelated_paths"], ["Z.txt"])
        self.commit_change(b"baseline\n")
        reverted = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]
        self.assertEqual(reverted["session_git_observations"][2]["path_correlation_to_final"]["uncorrelated_paths"],
                         ["Z.txt", "tracked.txt"])

    def test_optional_status_retains_dirty_output_and_numeric_identity(self):
        c, mapped = self.mapping()
        self.mark_change(mapped, "volicord", "B", "start", completed=True)
        (self.repo / "tracked.txt").write_bytes(b"dirty\n")
        self.boundary_check(mapped, "volicord", "B", "start")
        observation = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]["session_git_observations"][2]
        self.assertEqual(observation["end_head"], self.baseline)
        self.assertFalse(observation["end_status"]["workspace_clean"])
        self.assertEqual(observation["end_status"]["status_porcelain"], " M tracked.txt\n")
        self.assertEqual(observation["end_status"]["source_sha256"], mapped[("volicord", "B", "start")].capture.source_sha256)
        self.assertEqual(observation["end_status"]["exit_code"], 0)

    def test_invalid_or_stale_optional_status_does_not_invent_cleanliness_or_block(self):
        c, mapped = self.mapping()
        self.mark_change(mapped, "volicord", "B", "start", completed=True)
        self.commit_change(b"committed\n")
        self.boundary_check(mapped, "volicord", "B", "start")
        capture = mapped[("volicord", "B", "start")].capture
        original = capture.commands[0]
        for field, value in (("exit_code", None), ("output", "success"),
                             ("parsed_command", {"cmd": campaign.GIT_STATE_CHECK, "workdir": str(self.root)})):
            capture.commands = (replace(original, **{field: value}),)
            result = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]["session_git_observations"][2]
            self.assertEqual(result["git_state_observations"], [])
            self.assertIsNone(result["end_status"])
        capture.commands = (original, replace(original, sequence=20, completion_sequence=21,
                            parsed_command={"cmd": "other command"}))
        result = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]["session_git_observations"][2]
        self.assertIsNone(result["end_status"])
        self.assertFalse(result["git_state_observations"][0]["terminal_after_observed_activity"])

    def test_dirty_carryover_is_observed_baseline_without_hunk_attribution(self):
        c, mapped = self.mapping()
        self.mark_change(mapped, "volicord", "A", "resume", completed=True)
        self.mark_change(mapped, "volicord", "B", "start", completed=True)
        capture = mapped[("volicord", "B", "start")].capture
        checkpoint = capture.successful_calls("checkpoint_record")[0]
        checkpoint.result["pre_existing_dirty_paths"] = ["tracked.txt"]
        capture.successful_calls = lambda _operation: [checkpoint]
        result = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]
        carryover = result["dirty_carryover"][1]
        self.assertEqual(carryover["previous_observed_paths_still_dirty"], ["tracked.txt"])
        self.assertFalse(carryover["actor_or_hunk_attribution"])

    def test_absent_git_metadata_keeps_workspace_binding_and_unknown_git_facts(self):
        c, mapped = self.mapping()
        mapped[("volicord", "A", "start")].capture.git_revision = None
        item = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]["session_git_observations"][0]
        self.assertIsNone(item["start_head"])
        self.assertEqual(item["commits_to_next_observation"]["state"], "not_computable")

    def test_path_correlation_preserves_exact_rename_addition_and_deletion_leaves(self):
        c, mapped = self.mapping()
        added = "new path\nZ.txt"
        self.git("mv", "tracked.txt", "renamed space.txt")
        (self.repo / added).write_bytes(b"new\n")
        (self.repo / ".gitignore").unlink()
        self.git("add", "-A")
        self.git("commit", "-qm", "rename addition deletion")
        paths = ("tracked.txt", "renamed space.txt", added, ".gitignore")
        self.mark_change(mapped, "volicord", "B", "start", completed=True, paths=paths)
        item = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]["session_git_observations"][2]
        self.assertEqual(item["path_correlation_to_final"]["correlated_paths"], sorted(paths))
        self.assertEqual(item["path_correlation_to_final"]["uncorrelated_paths"], [])

    def test_optional_git_inspection_and_commit_are_not_product_verification(self):
        self.assertEqual(command_role({"cmd": campaign.GIT_STATE_CHECK}), "inspection")
        self.assertEqual(command_role({"cmd": "git add -- tracked.txt && git commit -m 'Work'"}), "repository_maintenance")

    def test_clean_and_naturally_committed_descendant(self):
        c, mapped = self.mapping()
        self.assertTrue(campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]["workspace_clean"])
        (self.repo / "tracked.txt").write_bytes(b"committed task\n")
        self.git("commit", "-qam", "ordinary task")
        result = campaign.collect_journey_git_evidence(c, mapped)
        self.assertNotEqual(result["journey-volicord"]["final_revision"], self.baseline)
        self.assertTrue(result["journey-volicord"]["workspace_clean"])

    def test_non_descendant_and_reversed_session_history(self):
        c, mapped = self.mapping()
        self.git("checkout", "--orphan", "unrelated")
        self.git("commit", "-qm", "unrelated root")
        with self.assertRaisesRegex(campaign.IntegrityError, "descend"):
            campaign.collect_journey_git_evidence(c, mapped)
        self.git("checkout", "-q", self.baseline)
        (self.repo / "tracked.txt").write_bytes(b"later\n")
        self.git("commit", "-qam", "later")
        later = self.git("rev-parse", "HEAD").strip().decode()
        slots = [slot for slot in mapped if slot[0] == "volicord"]
        mapped[slots[0]].capture.git_revision = later
        result = campaign.collect_journey_git_evidence(c, mapped)["journey-volicord"]
        self.assertEqual([item["revision"] for item in result["ordered_session_revisions"][:2]], [later, self.baseline])

    def test_tracked_and_untracked_tamper_before_publication(self):
        (self.repo / "untracked").write_bytes(b"one")
        captured, patches = state.observe(self.repo)
        for name in ("untracked", "tracked.txt"):
            original = (self.repo / name).read_bytes()
            (self.repo / name).write_bytes(b"tampered")
            with self.assertRaisesRegex(state.StateError, "changed before publication"):
                state.verify(self.repo, captured)
            (self.repo / name).write_bytes(original)
        damaged = copy.deepcopy(captured)
        damaged["untracked"][0]["sha256"] = "0" * 64
        with self.assertRaisesRegex(state.StateError, "fingerprint"):
            state.verify_retained(damaged, patches)
        with self.assertRaisesRegex(state.StateError, "diff"):
            state.verify_retained(captured, {**patches, "unstaged": b"altered"})

    def test_path_escape_wrong_root_and_missing_file_fail(self):
        (self.repo / "escape").symlink_to(self.root / "outside")
        with self.assertRaisesRegex(state.StateError, "escape"):
            state.observe(self.repo)
        (self.repo / "escape").unlink()
        (self.repo / "nested").mkdir()
        with self.assertRaisesRegex(state.StateError, "wrong repository identity"):
            state.observe(self.repo / "nested")
        with self.assertRaisesRegex(state.StateError, "missing"):
            self.file_state("absent")


def check_repository_state_regressions():
    result = unittest.TextTestRunner(verbosity=1).run(unittest.defaultTestLoader.loadTestsFromTestCase(RepositoryStateTests))
    if not result.wasSuccessful():
        raise AssertionError("repository-state regressions failed")


if __name__ == "__main__":
    unittest.main()
