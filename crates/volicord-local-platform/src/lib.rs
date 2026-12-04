//! Product-owned local process and filesystem mechanisms.

#![forbid(unsafe_code)]

mod filesystem;
mod process;
#[cfg(target_os = "linux")]
mod process_identity;
#[cfg(target_os = "linux")]
pub use process_identity::LinuxProcessIdentity;
mod runtime;

pub use filesystem::{
    open_regular_file, publish_directory_no_replace, publish_file_no_replace,
    read_regular_file_bounded, DirectoryEntryDurability, DirtyObservation, GitWorktreeLayout,
    LocalRepositoryCoordinate, NoReplacePublicationEffect, NoReplacePublicationError,
    NoReplacePublicationOutcome, NoReplacePublicationPhase, RepositoryPathError,
    RepositoryPathState, RepositoryRoot, ResolvedRepositoryPath, SourceFingerprint,
    SourceFingerprintError, VerifiedFileExcerpt,
};
#[cfg(target_os = "linux")]
pub use filesystem::{open_regular_file_at, try_lock_directory};
pub use process::{
    CancellationFlag, ProcessCompletion, ProcessObservation, ProcessRequest, ProcessStartError,
    ProcessStopTrigger, ProcessStreamArtifact, ProcessStreamCompleteness, ProcessTermination,
    ProcessTreeCleanup,
};
pub use runtime::{
    ensure_private_directory, ensure_private_file, MutationLockGuard, PrivateRuntimeError,
};
