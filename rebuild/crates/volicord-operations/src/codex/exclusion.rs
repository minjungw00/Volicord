//! Shared Git exclusions with independent worktree claims.

use super::transaction::{FileChange, FileState};
use super::{conflict, ExclusionEdit, OwnershipManifest};
use crate::Error;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    os::unix::ffi::OsStrExt,
    path::{Component, Path, PathBuf},
};

const BEGIN: &str = "# BEGIN Volicord Codex integration";
const END: &str = "# END Volicord Codex integration";
const CLAIMS: &str = "# Volicord exclusion claims ";
const CONFIG: &str = "/.codex/config.toml";
const MANIFEST: &str = "/.codex/volicord-integration.json";
const VERSION: u32 = 1;

pub(super) struct WorktreeClaims {
    pub current: String,
    pub registered_paths: BTreeSet<String>,
    pub registered_owners: BTreeSet<String>,
    pub registered_roots: BTreeSet<PathBuf>,
    pub unidentified_primary: bool,
}

#[derive(Serialize)]
pub(super) struct UnresolvedPathClaim {
    pub(super) path_sha256: String,
    patterns: Vec<String>,
}

pub(super) fn path_owner(path: &Path) -> String {
    digest(path.as_os_str().as_bytes())
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SharedExclusion {
    version: u32,
    owners: BTreeMap<String, Vec<String>>,
    prior_owner: Option<Vec<String>>,
    edit: Option<ExclusionEdit>,
}

impl SharedExclusion {
    fn new(edit: Option<ExclusionEdit>) -> Self {
        Self {
            version: VERSION,
            owners: BTreeMap::new(),
            prior_owner: None,
            edit,
        }
    }

    fn parse(block: &str) -> Result<Self, Error> {
        let Some(body) = block
            .strip_prefix(BEGIN)
            .and_then(|body| body.strip_prefix('\n'))
            .and_then(|body| body.strip_suffix(END))
            .and_then(|body| body.strip_suffix('\n'))
        else {
            return Err(changed());
        };
        if let Some(line) = body
            .lines()
            .next()
            .and_then(|line| line.strip_prefix(CLAIMS))
        {
            let state: Self = serde_json::from_str(line).map_err(|_| changed())?;
            if state.version != VERSION
                || state.is_empty()
                || state.owners.iter().any(|(owner, paths)| {
                    !is_digest(owner.strip_prefix("git-").unwrap_or(owner)) || !valid_paths(paths)
                })
                || state
                    .prior_owner
                    .as_ref()
                    .is_some_and(|paths| !valid_paths(paths))
                || state
                    .edit
                    .as_ref()
                    .and_then(|edit| edit.separator_prefix_sha256.as_deref())
                    .is_some_and(|value| !is_digest(value))
                || state.render()?.strip_suffix('\n') != Some(block)
            {
                return Err(changed());
            }
            return Ok(state);
        }
        // The earlier single-worktree marker can coexist during an update. Its
        // claim is kept until a matching repository ownership manifest is read.
        let paths: Vec<_> = body.split('\n').map(str::to_owned).collect();
        if !valid_paths(&paths) {
            return Err(changed());
        }
        let mut state = Self::new(None);
        state.prior_owner = Some(paths);
        Ok(state)
    }

    fn render(&self) -> Result<String, Error> {
        let claims = serde_json::to_string(self).map_err(|error| {
            Error::with_source("cannot encode Codex shared exclusion claims", error)
        })?;
        let paths: BTreeSet<_> = self
            .owners
            .values()
            .chain(self.prior_owner.iter())
            .flatten()
            .collect();
        let patterns = paths
            .into_iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n");
        Ok(format!("{BEGIN}\n{CLAIMS}{claims}\n{patterns}\n{END}\n"))
    }

    fn render_with_prior_owner(&self) -> Result<String, Error> {
        if self.owners.is_empty() {
            if let Some(prior) = &self.prior_owner {
                return Ok(format!("{BEGIN}\n{}\n{END}\n", prior.join("\n")));
            }
        }
        self.render()
    }

    fn is_empty(&self) -> bool {
        self.owners.is_empty() && self.prior_owner.is_none()
    }

    fn apply(
        &mut self,
        worktrees: &WorktreeClaims,
        repository: &Path,
        previous: Option<&OwnershipManifest>,
        paths: &[String],
    ) -> Result<(), Error> {
        let prior = previous.map_or(&[][..], |manifest| manifest.excluded_paths.as_slice());
        let owner = &worktrees.current;
        if let Some(current) = self.owners.get(owner) {
            if current != prior
                || previous.and_then(|manifest| manifest.git_owner.as_ref()) != Some(owner)
            {
                return Err(changed());
            }
        } else if !prior.is_empty() {
            let manifest = previous
                .filter(|manifest| manifest.git_owner.is_none())
                .ok_or_else(changed)?;
            let old_key = path_owner(&manifest.repository);
            let at_recorded_path = manifest.repository == repository;
            if self
                .owners
                .get(&old_key)
                .is_some_and(|paths| paths == prior)
                && (at_recorded_path
                    || (!worktrees.registered_paths.contains(&old_key)
                        && std::fs::symlink_metadata(&manifest.repository)
                            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)))
            {
                self.owners.remove(&old_key);
            } else if at_recorded_path && self.prior_owner.as_deref() == Some(prior) {
                self.prior_owner = None;
                self.edit = manifest.exclusion_edit.clone();
            } else {
                return Err(changed());
            }
        }
        // A missing path hash can belong to a moved worktree. Keep it until
        // its matching manifest proves ownership and completes the update.
        self.owners
            .retain(|key, _| !key.starts_with("git-") || worktrees.registered_owners.contains(key));
        if paths.is_empty() {
            self.owners.remove(owner);
        } else {
            self.owners.insert(owner.clone(), paths.to_vec());
        }
        Ok(())
    }
}

pub(super) fn update(
    path: &Path,
    worktrees: &WorktreeClaims,
    repository: &Path,
    previous: Option<&OwnershipManifest>,
    paths: &[String],
) -> Result<FileChange, Error> {
    edit(path, |state| {
        state.apply(worktrees, repository, previous, paths)
    })
}

pub(super) struct ExclusionInspection {
    pub unresolved_path_claims: Vec<UnresolvedPathClaim>,
    pub unattributed_patterns: Vec<String>,
}

pub(super) fn inspect(
    path: &Path,
    worktrees: &WorktreeClaims,
) -> Result<ExclusionInspection, Error> {
    let source = FileState::read(path)?;
    let (_, _, state) = load(source.as_ref())?;
    let unresolved_path_claims = state
        .owners
        .into_iter()
        .filter(|(owner, _)| is_digest(owner) && !worktrees.registered_paths.contains(owner))
        .map(|(path_sha256, patterns)| UnresolvedPathClaim {
            path_sha256,
            patterns,
        })
        .collect();
    Ok(ExclusionInspection {
        unresolved_path_claims,
        unattributed_patterns: state.prior_owner.unwrap_or_default(),
    })
}

pub(super) fn validate_release_path(
    worktrees: &WorktreeClaims,
    previous_path: &Path,
) -> Result<String, Error> {
    if !previous_path.is_absolute()
        || previous_path
            .components()
            .any(|part| part == Component::ParentDir)
    {
        return Err(conflict(
            "release requires the former absolute worktree path",
        ));
    }
    let owner = path_owner(previous_path);
    if worktrees.registered_paths.contains(&owner) {
        return Err(conflict(
            "the former worktree path is still registered by Git",
        ));
    }
    match std::fs::symlink_metadata(previous_path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Ok(_) => return Err(conflict("the former worktree path still exists")),
        Err(error) => {
            return Err(Error::with_source(
                "cannot verify the former worktree path",
                error,
            ))
        }
    }
    Ok(owner)
}

pub(super) fn release_path_claim(path: &Path, owner: &str) -> Result<FileChange, Error> {
    edit(path, |state| {
        state.owners.remove(owner).ok_or_else(|| {
            conflict("there is no retained exclusion for the former worktree path")
        })?;
        Ok(())
    })
}

fn load(
    source: Option<&FileState>,
) -> Result<(String, Option<Range<usize>>, SharedExclusion), Error> {
    let text = source.map_or_else(String::new, |state| state.text.clone());
    let found = block_range(&text)?;
    let state = match &found {
        Some(range) => SharedExclusion::parse(text[range.clone()].trim_end_matches('\n'))?,
        None => SharedExclusion::new(Some(ExclusionEdit {
            created_file: source.is_none(),
            separator_prefix_sha256: (!text.is_empty() && !text.ends_with('\n'))
                .then(|| digest(text.as_bytes())),
        })),
    };
    Ok((text, found, state))
}

fn edit(
    path: &Path,
    change: impl FnOnce(&mut SharedExclusion) -> Result<(), Error>,
) -> Result<FileChange, Error> {
    let source = FileState::read(path)?;
    let (mut text, found, mut state) = load(source.as_ref())?;
    change(&mut state)?;
    match (found, state.is_empty()) {
        (Some(range), false) => text.replace_range(range, &state.render_with_prior_owner()?),
        (None, false) => {
            if state
                .edit
                .as_ref()
                .is_some_and(|edit| edit.separator_prefix_sha256.is_some())
            {
                text.push('\n');
            }
            text.push_str(&state.render()?);
        }
        (Some(range), true) => {
            let separator = text[..range.start].strip_suffix('\n').filter(|prefix| {
                state
                    .edit
                    .as_ref()
                    .and_then(|edit| edit.separator_prefix_sha256.as_deref())
                    .is_some_and(|hash| digest(prefix.as_bytes()) == hash)
                    && (text[range.end..].is_empty() || text[range.end..].starts_with('\n'))
            });
            text.replace_range(separator.map_or(range.start, str::len)..range.end, "");
        }
        (None, true) => {}
    }
    let created = state.edit.is_some_and(|edit| edit.created_file);
    Ok(FileChange::new(
        source,
        (!(created && text.is_empty())).then_some(text),
    ))
}

fn block_range(text: &str) -> Result<Option<Range<usize>>, Error> {
    let mut bounds = text.match_indices(BEGIN).zip(text.match_indices(END));
    let Some(((start, _), (end, _))) = bounds.next() else {
        return if text.contains(BEGIN) || text.contains(END) {
            Err(changed())
        } else {
            Ok(None)
        };
    };
    let end_pos = end + END.len();
    if end <= start
        || text.matches(BEGIN).count() != 1
        || text.matches(END).count() != 1
        || (start != 0 && !text[..start].ends_with('\n'))
        || !text[end_pos..].starts_with('\n')
    {
        return Err(changed());
    }
    Ok(Some(start..end_pos + 1))
}

fn valid_paths(paths: &[String]) -> bool {
    let paths = paths.iter().map(String::as_str);
    paths.clone().eq([MANIFEST]) || paths.eq([CONFIG, MANIFEST])
}

fn is_digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn changed() -> Error {
    conflict("owned repository-local Git exclusion block was changed or removed")
}
