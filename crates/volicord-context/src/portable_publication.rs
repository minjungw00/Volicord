//! Local bundle I/O, publication ownership and crash recovery.
use super::{
    bundle_bytes, hex_encode, sha256_hex, storage_read, storage_write, validate_envelope,
    BundleExport, ValidatedBundle,
};
use crate::{Error, ErrorKind, ProjectId, Store};
use rusqlite::{params, OptionalExtension, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAX_BUNDLE_BYTES: u64 = 64 << 20;
const PUBLICATION_LOCK_WAIT: Duration = Duration::from_millis(500);
const LOCK_RETRY_INTERVAL: Duration = Duration::from_millis(20);

pub(super) fn export_bundle(
    store: &Store,
    project: ProjectId,
    path: &Path,
    check: impl Fn(&Path) -> io::Result<()>,
) -> Result<BundleExport, Error> {
    let _publication_lock = lock_bundle_publications(store)?;
    // Check the destination before recovery can make any changes.
    let destination = BundleDestination::open(path)?;
    let path = destination.path.clone();
    let mut current = destination.existing()?;
    ensure_store_is_protected(store, &path, current.as_ref())?;
    let check_destination = || {
        check(&path)
            .map_err(|error| Error::with_source(ErrorKind::InvalidInput, error.to_string(), error))
    };
    check_destination()?;
    // First-publication recovery can need the same or a different directory.
    drop(destination);
    initialize_bundle_publications(store)?;
    recover_first_base(store, project)?;
    let destination = BundleDestination::open(&path)?;
    if destination.path != path {
        return Err(Error::new(
            ErrorKind::StorageUnavailable,
            "bundle destination directory changed",
        ));
    }
    current = destination.existing()?;
    ensure_store_is_protected(store, &path, current.as_ref())?;
    check_destination()?;
    let key = path_text(&path)?;
    recover_publication(store, &destination, key, project, current.as_mut())?;
    let snapshot = begin_bundle_publication(store, key, project)?;
    finish_bundle_publication(store, &destination, key, project, &snapshot)?;
    Ok(BundleExport {
        project_id: project,
        checksum: snapshot.checksum,
        history_basis: snapshot.history_basis,
        path,
        bytes_written: snapshot.bytes.len() as u64,
    })
}

fn ensure_store_is_protected(
    store: &Store,
    path: &Path,
    existing: Option<&File>,
) -> Result<(), Error> {
    let canonical = fs::canonicalize(store.path()).map_err(bundle_file_error)?;
    let actual = existing
        .map(File::metadata)
        .transpose()
        .map_err(bundle_file_error)?;
    let mut protected = vec![canonical.clone()];
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut sidecar = canonical.as_os_str().to_os_string();
        sidecar.push(suffix);
        protected.push(PathBuf::from(sidecar));
    }
    for protected_path in protected {
        if protected_path == path
            || actual.as_ref().is_some_and(|current| {
                fs::metadata(&protected_path).is_ok_and(|reserved| same_entry(&reserved, current))
            })
        {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "bundle destination is a managed canonical store file",
            ));
        }
    }
    Ok(())
}

pub(crate) fn refresh_managed_bundles(store: &Store, project: ProjectId) -> Result<(), Error> {
    let _publication_lock = lock_bundle_publications(store)?;
    let mut statement = store.connection.prepare(
        "SELECT absolute_path FROM managed_bundle_paths WHERE project_id = ?1 ORDER BY absolute_path",
    ).map_err(storage_read)?;
    let paths = statement
        .query_map([project.as_bytes().as_slice()], |row| {
            row.get::<_, String>(0)
        })
        .map_err(storage_read)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(storage_read)?;
    if paths.is_empty() {
        return Ok(());
    }
    initialize_bundle_publications(store)?;
    let mut failures = 0;
    let mut first_failure = None;
    let mut refreshed = 0;
    for path in paths {
        match refresh_managed_bundle(store, project, &path) {
            Ok(true) => refreshed += 1,
            Ok(false) => {}
            Err(error) => {
                failures += 1;
                first_failure.get_or_insert_with(|| {
                    Error::with_source(
                        ErrorKind::RepairRequired,
                        format!("cannot refresh managed bundle at {path}"),
                        error,
                    )
                });
            }
        }
    }
    if let Some(error) = first_failure {
        return Err(Error::with_source(
            ErrorKind::RepairRequired,
            format!("refreshed {refreshed} managed bundle(s); {failures} require repair"),
            error,
        ));
    }
    Ok(())
}

fn refresh_managed_bundle(store: &Store, project: ProjectId, key: &str) -> Result<bool, Error> {
    let state = bundle_publication_basis(store, project, key)?;
    let Some(destination) = BundleDestination::open_if_present(Path::new(key))? else {
        return Ok(false);
    };
    let Some(mut existing) = destination.existing_for_recovery()? else {
        if state.published.is_some() && destination.has_entry()? {
            return Err(Error::new(
                ErrorKind::RepairRequired,
                "confirmed bundle path no longer names an ordinary file",
            ));
        }
        return Ok(false);
    };
    ensure_store_is_protected(store, &destination.path, Some(&existing))?;
    let current = digest_bundle_file(&mut existing)?;
    if state.pending.as_deref() == Some(&current) {
        recover_publication(store, &destination, key, project, Some(&mut existing))?;
    } else if state.published.as_deref() != Some(&current) {
        if state.published.is_none() && state.pending.is_some() {
            // An uninstalled first attempt established no ownership.
            return Ok(false);
        }
        let (bundle, observed) = read_bound_bundle_file(&mut existing)?;
        if observed != current {
            return Err(Error::new(
                ErrorKind::RepairRequired,
                "managed bundle changed while being checked",
            ));
        }
        if bundle.project_id != project {
            store
                .connection
                .execute(
                    "DELETE FROM managed_bundle_paths WHERE project_id = ?1 AND absolute_path = ?2",
                    params![project.as_bytes().as_slice(), key],
                )
                .map_err(storage_write)?;
            return Ok(false);
        }
        if state.published.is_some() {
            return Err(Error::new(
                ErrorKind::RepairRequired,
                "managed bundle content changed",
            ));
        }
    }
    let snapshot = begin_bundle_publication(store, key, project)?;
    finish_bundle_publication(store, &destination, key, project, &snapshot)?;
    Ok(true)
}

pub(crate) fn read_bundle(path: &Path) -> Result<ValidatedBundle, Error> {
    let path = validate_final_path(path)?;
    let target = fs::canonicalize(&path).map_err(|error| {
        Error::with_source(
            ErrorKind::StorageUnavailable,
            "cannot resolve bundle input",
            error,
        )
    })?;
    let target = validate_final_path(&target)?;
    let mut file = volicord_local_platform::open_regular_file(&target).map_err(|error| {
        if error.kind() == io::ErrorKind::InvalidInput {
            Error::with_source(
                ErrorKind::InvalidInput,
                "bundle input must be a regular file",
                error,
            )
        } else {
            bundle_file_error(error)
        }
    })?;
    read_bundle_file(&mut file)
}

fn validate_final_path(path: &Path) -> Result<PathBuf, Error> {
    if path.as_os_str().is_empty() {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "bundle path must be explicitly supplied",
        ));
    }
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".volicord-context.tmp"))
    {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "temporary bundle candidates are not authoritative import/export paths",
        ));
    }
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| {
                Error::with_source(
                    ErrorKind::StorageUnavailable,
                    "cannot resolve bundle path",
                    error,
                )
            })?
            .join(path)
    };
    Ok(absolute)
}

struct BundleDestination {
    path: PathBuf,
    directory: File,
}

impl BundleDestination {
    fn open(path: &Path) -> Result<Self, Error> {
        Self::open_if_present(path)?.ok_or_else(|| {
            Error::new(
                ErrorKind::StorageUnavailable,
                "bundle directory no longer exists",
            )
        })
    }

    fn open_if_present(path: &Path) -> Result<Option<Self>, Error> {
        let path = validate_final_path(path)?;
        let name = path
            .file_name()
            .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "bundle file name is required"))?;
        let parent = path
            .parent()
            .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "bundle directory is required"))?;
        let parent = match fs::canonicalize(parent) {
            Ok(parent) => parent,
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(None)
            }
            Err(error) => return Err(bundle_file_error(error)),
        };
        let path = parent.join(name);
        path_text(&path)?;
        use rustix::fs::{open, Mode, OFlags};
        let directory = match open(
            &parent,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        ) {
            Ok(directory) => File::from(directory),
            Err(rustix::io::Errno::NOENT | rustix::io::Errno::NOTDIR) => return Ok(None),
            Err(error) => return Err(bundle_file_error(error.into())),
        };
        acquire_publication_lock(&directory, &parent)?;
        let destination = Self { path, directory };
        destination.check_path()?;
        Ok(Some(destination))
    }

    fn name(&self) -> &std::ffi::OsStr {
        self.path.file_name().unwrap_or_default()
    }

    fn check_path(&self) -> Result<(), Error> {
        let pinned = self.directory.metadata().map_err(bundle_file_error)?;
        let named = self
            .path
            .parent()
            .and_then(|parent| fs::symlink_metadata(parent).ok());
        if named
            .is_some_and(|current| current.dev() == pinned.dev() && current.ino() == pinned.ino())
        {
            Ok(())
        } else {
            Err(Error::new(
                ErrorKind::StorageUnavailable,
                format!(
                    "bundle destination directory changed: {}",
                    self.path.display()
                ),
            ))
        }
    }

    fn existing(&self) -> Result<Option<File>, Error> {
        match volicord_local_platform::open_regular_file_at(&self.directory, Path::new(self.name()))
        {
            Ok(file) => Ok(Some(file)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) if error.kind() == io::ErrorKind::InvalidInput => Err(Error::with_source(
                ErrorKind::InvalidInput,
                "bundle destination must be a regular file",
                error,
            )),
            Err(error) => Err(bundle_file_error(error)),
        }
    }

    fn entry_kind(&self) -> Result<Option<rustix::fs::FileType>, Error> {
        use rustix::fs::{statat, AtFlags, FileType};
        match statat(&self.directory, self.name(), AtFlags::SYMLINK_NOFOLLOW) {
            Ok(stat) => Ok(Some(FileType::from_raw_mode(stat.st_mode))),
            Err(rustix::io::Errno::NOENT) => Ok(None),
            Err(error) => Err(bundle_file_error(error.into())),
        }
    }

    fn existing_for_recovery(&self) -> Result<Option<File>, Error> {
        if self.entry_kind()? == Some(rustix::fs::FileType::RegularFile) {
            self.existing()
        } else {
            Ok(None)
        }
    }

    fn has_entry(&self) -> Result<bool, Error> {
        self.entry_kind().map(|kind| kind.is_some())
    }
}

fn lock_bundle_publications(store: &Store) -> Result<File, Error> {
    // Serialize the first confirmed base across destinations belonging to the
    // same store. SQLite uses its own independent transaction locks.
    let file = volicord_local_platform::open_regular_file(
        &fs::canonicalize(store.path()).map_err(bundle_file_error)?,
    )
    .map_err(bundle_file_error)?;
    acquire_publication_lock(&file, store.path())?;
    Ok(file)
}

fn acquire_publication_lock(file: &File, scope: &Path) -> Result<(), Error> {
    use rustix::fs::{flock, FlockOperation};
    use rustix::io::Errno;
    let deadline = Instant::now() + PUBLICATION_LOCK_WAIT;
    loop {
        match flock(file, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => return Ok(()),
            Err(Errno::WOULDBLOCK | Errno::INTR) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Err(Error::new(
                        ErrorKind::StorageUnavailable,
                        format!(
                            "bundle publication lock is busy at {} (waited {} ms)",
                            scope.display(),
                            PUBLICATION_LOCK_WAIT.as_millis()
                        ),
                    ));
                }
                std::thread::sleep(remaining.min(LOCK_RETRY_INTERVAL));
            }
            Err(error) => return Err(bundle_file_error(error.into())),
        }
    }
}

fn bundle_file_error(error: io::Error) -> Error {
    Error::with_source(
        ErrorKind::StorageUnavailable,
        "bundle file operation failed",
        error,
    )
}

fn same_entry(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    left.dev() == right.dev() && left.ino() == right.ino()
}

pub(super) fn check_bundle_length(length: u64) -> Result<(), Error> {
    if length > MAX_BUNDLE_BYTES {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            format!("portable bundle exceeds the {MAX_BUNDLE_BYTES} byte limit"),
        ));
    }
    Ok(())
}

fn digest_bundle_file(file: &mut File) -> Result<String, Error> {
    check_bundle_length(file.metadata().map_err(bundle_file_error)?.len())?;
    file.rewind().map_err(bundle_file_error)?;
    let mut digest = Sha256::new();
    let length =
        io::copy(&mut file.take(MAX_BUNDLE_BYTES + 1), &mut digest).map_err(bundle_file_error)?;
    check_bundle_length(length)?;
    Ok(format!("{:x}", digest.finalize()))
}

struct BundleInput<'a> {
    file: io::Take<&'a mut File>,
    digest: Sha256,
    length: u64,
    last: Option<u8>,
    carriage_return: bool,
}

impl Read for BundleInput<'_> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let size = self.file.read(bytes)?;
        let bytes = &bytes[..size];
        if let Some(last) = bytes.last() {
            self.last = Some(*last);
            self.length += size as u64;
            self.carriage_return |= bytes.contains(&b'\r');
            self.digest.update(bytes);
        }
        Ok(size)
    }
}

fn read_bound_bundle_file(file: &mut File) -> Result<(ValidatedBundle, String), Error> {
    check_bundle_length(file.metadata().map_err(bundle_file_error)?.len())?;
    file.rewind().map_err(bundle_file_error)?;
    let mut reader = BufReader::new(BundleInput {
        file: file.take(MAX_BUNDLE_BYTES + 1),
        digest: Sha256::new(),
        length: 0,
        last: None,
        carriage_return: false,
    });
    let parsed = serde_json::from_reader(&mut reader);
    let observed = reader.into_inner();
    check_bundle_length(observed.length)?;
    let envelope = parsed.map_err(|error: serde_json::Error| {
        Error::with_source(ErrorKind::CorruptState, "bundle JSON is malformed", error)
    })?;
    if observed.last != Some(b'\n') || observed.carriage_return {
        return Err(Error::new(
            ErrorKind::CorruptState,
            "bundle must be LF-terminated UTF-8 JSON",
        ));
    }
    Ok((
        validate_envelope(envelope)?,
        format!("{:x}", observed.digest.finalize()),
    ))
}

fn read_bundle_file(file: &mut File) -> Result<ValidatedBundle, Error> {
    read_bound_bundle_file(file).map(|(bundle, _)| bundle)
}

/// Local publication state is outside the canonical and portable formats.
fn initialize_bundle_publications(store: &Store) -> Result<(), Error> {
    store
        .connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS managed_bundle_publications(
            project_id BLOB NOT NULL,
            absolute_path TEXT NOT NULL,
            published_digest TEXT,
            pending_digest TEXT,
            PRIMARY KEY(project_id, absolute_path),
            FOREIGN KEY(project_id, absolute_path)
                REFERENCES managed_bundle_paths(project_id, absolute_path) ON DELETE CASCADE
        ) WITHOUT ROWID",
        )
        .map_err(storage_write)
}

fn bundle_publication_basis(
    store: &Store,
    project: ProjectId,
    key: &str,
) -> Result<BundlePathState, Error> {
    Ok(store
        .connection
        .query_row(
            "SELECT published_digest, pending_digest FROM managed_bundle_publications
         WHERE project_id = ?1 AND absolute_path = ?2",
            params![project.as_bytes().as_slice(), key],
            |row| {
                Ok(BundlePathState {
                    published: row.get(0)?,
                    pending: row.get(1)?,
                })
            },
        )
        .optional()
        .map_err(storage_read)?
        .unwrap_or_default())
}

#[derive(Default)]
struct BundlePathState {
    published: Option<String>,
    pending: Option<String>,
}

fn recover_first_base(store: &Store, project: ProjectId) -> Result<(), Error> {
    let has_base: bool = store
        .connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM bundle_lineage WHERE project_id = ?1)",
            [project.as_bytes().as_slice()],
            |row| row.get(0),
        )
        .map_err(storage_read)?;
    if has_base {
        return Ok(());
    }
    let mut statement = store
        .connection
        .prepare(
            "SELECT absolute_path FROM managed_bundle_publications
         WHERE project_id = ?1 AND pending_digest IS NOT NULL ORDER BY absolute_path",
        )
        .map_err(storage_read)?;
    let paths = statement
        .query_map([project.as_bytes().as_slice()], |row| {
            row.get::<_, String>(0)
        })
        .map_err(storage_read)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(storage_read)?;
    for key in paths {
        if let Some(destination) = BundleDestination::open_if_present(Path::new(&key))? {
            let mut file = destination.existing_for_recovery()?;
            if recover_publication(store, &destination, &key, project, file.as_mut())? {
                break;
            }
        }
    }
    Ok(())
}

fn recover_publication(
    store: &Store,
    destination: &BundleDestination,
    key: &str,
    project: ProjectId,
    file: Option<&mut File>,
) -> Result<bool, Error> {
    let pending = bundle_publication_basis(store, project, key)?.pending;
    let (Some(expected), Some(file)) = (pending, file) else {
        return Ok(false);
    };
    if file.metadata().map_err(bundle_file_error)?.len() > MAX_BUNDLE_BYTES
        || digest_bundle_file(file)? != expected
    {
        return Ok(false);
    }
    let (bundle, digest) = read_bound_bundle_file(file)?;
    if digest != expected || bundle.project_id != project {
        return Err(Error::new(
            ErrorKind::RepairRequired,
            "installed bundle changed during recovery",
        ));
    }
    confirm_installed_bundle(
        store,
        destination,
        key,
        project,
        &digest,
        &bundle.payload.lineage.common_base_basis,
    )?;
    Ok(true)
}

fn begin_bundle_publication(
    store: &Store,
    key: &str,
    project: ProjectId,
) -> Result<PublicationIntent, Error> {
    // A concurrent deletion sees either this reservation or a newer snapshot.
    let transaction =
        rusqlite::Transaction::new_unchecked(&store.connection, TransactionBehavior::Immediate)
            .map_err(storage_write)?;
    let (bytes, checksum, history_basis) = bundle_bytes(store, project)?;
    let previous = bundle_publication_basis(store, project, key)?;
    let registered = transaction
        .execute(
            "INSERT OR IGNORE INTO managed_bundle_paths(project_id, absolute_path) VALUES (?1, ?2)",
            params![project.as_bytes().as_slice(), key],
        )
        .map_err(storage_write)?;
    let digest = sha256_hex(&bytes);
    transaction.execute(
        "INSERT INTO managed_bundle_publications(project_id, absolute_path, pending_digest)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(project_id, absolute_path) DO UPDATE SET pending_digest = excluded.pending_digest",
        params![project.as_bytes().as_slice(), key, digest],
    ).map_err(storage_write)?;
    transaction.commit().map_err(storage_write)?;
    Ok(PublicationIntent {
        bytes,
        checksum,
        history_basis,
        digest,
        previous_pending: previous.pending,
        new_path: registered == 1,
    })
}

struct PublicationIntent {
    bytes: Vec<u8>,
    checksum: String,
    history_basis: String,
    digest: String,
    previous_pending: Option<String>,
    new_path: bool,
}

fn abort_uninstalled_bundle(
    store: &Store,
    key: &str,
    project: ProjectId,
    intent: &PublicationIntent,
) -> Result<(), Error> {
    let transaction = store
        .connection
        .unchecked_transaction()
        .map_err(storage_write)?;
    if intent.new_path {
        transaction
            .execute(
                "DELETE FROM managed_bundle_paths WHERE project_id = ?1 AND absolute_path = ?2",
                params![project.as_bytes().as_slice(), key],
            )
            .map_err(storage_write)?;
    } else {
        transaction
            .execute(
                "UPDATE managed_bundle_publications SET pending_digest = ?3
            WHERE project_id = ?1 AND absolute_path = ?2 AND pending_digest = ?4",
                params![
                    project.as_bytes().as_slice(),
                    key,
                    intent.previous_pending,
                    intent.digest
                ],
            )
            .map_err(storage_write)?;
    }
    transaction.commit().map_err(storage_write)
}

fn confirm_installed_bundle(
    store: &Store,
    destination: &BundleDestination,
    key: &str,
    project: ProjectId,
    digest: &str,
    base: &str,
) -> Result<(), Error> {
    let confirmation = || -> Result<(), Error> {
        destination
            .directory
            .sync_all()
            .map_err(bundle_file_error)?;
        destination.check_path()?;
        let transaction = store
            .connection
            .unchecked_transaction()
            .map_err(storage_write)?;
        let changed = transaction.execute(
            "UPDATE managed_bundle_publications SET published_digest = pending_digest, pending_digest = NULL
             WHERE project_id = ?1 AND absolute_path = ?2 AND pending_digest = ?3",
            params![project.as_bytes().as_slice(), key, digest],
        ).map_err(storage_write)?;
        if changed != 1 {
            return Err(Error::new(
                ErrorKind::CorruptState,
                "bundle publication intent changed",
            ));
        }
        transaction.execute(
            "INSERT OR IGNORE INTO bundle_lineage(project_id, common_base_basis) VALUES (?1, ?2)",
            params![project.as_bytes().as_slice(), base],
        ).map_err(storage_write)?;
        transaction.commit().map_err(storage_write)
    };
    confirmation().map_err(|error| Error::with_source(ErrorKind::RepairRequired,
        format!("bundle published in the locked directory for {}; publication confirmation needs recovery", destination.path.display()), error))
}

fn finish_bundle_publication(
    store: &Store,
    destination: &BundleDestination,
    key: &str,
    project: ProjectId,
    intent: &PublicationIntent,
) -> Result<(), Error> {
    if let Err(error) = publish_atomic(destination, &intent.bytes) {
        // publish_atomic reports errors only before a successful rename.
        abort_uninstalled_bundle(store, key, project, intent).map_err(|cleanup| {
            Error::with_source(
                ErrorKind::RepairRequired,
                format!(
                    "bundle was not installed at {}, and its intent could not be cleared: {error}",
                    destination.path.display()
                ),
                cleanup,
            )
        })?;
        return Err(error);
    }
    confirm_installed_bundle(
        store,
        destination,
        key,
        project,
        &intent.digest,
        &intent.history_basis,
    )
}

fn publish_atomic(destination: &BundleDestination, bytes: &[u8]) -> Result<(), Error> {
    use rustix::fs::{openat, renameat, unlinkat, AtFlags, Mode, OFlags};
    let directory = &destination.directory;
    let name = destination.name();
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).map_err(|error| {
        Error::with_source(
            ErrorKind::StorageUnavailable,
            "cannot allocate a bundle staging name",
            error,
        )
    })?;
    let temporary = format!(".{}.volicord-context.tmp", hex_encode(&nonce));
    let mut file = File::from(
        openat(
            directory,
            &temporary,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )
        .map_err(|error| bundle_file_error(error.into()))?,
    );
    let mut write_and_install = || -> Result<(), Error> {
        file.write_all(bytes).map_err(bundle_file_error)?;
        file.sync_all().map_err(bundle_file_error)?;
        destination.check_path()?;
        if !stage_is_owned(&file, directory, &temporary) {
            return Err(Error::new(
                ErrorKind::StorageUnavailable,
                "bundle staging entry changed",
            ));
        }
        renameat(directory, &temporary, directory, name)
            .map_err(|error| bundle_file_error(error.into()))
    };
    let result = write_and_install();
    if result.is_err() && stage_is_owned(&file, directory, &temporary) {
        let _ = unlinkat(directory, &temporary, AtFlags::empty());
    }
    result
}

fn stage_is_owned(file: &File, directory: &File, name: &str) -> bool {
    use rustix::fs::{statat, AtFlags};
    file.metadata().is_ok_and(|opened| {
        statat(directory, name, AtFlags::SYMLINK_NOFOLLOW)
            .is_ok_and(|named| opened.dev() == named.st_dev && opened.ino() == named.st_ino)
    })
}

fn path_text(path: &Path) -> Result<&str, Error> {
    path.to_str()
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "managed bundle path must be UTF-8"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publication_rejects_replacement_of_the_locked_directory(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        let directory = root.path().join("output");
        let previous = root.path().join("previous");
        std::fs::create_dir(&directory)?;
        let destination = BundleDestination::open(&directory.join("context.json"))?;
        std::fs::rename(&directory, &previous)?;
        std::fs::create_dir(&directory)?;
        assert!(publish_atomic(&destination, b"fixture").is_err());
        assert_eq!(std::fs::read_dir(&directory)?.count(), 0);
        assert_eq!(std::fs::read_dir(&previous)?.count(), 0);
        Ok(())
    }
}
