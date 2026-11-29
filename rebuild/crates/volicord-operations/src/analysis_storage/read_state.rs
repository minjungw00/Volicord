use crate::analysis_io::{
    analysis_file_error, blob_dir, read_project_manifest, AnalysisHeader, AnalysisManifest,
};
use crate::error::AnalysisStorageProblem;
use crate::Error;
use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};
use volicord_context::ProjectId;

#[derive(Clone, Copy, PartialEq, Eq)]
struct FileStamp {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl FileStamp {
    fn read(path: &Path) -> Result<Self, Error> {
        let metadata = fs::symlink_metadata(path)
            .map_err(|error| analysis_file_error("cannot inspect stored Analysis file", error))?;
        if !metadata.is_file() {
            return Err(Error::new(format!(
                "managed Analysis file is not a regular file: {}",
                path.display()
            ))
            .with_analysis_storage_unavailable());
        }
        Ok(Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            size: metadata.len(),
            modified: (metadata.mtime(), metadata.mtime_nsec()),
            changed: (metadata.ctime(), metadata.ctime_nsec()),
        })
    }

    fn matches(self, path: &Path) -> bool {
        Self::read(path).is_ok_and(|current| current == self)
    }
}

/// Reuse the lightweight index for one Project and discard entries which left its inventory.
/// Auditing the durable payloads is a separate operation.
#[derive(Default)]
pub(crate) struct AnalysisSelection {
    project: Option<ProjectId>,
    headers: BTreeMap<PathBuf, (FileStamp, AnalysisHeader)>,
}

impl AnalysisSelection {
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.headers.len()
    }

    pub(crate) fn latest(
        &mut self,
        project: ProjectId,
        paths: Vec<PathBuf>,
    ) -> Result<Option<(AnalysisHeader, PathBuf)>, Error> {
        if self.project != Some(project) {
            self.project = Some(project);
            self.headers.clear();
        }
        let mut previous = std::mem::take(&mut self.headers);
        let mut latest: Option<(AnalysisHeader, PathBuf)> = None;
        for path in paths {
            let stamp = FileStamp::read(&path)?;
            let header = match previous.remove(&path) {
                Some((cached, header)) if stamp == cached => header,
                _ => {
                    let header = AnalysisHeader::read(&path, project);
                    if !stamp.matches(&path) {
                        return Err(analysis_changed());
                    }
                    header?
                }
            };
            if latest.as_ref().is_none_or(|(current, _)| {
                (header.generated_at_unix_micros, header.identity)
                    > (current.generated_at_unix_micros, current.identity)
            }) {
                latest = Some((header.clone(), path.clone()));
            }
            self.headers.insert(path, (stamp, header));
        }
        Ok(latest)
    }
}

pub(crate) struct AnalysisValidationReceipt {
    manifest: (PathBuf, FileStamp),
    blobs: Vec<(PathBuf, FileStamp)>,
}

pub(crate) struct AnalysisValidationFailure {
    pub(crate) error: Error,
    receipt: Option<Box<AnalysisValidationReceipt>>,
}

impl From<Error> for AnalysisValidationFailure {
    fn from(error: Error) -> Self {
        Self {
            error,
            receipt: None,
        }
    }
}

impl AnalysisValidationFailure {
    pub(crate) fn detach(self) -> Result<(), Error> {
        let Some(receipt) = self.receipt else {
            return Err(self.error);
        };
        if self.error.analysis_storage_problem() == AnalysisStorageProblem::Unavailable {
            return Err(self.error);
        }
        receipt.require_current()?;
        let path = &receipt.manifest.0;
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(analysis_changed()),
            Err(error) => Err(Error::with_source(
                format!(
                    "cannot detach invalid Analysis manifest {}: {error}",
                    path.display()
                ),
                error,
            )),
        }
    }
}

const VALIDATION_CACHE_CAPACITY: usize = 64;

#[derive(Default)]
pub(crate) struct AnalysisValidationCache(VecDeque<(PathBuf, AnalysisValidationReceipt)>);

impl AnalysisValidationCache {
    pub(crate) fn is_current(&mut self, path: &Path) -> bool {
        let Some(index) = self.0.iter().position(|(candidate, _)| candidate == path) else {
            return false;
        };
        let Some(entry) = self.0.remove(index) else {
            return false;
        };
        if !entry.1.is_current() {
            return false;
        }
        self.0.push_back(entry);
        true
    }

    pub(crate) fn remember(&mut self, path: PathBuf, receipt: AnalysisValidationReceipt) {
        if let Some(index) = self.0.iter().position(|(candidate, _)| *candidate == path) {
            self.0.remove(index);
        } else if self.0.len() == VALIDATION_CACHE_CAPACITY {
            self.0.pop_front();
        }
        self.0.push_back((path, receipt));
    }

    /// Reserve the scan's new receipts until after lookups finish. A history
    /// just larger than the cache cannot evict every upcoming hit in one pass.
    pub(crate) fn remember_audit(&mut self, pending: Self) {
        for (path, receipt) in pending.0 {
            self.remember(path, receipt);
        }
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl AnalysisValidationReceipt {
    pub(crate) fn read<T>(
        path: &Path,
        project: ProjectId,
        load: impl FnOnce(&AnalysisManifest) -> Result<T, Error>,
    ) -> Result<(T, Self), AnalysisValidationFailure> {
        let receipt = Self {
            manifest: (path.to_owned(), FileStamp::read(path)?),
            blobs: Vec::new(),
        };
        let (manifest, mut receipt) = receipt.finish(read_project_manifest(path, project))?;
        let directory = blob_dir(path)?;
        for name in manifest.blob_names() {
            let path = directory.join(name);
            let stamp = FileStamp::read(&path)?;
            receipt.blobs.push((path, stamp));
        }
        receipt.require_current()?;
        receipt.finish(load(&manifest))
    }

    fn finish<T>(self, result: Result<T, Error>) -> Result<(T, Self), AnalysisValidationFailure> {
        self.require_current()?;
        match result {
            Ok(value) => Ok((value, self)),
            Err(error) => Err(AnalysisValidationFailure {
                error,
                receipt: Some(Box::new(self)),
            }),
        }
    }

    pub(crate) fn is_current(&self) -> bool {
        std::iter::once(&self.manifest)
            .chain(&self.blobs)
            .all(|(path, stamp)| stamp.matches(path))
    }

    fn require_current(&self) -> Result<(), Error> {
        if self.is_current() {
            Ok(())
        } else {
            Err(analysis_changed())
        }
    }
}

fn analysis_changed() -> Error {
    Error::new("Analysis Snapshot changed during validation").with_analysis_storage_unavailable()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis_io::read_analysis_from_manifest;
    use crate::{LocalOperations, RuntimeLayout};
    use std::error::Error as StdError;

    #[test]
    fn failed_reads_and_detachment_require_the_same_storage_observation(
    ) -> Result<(), Box<dyn StdError>> {
        let fixture = tempfile::tempdir()?;
        let repository = fixture.path().join("repo");
        fs::create_dir(&repository)?;
        fs::write(repository.join("fixture.py"), "VALUE = 7\n")?;
        let operations = LocalOperations::new(RuntimeLayout::new(fixture.path().join("runtime"))?);
        let project = operations
            .initialize_project("Analysis observations", Some(&repository))?
            .project
            .id;
        let path = operations
            .analyze(project, vec![])?
            .value
            .ok_or("analysis")?
            .stored_at;
        let original = fs::read(&path)?;
        let Err(failure) = AnalysisValidationReceipt::read(&path, project, |manifest| {
            let name = manifest
                .blob_names()
                .next()
                .ok_or_else(|| Error::new("fixture shape blob is missing"))?;
            let blob = blob_dir(&path)?.join(name);
            fs::write(blob, b"changed during decode")
                .map_err(|error| Error::with_source("cannot update the fixture blob", error))?;
            read_analysis_from_manifest(&path, manifest)
        }) else {
            return Err("expected a failed read".into());
        };
        assert_eq!(
            failure.error.analysis_storage_problem(),
            AnalysisStorageProblem::Unavailable
        );
        assert!(failure.detach().is_err());
        assert_eq!(fs::read(&path)?, original);

        let Err(failure) = AnalysisValidationReceipt::read(&path, project, |manifest| {
            read_analysis_from_manifest(&path, manifest)
        }) else {
            return Err("expected a failed read".into());
        };
        assert_eq!(
            failure.error.analysis_storage_problem(),
            AnalysisStorageProblem::Corrupt
        );
        let candidate = path.with_extension("replacement");
        fs::write(&candidate, &original)?;
        fs::rename(candidate, &path)?;
        let error = failure
            .detach()
            .expect_err("the replacement must not be detached");
        assert_eq!(
            error.analysis_storage_problem(),
            AnalysisStorageProblem::Unavailable
        );
        assert_eq!(fs::read(&path)?, original);
        Ok(())
    }
}
