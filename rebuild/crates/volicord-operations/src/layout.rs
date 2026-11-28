use crate::Error;
use std::{
    env,
    path::{Path, PathBuf},
};
use volicord_context::ProjectId;
use volicord_local_platform::{ensure_private_directory, ensure_private_file, MutationLockGuard};

const RUNTIME_ENV: &str = "VOLICORD_RUNTIME_DIR";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuntimeLayout {
    root: PathBuf,
}

impl RuntimeLayout {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, Error> {
        let root = root.into();
        if root.as_os_str().is_empty() {
            return Err(Error::new("runtime root must be explicitly supplied"));
        }
        if !root.is_absolute() {
            return Err(Error::new("runtime root must be absolute"));
        }
        Ok(Self { root })
    }

    /// Selects only the current product runtime. No legacy runtime variable
    /// or schema is inspected.
    pub fn from_environment() -> Result<Self, Error> {
        if let Some(root) = env::var_os(RUNTIME_ENV) {
            return Self::new(PathBuf::from(root));
        }
        if let Some(root) = env::var_os("XDG_DATA_HOME") {
            return Self::new(PathBuf::from(root).join("volicord"));
        }
        let home = env::var_os("HOME")
            .ok_or_else(|| Error::new("set VOLICORD_RUNTIME_DIR or XDG_DATA_HOME"))?;
        Self::new(PathBuf::from(home).join(".local/share/volicord"))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn canonical_store(&self) -> PathBuf {
        self.root.join("canonical.sqlite3")
    }
    pub fn candidate_store(&self) -> PathBuf {
        self.root.join("candidates.sqlite3")
    }
    pub fn privacy_store(&self) -> PathBuf {
        self.root.join("privacy.sqlite3")
    }
    pub fn guarded_store(&self) -> PathBuf {
        self.root.join("guarded.sqlite3")
    }
    pub fn forgetting_store(&self) -> PathBuf {
        self.root.join("forgetting.sqlite3")
    }
    pub fn mutation_lock(&self) -> PathBuf {
        self.root.join("mutation.lock")
    }
    pub fn derived_dir(&self) -> PathBuf {
        self.root.join("derived")
    }
    pub fn analysis_dir(&self) -> PathBuf {
        self.derived_dir().join("analysis")
    }
    pub fn analysis_project_dir(&self, project_id: ProjectId) -> PathBuf {
        self.analysis_dir().join(project_id.to_string())
    }
    pub fn artifacts_dir(&self) -> PathBuf {
        self.root.join("operations")
    }

    fn stores(&self) -> [PathBuf; 5] {
        [
            self.canonical_store(),
            self.candidate_store(),
            self.privacy_store(),
            self.guarded_store(),
            self.forgetting_store(),
        ]
    }

    fn managed_directories(&self) -> [PathBuf; 3] {
        [
            self.derived_dir(),
            self.analysis_dir(),
            self.artifacts_dir(),
        ]
    }

    fn store_sidecars(store: &Path) -> [PathBuf; 3] {
        ["-wal", "-shm", "-journal"].map(|suffix| {
            let mut path = store.as_os_str().to_os_string();
            path.push(suffix);
            PathBuf::from(path)
        })
    }

    pub(crate) fn check_bundle_destination(&self, destination: &Path) -> std::io::Result<()> {
        use std::{fs, io, os::unix::fs::MetadataExt};

        let canonical = Self {
            root: fs::canonicalize(&self.root)?,
        };
        let existing = fs::metadata(destination).ok();
        let reserved_file = canonical
            .stores()
            .into_iter()
            .chain([canonical.mutation_lock()])
            .flat_map(|store| {
                let sidecars = Self::store_sidecars(&store);
                std::iter::once(store).chain(sidecars)
            })
            .any(|protected| {
                protected == destination
                    || existing.as_ref().is_some_and(|file| {
                        fs::metadata(protected).is_ok_and(|reserved| {
                            file.dev() == reserved.dev() && file.ino() == reserved.ino()
                        })
                    })
            });
        if reserved_file
            || canonical
                .managed_directories()
                .iter()
                .any(|path| destination.starts_with(path))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "bundle destination is managed by the Runtime Home",
            ));
        }
        Ok(())
    }

    pub(crate) fn prepare_private_paths(&self) -> Result<(), Error> {
        ensure_private_directory(&self.root)
            .map_err(|error| Error::with_source("Runtime Home is not private", error))?;
        for directory in self.managed_directories() {
            ensure_private_directory(&directory).map_err(|error| {
                Error::with_source("managed Runtime Home directory is not private", error)
            })?;
        }
        for path in self.stores() {
            if path.try_exists().map_err(|error| {
                Error::with_source("cannot inspect managed Runtime Home file", error)
            })? {
                ensure_private_file(&path).map_err(|error| {
                    Error::with_source("managed Runtime Home file is not private", error)
                })?;
            }
        }
        ensure_private_file(&self.mutation_lock())
            .map_err(|error| Error::with_source("mutation lock is not private", error))?;
        Ok(())
    }

    pub(crate) fn enforce_private_store_files(&self) -> Result<(), Error> {
        for path in self.stores() {
            ensure_private_file(&path).map_err(|error| {
                Error::with_source("managed Runtime Home store is not private", error)
            })?;
            for sidecar in Self::store_sidecars(&path) {
                if sidecar.try_exists().map_err(|error| {
                    Error::with_source("cannot inspect managed SQLite sidecar", error)
                })? {
                    ensure_private_file(&sidecar).map_err(|error| {
                        Error::with_source("managed SQLite sidecar is not private", error)
                    })?;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn acquire_mutation_lock(&self) -> Result<MutationLockGuard, Error> {
        self.prepare_private_paths()?;
        MutationLockGuard::acquire(&self.mutation_lock())
            .map_err(|error| Error::with_source("cannot coordinate Runtime Home mutation", error))
    }

    pub(crate) fn acquire_health_lock(&self) -> Result<MutationLockGuard, Error> {
        // Store-specific access failures belong to their individual health results.
        ensure_private_directory(&self.root)
            .map_err(|error| Error::with_source("Runtime Home is not private", error))?;
        ensure_private_file(&self.mutation_lock())
            .map_err(|error| Error::with_source("mutation lock is not private", error))?;
        MutationLockGuard::acquire(&self.mutation_lock())
            .map_err(|error| Error::with_source("cannot coordinate Runtime Home inspection", error))
    }
}
