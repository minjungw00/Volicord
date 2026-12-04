//! Reconstruction-owned local orchestration and user/operator CLI surface.
//!
//! This crate owns local runtime layout, operation observation, and sequencing.
//! It deliberately delegates canonical, analysis, privacy, inquiry, projection,
//! and portable-format meaning to their existing subsystem owners.

mod analysis_io;
mod analysis_status;
mod analysis_storage;
mod cli;
mod codex;
mod error;
mod evidence;
mod explanation;
mod explanation_assessment;
mod explanation_first_publication;
mod explanation_production;
mod explanation_reader_review;
pub use explanation_assessment::{DiagramAssessmentOutcome, ExplanationDiagramAssessment};
pub use explanation_reader_review::{
    ExplanationReaderReview, ReaderReviewCheck, ReaderReviewOutcome,
};
mod explanation_sources;
pub use explanation::{ExplanationCitationSelection, ExplanationEvidencePage};
pub use explanation_production::{ExplanationProductionFailure, ExplanationProductionReason};
mod forgetting;
mod guarded;
mod inspection;
pub use inspection::{
    InspectionClass, InspectionFailure, InspectionPage, InspectionQuery, InspectionReadCost,
    InspectionRelation, InspectionRow, INSPECTION_ROLES, INSPECTION_STATES,
};
mod check_capture;
mod code_origin;
pub use code_origin::CodeOriginRequest;
mod lifecycle;
pub use lifecycle::{
    collection_policy_json, managed_lifecycle_json, parse_collection_kind, parse_managed_id,
    AnnotationDeletionPlan, AnnotationDeletionRequest, ExpiryCleanupOutcome, ExpiryPartition,
    COLLECTION_KINDS,
};
mod layout;
mod model;
mod operations;
mod payload;
mod provider;
mod recall;
mod repository_explanation;
mod resume_reading;
#[cfg(test)]
mod semantic_receiver_tests;
mod source_observations;
mod work_catalogue;
mod work_explanation;
mod work_verification;
pub use check_capture::{WorkCheckProcessOutcome, WorkCheckReceipt, WorkCheckRecording};
pub use repository_explanation::{
    RepositoryClaimRange, RepositoryExplanationDraft, RepositoryFileObservationRequest,
    RepositoryReaderUnit,
};
pub use work_explanation::{WorkClaimRange, WorkExplanationDraft, WorkReaderUnit};

pub use analysis_storage::{
    AnalysisFileFootprint, AnalysisReachabilityReference, AnalysisSectionFootprint,
    AnalysisStorageFootprint,
};
pub use cli::{run_cli, run_cli_with_input, CliExit};
pub use error::{AnalysisReceiptFailure, Error};
pub use evidence::EvidenceDetailRequest;
pub use forgetting::ForgettingState;
pub use guarded::{
    BackgroundProviderDispatcher, BackgroundProviderOperationDraft, ConfirmationDecision,
    ConfirmationRejection, ConfirmationRequestId, ConfirmationResponse, ConfirmationResponseId,
    DispatchExpectation, DispatchObservation, GuardedEffectCandidate, GuardedEffectCategory,
    GuardedEffectDispatcher, GuardedEffectDraft, GuardedOperationId, GuardedOperationOutcome,
    GuardedOperationResult, GuardedProviderInspection, GuardedProviderPreparation,
    GuardedProviderPreparationOutcome, GuardedRisk, GuardedStore, RequestingProvenance,
};
pub use layout::RuntimeLayout;
pub use model::{
    bounded_repository_analysis_json, complete_repository_analysis_json, AnalysisOutcome,
    BindingOutcome, CandidateRepositoryResearchDraft, CanonicalMutationOutcome,
    CheckpointScopeViolation, ChildProcessOutcome, CommandVerificationDraft,
    EngineeringChoiceAuthoringBasis, EngineeringChoiceDiscoveryDraft,
    EngineeringChoiceDiscoveryOutcome, ForgettingOutcome, GroundedCheckpointDraft,
    GroundedCheckpointOutcome, HealthIssue, HealthIssueKind, HealthReport, HealthState,
    LearningDeliberationDraft, LearningDeliberationOutcome, LearningFeedbackDraft,
    LearningReconsiderationDraft, LearningResponseDraft, LongOperationResult,
    MaterialityReviewDraft, MaterialityReviewOutcome, MaterialityReviewRevisionDraft,
    OperationState, PartialOutcome, ProgressState, ProjectInitialization, ProjectResolution,
    PublicationOutcome, RepairKind, RepairOutcome, UserContextRecordingOutcome, WorkTransition,
    WorkflowAction, WorkflowBasisIdentity, WorkflowDirective, WorkflowDisposition,
    WorkflowRequirement, WorkflowStage,
};
pub use operations::{HealthCheckProfile, LocalOperations, ProjectProjectionProfile};
pub use payload::{
    bounded_read_section, HOST_READ_RESULT_BYTE_BUDGET, HOST_READ_STRUCTURED_BYTE_BUDGET,
};
pub use provider::{
    CodexCliProviderConfig, CodexCliSemanticProvider, CODEX_CLI_PROVIDER, CODEX_EXECUTABLE_ENV,
};
pub use recall::{
    decision_reading_json, resume_brief_json, work_learning_inspection_json, work_reading_json,
};
pub use source_observations::{
    FileByteRange, FileObservationRequest, SourceObservationReceipt, WorkCommandRequest,
};
pub use volicord_inquiry::{
    AuthoritySourceEvidence, AuthoritySourceRole, BehavioralContextBasis,
    CoupledArtifactAssessment, CoupledArtifactCategory, CoupledArtifactDisposition,
    CoupledArtifactReview, DiscoveredAlternativeAccounting, DiscoveredAlternativeResolution,
    EngineeringAlternative, EngineeringChoice, EngineeringChoiceEvidenceState,
    EngineeringChoiceRelationship, EngineeringEffectCategory, ExactAuthoritySufficiency,
    ExplicitDelegationEvidence, ExploratoryDisposition, ImplementationDiscretionCounterfactual,
    LearningAlternativeSelection, LearningDeliberationState, LearningInitialResponse,
    LearningParticipation, LearningRecommendation, LearningValueAssessment, LearningValueRevision,
    LearningValueRevisionBasis, LearningValueRevisionRequest, MaterialBoundaryConclusion,
    MaterialBoundaryReview, MaterialOutcomeOwnershipAssessment, MaterialOutcomeSignal,
    MaterialityDimension, MaterialityDisposition, WorkAuthorityAction, WorkAuthorityBasis,
    WorkAuthorityBasisKind, WorkAuthorityCandidateBasis, WorkAuthorityDisposition,
    WorkAuthorityRequirement, WorkAuthorityResult, WorkAuthorityStage,
};
pub use volicord_privacy::{
    FilterOutcome, ProviderRequestId, ProviderRequestOutcome, ProviderRequestRecord, ScopeOutcome,
    SourceClass, TransmissionOutcome,
};
pub use volicord_repository_intelligence::AnalysisSnapshotId;
