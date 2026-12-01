"""Collector/publication/reviewer integration over a real disposable Git target."""
import copy
import errno
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading
from concurrent.futures import ThreadPoolExecutor
import unittest
from unittest.mock import patch

import campaign as c
import campaign_self_test as fixtures
import harness
import repository_state
import review_operations


class EvidenceControlTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.parent = Path(self.temporary.name)
        self.seed = self.parent / "seed"
        self.seed.mkdir()
        self.git(self.seed, "init", "-q")
        self.git(self.seed, "config", "user.name", "Fixture")
        self.git(self.seed, "config", "user.email", "fixture@example.invalid")
        (self.seed / "tracked.txt").write_bytes(b"baseline\n")
        (self.seed / ".gitignore").write_bytes(b".codex/\n")
        self.git(self.seed, "add", ".")
        self.git(self.seed, "commit", "-qm", "baseline")
        baseline = self.git(self.seed, "rev-parse", "HEAD").strip().decode()
        clean = patch.object(harness, "git_clean", return_value=True)
        clean.start()
        self.addCleanup(clean.stop)
        revision = patch.object(fixtures, "REVISION", baseline)
        revision.start()
        self.addCleanup(revision.stop)
        binary = self.parent / "candidate/bin/volicord"
        fixtures.write_fake_binary(binary)
        self.root, self.captures, self.bundles = fixtures.prepared_batch(self.parent, "campaign", binary)
        self.repository = Path(c.load_campaign(self.root)["journeys"]["journey-small-python"]["repository_path"])
        shutil.copytree(self.seed, self.repository, dirs_exist_ok=True)
        self.baseline = baseline

    def git(self, repository, *args):
        return subprocess.run(["git", *args], cwd=repository, check=True,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE).stdout

    def collect(self):
        return c.collect_batch(self.root, self.captures, exporter=fixtures.batch_exporter(self.bundles),
            documenter=fixtures.documenter, snapshotter=fixtures.snapshotter)

    def dirty(self):
        (self.repository / "tracked.txt").write_bytes(b"staged exact bytes\n")
        self.git(self.repository, "add", "tracked.txt")
        (self.repository / "tracked.txt").write_bytes(b"unstaged exact bytes\n")
        (self.repository / "untracked.txt").write_bytes(b"untracked exact bytes\n")

    def test_dirty_target_collection_publishes_exact_attestation_without_mutation(self):
        self.dirty()
        before, patches = repository_state.observe(self.repository)
        index = (self.repository / ".git/index").read_bytes()
        result = self.collect()
        self.assertEqual(result["collection_state"], "collected")
        manifest = c.load_evidence_set(self.root)
        final = next(item for item in manifest["journey_final_evidence"] if item["journey_id"] == "journey-small-python")
        lineage = final["repository_revision_lineage"]
        self.assertEqual(lineage["repository_state"], before)
        self.assertEqual(lineage["final_revision"], self.baseline)
        self.assertFalse(lineage["workspace_clean"])
        self.assertEqual(repository_state.observe(self.repository), (before, patches))
        self.assertEqual((self.repository / ".git/index").read_bytes(), index)
        for key, content in patches.items():
            self.assertEqual((self.root / lineage["attestation_artifacts"][key]).read_bytes(), content)
        # The portable, bounded observation is citable but makes no actor/verification claim.
        files, evidence_index, *_ = review_operations.select_evidence(self.root, manifest, None, include_raw=False)
        evidence = evidence_index["evidence"]["journey-small-python-repository-state"]
        self.assertEqual(c.read_json(self.root / lineage["attestation_artifacts"]["state"]), before)
        self.assertIn(b'"workspace_clean": false', files[evidence["path"]])
        git_surface = evidence_index["evidence"]["journey-small-python-git-observations"]
        git_evidence = json.loads(files[git_surface["path"]])["observation"]
        self.assertFalse(git_evidence["workspace_clean"])
        self.assertEqual(git_evidence["commits"]["commits"], [])
        self.assertEqual(len(git_evidence["session_git_observations"]), 2)
        self.assertFalse(any(item["surface"] in {"work_capture", "resume_capture"}
                             for item in evidence_index["evidence"].values()))
        git_path = self.root / lineage["attestation_artifacts"]["git_observations"]
        original_git = git_path.read_bytes()
        try:
            damaged = json.loads(original_git)
            damaged["observation"]["workspace_clean"] = True
            c.write_json(git_path, damaged)
            with self.assertRaisesRegex(c.CampaignError, "immutable evidence-set artifact changed"):
                repository_state.verify_final_repository_states(self.root, manifest, live=False)
            with self.assertRaises(c.CampaignError):
                c.load_evidence_set(self.root)
        finally:
            git_path.write_bytes(original_git)
        (self.repository / "tracked.txt").write_bytes(b"later ordinary task")
        # Historical inspection does not bind mutable current work to old evidence.
        self.assertEqual(c.load_evidence_set(self.root), manifest)

    def test_naturally_committed_descendant_is_collected(self):
        (self.repository / "tracked.txt").write_bytes(b"committed task\n")
        self.git(self.repository, "commit", "-qam", "task")
        result = self.collect()
        final = next(item for item in result["journey_final_evidence"] if item["journey_id"] == "journey-small-python")
        self.assertNotEqual(final["repository_revision_lineage"]["final_revision"], self.baseline)
        self.assertTrue(final["repository_revision_lineage"]["workspace_clean"])

    def test_hidden_git_change_survives_collection_review_and_copied_lineage(self):
        self.git(self.repository, "update-index", "--skip-worktree", "--", "tracked.txt")
        (self.repository / "tracked.txt").write_bytes(b"changed behind Git status\n")
        self.assertEqual(self.git(self.repository, "status", "--porcelain=v1"), b"")
        self.assert_observation_survives_collection(
            "index_checks", {"path": "tracked.txt", "flags": ["skip_worktree"],
                "index_sha256": repository_state.digest(b"baseline\n"),
                "normalization_possible": False, "outcome": "different"})

    def test_executable_change_survives_collection_review_and_copied_lineage(self):
        self.git(self.repository, "config", "core.filemode", "false")
        (self.repository / "tracked.txt").chmod(0o755)
        self.assertEqual(self.git(self.repository, "status", "--porcelain=v1"), b"")
        self.assert_observation_survives_collection(
            "status", {"path": "tracked.txt", "index": " ", "worktree": "M"})

    def assert_observation_survives_collection(self, field, expected):
        original_index = (self.repository / ".git/index").read_bytes()
        self.assertEqual(self.collect()["collection_state"], "collected")
        manifest = c.load_evidence_set(self.root)
        final = next(item for item in manifest["journey_final_evidence"] if item["journey_id"] == "journey-small-python")
        lineage = final["repository_revision_lineage"]
        self.assertIs(lineage["workspace_clean"], False)
        state = lineage["repository_state"]
        self.assertIn(expected, state[field])
        self.assertEqual((self.repository / ".git/index").read_bytes(), original_index)
        files, index, _ = review_operations.select_evidence(self.root, manifest, None, include_raw=False)
        surface = index["evidence"]["journey-small-python-git-observations"]
        observation = json.loads(files[surface["path"]])["observation"]
        self.assertIs(observation["workspace_clean"], False)
        if field == "status":
            self.assertTrue(state["diffs"]["unstaged"]["bytes"])
        else:
            self.assertEqual(observation[field], state[field])

        self.assert_copied_lineage_survives_withdrawn_checkout(manifest)

    def assert_copied_lineage_survives_withdrawn_checkout(self, manifest):
        import qualification_policy
        import result_lineage

        evaluation = Path(c.evaluate_campaign(self.root, self.parent / "evaluation")["evaluation"])
        qualification = self.parent / "qualification"
        qualification_policy.qualify(self.root, evaluation, qualification, candidate=manifest["candidate_head"])
        copied = self.parent / "copied-lineage"
        result_lineage.publish(self.root, evaluation, [], qualification / "qualification.json", output=copied)
        self.repository.rename(self.parent / "withdrawn-checkout")
        self.assertEqual(c.load_evidence_set(self.root), manifest)
        self.assertEqual(result_lineage.verify(copied)["state"], "verified")

    def test_campaign_retains_native_filename_when_private_zip_cannot_represent_it(self):
        name = os.fsdecode(b"native-\xff.txt")
        content = b"native-name contents\n"
        (self.repository / name).write_bytes(content)
        self.assertEqual(self.collect()["collection_state"], "collected")
        manifest = c.load_evidence_set(self.root)
        final = next(item for item in manifest["journey_final_evidence"]
            if item["journey_id"] == "journey-small-python")
        lineage = final["repository_revision_lineage"]
        state_path = self.root / lineage["attestation_artifacts"]["state"]
        retained = c.read_json(state_path)
        self.assertEqual(retained, lineage["repository_state"])
        self.assertEqual(retained["untracked"], [{"path": name, "state": "file",
            "bytes": len(content), "sha256": repository_state.digest(content)}])
        output = self.parent / "replay.zip"
        result = subprocess.run([sys.executable, "-B", str(Path(__file__).with_name("repository_replay.py")),
            "--attestation", str(state_path.parent), "--repository", str(self.repository),
            "--output", str(output), "--include-untracked", name], capture_output=True, text=True)
        self.assertEqual(result.returncode, 1)
        self.assertIn(f"untracked path cannot be represented in the replay ZIP as UTF-8: {name!r}", result.stderr)
        self.assertNotIn("Traceback", result.stderr)
        self.assertFalse(output.exists())
        self.assertEqual(list(self.parent.glob(".publication-*")), [])
        self.assert_copied_lineage_survives_withdrawn_checkout(manifest)

    def test_interrupted_hidden_file_check_leaves_campaign_unpublished(self):
        self.git(self.repository, "update-index", "--assume-unchanged", "--", "tracked.txt")
        original = self.snapshot_campaign()
        with patch.object(repository_state, "blob_sha256", side_effect=KeyboardInterrupt):
            with self.assertRaises(KeyboardInterrupt):
                self.collect()
        self.assertEqual(self.snapshot_campaign(), original)
        self.assertFalse((self.root / "evidence-set.json").exists())

    def test_cyclic_symlink_is_classified_and_same_campaign_can_retry(self):
        first = self.repository / "local-link"
        second = self.repository / "other-link"
        first.symlink_to(second.name)
        second.symlink_to(first.name)
        before = self.snapshot_campaign()

        def assert_rejected():
            with self.assertRaisesRegex(c.IntegrityError, "cannot resolve repository symlink 'local-link'") as failure:
                self.collect()
            diagnostic = failure.exception.diagnostic
            self.assertEqual(diagnostic["kind"], "dogfood_integrity_rejection")
            self.assertEqual(diagnostic["collection_state"], "rejected")
            self.assertEqual(diagnostic["finding"]["check"], "project_binding")
            self.assertEqual(diagnostic["finding"]["basis"]["error_kind"], "StateError")
            self.assertEqual(self.snapshot_campaign(), before)

        assert_rejected()
        second.unlink()
        verify = c.verify_final_repository_states_for_publication

        def cycle_during_publication(staged):
            if (self.root / "batch-publication.json").is_file():
                second.symlink_to(first.name)
            verify(staged)

        with patch.object(c, "verify_final_repository_states_for_publication", side_effect=cycle_during_publication):
            assert_rejected()
        self.assertTrue(second.is_symlink())

        second.unlink()
        # A dangling, in-scope target preserves the original link text.
        self.assertEqual(self.collect()["collection_state"], "collected")
        manifest = c.load_evidence_set(self.root)
        final = next(item for item in manifest["journey_final_evidence"]
            if item["journey_id"] == "journey-small-python")
        record, = final["repository_revision_lineage"]["repository_state"]["untracked"]
        self.assertEqual(record, {"path": first.name, "state": "symlink",
            "bytes": len(second.name), "sha256": repository_state.digest(os.fsencode(second.name))})
        self.assert_copied_lineage_survives_withdrawn_checkout(manifest)

    def test_multi_commit_work_retains_history_without_terminal_check(self):
        for content in (b"first\n", b"second\n"):
            (self.repository / "tracked.txt").write_bytes(content)
            self.git(self.repository, "commit", "-qam", "ordinary task")
        result = self.collect()
        final = next(item for item in result["journey_final_evidence"]
                     if item["journey_id"] == "journey-small-python")
        history = final["repository_revision_lineage"]["commits"]
        self.assertEqual(len(history["commits"]), 2)
        self.assertTrue(all(item["paths"] == ["tracked.txt"] for item in history["commits"]))

    def test_absent_session_git_metadata_remains_unknown_in_collected_evidence(self):
        for path in self.captures:
            events = [json.loads(line) for line in path.read_text().splitlines()]
            if events[0]["payload"]["cwd"] == str(self.repository):
                events[0]["payload"].pop("git", None)
                path.write_text("".join(json.dumps(event) + "\n" for event in events))
        result = self.collect()
        final = next(item for item in result["journey_final_evidence"]
                     if item["journey_id"] == "journey-small-python")
        for item in final["repository_revision_lineage"]["session_git_observations"]:
            self.assertIsNone(item["start_head"])
            self.assertEqual(item["path_correlation_to_final"]["state"], "not_computable")

    def assert_distinct_works_git_collection(self, *, combined_before_collection):
        # Keep the exact Product candidate as this journey's pinned baseline.
        repository = Path(c.load_campaign(self.root)["journeys"]["journey-volicord"]["repository_path"])
        clone = self.parent / "volicord-clone"
        self.git(c.ROOT, "clone", "--quiet", "--shared", "--no-checkout", str(c.ROOT), str(clone))
        shutil.move(str(clone / ".git"), repository / ".git")
        self.git(repository, "reset", "--hard", "HEAD")
        self.git(repository, "config", "user.name", "Fixture")
        self.git(repository, "config", "user.email", "fixture@example.invalid")
        with (repository / ".git/info/exclude").open("a") as stream:
            stream.write("\n/.codex/\n")
        baseline = self.git(repository, "rev-parse", "HEAD").strip().decode()
        for path in self.captures:
            events = [json.loads(line) for line in path.read_text().splitlines()]
            if events[0]["payload"]["cwd"] != str(repository):
                continue
            events[0]["payload"]["git"]["commit_hash"] = baseline
            # No synthetic commit or status commands: actual Git observations
            # are collected, and the captured canonical identities stay intact.
            events = [event for event in events if not event.get("payload", {}).get("call_id", "").startswith(("commit-", "boundary-"))]
            path.write_text("".join(json.dumps(event) + "\n" for event in events))
        (repository / "work-changes.txt").write_bytes(b"several Works before any commit\n")
        mapped = c.map_batch_rollouts(self.root, self.captures)
        dirty = c.collect_journey_git_evidence(c.load_campaign(self.root), mapped)["journey-volicord"]
        self.assertFalse(dirty["workspace_clean"])
        self.assertEqual(dirty["commits"]["commits"], [])
        # Publish once while dirty. The earlier observation remains usable after
        # a later combined commit; no Work is created or merged by that commit.
        if combined_before_collection:
            self.git(repository, "add", "work-changes.txt")
            self.git(repository, "commit", "-qm", "combined changes")
        self.collect()
        manifest = c.load_evidence_set(self.root)
        final = next(item for item in manifest["journey_final_evidence"] if item["journey_id"] == "journey-volicord")
        self.assertEqual(final["repository_revision_lineage"]["workspace_clean"], combined_before_collection)
        self.assertEqual(len(final["repository_revision_lineage"]["commits"]["commits"]), int(combined_before_collection))
        works = [item for item in manifest["work_evidence"] if item["repository_class"] == "volicord"]
        self.assertEqual(len({item["work_item_id"] for item in works}), 3)
        if not combined_before_collection:
            self.git(repository, "add", "work-changes.txt")
            self.git(repository, "commit", "-qm", "combined changes")
        later = c.collect_journey_git_evidence(c.load_campaign(self.root), mapped)["journey-volicord"]
        self.assertEqual(len(later["commits"]["commits"]), 1)
        self.assertTrue(later["workspace_clean"])
        self.assertEqual(c.load_evidence_set(self.root), manifest)
        evaluated = c.evaluate_campaign(self.root)
        evaluation = c.read_json(self.root / evaluated["evaluation"])
        git_findings = [finding for journey in evaluation["journeys"] for finding in journey["findings"]
                        if finding["check"] == "git_history_observation"]
        self.assertTrue(all(finding["disposition"] == "advisory" for finding in git_findings))

    def test_distinct_works_at_dirty_zero_commit_head_are_collected(self):
        self.assert_distinct_works_git_collection(combined_before_collection=False)

    def test_distinct_works_before_later_combined_commit_are_collected(self):
        self.assert_distinct_works_git_collection(combined_before_collection=True)

    def snapshot_campaign(self):
        return {p.relative_to(self.root).as_posix(): p.read_bytes() for p in self.root.rglob("*")
            if p.is_file() and not p.is_relative_to(self.repository)}

    def test_tracked_or_untracked_mutation_before_publication_is_atomic_rejection(self):
        self.dirty()
        publish = c.publish_batch
        for name in ("tracked.txt", "untracked.txt"):
            original = (self.repository / name).read_bytes()
            before = self.snapshot_campaign()
            def tampered_publish(root, stage, baseline):
                (self.repository / name).write_bytes(b"changed after capture")
                return publish(root, stage, baseline)
            with patch.object(c, "publish_batch", side_effect=tampered_publish):
                with self.assertRaisesRegex(c.IntegrityError, "changed before publication"):
                    self.collect()
            self.assertEqual(self.snapshot_campaign(), before)
            self.assertFalse((self.root / "evidence-set.json").exists())
            self.assertFalse((self.root / "batch-publication.json").exists())
            (self.repository / name).write_bytes(original)

    def test_change_with_same_git_status_during_final_check_rolls_back_installed_files(self):
        self.dirty()
        path = self.repository / "untracked.txt"
        status = self.git(self.repository, "status", "--porcelain=v1", "-z")
        before = self.snapshot_campaign()
        real_git = repository_state.git
        fired = False

        def mutate(repository, *arguments, **options):
            nonlocal fired
            if (not fired and repository == self.repository and arguments[0] == "diff"
                    and "--cached" not in arguments
                    and (self.root / "batch-publication.json").is_file()):
                self.assertTrue((self.root / "evidence-set.json").is_file())
                fired = True
                path.write_bytes(b"changed while publishing\n")
            return real_git(repository, *arguments, **options)

        with patch.object(repository_state, "git", side_effect=mutate):
            with self.assertRaisesRegex(c.IntegrityError, "changed during attestation"):
                self.collect()
        self.assertTrue(fired)
        self.assertEqual(self.git(self.repository, "status", "--porcelain=v1", "-z"), status)
        self.assertEqual(self.snapshot_campaign(), before)
        self.assertFalse((self.root / "evidence-set.json").exists())
        self.assertFalse((self.root / "batch-publication.json").exists())
        self.collect()
        manifest = c.load_evidence_set(self.root)
        final = next(item for item in manifest["journey_final_evidence"]
            if item["journey_id"] == "journey-small-python")
        record, = final["repository_revision_lineage"]["repository_state"]["untracked"]
        self.assertEqual(record["path"], path.name)
        self.assertEqual(record["sha256"], repository_state.digest(path.read_bytes()))

    def test_regular_file_read_failure_at_publication_rolls_back_and_allows_retry(self):
        note = self.repository / "untracked.txt"
        contents = b"exact publication contents\n"
        note.write_bytes(contents)
        note.chmod(0o644)
        before = self.snapshot_campaign()
        read = repository_state.regular_file_record

        for interrupted in (False, True):
            with self.subTest(interrupted=interrupted):
                fired = False

                def after_read(directory, leaf, observed, name, **options):
                    nonlocal fired
                    result = read(directory, leaf, observed, name, **options)
                    if name == note.name and (self.root / "batch-publication.json").is_file():
                        fired = True
                        if interrupted:
                            raise KeyboardInterrupt
                        note.chmod(0o755)
                    return result

                error = KeyboardInterrupt if interrupted else c.IntegrityError
                try:
                    with patch.object(repository_state, "regular_file_record", side_effect=after_read):
                        with self.assertRaises(error) as failure:
                            self.collect()
                    self.assertTrue(fired)
                    if not interrupted:
                        self.assertIn("repository entry changed during attestation", str(failure.exception))
                    self.assertEqual(self.snapshot_campaign(), before)
                    self.assertFalse((self.root / "evidence-set.json").exists())
                    self.assertFalse((self.root / "batch-publication.json").exists())
                finally:
                    note.chmod(0o644)

        self.assertEqual(self.collect()["collection_state"], "collected")
        manifest = c.load_evidence_set(self.root)
        final = next(item for item in manifest["journey_final_evidence"]
            if item["journey_id"] == "journey-small-python")
        record, = final["repository_revision_lineage"]["repository_state"]["untracked"]
        self.assertEqual(record, {"path": note.name, "state": "file",
            "bytes": len(contents), "sha256": repository_state.digest(contents)})
        self.assert_copied_lineage_survives_withdrawn_checkout(manifest)

    def test_new_path_during_last_leaf_scan_rolls_back_and_retry_attests_it(self):
        path = self.repository / "new-during-scan.txt"
        contents = b"added during final scan\n"
        before = self.snapshot_campaign()
        real_files = repository_state.worktree_files
        reads_while_publishing = 0

        def add_path(repository, **scope):
            nonlocal reads_while_publishing
            if repository == self.repository and (self.root / "batch-publication.json").is_file():
                reads_while_publishing += 1
                if reads_while_publishing == 2:
                    self.assertTrue((self.root / "evidence-set.json").is_file())
                    path.write_bytes(contents)
            return real_files(repository, **scope)

        with patch.object(repository_state, "worktree_files", side_effect=add_path):
            with self.assertRaisesRegex(c.IntegrityError, "changed during attestation"):
                self.collect()
        self.assertEqual(reads_while_publishing, 2)
        self.assertEqual(self.snapshot_campaign(), before)
        self.assertFalse((self.root / "evidence-set.json").exists())
        self.assertFalse((self.root / "batch-publication.json").exists())
        self.collect()
        manifest = c.load_evidence_set(self.root)
        final = next(item for item in manifest["journey_final_evidence"]
            if item["journey_id"] == "journey-small-python")
        record, = final["repository_revision_lineage"]["repository_state"]["untracked"]
        self.assertEqual(record, {"path": path.name, "state": "file",
            "bytes": len(contents), "sha256": repository_state.digest(contents)})
        self.assert_copied_lineage_survives_withdrawn_checkout(manifest)

    def test_second_batch_publisher_cannot_overwrite_a_newer_baseline(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            first, second = root / "first-stage", root / "second-stage"
            for path, state in ((root, "before"), (first, "first"), (second, "second")):
                path.mkdir(exist_ok=True)
                c.write_json(path / "campaign.json", {"candidate_head": "a" * 40, "state": state})
                c.write_json(c.inventory_path(path), c.load_inventory(path))
            baseline = {name: (root / name).read_bytes()
                        for name in ("campaign.json", "evidence-inventory.json")}
            journal = root / "batch-publication.json"
            with patch.object(c, "require_current_candidate"), patch.object(c, "verify_candidate_artifacts"), \
                    patch.object(c, "verify_final_repository_states_for_publication"):
                c.publish_batch(root, first, baseline)
                with self.assertRaisesRegex(c.CampaignError, "changed during batch evaluation"):
                    c.publish_batch(root, second, baseline)
            self.assertEqual(c.read_json(root / "campaign.json")["state"], "first")
            self.assertFalse(journal.exists())

    def test_interruption_preserves_the_exact_publication_phase(self):
        baseline = {name: (self.root / name).read_bytes()
                    for name in ("campaign.json", "evidence-inventory.json")}
        stage = self.root / "fixture-stage"
        stage.mkdir()
        for name, value in baseline.items():
            (stage / name).write_bytes(value)
        c.write_json(stage / "campaign.json", {**c.read_json(stage / "campaign.json"), "fixture": True})
        journal = self.root / "batch-publication.json"

        def interrupt(first_target):
            child = os.fork()
            if child == 0:
                original_write, original_copy = c.atomic_write_bytes, c.atomic_copy_file
                def write(path, data):
                    if path == first_target:
                        os._exit(29)
                    original_write(path, data)
                def copy(source, destination):
                    if destination == first_target:
                        os._exit(29)
                    original_copy(source, destination)
                with patch.object(c, "atomic_write_bytes", side_effect=write), \
                        patch.object(c, "atomic_copy_file", side_effect=copy), \
                        patch.object(c, "verify_final_repository_states_for_publication"):
                    try:
                        c.publish_batch(self.root, stage, baseline)
                    finally:
                        os._exit(30)
            _, status = os.waitpid(child, 0)
            self.assertEqual(os.waitstatus_to_exitcode(status), 29)

        # Use a manifest with only the staged fixture files.
        c.write_json(c.inventory_path(stage), c.load_inventory(self.root) | {"artifacts": {}})
        interrupt(journal)
        self.assertFalse(journal.exists())
        self.assertEqual(c.load_campaign(self.root)["collection_state"], "pending")
        shutil.rmtree(stage / "publication-backup")
        interrupt(self.root / "evidence-inventory.json")
        marker = c.read_json(journal)
        self.assertEqual(marker["stage_directory"], stage.name)
        self.assertTrue(marker["artifacts"])
        with self.assertRaisesRegex(c.CampaignError, "batch publication is incomplete"):
            c.load_campaign(self.root)
        with self.assertRaisesRegex(c.CampaignError, "batch publication is incomplete"):
            c.collection_runs.verify_publication(self.root)
        self.assertEqual({name: (self.root / name).read_bytes() for name in baseline}, baseline)

    def test_failed_commit_sync_reports_visible_resource_and_retains_recovery(self):
        import errno
        from publication import PublicationDurabilityError

        initial = c.load_campaign(self.root)
        sample = self.parent / "resource.json"
        c.write_json(sample, initial["naturalistic_memory_evidence"])
        sync = c.sync_directory
        observed = self.root / "resources/observation.json"
        journal = self.root / "batch-publication.json"

        def fail_final_sync(path):
            if path == self.root and observed.exists() and not journal.exists():
                raise OSError(errno.EIO, "fixture: final sync fails")
            sync(path)

        with patch.object(c, "sync_directory", side_effect=fail_final_sync):
            with self.assertRaises(PublicationDurabilityError) as failed:
                c.record_resources(self.root, sample)
        self.assertEqual(failed.exception.publication, {
            "path": str(self.root), "effect": "published", "directory_sync": "unconfirmed"})
        c.verify_inventory(self.root)
        self.assertEqual(sample.read_bytes(), observed.read_bytes())
        self.assertFalse(journal.exists())
        self.assertEqual(len(list(self.root.glob(".batch-intake-*"))), 1)

    def test_lineage_rejects_a_copy_that_does_not_match_its_manifest(self):
        import publication
        import qualification_policy
        import result_lineage

        self.collect()
        manifest = c.load_evidence_set(self.root)
        evaluation = self.root / c.evaluate_campaign(self.root)["evaluation"]
        qualification = self.parent / "qualification"
        qualification_policy.qualify(self.root, evaluation, qualification,
                                     candidate=manifest["candidate_head"])
        member = next(name for name in manifest["artifacts"] if name.endswith(".rollout.jsonl"))
        source = self.root / member
        original = source.read_bytes()
        verify = publication.verify_file_binding

        def changed_while_copying(path, binding, maximum, *, output=None):
            if path != source:
                return verify(path, binding, maximum, output=output)
            try:
                source.write_bytes(original + b"\n")
                return verify(path, binding, maximum, output=output)
            finally:
                source.write_bytes(original)

        destination = self.parent / "lineage"
        with patch.object(publication, "verify_file_binding", side_effect=changed_while_copying):
            with self.assertRaisesRegex(ValueError, "sealed publication input changed"):
                result_lineage.publish(self.root, evaluation, (), qualification / "qualification.json", destination)
        self.assertFalse(destination.exists())
        self.assertEqual(c.load_evidence_set(self.root), manifest)

        with patch.object(publication, "verify_file_binding", side_effect=OSError(errno.ENOSPC, "stage write failed")):
            with self.assertRaises(OSError) as failure:
                result_lineage.publish(self.root, evaluation, (), qualification / "qualification.json", destination)
        self.assertEqual(failure.exception.errno, errno.ENOSPC)
        self.assertFalse(destination.exists())

    def test_nested_publication_synchronizes_new_ancestor_entries(self):
        import publication

        output = self.parent / "new" / "nested" / "result"
        with patch.object(publication, "sync_directory", wraps=publication.sync_directory) as sync, \
             patch.object(publication, "_confirm_publication_directory",
                          wraps=publication._confirm_publication_directory) as confirm:
            publication.publish_directory(output, {"file": b"complete evidence"})
        self.assertEqual([call.args[0] for call in sync.call_args_list[:2]],
                         [self.parent, self.parent / "new"])
        self.assertEqual(confirm.call_args.args[1], output.parent)

    def test_nested_publication_reports_parent_moved_after_installation(self):
        import publication

        parent = self.parent / 'destination'
        moved = self.parent / 'moved'
        parent.mkdir()
        output = parent / 'result'
        rename = publication.rename_directory_no_replace

        def install_then_move(source, destination):
            rename(source, destination)
            parent.rename(moved)
            parent.mkdir()

        with patch.object(publication, 'rename_directory_no_replace', side_effect=install_then_move):
            with self.assertRaises(publication.PublicationDurabilityError) as raised:
                publication.publish_directory(output, {'file': b'complete evidence'})
        self.assertEqual(raised.exception.publication['effect'], 'published')
        self.assertFalse(output.exists())
        self.assertEqual((moved / 'result/file').read_bytes(), b'complete evidence')

    def test_nested_publication_retries_the_first_ancestor_sync(self):
        import publication

        output = self.parent / 'new' / 'nested' / 'result'
        with patch.object(publication, 'sync_directory', side_effect=OSError(errno.EIO, 'sync interrupted')):
            with self.assertRaises(OSError):
                publication.publish_directory(output, {'file': b'complete evidence'})
        self.assertTrue((self.parent / 'new').is_dir())
        self.assertFalse(output.exists())
        with patch.object(publication, 'sync_directory', wraps=publication.sync_directory) as sync:
            publication.publish_directory(output, {'file': b'complete evidence'})
        self.assertIn(self.parent, [call.args[0] for call in sync.call_args_list])

    def test_lineage_binds_source_inventory_when_semantic_verification_reads_it(self):
        import qualification_policy
        import result_lineage

        self.collect()
        manifest = c.load_evidence_set(self.root)
        evaluation = self.root / c.evaluate_campaign(self.root)['evaluation']
        qualified = self.parent / 'qualified'
        qualification_policy.qualify(self.root, evaluation, qualified, candidate=manifest['candidate_head'])
        target = self.parent / 'lineage'
        result_lineage.publish(self.root, evaluation, (), qualified / 'qualification.json', target)

        inventory = target / 'source/evidence-inventory.json'
        data = c.read_json(inventory)
        self.assertTrue(data['artifacts'])
        read = review_operations.bounded_read
        def replace_at_read(path, *args, **kwargs):
            if path == inventory:
                inventory.chmod(0o600)
                c.write_json(inventory, {**data, 'artifacts': {}})
            return read(path, *args, **kwargs)

        with patch.object(review_operations, 'bounded_read', side_effect=replace_at_read):
            with self.assertRaisesRegex(ValueError, 'copied source inventory binding changed'):
                result_lineage.verify(target)

    def test_lineage_binds_nested_artifacts_when_replaying_work(self):
        import qualification_policy
        import result_lineage

        self.collect()
        manifest = c.load_evidence_set(self.root)
        evaluation = self.root / c.evaluate_campaign(self.root)['evaluation']
        qualified = self.parent / 'qualified'
        qualification_policy.qualify(self.root, evaluation, qualified, candidate=manifest['candidate_head'])
        target = self.parent / 'lineage'
        result_lineage.publish(self.root, evaluation, (), qualified / 'qualification.json', target)
        self.assertEqual(result_lineage.verify(target)['state'], 'verified')

        source = target / 'source'
        kind = c.CLASSES[-1]
        work = c.work_labels(kind)[-1]
        descriptor = c.read_json(source / 'tasks/descriptors' / f'{c.work_key(kind, work)}.json')
        evidence = descriptor['evidence']
        documents = c.read_json(source / evidence['generated_documents']['file'])
        formats = next(iter(documents['documents'].values()))['formats']
        document_path = next(iter(formats.values()))['relative_evidence_path']
        snapshot = c.read_json(source / evidence['viewer_snapshot']['file'])
        references = (
            evidence['runtime_summary'], evidence['activation_summary'],
            evidence['captures']['work'], evidence['canonical_bundle'],
            evidence['generated_documents'], evidence['viewer_snapshot'],
            {'file': document_path}, {'file': snapshot['relative_evidence_path']},
        )
        read = harness.read_verified_evidence
        for artifact in references:
            relative = artifact['file']
            path = source / relative
            original = path.read_bytes()
            mode = path.stat().st_mode & 0o777

            def replace_at_replay(reference, directory, **options):
                if isinstance(reference, dict) and reference.get('file') == relative:
                    self.assertIsNotNone(options.get('read_member'))
                    path.chmod(0o600)
                    path.write_bytes(bytes([original[0] ^ 1]) + original[1:])
                return read(reference, directory, **options)

            with self.subTest(artifact=relative):
                try:
                    with patch.object(harness, 'read_verified_evidence', side_effect=replace_at_replay):
                        with self.assertRaisesRegex(ValueError, 'result lineage artifact changed'):
                            result_lineage.verify(target)
                finally:
                    path.chmod(0o600)
                    path.write_bytes(original)
                    path.chmod(mode)

        runtime = source / evidence['runtime_summary']['file']
        activation = source / evidence['activation_summary']['file']
        saved = runtime.with_suffix('.saved')
        runtime_reference = evidence['runtime_summary']

        def replace_with_alias(reference, directory, **options):
            if reference == runtime_reference:
                runtime.rename(saved)
                runtime.symlink_to(activation)
            return read(reference, directory, **options)

        try:
            with patch.object(harness, 'read_verified_evidence', side_effect=replace_with_alias):
                with self.assertRaisesRegex(ValueError, 'symlink review evidence is unsupported'):
                    result_lineage.verify(target)
        finally:
            if saved.exists():
                runtime.unlink()
                saved.rename(runtime)
        self.assertEqual(result_lineage.verify(target)['state'], 'verified')

    def test_lineage_checks_the_exact_evaluation_receipt_and_malformed_package(self):
        import qualification_policy
        import result_lineage

        self.collect()
        manifest = c.load_evidence_set(self.root)
        evaluation = self.root / c.evaluate_campaign(self.root)['evaluation']
        qualification = self.parent / 'qualification'
        qualification_policy.qualify(self.root, evaluation, qualification, candidate=manifest['candidate_head'])
        target = self.parent / 'lineage'
        receipt = evaluation.with_name('receipt.json')
        read = review_operations.bounded_read

        def replaced_at_copy(path, *args, **kwargs):
            return b'{}\n' if path == receipt else read(path, *args, **kwargs)

        with patch.object(review_operations, 'bounded_read', side_effect=replaced_at_copy):
            with self.assertRaisesRegex(ValueError, 'result source changed'):
                result_lineage.publish(self.root, evaluation, (), qualification / 'qualification.json', target)
        self.assertFalse(target.exists())
        result_lineage.publish(self.root, evaluation, (), qualification / 'qualification.json', target)
        self.assertEqual(result_lineage.verify(target)['state'], 'verified')

        outer_receipt = target / 'receipt.json'
        outer_receipt.chmod(0o600)
        outer_receipt.write_bytes(b'[]\n')
        result = subprocess.run(
            [str(c.ROOT / 'rebuild/scripts/dogfood-campaign'), 'verify-result-lineage', '--lineage-root', str(target)],
            capture_output=True, text=True, check=False,
        )
        self.assertEqual(result.returncode, 1)
        self.assertIn('expected a JSON metadata object', json.loads(result.stdout)['error'])
        self.assertEqual(result.stderr, '')

    def test_campaign_diagnosis_returns_a_structured_error_for_non_object_metadata(self):
        root = self.parent / "malformed"
        root.mkdir()
        for data, message in ((b"[]", "expected a JSON metadata object"),
                              (b'{"kind":"phase8_dogfood_campaign","schema_version":9}', "required campaign metadata")):
            (root / "campaign.json").write_bytes(data)
            result = subprocess.run(
                [str(c.ROOT / "rebuild/scripts/dogfood-campaign"), "diagnose", "--campaign-root",
                 str(root), "--output", str(self.parent / "unused")], capture_output=True, text=True,
            )
            self.assertEqual(result.returncode, 1)
            self.assertEqual(json.loads(result.stdout)["status"], "failed")
            self.assertIn(message, json.loads(result.stdout)["error"])
            self.assertEqual(result.stderr, "")

    def test_oversized_resource_evidence_is_rejected_before_reading_payload(self):
        path = self.parent / "resource.json"
        with path.open("wb") as output:
            output.truncate((32 << 20) + 1)
        open_file = Path.open

        def observe(candidate, *args, **kwargs):
            file = open_file(candidate, *args, **kwargs)
            if candidate != path:
                return file
            self.enterContext(patch.object(file, "read", side_effect=AssertionError("oversize payload read")))
            return file

        with patch.object(Path, "open", observe):
            with self.assertRaisesRegex(c.CampaignError, "resource evidence exceeds bound"):
                c.record_resources(self.root, path)
        self.assertFalse((self.root / "resources/observation.json").exists())
        self.assertFalse((self.root / "batch-publication.json").exists())

    def test_resource_writer_reads_state_after_collection_unlocks(self):
        from publication import directory_lock

        started = threading.Event()
        loaded = threading.Event()
        path = self.root / "campaign.json"

        def attach():
            started.set()
            return c.record_resources(self.root, self.root / "unused-resource.json")

        def load(root):
            loaded.set()
            return c.read_json(root / "campaign.json")

        with patch.object(c, "load_campaign_for_mutation", side_effect=load):
            with ThreadPoolExecutor(max_workers=1) as executor:
                with directory_lock(self.root):
                    result = executor.submit(attach)
                    self.assertTrue(started.wait(5))
                    self.assertFalse(loaded.wait(0.1))
                    metadata = c.read_json(path)
                    metadata["collection_state"] = "collected"
                    c.save_campaign(self.root, metadata)
                with self.assertRaisesRegex(c.CampaignError, "uncollected campaign"):
                    result.result(timeout=5)
        self.assertTrue(loaded.is_set())
        self.assertEqual(c.read_json(path)["collection_state"], "collected")

    def test_non_descendant_target_rejected_before_any_publication(self):
        before = self.snapshot_campaign()
        self.git(self.repository, "checkout", "--orphan", "unrelated")
        self.git(self.repository, "commit", "-qm", "unrelated root")
        with self.assertRaisesRegex(c.IntegrityError, "descend"):
            self.collect()
        self.assertEqual(self.snapshot_campaign(), before)


def check_evidence_control_regressions():
    result = unittest.TextTestRunner(verbosity=1).run(unittest.defaultTestLoader.loadTestsFromTestCase(EvidenceControlTests))
    if not result.wasSuccessful():
        raise AssertionError("evidence control integration regressions failed")


if __name__ == "__main__":
    unittest.main()
