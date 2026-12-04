//! Repository-local Codex integration updates and interruption recovery.

use super::{conflict, exclusion::WorktreeClaims, Error};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};
use volicord_local_platform::{ensure_private_directory, open_regular_file, GitWorktreeLayout};

const FORMAT: &str = "volicord_codex_integration_change";
const VERSION: u32 = 3;
const FILE_BYTE_LIMIT: u64 = 1 << 20;
const PENDING_BYTE_LIMIT: u64 = 32 << 20;

pub(super) fn pending_path(state_home: &Path, repository: &Path) -> Result<PathBuf, Error> {
    recovery_path(state_home, repository, true)
}

fn recovery_path(state_home: &Path, repository: &Path, prepare: bool) -> Result<PathBuf, Error> {
    if !state_home.is_absolute()
        || state_home
            .components()
            .any(|part| part == Component::ParentDir)
    {
        return Err(conflict(
            "Codex recovery requires an absolute user state directory",
        ));
    }
    // Resolve existing ancestors before creating anything, including aliases
    // where the final state directory does not exist yet.
    let mut state_base = None;
    for parent in state_home.ancestors() {
        match fs::canonicalize(parent) {
            Ok(canonical) => {
                let remainder = state_home
                    .strip_prefix(parent)
                    .map_err(|_| conflict("cannot resolve Codex recovery state"))?;
                state_base = Some(canonical.join(remainder));
                break;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(file_error(
                    "cannot resolve Codex recovery state",
                    parent,
                    error,
                ))
            }
        }
    }
    let state_base = state_base.ok_or_else(|| conflict("cannot resolve Codex recovery state"))?;
    let product = state_base.join("volicord");
    let directory = product.join("codex-recovery");
    let repository_key = Sha256::digest(repository.as_os_str().as_bytes());
    let file = format!("{repository_key:x}.json");
    if state_base.starts_with(repository) || directory.starts_with(repository) {
        return Err(conflict(
            "Codex recovery state must be outside the repository",
        ));
    }
    match fs::symlink_metadata(&state_base) {
        Ok(metadata) if metadata.is_dir() && metadata.mode() & 0o022 == 0 => {}
        Ok(_) => {
            return Err(conflict(
                "Codex recovery user state directory is writable by others",
            ))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            if !prepare {
                return Ok(directory.join(file));
            }
            ensure_private_directory(&state_base).map_err(|error| {
                Error::with_source("cannot create private Codex user state", error)
            })?;
        }
        Err(error) => {
            return Err(file_error(
                "cannot inspect Codex user state",
                &state_base,
                error,
            ))
        }
    }
    for path in [&product, &directory] {
        if prepare {
            ensure_private_directory(path).map_err(|error| {
                Error::with_source("cannot prepare private Codex recovery directory", error)
            })?;
        } else {
            match fs::symlink_metadata(path) {
                Ok(metadata) if metadata.is_dir() && metadata.mode() & 0o777 == 0o700 => {}
                Ok(_) => return Err(conflict("Codex recovery directory is not private")),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    return Ok(directory.join(file))
                }
                Err(error) => {
                    return Err(file_error(
                        "cannot inspect Codex recovery directory",
                        path,
                        error,
                    ))
                }
            }
        }
    }
    let directory = fs::canonicalize(&directory).map_err(|error| {
        file_error(
            "cannot identify Codex recovery directory",
            &directory,
            error,
        )
    })?;
    if directory.starts_with(repository) {
        return Err(conflict(
            "Codex recovery state must be outside the repository",
        ));
    }
    Ok(directory.join(file))
}

pub(super) fn integration_pending_path(
    state_home: &Path,
    repository: &Path,
    git: Option<&GitRecoveryBinding>,
) -> Result<PathBuf, Error> {
    let local = pending_path(state_home, repository)?;
    let Some(git) = git else { return Ok(local) };
    match fs::symlink_metadata(&local) {
        Ok(_) => return Err(conflict("an older worktree recovery record requires inspection before Git integration can change")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {},
        Err(error) => return Err(file_error("cannot inspect prior Codex recovery record", &local, error)),
    }
    Ok(shared_pending_path(&local, git))
}

pub(super) fn inspect_shared_pending_path(
    state_home: &Path,
    repository: &Path,
    git: &GitRecoveryBinding,
) -> Result<PathBuf, Error> {
    Ok(shared_pending_path(
        &recovery_path(state_home, repository, false)?,
        git,
    ))
}

fn shared_pending_path(local: &Path, git: &GitRecoveryBinding) -> PathBuf {
    let key = Sha256::digest(git.common.path.as_os_str().as_bytes());
    local.with_file_name(format!("git-{key:x}.json"))
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileState {
    pub text: String,
    mode: u32,
}

impl FileState {
    pub(super) fn read(path: &Path) -> Result<Option<Self>, Error> {
        let file = match open_regular_file(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(file_error(
                    "cannot open Codex integration file",
                    path,
                    error,
                ))
            }
        };
        let mode = file
            .metadata()
            .map_err(|error| file_error("cannot inspect Codex integration file", path, error))?
            .permissions()
            .mode()
            & 0o777;
        let mut bytes = Vec::new();
        file.take(FILE_BYTE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| file_error("cannot read Codex integration file", path, error))?;
        if bytes.len() as u64 > FILE_BYTE_LIMIT {
            return Err(conflict(format!(
                "Codex integration file exceeds {FILE_BYTE_LIMIT} bytes: {}",
                path.display()
            )));
        }
        let text = String::from_utf8(bytes)
            .map_err(|error| Error::with_source("Codex integration file is not UTF-8", error))?;
        Ok(Some(Self { text, mode }))
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct FileChange {
    before: Option<FileState>,
    after: Option<FileState>,
}

impl FileChange {
    pub(super) fn new(before: Option<FileState>, next: Option<String>) -> Self {
        let after = next.map(|text| FileState {
            text,
            mode: before.as_ref().map_or(0o600, |state| state.mode),
        });
        Self { before, after }
    }

    pub(super) fn unchanged(state: Option<FileState>) -> Self {
        Self {
            before: state.clone(),
            after: state,
        }
    }

    pub(super) fn has_effect(&self) -> bool {
        self.before != self.after
    }

    fn validate(&self) -> bool {
        self.before
            .iter()
            .chain(self.after.iter())
            .all(|state| state.mode <= 0o777 && state.text.len() as u64 <= FILE_BYTE_LIMIT)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PendingChange {
    kind: String,
    version: u32,
    repository: PathBuf,
    worktree: WorktreeIdentity,
    git: Option<GitRecoveryBinding>,
    exclusion_path: Option<PathBuf>,
    changes: Vec<FileChange>,
}

#[derive(Clone, Copy, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum SharedRecoveryState {
    Ready,
    LocalOnly,
    RequiresOwner,
    ConflictingContents,
}

#[derive(Serialize)]
pub(super) struct SharedRecoveryInspection {
    journal_sha256: String,
    recorded_worktree: PathBuf,
    state: SharedRecoveryState,
}

#[derive(Serialize)]
pub(super) struct SharedRecoveryOutcome {
    pub changed: bool,
    pub recovered: bool,
    preserved_receipt: PathBuf,
    diagnostic: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct WorktreeIdentity {
    device: u64,
    inode: u64,
    created: Option<(u64, u32)>,
}

impl From<&fs::Metadata> for WorktreeIdentity {
    fn from(metadata: &fs::Metadata) -> Self {
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            created: metadata
                .created()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| (duration.as_secs(), duration.subsec_nanos())),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct GitDirectoryBinding {
    path: PathBuf,
    identity: WorktreeIdentity,
}

impl GitDirectoryBinding {
    fn read(path: &Path) -> Result<Self, Error> {
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| file_error("cannot inspect Codex Git directory", path, error))?;
        if !metadata.is_dir() {
            return Err(conflict("Codex Git control path is not a directory"));
        }
        Ok(Self {
            path: path.to_owned(),
            identity: WorktreeIdentity::from(&metadata),
        })
    }

    fn hash_into(&self, digest: &mut Sha256) {
        let path = self.path.as_os_str().as_bytes();
        digest.update((path.len() as u64).to_le_bytes());
        digest.update(path);
        digest.update(self.identity.device.to_le_bytes());
        digest.update(self.identity.inode.to_le_bytes());
        digest.update([u8::from(self.identity.created.is_some())]);
        if let Some((seconds, nanos)) = self.identity.created {
            digest.update(seconds.to_le_bytes());
            digest.update(nanos.to_le_bytes());
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct GitRecoveryBinding {
    worktree: GitDirectoryBinding,
    common: GitDirectoryBinding,
}

impl GitRecoveryBinding {
    pub(super) fn common_path(&self) -> &Path {
        &self.common.path
    }

    pub(super) fn is_primary(&self) -> bool {
        self.worktree == self.common
    }

    pub(super) fn shares_common_with(&self, other: &Self) -> bool {
        self.common == other.common
    }

    pub(super) fn read(layout: &GitWorktreeLayout) -> Result<Self, Error> {
        Ok(Self {
            worktree: GitDirectoryBinding::read(layout.git_dir())?,
            common: GitDirectoryBinding::read(layout.common_dir())?,
        })
    }

    pub(super) fn exclusion_owner(&self) -> String {
        self.owner_for(&self.worktree)
    }

    fn owner_for(&self, worktree: &GitDirectoryBinding) -> String {
        let mut hash = Sha256::new();
        self.common.hash_into(&mut hash);
        worktree.hash_into(&mut hash);
        format!("git-{:x}", hash.finalize())
    }

    pub(super) fn registered_exclusion_owners(&self) -> Result<Vec<String>, Error> {
        let mut owners = vec![self.owner_for(&self.common)];
        let path = self.common.path.join("worktrees");
        let inspect = |error| {
            file_error(
                "cannot inspect registered Git worktree directories",
                &path,
                error,
            )
        };
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(owners),
            Err(error) => return Err(inspect(error)),
            Ok(metadata) if !metadata.is_dir() => {
                return Err(conflict("Git worktree inventory is not a directory"))
            }
            Ok(_) => {}
        }
        for entry in fs::read_dir(&path).map_err(inspect)? {
            let entry = entry.map_err(inspect)?;
            let kind = entry.file_type().map_err(inspect)?;
            if kind.is_symlink() {
                return Err(conflict("Git worktree inventory contains a symbolic link"));
            }
            if kind.is_dir() {
                owners.push(self.owner_for(&GitDirectoryBinding::read(&entry.path())?));
            }
        }
        Ok(owners)
    }

    fn observe(repository: &Path) -> Result<Option<Self>, Error> {
        GitWorktreeLayout::resolve(repository)
            .map_err(|error| Error::with_source("cannot resolve locked Codex Git layout", error))?
            .as_ref()
            .map(Self::read)
            .transpose()
    }
}

pub(super) struct IntegrationFiles<'a> {
    pub repository: &'a Path,
    pub repository_lock: &'a File,
    pub git: Option<&'a GitRecoveryBinding>,
    pub config: &'a Path,
    pub manifest: &'a Path,
    pub pending: &'a Path,
    pub exclude: Option<&'a Path>,
}

impl IntegrationFiles<'_> {
    fn worktree(&self) -> Result<WorktreeIdentity, Error> {
        let locked = self.repository_lock.metadata().map_err(|error| {
            file_error(
                "cannot identify locked Codex worktree",
                self.repository,
                error,
            )
        })?;
        let current = fs::symlink_metadata(self.repository).map_err(|error| {
            file_error(
                "cannot inspect active Codex worktree",
                self.repository,
                error,
            )
        })?;
        let identity = WorktreeIdentity::from(&locked);
        if !current.is_dir() || WorktreeIdentity::from(&current) != identity {
            return Err(conflict("the Codex worktree changed while locked"));
        }
        if GitRecoveryBinding::observe(self.repository)?.as_ref() != self.git {
            return Err(conflict(
                "the Codex Git worktree or common directory changed while locked",
            ));
        }
        Ok(identity)
    }

    fn targets(&self) -> impl DoubleEndedIterator<Item = &Path> {
        self.exclude.into_iter().chain([self.config, self.manifest])
    }

    fn validate_pending(&self, pending: &PendingChange) -> Result<(), Error> {
        if pending.kind != FORMAT
            || pending.version != VERSION
            || !pending.repository.is_absolute()
            || pending.exclusion_path.as_deref() != self.exclude
            || pending.changes.len() != self.targets().count()
            || !pending.changes.iter().all(FileChange::validate)
        {
            return Err(conflict(
                "pending change does not match the active Codex worktree and integration files",
            ));
        }
        Ok(())
    }

    fn shared_change_state(
        &self,
        pending: &PendingChange,
        worktrees: &WorktreeClaims,
    ) -> Result<SharedRecoveryState, Error> {
        self.validate_pending(pending)?;
        let (owner, current) = pending
            .git
            .as_ref()
            .zip(self.git)
            .filter(|(owner, current)| owner.shares_common_with(current))
            .ok_or_else(|| {
                conflict("pending change belongs to a different Git common directory")
            })?;
        let (exclude, change) = self
            .exclude
            .zip(pending.changes.first())
            .ok_or_else(|| conflict("pending change has no shared exclusion file"))?;
        if !change.has_effect() {
            return Ok(SharedRecoveryState::LocalOnly);
        }
        let observed = FileState::read(exclude)?;
        if observed != change.before && observed != change.after {
            return Ok(SharedRecoveryState::ConflictingContents);
        }
        let own_shared_only = owner == current
            && pending.worktree == self.worktree()?
            && pending
                .changes
                .iter()
                .skip(1)
                .all(|change| !change.has_effect());
        let owner_retired = owner.worktree.path.parent()
            == Some(&owner.common.path.join("worktrees"))
            && !worktrees
                .registered_owners
                .contains(&owner.exclusion_owner())
            && !worktrees
                .registered_paths
                .contains(&super::exclusion::path_owner(&pending.repository))
            && absent(&owner.worktree.path)?
            && absent(&pending.repository)?;
        Ok(if own_shared_only || owner_retired {
            SharedRecoveryState::Ready
        } else {
            SharedRecoveryState::RequiresOwner
        })
    }

    pub(super) fn inspect_shared(
        &self,
        worktrees: &WorktreeClaims,
    ) -> Result<Option<SharedRecoveryInspection>, Error> {
        let Some((pending, bytes)) = read_pending(self.pending)? else {
            return Ok(None);
        };
        let state = self.shared_change_state(&pending, worktrees)?;
        Ok(Some(SharedRecoveryInspection {
            journal_sha256: format!("{:x}", Sha256::digest(&bytes)),
            recorded_worktree: pending.repository,
            state,
        }))
    }

    pub(super) fn recover_shared(
        &self,
        expected: &str,
        worktrees: &WorktreeClaims,
    ) -> Result<SharedRecoveryOutcome, Error> {
        let Some((pending, bytes)) = read_pending(self.pending)? else {
            return Err(conflict("there is no pending shared exclusion change"));
        };
        let digest = format!("{:x}", Sha256::digest(&bytes));
        if expected != digest {
            return Err(conflict(
                "shared recovery receipt changed. Inspect codex exclusions again",
            ));
        }
        match self.shared_change_state(&pending, worktrees)? {
            SharedRecoveryState::Ready => {}
            SharedRecoveryState::ConflictingContents => {
                return Err(conflict(
                    "the shared exclusion file differs from both recorded states",
                ))
            }
            SharedRecoveryState::LocalOnly | SharedRecoveryState::RequiresOwner => {
                return Err(conflict(
                    "this recovery requires the original worktree's enable or disable command",
                ))
            }
        }
        let (path, change) = self
            .exclude
            .zip(pending.changes.first())
            .ok_or_else(|| conflict("pending change has no shared exclusion file"))?;
        let preserved_receipt = self
            .pending
            .with_file_name(format!("recovered-{digest}.json"));
        preserve_pending(self.pending, &preserved_receipt, &bytes)?;
        self.worktree()?;
        let changed = FileState::read(path)? != change.before;
        let diagnostic = match apply_change(path, &change.after, &change.before) {
            Ok(()) => remove(self.pending).err().map(|error| error.to_string()),
            Err(error) if FileState::read(path).is_ok_and(|state| state == change.before) => {
                Some(error.to_string())
            }
            Err(error) => return Err(error),
        };
        Ok(SharedRecoveryOutcome {
            changed,
            recovered: diagnostic.is_none(),
            preserved_receipt,
            diagnostic,
        })
    }

    pub(super) fn recover(
        &self,
        authorize: impl Fn(&Path) -> Result<(), Error>,
    ) -> Result<bool, Error> {
        let recovered_shared = self.recover_at(self.pending, false, &authorize)?;
        let recovered_local = match self.git {
            Some(git) => {
                self.recover_at(&worktree_pending_path(self.pending, git), true, &authorize)?
            }
            None => false,
        };
        Ok(recovered_shared || recovered_local)
    }

    fn recover_at(
        &self,
        path: &Path,
        worktree_only: bool,
        authorize: &impl Fn(&Path) -> Result<(), Error>,
    ) -> Result<bool, Error> {
        let Some((pending, bytes)) = read_pending(path)? else {
            return Ok(false);
        };
        let shared_effect =
            self.git.is_some() && pending.changes.first().is_some_and(FileChange::has_effect);
        self.validate_pending(&pending)?;
        if worktree_only && shared_effect {
            return Err(conflict(
                "pending change does not match the active Codex worktree and integration files",
            ));
        }
        let same_git = pending.git.as_ref() == self.git;
        let same_worktree = pending.worktree == self.worktree()?;
        if !same_worktree
            || !same_git
            || (self.git.is_none() && pending.repository != self.repository)
        {
            // Older Git records used the common path for every edit. Park a
            // local-only record at its original owner's worktree journal so
            // the shared slot is available without touching the owner's files.
            if !worktree_only && !shared_effect {
                if let Some((owner, current)) = pending.git.as_ref().zip(self.git) {
                    if owner.common == current.common && owner != current {
                        park_worktree_pending(path, &worktree_pending_path(path, owner), &bytes)?;
                        return Ok(false);
                    }
                }
            }
            return Err(conflict(format!(
                "pending change does not match the active Codex worktree; retry from the worktree that started the change (recorded at {}), or inspect the preserved recovery record at {} if that worktree is unavailable",
                pending.repository.display(),
                path.display(),
            )));
        }
        for (path, change) in self.targets().zip(&pending.changes) {
            if change.has_effect() {
                authorize(path)?;
            }
        }
        self.rollback(path, &pending.changes)
    }

    pub(super) fn commit(
        &self,
        config: FileChange,
        manifest: FileChange,
        exclude: Option<FileChange>,
    ) -> Result<(), Error> {
        self.commit_changes(config, manifest, exclude, true)
    }

    pub(super) fn commit_exclusions(&self, exclude: FileChange) -> Result<(), Error> {
        self.commit_changes(
            FileChange::unchanged(None),
            FileChange::unchanged(None),
            Some(exclude),
            false,
        )
    }

    fn commit_changes(
        &self,
        config: FileChange,
        manifest: FileChange,
        exclude: Option<FileChange>,
        compare_unchanged: bool,
    ) -> Result<(), Error> {
        let worktree = self.worktree()?;
        let shared_effect = exclude.as_ref().is_some_and(FileChange::has_effect);
        let local_pending = self
            .git
            .filter(|_| !shared_effect)
            .map(|git| worktree_pending_path(self.pending, git));
        let pending_path = local_pending.as_deref().unwrap_or(self.pending);
        let changes: Vec<_> = exclude.into_iter().chain([config, manifest]).collect();
        if changes.len() != self.targets().count() || !changes.iter().all(FileChange::validate) {
            return Err(conflict("Codex integration change exceeds its file bounds"));
        }
        for (path, change) in self
            .targets()
            .zip(&changes)
            .filter(|(_, change)| compare_unchanged || change.has_effect())
        {
            if FileState::read(path)? != change.before {
                return Err(conflict(format!(
                    "file changed during Codex preparation: {}",
                    path.display()
                )));
            }
        }
        if changes.iter().all(|change| change.before == change.after) {
            return Ok(());
        }
        let pending = PendingChange {
            kind: FORMAT.into(),
            version: VERSION,
            repository: self.repository.into(),
            worktree,
            git: self.git.cloned(),
            exclusion_path: self.exclude.map(Path::to_path_buf),
            changes,
        };
        let encoded = serde_json::to_vec(&pending).map_err(|error| {
            Error::with_source("cannot encode pending Codex integration change", error)
        })?;
        if encoded.len() as u64 > PENDING_BYTE_LIMIT {
            return Err(conflict(
                "pending Codex integration change exceeds its byte bound",
            ));
        }
        write_atomic(pending_path, &encoded, 0o600, false)?;

        let apply = || {
            for (path, change) in self
                .targets()
                .zip(&pending.changes)
                .filter(|(_, change)| change.has_effect())
            {
                self.worktree()?;
                apply_change(path, &change.before, &change.after)?;
            }
            Ok(())
        };
        if let Err(error) = apply() {
            return match self.rollback(pending_path, &pending.changes) {
                Ok(_) => Err(error),
                Err(recovery) => Err(Error::with_source(
                    format!("Codex integration change failed ({error}). Retry after resolving pending recovery"),
                    recovery,
                )),
            };
        }
        remove(pending_path)
    }

    fn rollback(&self, pending_path: &Path, changes: &[FileChange]) -> Result<bool, Error> {
        self.worktree()?;
        let mut changed = false;
        for (path, change) in self
            .targets()
            .zip(changes)
            .filter(|(_, change)| change.has_effect())
        {
            let current = FileState::read(path)?;
            if current != change.before && current != change.after {
                return Err(conflict(format!(
                    "file changed outside the pending Codex integration update: {}",
                    path.display()
                )));
            }
            changed |= current != change.before;
        }
        for (path, change) in self
            .targets()
            .rev()
            .zip(changes.iter().rev())
            .filter(|(_, change)| change.has_effect())
        {
            self.worktree()?;
            apply_change(path, &change.after, &change.before)?;
        }
        remove(pending_path)?;
        Ok(changed)
    }
}

fn worktree_pending_path(shared: &Path, git: &GitRecoveryBinding) -> PathBuf {
    shared.with_file_name(format!("worktree-{}.json", git.exclusion_owner()))
}

fn park_worktree_pending(shared: &Path, local: &Path, bytes: &[u8]) -> Result<(), Error> {
    preserve_pending(shared, local, bytes)?;
    remove(shared)
}

fn preserve_pending(shared: &Path, local: &Path, bytes: &[u8]) -> Result<(), Error> {
    match read_pending(local)? {
        None => write_atomic(local, bytes, 0o600, false)?,
        Some((_, existing)) if existing == bytes => {}
        Some(_) => {
            return Err(conflict(format!(
                "the same worktree has different pending Codex changes at {} and {}",
                shared.display(),
                local.display(),
            )))
        }
    }
    Ok(())
}

fn absent(path: &Path) -> Result<bool, Error> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(file_error(
            "cannot establish whether the recorded worktree is retired",
            path,
            error,
        )),
    }
}

fn read_pending(path: &Path) -> Result<Option<(PendingChange, Vec<u8>)>, Error> {
    let file = match open_regular_file(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(file_error(
                "cannot read pending Codex integration change",
                path,
                error,
            ))
        }
    };
    let metadata = file.metadata().map_err(|error| {
        file_error(
            "cannot inspect pending Codex integration change",
            path,
            error,
        )
    })?;
    let directory = fs::metadata(
        path.parent()
            .ok_or_else(|| conflict("Codex recovery has no directory"))?,
    )
    .map_err(|error| file_error("cannot inspect Codex recovery directory", path, error))?;
    if metadata.uid() != directory.uid()
        || directory.mode() & 0o777 != 0o700
        || metadata.mode() & 0o777 != 0o600
        || metadata.nlink() != 1
        || metadata.len() > PENDING_BYTE_LIMIT
    {
        return Err(conflict(
            "pending Codex integration change lacks private file ownership",
        ));
    }
    let mut bytes = Vec::new();
    file.take(PENDING_BYTE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| file_error("cannot read pending Codex integration change", path, error))?;
    if bytes.len() as u64 > PENDING_BYTE_LIMIT {
        return Err(conflict(
            "pending Codex integration change exceeds its byte bound",
        ));
    }
    let pending: PendingChange = serde_json::from_slice(&bytes).map_err(|error| {
        Error::with_source("pending Codex integration change is corrupt", error)
    })?;
    Ok(Some((pending, bytes)))
}

fn apply_change(
    path: &Path,
    before: &Option<FileState>,
    after: &Option<FileState>,
) -> Result<(), Error> {
    let current = FileState::read(path)?;
    if &current == after {
        return Ok(());
    }
    if &current != before {
        return Err(conflict(format!(
            "file changed during Codex integration update: {}",
            path.display()
        )));
    }
    match after {
        Some(state) => write_atomic(path, state.text.as_bytes(), state.mode, before.is_some()),
        None => remove(path),
    }
}

fn write_atomic(path: &Path, bytes: &[u8], mode: u32, replace: bool) -> Result<(), Error> {
    let parent = path
        .parent()
        .ok_or_else(|| conflict("Codex integration file has no directory"))?;
    fs::create_dir_all(parent)
        .map_err(|error| file_error("cannot create Codex integration parent", parent, error))?;
    let mut nonce = [0_u8; 16];
    getrandom::fill(&mut nonce)
        .map_err(|error| Error::with_source("cannot allocate Codex staging name", error))?;
    let stage = parent.join(format!(
        ".volicord-codex-{:032x}.tmp",
        u128::from_le_bytes(nonce)
    ));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&stage)
        .map_err(|error| file_error("cannot create Codex staging file", &stage, error))?;
    let result = (|| -> io::Result<()> {
        file.set_permissions(fs::Permissions::from_mode(mode))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        if replace {
            fs::rename(&stage, path)?;
        } else {
            match volicord_local_platform::publish_file_no_replace(&stage, path)
                .map_err(io::Error::other)?
            {
                volicord_local_platform::NoReplacePublicationOutcome::DestinationExists => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "Codex integration destination exists",
                    ));
                }
                volicord_local_platform::NoReplacePublicationOutcome::Published { .. } => {}
            }
        }
        File::open(parent)?.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(&stage);
    }
    result.map_err(|error| file_error("cannot publish Codex integration file", path, error))
}

fn remove(path: &Path) -> Result<(), Error> {
    match fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result
            .and_then(|()| File::open(path.parent().unwrap_or(path))?.sync_all())
            .map_err(|error| file_error("cannot remove Codex integration file", path, error)),
    }
}

fn file_error(action: &str, path: &Path, error: io::Error) -> Error {
    Error::with_source(format!("{action}: {}", path.display()), error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interrupted_integration_rolls_back_and_preserves_conflicting_edits(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let config = root.path().join("config.toml");
        let manifest = root.path().join("ownership.json");
        let state = tempfile::tempdir()?;
        let pending = pending_path(state.path(), root.path())?;
        let repository_lock = super::super::lock_repository(root.path())?;
        let files = IntegrationFiles {
            repository: root.path(),
            repository_lock: &repository_lock,
            git: None,
            config: &config,
            manifest: &manifest,
            pending: &pending,
            exclude: None,
        };
        write_atomic(&config, b"prior", 0o640, false)?;
        let change = PendingChange {
            kind: FORMAT.into(),
            version: VERSION,
            repository: root.path().into(),
            worktree: files.worktree()?,
            git: None,
            exclusion_path: None,
            changes: vec![
                FileChange::new(FileState::read(&config)?, Some("planned".into())),
                FileChange::new(None, Some("manifest".into())),
            ],
        };
        write_atomic(&pending, &serde_json::to_vec(&change)?, 0o600, false)?;
        apply_change(&config, &change.changes[0].before, &change.changes[0].after)?;
        fs::set_permissions(&pending, fs::Permissions::from_mode(0o644))?;
        assert!(files.recover(|_| Ok(())).is_err());
        assert_eq!(fs::read(&config)?, b"planned");
        fs::set_permissions(&pending, fs::Permissions::from_mode(0o600))?;
        write_atomic(&manifest, b"user edit", 0o600, false)?;
        assert!(files.recover(|_| Ok(())).is_err());
        assert_eq!(fs::read(&manifest)?, b"user edit");
        assert_eq!(fs::read(&config)?, b"planned");
        fs::remove_file(&manifest)?;
        assert!(files.recover(|_| Ok(()))?);
        assert_eq!(FileState::read(&config)?, change.changes[0].before);
        assert!(!pending.exists());
        assert!(!files.recover(|_| Ok(()))?);
        files.commit(
            FileChange::new(FileState::read(&config)?, Some("planned".into())),
            FileChange::new(None, Some("manifest".into())),
            None,
        )?;
        assert_eq!(fs::read(&config)?, b"planned");
        assert_eq!(fs::read(&manifest)?, b"manifest");
        Ok(())
    }

    #[test]
    fn pending_change_cannot_roll_back_a_replacement_worktree(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let repository = root.path().join("worktree");
        fs::create_dir(&repository)?;
        let config = repository.join("config.toml");
        let manifest = repository.join("ownership.json");
        let state = tempfile::tempdir()?;
        let pending = pending_path(state.path(), &repository)?;
        fs::write(&config, b"original settings")?;
        let previous = FileState::read(&config)?;
        let change = PendingChange {
            kind: FORMAT.into(),
            version: VERSION,
            repository: repository.clone(),
            worktree: WorktreeIdentity::from(&fs::metadata(&repository)?),
            git: None,
            exclusion_path: None,
            changes: vec![
                FileChange::new(previous, Some("same settings".into())),
                FileChange::new(None, None),
            ],
        };
        let bytes = serde_json::to_vec(&change)?;
        write_atomic(&pending, &bytes, 0o600, false)?;
        fs::rename(&repository, root.path().join("old-worktree"))?;
        fs::create_dir(&repository)?;
        apply_change(&config, &None, &change.changes[0].after)?;
        let repository_lock = super::super::lock_repository(&repository)?;
        let files = IntegrationFiles {
            repository: &repository,
            repository_lock: &repository_lock,
            git: None,
            config: &config,
            manifest: &manifest,
            pending: &pending,
            exclude: None,
        };
        assert!(files
            .recover(|_| Ok(()))
            .unwrap_err()
            .to_string()
            .contains("does not match the active Codex worktree"));
        assert_eq!(fs::read(&config)?, b"same settings");
        assert_eq!(fs::read(&pending)?, bytes);
        Ok(())
    }

    #[test]
    fn interrupted_linked_integration_recovers_from_its_current_git_location(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let fixture = tempfile::tempdir()?;
        let primary = fixture.path().join("primary");
        let linked = fixture.path().join("linked");
        let moved = fixture.path().join("moved");
        let state = fixture.path().join("state");
        fs::create_dir(&primary)?;
        let git = || {
            let mut command = std::process::Command::new("git");
            command.current_dir(&primary);
            command
        };
        assert!(git().args(["init", "-q"]).status()?.success());
        assert!(git()
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "--allow-empty",
                "-qm",
                "fixture",
            ])
            .status()?
            .success());
        assert!(git()
            .args(["worktree", "add", "-q", "-b", "linked"])
            .arg(&linked)
            .status()?
            .success());
        let config = linked.join(".codex/config.toml");
        fs::create_dir_all(config.parent().ok_or("config directory")?)?;
        let before = "model = \"before\"\n";
        let after = "model = \"after\"\n";
        fs::write(&config, before)?;
        let exclude = primary.join(".git/info/exclude");
        let original_exclude = fs::read(&exclude)?;
        let binding = GitRecoveryBinding::observe(&linked)?.ok_or("Git binding")?;
        let pending = integration_pending_path(&state, &linked, Some(&binding))?;
        let change = PendingChange {
            kind: FORMAT.into(),
            version: VERSION,
            repository: linked.clone(),
            worktree: WorktreeIdentity::from(&fs::metadata(&linked)?),
            git: Some(binding),
            exclusion_path: Some(exclude.clone()),
            changes: vec![
                FileChange::new(
                    FileState::read(&exclude)?,
                    Some("# interrupted edit\n".into()),
                ),
                FileChange::new(FileState::read(&config)?, Some(after.into())),
                FileChange::unchanged(None),
            ],
        };
        let bytes = serde_json::to_vec(&change)?;
        write_atomic(&pending, &bytes, 0o600, false)?;
        for (path, change) in [&exclude, &config].into_iter().zip(&change.changes) {
            apply_change(path, &change.before, &change.after)?;
        }
        assert!(git()
            .args(["worktree", "move"])
            .arg(&linked)
            .arg(&moved)
            .status()?
            .success());
        let wrong_worktree = super::super::disable(&primary, &state).unwrap_err();
        assert!(wrong_worktree
            .to_string()
            .contains("retry from the worktree"));
        assert_eq!(fs::read(&pending)?, bytes);
        assert_eq!(fs::read(&exclude)?, b"# interrupted edit\n");
        assert_eq!(fs::read_to_string(moved.join(".codex/config.toml"))?, after);
        assert_eq!(super::super::disable(&moved, &state)?["recovered"], true);
        assert!(!pending.exists());
        assert_eq!(fs::read(&exclude)?, original_exclude);
        assert_eq!(
            fs::read_to_string(moved.join(".codex/config.toml"))?,
            before
        );

        let mut local = change;
        local.repository = moved.clone();
        local.changes[0] = FileChange::unchanged(FileState::read(&exclude)?);
        let bytes = serde_json::to_vec(&local)?;
        let local_path = worktree_pending_path(&pending, local.git.as_ref().ok_or("Git binding")?);
        let moved_config = moved.join(".codex/config.toml");
        write_atomic(&pending, &bytes, 0o600, false)?;
        fs::write(&moved_config, after)?;
        // Leave both copies to emulate interruption after the durable copy.
        write_atomic(&local_path, &bytes, 0o600, false)?;
        assert_eq!(super::super::disable(&primary, &state)?["changed"], false);
        assert!(!pending.exists());
        assert_eq!(fs::read(&local_path)?, bytes);
        fs::write(&exclude, b"# a surviving sibling updated the exclusion\n")?;
        assert_eq!(super::super::disable(&moved, &state)?["recovered"], true);
        assert!(!local_path.exists());
        assert_eq!(fs::read_to_string(&moved_config)?, before);
        assert_eq!(
            fs::read(&exclude)?,
            b"# a surviving sibling updated the exclusion\n"
        );

        // A permanently removed worktree also leaves the shared slot usable.
        fs::write(&moved_config, after)?;
        write_atomic(&pending, &bytes, 0o600, false)?;
        assert!(git()
            .args(["worktree", "remove", "--force"])
            .arg(&moved)
            .status()?
            .success());
        let executable = fixture.path().join("volicord");
        write_atomic(&executable, b"fixture executable", 0o755, false)?;
        write_atomic(
            &fixture.path().join("volicord-mcp"),
            b"fixture executable",
            0o755,
            false,
        )?;
        let runtime = fixture.path().join("runtime");
        super::super::enable(&primary, &runtime, &executable, &state)?;
        assert_eq!(super::super::disable(&primary, &state)?["changed"], true);
        assert!(!pending.exists());
        assert_eq!(fs::read(&local_path)?, bytes);
        assert_eq!(
            fs::read(&exclude)?,
            b"# a surviving sibling updated the exclusion\n"
        );
        let shared_before = fs::read(&exclude)?;
        let staged = "# staged for removed worktree\n";
        local.changes[0] = FileChange::new(FileState::read(&exclude)?, Some(staged.into()));
        let orphan = serde_json::to_vec(&local)?;
        write_atomic(&pending, &orphan, 0o600, false)?;
        fs::write(&exclude, staged)?;
        use super::super::{exclusions, ExclusionAction};
        let status = exclusions(&primary, Some(&state), ExclusionAction::Inspect)?;
        let shared = &status["shared_recovery"];
        let digest = shared["journal_sha256"].as_str().ok_or("recovery digest")?;
        assert_eq!(shared["state"], "ready");
        assert!(
            exclusions(&primary, Some(&state), ExclusionAction::Release(&primary))
                .unwrap_err()
                .to_string()
                .contains("still registered")
        );
        assert!(exclusions(
            &primary,
            Some(&state),
            ExclusionAction::RecoverShared("wrong")
        )
        .is_err());
        assert_eq!(fs::read(&pending)?, orphan);
        assert_eq!(fs::read_to_string(&exclude)?, staged);

        let unrelated = b"# BEGIN Volicord Codex integration\n# edited incomplete block\n";
        fs::write(&exclude, unrelated)?;
        let conflict_status = exclusions(&primary, Some(&state), ExclusionAction::Inspect)?;
        assert_eq!(
            conflict_status["shared_recovery"]["state"],
            "conflicting_contents"
        );
        assert!(conflict_status["inspection_diagnostic"].as_str().is_some());
        assert!(exclusions(
            &primary,
            Some(&state),
            ExclusionAction::RecoverShared(digest)
        )
        .is_err());
        assert_eq!(fs::read(&exclude)?, unrelated);
        assert_eq!(fs::read(&pending)?, orphan);

        fs::write(&exclude, staged)?;
        let recovered = exclusions(
            &primary,
            Some(&state),
            ExclusionAction::RecoverShared(digest),
        )?;
        assert_eq!(recovered["changed"], true);
        assert_eq!(recovered["recovered"], true);
        assert!(recovered["shared_recovery"].is_null());
        let receipt = recovered["recovery_outcome"]["preserved_receipt"]
            .as_str()
            .ok_or("preserved receipt")?;
        assert_eq!(fs::read(receipt)?, orphan);
        assert_eq!(fs::read(&exclude)?, shared_before);
        assert_eq!(fs::read(&local_path)?, bytes);
        assert!(!pending.exists());
        assert!(!primary.join(".codex").exists());
        assert_eq!(super::super::disable(&primary, &state)?["changed"], false);
        Ok(())
    }

    #[test]
    fn pending_change_preserves_replaced_git_metadata_at_the_same_path(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let fixture = tempfile::tempdir()?;
        let repository = fixture.path().join("repository");
        fs::create_dir(&repository)?;
        let git_init = || {
            std::process::Command::new("git")
                .current_dir(&repository)
                .args(["init", "-q"])
                .status()
        };
        assert!(git_init()?.success());
        let state = fixture.path().join("state");
        let config = repository.join("config.toml");
        let manifest = repository.join("ownership.json");
        let exclude = repository.join(".git/info/exclude");
        let original = GitRecoveryBinding::observe(&repository)?.ok_or("Git binding")?;
        let pending = integration_pending_path(&state, &repository, Some(&original))?;
        fs::write(&config, b"previous")?;
        let before = FileState::read(&config)?;
        fs::write(&config, b"current")?;
        let after = FileState::read(&config)?;
        let change = PendingChange {
            kind: FORMAT.into(),
            version: VERSION,
            repository: repository.clone(),
            worktree: WorktreeIdentity::from(&fs::metadata(&repository)?),
            git: Some(original.clone()),
            exclusion_path: Some(exclude.clone()),
            changes: vec![
                FileChange::new(FileState::read(&exclude)?, None),
                FileChange { before, after },
                FileChange::new(None, None),
            ],
        };
        let bytes = serde_json::to_vec(&change)?;
        write_atomic(&pending, &bytes, 0o600, false)?;
        fs::rename(
            repository.join(".git"),
            fixture.path().join("displaced-git"),
        )?;
        assert!(git_init()?.success());
        let current = GitRecoveryBinding::observe(&repository)?.ok_or("Git binding")?;
        assert_ne!(original, current);
        assert_eq!(
            integration_pending_path(&state, &repository, Some(&current))?,
            pending
        );
        let repository_lock = super::super::lock_repository(&repository)?;
        let files = IntegrationFiles {
            repository: &repository,
            repository_lock: &repository_lock,
            git: Some(&current),
            config: &config,
            manifest: &manifest,
            pending: &pending,
            exclude: Some(&exclude),
        };
        assert!(files
            .recover(|_| Ok(()))
            .unwrap_err()
            .to_string()
            .contains("does not match the active Codex worktree"));
        assert_eq!(fs::read(&config)?, b"current");
        assert_eq!(fs::read(&pending)?, bytes);
        Ok(())
    }
}
