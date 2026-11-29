use crate::analysis_io::{
    analysis_file_error, blob_dir, read_project_manifest, AnalysisHeader, AnalysisManifest,
};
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
                    let header = AnalysisHeader::read(&path, project)?;
                    if !stamp.matches(&path) {
                        return Err(analysis_changed());
                    }
                    header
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

pub(crate) struct AnalysisValidationReceipt(Vec<(PathBuf, FileStamp)>);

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
    pub(crate) fn prepare(
        path: &Path,
        project: ProjectId,
    ) -> Result<(AnalysisManifest, Self), Error> {
        let manifest_stamp = FileStamp::read(path)?;
        let manifest = read_project_manifest(path, project)?;
        let directory = blob_dir(path)?;
        let mut files = vec![(path.to_owned(), manifest_stamp)];
        for name in manifest.blob_names() {
            let path = directory.join(name);
            files.push((path.clone(), FileStamp::read(&path)?));
        }
        let receipt = Self(files);
        receipt.require_current()?;
        Ok((manifest, receipt))
    }

    pub(crate) fn is_current(&self) -> bool {
        self.0.iter().all(|(path, stamp)| stamp.matches(path))
    }

    pub(crate) fn require_current(&self) -> Result<(), Error> {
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
