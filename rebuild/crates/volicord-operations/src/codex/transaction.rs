//! Repository-local Codex integration updates and interruption recovery.

use super::{conflict, Error};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};
use volicord_local_platform::{open_regular_file, read_regular_file_bounded};

pub(super) const PENDING_NAME: &str = ".volicord-integration.pending";
const FORMAT: &str = "volicord_codex_integration_change";
const FILE_BYTE_LIMIT: u64 = 1 << 20;
const PENDING_BYTE_LIMIT: u64 = 32 << 20;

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
    exclusion_path: Option<PathBuf>,
    changes: Vec<FileChange>,
}

pub(super) struct IntegrationFiles<'a> {
    pub repository: &'a Path,
    pub config: &'a Path,
    pub manifest: &'a Path,
    pub pending: &'a Path,
    pub exclude: Option<&'a Path>,
}

impl IntegrationFiles<'_> {
    fn targets(&self) -> impl DoubleEndedIterator<Item = &Path> {
        self.exclude.into_iter().chain([self.config, self.manifest])
    }

    pub(super) fn recover(&self) -> Result<(), Error> {
        let bytes = match read_regular_file_bounded(self.pending, PENDING_BYTE_LIMIT) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => {
                return Err(file_error(
                    "cannot read pending Codex integration change",
                    self.pending,
                    error,
                ))
            }
        };
        let pending: PendingChange = serde_json::from_slice(&bytes).map_err(|error| {
            Error::with_source("pending Codex integration change is corrupt", error)
        })?;
        if pending.kind != FORMAT
            || pending.version != 1
            || pending.repository != self.repository
            || pending.exclusion_path.as_deref() != self.exclude
            || pending.changes.len() != self.targets().count()
            || !pending.changes.iter().all(FileChange::validate)
        {
            return Err(conflict(
                "pending change does not match the active Codex integration files",
            ));
        }
        self.rollback(&pending.changes)
    }

    pub(super) fn commit(
        &self,
        config: FileChange,
        manifest: FileChange,
        exclude: Option<FileChange>,
    ) -> Result<(), Error> {
        let changes: Vec<_> = exclude.into_iter().chain([config, manifest]).collect();
        if changes.len() != self.targets().count() || !changes.iter().all(FileChange::validate) {
            return Err(conflict("Codex integration change exceeds its file bounds"));
        }
        for (path, change) in self.targets().zip(&changes) {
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
            version: 1,
            repository: self.repository.into(),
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
        write_atomic(self.pending, &encoded, 0o600, false)?;

        let apply = || {
            for (path, change) in self.targets().zip(&pending.changes) {
                apply_change(path, &change.before, &change.after)?;
            }
            Ok(())
        };
        if let Err(error) = apply() {
            return match self.rollback(&pending.changes) {
                Ok(()) => Err(error),
                Err(recovery) => Err(Error::with_source(
                    format!("Codex integration change failed ({error}). Retry after resolving pending recovery"),
                    recovery,
                )),
            };
        }
        remove(self.pending)
    }

    fn rollback(&self, changes: &[FileChange]) -> Result<(), Error> {
        for (path, change) in self.targets().zip(changes) {
            let current = FileState::read(path)?;
            if current != change.before && current != change.after {
                return Err(conflict(format!(
                    "file changed outside the pending Codex integration update: {}",
                    path.display()
                )));
            }
        }
        for (path, change) in self.targets().rev().zip(changes.iter().rev()) {
            apply_change(path, &change.after, &change.before)?;
        }
        remove(self.pending)
    }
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
            fs::hard_link(&stage, path)?;
            fs::remove_file(&stage)?;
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
        let pending = root.path().join(PENDING_NAME);
        let files = IntegrationFiles {
            repository: root.path(),
            config: &config,
            manifest: &manifest,
            pending: &pending,
            exclude: None,
        };
        write_atomic(&config, b"prior", 0o640, false)?;
        let change = PendingChange {
            kind: FORMAT.into(),
            version: 1,
            repository: root.path().into(),
            exclusion_path: None,
            changes: vec![
                FileChange::new(FileState::read(&config)?, Some("planned".into())),
                FileChange::new(None, Some("manifest".into())),
            ],
        };
        write_atomic(&pending, &serde_json::to_vec(&change)?, 0o600, false)?;
        apply_change(&config, &change.changes[0].before, &change.changes[0].after)?;
        write_atomic(&manifest, b"user edit", 0o600, false)?;
        assert!(files.recover().is_err());
        assert_eq!(fs::read(&manifest)?, b"user edit");
        assert_eq!(fs::read(&config)?, b"planned");
        fs::remove_file(&manifest)?;
        files.recover()?;
        assert_eq!(FileState::read(&config)?, change.changes[0].before);
        assert!(!pending.exists());
        files.commit(
            FileChange::new(FileState::read(&config)?, Some("planned".into())),
            FileChange::new(None, Some("manifest".into())),
            None,
        )?;
        assert_eq!(fs::read(&config)?, b"planned");
        assert_eq!(fs::read(&manifest)?, b"manifest");
        Ok(())
    }
}
