//! Synchronous Canonical Context Kernel.
//!
//! The crate owns the durable Canonical Context responsibility boundary:
//! stable Projects, typed Sources and relations, Questions and explicit user
//! Decisions, Context Items, source-grounded Checkpoints, and replay-safe
//! SQLite operations at a caller-supplied path.

mod canonical_codec;
mod canonical_state;
mod verification;
pub use verification::*;
mod error;
mod identity;
mod merge;
mod model;
mod portable;
mod read;
mod store;
mod time;

pub use error::{
    validate_checkpoint_decision_work_scope, CheckpointDecisionWorkMismatch, Error, ErrorKind,
};
pub use identity::{
    decode_hex_identity, CheckpointId, ContextItemId, DecisionId, DeterministicIdGenerator,
    IdGenerator, LocalBindingId, OperationId, ProjectId, QuestionId, SourceId, SystemIdGenerator,
};
pub use merge::{
    BundleBasis, BundleComparison, BundleConflict, BundleConflictClass, BundleMerge,
    BundleMergeInput, BundleMergeStatus, ConflictSourceBasis, MergeResolution, MergeResolutionMode,
    SourceBindingCandidate,
};
pub use model::{
    AgentRecommendation, ApplicabilityScope, Availability, CanonicalInvalidation,
    CanonicalRecordId, CanonicalRecordKind, CanonicalRelation, CanonicalRelationKind, Checkpoint,
    CheckpointDraft, CheckpointKind, CommandOutcome, CommandTermination, ContextItem,
    ContextItemCorrectionDraft, ContextItemDraft, ContextItemRole, CorrectionKind,
    CurrentHostResponseOrigin, Decision, DecisionChoice, DecisionCorrectionDraft,
    DecisionLifecycle, DecisionSupersessionDraft, DecisionWorkScope, ExplicitQuestionResponse,
    ForgetResult, LocalBinding, NonUserQuestionOutcome, OperationResult, Principal, PrincipalKind,
    Project, Question, QuestionAlternative, QuestionDependency, QuestionDispositionDraft,
    QuestionDraft, QuestionEstablishedFact, QuestionEvidenceFreshness, QuestionMateriality,
    QuestionReference, QuestionResearchState, QuestionResponseDraft, QuestionResponseResult,
    QuestionState, QuestionTerminalDisposition, QuestionTerminalOutcome, ReviewDue, ReviewDueDraft,
    ReviewDueKind, Source, SourceDraft, SourcePayload, SourceRelation, SourceRelationKind,
    StatementProvenanceRole, Tombstone, UserAcceptanceFact, UserAcceptanceState, UserReviewFact,
    UserReviewState, UserTurnSource, VerificationFact, VerificationState, WorkState,
};
pub use portable::{
    BundleExport, BundleImport, BundleImportStatus, ValidatedBundle, BUNDLE_FORMAT_VERSION,
    BUNDLE_KIND,
};
pub use read::{
    CanonicalReadBasis, CanonicalReadOptions, CanonicalRevisionBasis,
    ForgottenCheckpointSourceBasis, ForgottenRecordBasis, MergeReadBasis, ReadRelationBasis,
    SourceFreshness, SourceReadBasis,
};
pub use store::{Store, SCHEMA_KIND, SCHEMA_VERSION};
pub use time::{Clock, FixedClock, SystemClock, TimestampMicros};
