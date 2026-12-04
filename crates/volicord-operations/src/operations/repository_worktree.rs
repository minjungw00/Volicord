use super::{Error, LocalOperations, OperationState};
use sha2::{Digest, Sha256};
use std::{ffi::OsString, path::Path, time::Duration};
use volicord_local_platform::{
    read_regular_file_bounded, CancellationFlag, DirtyObservation, GitWorktreeLayout,
    RepositoryRoot,
};
use volicord_repository_intelligence::RepositoryWorktreeObservation;

const STATUS: &[&str] = &["status", "--porcelain=v2", "-z", "--untracked-files=all"];
const INDEX: &[&str] = &["ls-files", "-v", "--stage", "-z"];
const ATTRIBUTES: &[&str] = &["filter", "text", "eol", "ident", "working-tree-encoding"];
const OUTPUT_LIMIT: u64 = 32 << 20;
const FLAGGED_PATH_LIMIT: usize = 128;
const FLAGGED_BYTE_LIMIT: u64 = 64 << 20;

struct FlaggedEntry<'a> {
    path: &'a str,
    mode: &'a str,
    object: &'a str,
}

fn flagged_entries(index: &[u8]) -> Option<Vec<FlaggedEntry<'_>>> {
    if index.is_empty() {
        return Some(Vec::new());
    }
    let mut flagged = Vec::new();
    for record in index.strip_suffix(b"\0")?.split(|byte| *byte == 0) {
        if record.get(1) != Some(&b' ') {
            return None;
        }
        if !matches!(record[0], b'h' | b'S' | b's') {
            continue;
        }
        if flagged.len() == FLAGGED_PATH_LIMIT {
            return None;
        }
        let (metadata, path) = std::str::from_utf8(&record[2..]).ok()?.split_once('\t')?;
        if path
            .split('/')
            .any(|part| matches!(part, "" | "." | ".." | ".git"))
        {
            return None;
        }
        let mut fields = metadata.split(' ');
        let mode = fields.next()?;
        let object = fields.next()?;
        if !matches!(mode, "100644" | "100755" | "120000")
            || !matches!(object.len(), 40 | 64)
            || !object.bytes().all(|byte| byte.is_ascii_hexdigit())
            || fields.next() != Some("0")
            || fields.next().is_some()
        {
            return None;
        }
        flagged.push(FlaggedEntry { path, mode, object });
    }
    Some(flagged)
}

impl LocalOperations {
    pub(super) fn observe_repository_worktree(
        &self,
        root: &RepositoryRoot,
    ) -> Result<RepositoryWorktreeObservation, Error> {
        let Some(layout) = GitWorktreeLayout::resolve(root.canonical_path()).map_err(|error| {
            Error::with_source("cannot resolve Git worktree for analysis", error)
        })?
        else {
            return Ok(RepositoryWorktreeObservation::NonGit);
        };
        if layout.check_status_controls().is_err() {
            return Ok(RepositoryWorktreeObservation::Unavailable);
        }
        Ok(self
            .read_repository_worktree(root)?
            .unwrap_or(RepositoryWorktreeObservation::Unavailable))
    }

    fn read_repository_worktree(
        &self,
        root: &RepositoryRoot,
    ) -> Result<Option<RepositoryWorktreeObservation>, Error> {
        let Some(status) = self.read_worktree_git(root, STATUS, None)? else {
            return Ok(None);
        };
        let Ok(observation) = DirtyObservation::from_porcelain_v2(&status) else {
            return Ok(None);
        };
        let Some(index) = self.read_worktree_git(root, INDEX, None)? else {
            return Ok(None);
        };
        let Some(flagged) = flagged_entries(&index) else {
            return Ok(None);
        };
        let mut dirty_paths = observation.dirty_paths().to_vec();
        let mut checked = Vec::with_capacity(flagged.len());
        let mut checked_normalization = Vec::new();
        let mut remaining = FLAGGED_BYTE_LIMIT;
        let mut additional = Sha256::new();
        let mut has_additional = false;
        additional.update(b"volicord-git-checked-worktree\0");
        additional.update(observation.fingerprint());
        for entry in flagged {
            let Ok(leaf) = root.read_git_worktree_leaf(Path::new(entry.path), remaining) else {
                return Ok(None);
            };
            remaining -= leaf.bytes.len() as u64;
            let digest = Sha256::digest(&leaf.bytes);
            checked.push((entry.path, leaf.mode, digest));

            if leaf.mode == entry.mode {
                let Some(object) = self.read_worktree_git(
                    root,
                    &["hash-object", "--no-filters", "--stdin"],
                    Some(leaf.bytes),
                )?
                else {
                    return Ok(None);
                };
                let Some(object) = object.strip_suffix(b"\n") else {
                    return Ok(None);
                };
                if object.len() != entry.object.len() || !object.iter().all(u8::is_ascii_hexdigit) {
                    return Ok(None);
                }
                if object == entry.object.as_bytes() {
                    continue;
                }
                if leaf.mode != "120000" {
                    if self.git_may_normalize(root, entry.path)? {
                        return Ok(None);
                    }
                    checked_normalization.push(entry.path);
                }
            }

            has_additional = true;
            additional.update((entry.path.len() as u64).to_be_bytes());
            additional.update(entry.path);
            additional.update(entry.mode);
            additional.update(entry.object);
            additional.update(leaf.mode);
            additional.update(digest);
            dirty_paths.push(entry.path.to_owned());
        }
        if !checked.is_empty() {
            if self.read_worktree_git(root, INDEX, None)?.as_ref() != Some(&index)
                || self.read_worktree_git(root, STATUS, None)?.as_ref() != Some(&status)
            {
                return Ok(None);
            }
            // The index flags can hide a second file change from both Git reads.
            let mut remaining = FLAGGED_BYTE_LIMIT;
            for (path, mode, digest) in checked {
                let Ok(leaf) = root.read_git_worktree_leaf(Path::new(path), remaining) else {
                    return Ok(None);
                };
                remaining -= leaf.bytes.len() as u64;
                if leaf.mode != mode || Sha256::digest(&leaf.bytes) != digest {
                    return Ok(None);
                }
            }
            for path in checked_normalization {
                if self.git_may_normalize(root, path)? {
                    return Ok(None);
                }
            }
        }
        dirty_paths.sort_unstable();
        dirty_paths.dedup();
        Ok(Some(RepositoryWorktreeObservation::Git {
            status_fingerprint: if has_additional {
                format!("sha256:{:x}", additional.finalize())
            } else {
                observation.fingerprint().to_owned()
            },
            dirty_paths,
        }))
    }

    fn read_worktree_git(
        &self,
        root: &RepositoryRoot,
        arguments: &[&str],
        stdin: Option<Vec<u8>>,
    ) -> Result<Option<Vec<u8>>, Error> {
        let result = self.run_child_with_input(
            "git",
            [
                "--no-optional-locks",
                "--no-replace-objects",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.filemode=true",
                "-c",
                "core.symlinks=true",
            ]
            .into_iter()
            .chain(arguments.iter().copied())
            .map(OsString::from),
            Some(root.canonical_path()),
            vec!["git_worktree_status".into()],
            Duration::from_secs(30),
            CancellationFlag::default(),
            stdin,
        )?;
        if result.state != OperationState::Succeeded {
            return Ok(None);
        }
        let outcome = result.value.ok_or_else(|| {
            Error::new("Git worktree observation has no preserved process result")
        })?;
        Ok(read_regular_file_bounded(outcome.stdout.path(), OUTPUT_LIMIT).ok())
    }

    fn git_may_normalize(&self, root: &RepositoryRoot, path: &str) -> Result<bool, Error> {
        let mut arguments = vec!["check-attr", "-z"];
        arguments.extend_from_slice(ATTRIBUTES);
        arguments.extend(["--", path]);
        let Some(bytes) = self.read_worktree_git(root, &arguments, None)? else {
            return Ok(true);
        };
        let Some(bytes) = bytes.strip_suffix(b"\0") else {
            return Ok(true);
        };
        let entries: Vec<_> = bytes.split(|byte| *byte == 0).collect();
        if entries.len() != 3 * ATTRIBUTES.len() {
            return Ok(true);
        }
        let mut text_disabled = false;
        for (entry, attribute) in entries.chunks_exact(3).zip(ATTRIBUTES) {
            if entry[0] != path.as_bytes()
                || entry[1] != attribute.as_bytes()
                || !matches!(entry[2], b"unspecified" | b"unset")
            {
                return Ok(true);
            }
            text_disabled |= *attribute == "text" && entry[2] == b"unset";
        }
        if text_disabled {
            return Ok(false);
        }
        // --default gives a successful and unambiguous value for missing configuration.
        let config = self.read_worktree_git(
            root,
            &[
                "config",
                "--type=bool",
                "--default",
                "false",
                "--get",
                "core.autocrlf",
            ],
            None,
        )?;
        Ok(config.as_deref() != Some(b"false\n"))
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::{analysis_io::read_repository_change_basis, RuntimeLayout};
    use std::{error::Error as StdError, fs, os::unix::fs::PermissionsExt, process::Command};
    use volicord_inquiry::{attribute_repository_changes, ChangeAttribution, RepositoryWorkBasis};
    use volicord_repository_intelligence::RepositoryChangeView;

    fn git(root: &Path, arguments: &[&str]) -> Result<Vec<u8>, Box<dyn StdError>> {
        let result = Command::new("git")
            .current_dir(root)
            .args(arguments)
            .output()?;
        if !result.status.success() {
            return Err(String::from_utf8_lossy(&result.stderr).into_owned().into());
        }
        Ok(result.stdout)
    }

    #[test]
    fn retained_inventory_distinguishes_unavailable_evidence_from_deletion(
    ) -> Result<(), Box<dyn StdError>> {
        let home = tempfile::tempdir()?;
        let repository = home.path().join("repository");
        fs::create_dir(&repository)?;
        let path = repository.join("value.py");
        fs::write(&path, b"value = 1\n")?;
        let operations = LocalOperations::new(RuntimeLayout::new(home.path().join("runtime"))?);
        let project = operations
            .initialize_project("Inventory observation", Some(&repository))?
            .project
            .id;
        let analyze = || -> Result<_, Box<dyn StdError>> {
            let outcome = operations
                .analyze(project, Vec::new())?
                .value
                .ok_or("analysis missing")?;
            Ok(read_repository_change_basis(&outcome.stored_at)?)
        };
        let baseline = analyze()?;
        let compare = |baseline: &_, current: &_| {
            attribute_repository_changes(project, &RepositoryWorkBasis { baseline, current })
        };

        fs::set_permissions(&path, fs::Permissions::from_mode(0o000))?;
        if fs::read(&path).is_err() {
            let unreadable = analyze()?;
            assert!(matches!(
                compare(&baseline, &unreadable),
                ChangeAttribution::Unavailable { .. }
            ));
            assert!(matches!(
                compare(&unreadable, &analyze()?),
                ChangeAttribution::Unavailable { .. }
            ));
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644))?;

        let ignore = repository.join(".gitignore");
        std::os::unix::fs::symlink("value.py", &ignore)?;
        let incomplete = analyze()?;
        assert!(matches!(
            compare(&baseline, &incomplete),
            ChangeAttribution::Unavailable { .. }
        ));
        fs::remove_file(&ignore)?;
        let restored = analyze()?;
        assert!(
            matches!(compare(&baseline, &restored), ChangeAttribution::Attributed { changed_paths, .. }
            if changed_paths.is_empty())
        );

        fs::remove_file(&path)?;
        let deleted = analyze()?;
        assert!(
            matches!(compare(&baseline, &deleted), ChangeAttribution::Attributed { changed_paths, .. }
            if changed_paths == ["value.py"])
        );
        Ok(())
    }

    #[test]
    fn analysis_retains_checked_git_paths_for_work_attribution() -> Result<(), Box<dyn StdError>> {
        let home = tempfile::tempdir()?;
        let repository = home.path().join("repository");
        fs::create_dir(&repository)?;
        let tracked = repository.join("tracked.py");
        fs::write(&tracked, b"value = 1\n")?;
        git(&repository, &["init", "-q"])?;
        git(&repository, &["add", "tracked.py"])?;
        git(
            &repository,
            &[
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "user.name=Fixture",
                "commit",
                "-qm",
                "baseline",
            ],
        )?;
        let operations = LocalOperations::new(RuntimeLayout::new(home.path().join("runtime"))?);
        let project = operations
            .initialize_project("Git observation", Some(&repository))?
            .project
            .id;
        let analyze = || -> Result<_, Box<dyn StdError>> {
            let outcome = operations
                .analyze(project, Vec::new())?
                .value
                .ok_or("analysis missing")?;
            let retained = read_repository_change_basis(&outcome.stored_at)?;
            assert_eq!(retained, *outcome.analysis.change_basis());
            Ok((retained, outcome.repository_observation_basis))
        };
        let raw_status = || git(&repository, &["status", "--porcelain=v2", "-z"]);
        let (clean, clean_equivalence) = analyze()?;
        assert!(clean.repository_worktree.is_available());
        assert!(clean.repository_worktree.dirty_paths().is_empty());

        for (flag, clear) in [
            ("--assume-unchanged", "--no-assume-unchanged"),
            ("--skip-worktree", "--no-skip-worktree"),
        ] {
            git(&repository, &["update-index", flag, "--", "tracked.py"])?;
            let index = fs::read(repository.join(".git/index"))?;
            assert_eq!(analyze()?.1, clean_equivalence);
            fs::write(&tracked, b"value = 2\n")?;
            assert!(raw_status()?.is_empty());
            let (baseline, baseline_equivalence) = analyze()?;
            assert_eq!(baseline.repository_worktree.dirty_paths(), ["tracked.py"]);
            assert!(baseline_equivalence.is_some());
            assert_ne!(baseline_equivalence, clean_equivalence);
            assert_eq!(analyze()?.1, baseline_equivalence);

            fs::write(&tracked, b"value = 3\n")?;
            let (current, current_equivalence) = analyze()?;
            let work = RepositoryWorkBasis {
                baseline: &baseline,
                current: &current,
            };
            assert_eq!(
                attribute_repository_changes(project, &work),
                ChangeAttribution::Attributed {
                    pre_existing_paths: vec!["tracked.py".into()],
                    changed_paths: vec!["tracked.py".into()],
                }
            );
            assert_ne!(baseline_equivalence, current_equivalence);

            fs::remove_file(&tracked)?;
            let (missing, equivalence) = analyze()?;
            assert_eq!(
                missing.repository_worktree,
                RepositoryWorktreeObservation::Unavailable
            );
            assert!(equivalence.is_none());
            assert!(matches!(
                attribute_repository_changes(
                    project,
                    &RepositoryWorkBasis {
                        baseline: &baseline,
                        current: &missing,
                    }
                ),
                ChangeAttribution::Unavailable { .. }
            ));
            assert_eq!(fs::read(repository.join(".git/index"))?, index);
            fs::write(&tracked, b"value = 1\n")?;
            git(&repository, &["update-index", clear, "--", "tracked.py"])?;
        }

        git(&repository, &["config", "core.filemode", "false"])?;
        fs::set_permissions(&tracked, fs::Permissions::from_mode(0o755))?;
        assert!(raw_status()?.is_empty());
        assert_eq!(
            analyze()?.0.repository_worktree.dirty_paths(),
            ["tracked.py"]
        );
        fs::set_permissions(&tracked, fs::Permissions::from_mode(0o644))?;
        assert!(analyze()?.0.repository_worktree.dirty_paths().is_empty());

        git(&repository, &["config", "core.autocrlf", "true"])?;
        git(
            &repository,
            &["update-index", "--assume-unchanged", "--", "tracked.py"],
        )?;
        fs::write(&tracked, b"value = 1\r\n")?;
        let (normalized, equivalence) = analyze()?;
        assert_eq!(
            normalized.repository_worktree,
            RepositoryWorktreeObservation::Unavailable
        );
        assert!(equivalence.is_none());

        git(
            &repository,
            &["update-index", "--no-assume-unchanged", "--", "tracked.py"],
        )?;
        fs::write(&tracked, b"value = 1\n")?;
        git(&repository, &["config", "core.autocrlf", "false"])?;
        let link = repository.join("alias.py");
        std::os::unix::fs::symlink("tracked.py", &link)?;
        git(&repository, &["add", "alias.py"])?;
        git(
            &repository,
            &[
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "user.name=Fixture",
                "commit",
                "-qm",
                "link",
            ],
        )?;
        git(
            &repository,
            &["update-index", "--assume-unchanged", "--", "alias.py"],
        )?;
        assert!(analyze()?.0.repository_worktree.dirty_paths().is_empty());
        fs::remove_file(&link)?;
        std::os::unix::fs::symlink("unavailable.py", &link)?;
        assert!(raw_status()?.is_empty());
        assert_eq!(analyze()?.0.repository_worktree.dirty_paths(), ["alias.py"]);
        git(
            &repository,
            &["update-index", "--no-assume-unchanged", "--", "alias.py"],
        )?;
        git(&repository, &["config", "core.symlinks", "false"])?;
        fs::remove_file(&link)?;
        fs::write(&link, b"tracked.py")?;
        assert!(raw_status()?.is_empty());
        assert_eq!(analyze()?.0.repository_worktree.dirty_paths(), ["alias.py"]);
        Ok(())
    }
}
