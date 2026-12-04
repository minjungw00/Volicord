use crate::analysis_io::{
    analysis_cache_path, analysis_manifest_name, analysis_manifest_paths,
    audit_analysis_from_manifest, digest_file, digest_reader, encode_analysis, read_analysis,
    read_analysis_with_cache, read_project_manifest, write_analysis_cache, AnalysisHeader,
};
#[cfg(test)]
use crate::analysis_io::{blob_dir, read_analysis_durable, read_manifest};
use crate::analysis_storage::{
    AnalysisArea, AnalysisSelection, AnalysisValidationCache, AnalysisValidationFailure,
    AnalysisValidationReceipt, ManagedAnalysisFile,
};
use crate::error::AnalysisStorageProblem;
use crate::forgetting::{ForgettingOperationRecord, ForgettingState, ForgettingStore};
use crate::guarded::{
    provider_completion_observation, provider_request_observation, provider_start_failure,
    GuardedDispatchStart,
};
use crate::{
    AnalysisOutcome, BindingOutcome, CandidateRepositoryResearchDraft, CanonicalMutationOutcome,
    ChildProcessOutcome, CodexCliProviderConfig, CodexCliSemanticProvider,
    CommandVerificationDraft, EngineeringChoiceDiscoveryDraft, EngineeringChoiceDiscoveryOutcome,
    Error, ForgettingOutcome, GroundedCheckpointDraft, GroundedCheckpointOutcome, HealthIssue,
    HealthIssueKind, HealthReport, HealthState, LearningDeliberationDraft,
    LearningDeliberationOutcome, LearningFeedbackDraft, LearningReconsiderationDraft,
    LearningResponseDraft, LongOperationResult, MaterialityReviewDraft, MaterialityReviewOutcome,
    MaterialityReviewRevisionDraft, OperationState, PartialOutcome, ProgressState,
    ProjectInitialization, ProjectResolution, PublicationOutcome, RepairKind, RepairOutcome,
    RuntimeLayout, UserContextRecordingOutcome, WorkflowAction, WorkflowBasisIdentity,
    WorkflowDirective, WorkflowDisposition, WorkflowRequirement, WorkflowStage,
};
use crate::{
    BackgroundProviderOperationDraft, ConfirmationDecision, ConfirmationRequestId,
    ConfirmationResponse, DispatchExpectation, DispatchObservation, GuardedEffectCandidate,
    GuardedEffectCategory, GuardedEffectDispatcher, GuardedEffectDraft, GuardedOperationId,
    GuardedOperationResult, GuardedProviderInspection, GuardedProviderPreparation,
    GuardedProviderPreparationOutcome, GuardedRisk, GuardedStore,
};
use sha2::{Digest, Sha256};
#[cfg(target_os = "linux")]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    error::Error as StdError,
    ffi::{OsStr, OsString},
    fs::{self, OpenOptions},
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use volicord_context::{
    ApplicabilityScope, Availability, BundleComparison, BundleMerge, CanonicalInvalidation,
    CanonicalReadBasis, CanonicalReadOptions, CanonicalRecordId, CheckpointDraft, CheckpointId,
    Clock, CommandOutcome, ContextItemCorrectionDraft, ContextItemDraft, ContextItemId,
    ContextItemRole, DecisionChoice, DecisionCorrectionDraft, DecisionId,
    DecisionSupersessionDraft, MergeResolution, OperationId, OperationResult, Principal,
    PrincipalKind, ProjectId, SourceDraft, SourceId, SourcePayload, StatementProvenanceRole, Store,
    SystemClock, TimestampMicros, UserAcceptanceFact, UserAcceptanceState, UserReviewFact,
    UserReviewState, UserTurnSource, VerificationFact, VerificationState,
};
use volicord_inquiry::{
    attribute_repository_changes, bind_question_candidate_to_materiality, compute_frontier,
    evaluate_checkpoint_candidate, evaluate_decision_applicability, evaluate_work_authority,
    materiality_scope_token, record_checkpoint as persist_evaluated_checkpoint,
    record_response_batch, ApplicabilityQuery, BatchResponseItem, BatchResponseResult,
    CandidateCollectionMode, CandidateCollectionScope, CandidateContent, CandidateDisposition,
    CandidateDraft, CandidateId, CandidateKind, CandidateObservationBasis, CandidateOrigin,
    CandidateReadBasis, CandidateRecord, CandidateRetention, CandidateStore, ChangeAttribution,
    CheckpointCandidate, CheckpointEvaluation, CoupledArtifactReview, DecisionApplicabilityState,
    EngineeringChoiceDiscovery, FrontierRead, InquiryScope, LearningDeliberation,
    LearningDeliberationState, LearningParticipation, MaterialityDisposition, MaterialityReview,
    PromotionResult, RepositoryResearchBasis, RepositoryWorkBasis, SubmissionOutcome,
    WorkAuthorityCandidateBasis, WorkAuthorityDisposition, WorkAuthorityResult,
};
use volicord_local_platform::{
    publish_file_no_replace, CancellationFlag, DirectoryEntryDurability, GitWorktreeLayout,
    NoReplacePublicationEffect, NoReplacePublicationOutcome, ProcessCompletion, ProcessRequest,
    ProcessStopTrigger, ProcessTermination, ProcessTreeCleanup, RepositoryPathState,
    RepositoryRoot,
};
use volicord_privacy::{
    BackgroundSemanticProvider, BackgroundSemanticRequest, BackgroundSource, PreparationOutcome,
    PrivacyStore, ProjectPrivacyInspection, ProviderDeletionOutcome, ProviderIdentity,
    ProviderIntentProvenance, ProviderOptInEvent, ProviderOptInPolicy, ProviderRequestId,
    ProviderRequestRecord, SourceClass, BACKGROUND_REQUEST_BYTE_LIMIT,
    BACKGROUND_SOURCE_BYTE_LIMIT, BACKGROUND_SOURCE_COUNT_LIMIT,
};
use volicord_projections::{
    build_memory_inspection, build_project_projection, generate_documents, prepare_narrative_plan,
    realize_narrative, CandidateContentAccess, CandidateDependencyFailure,
    CandidateDependencyFailureKind, CandidateProjectionInput, DocumentKind, DocumentRequest,
    DocumentSet, GeneratedDocument, MemoryInspectionProjection, NarrativePlan,
    NarrativeRealization, OutputFormat, ProjectProjection, ProjectProjectionInputs,
    ProjectionBound, ResumeBrief,
};
use volicord_repository_intelligence::{
    analyze_repository_semantics, AnalysisMetadata, AnalysisSnapshot, AnalysisSnapshotId,
    CanonicalGrounding, CapabilityState, EntryKind, InventoryClassification, InventoryEntry,
    InventoryRequest, RepositoryChangeBasis, RepositoryChangeView, RepositoryWorktreeObservation,
    SemanticAnalysisRequest, StructuralAnalysisRequest,
};

mod repository_worktree;

pub struct LocalOperations {
    layout: RuntimeLayout,
    analysis_selection: RefCell<AnalysisSelection>,
    analysis_validations: RefCell<AnalysisValidationCache>,
}

struct AnalysisInspection {
    count: usize,
    issues: Vec<(PathBuf, Error)>,
    decodes: usize,
}

struct PreparedAnalysisBasis {
    root: RepositoryRoot,
    requested_path: PathBuf,
    canonical: CanonicalReadBasis,
    repository_source: SourceId,
    repository_worktree: RepositoryWorktreeObservation,
}

enum ReaderCatalogue<'a> {
    None,
    Live {
        query: &'a volicord_projections::WorkCatalogueQuery,
        language: &'a str,
        repository_introduction: bool,
    },
    Snapshot {
        language: &'a str,
        overview_limit: usize,
    },
}

/// Monotonic stage timings for one construction of a Project projection.
///
/// These measurements describe local request work only. They are diagnostic
/// observations, not a maintained latency budget.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ProjectProjectionProfile {
    pub canonical_read: Duration,
    pub repository_analysis_read: Duration,
    pub analysis_snapshot_decodes: usize,
    pub analysis_metadata_decodes: usize,
    /// Successful current inventory observations reused by catalogue and repository introduction.
    pub catalogue_inventory_observations: usize,
    pub candidate_reads: usize,
    pub candidate_read: Duration,
    pub projection_build: Duration,
    pub work_read_cost: volicord_projections::WorkReadCost,
    /// Freshness plans are recomputed once per unique retained subject/language.
    pub explanation_basis_preparations: usize,
    pub total: Duration,
}

/// Exact expensive Analysis Snapshot validations performed by one health read.
///
/// This is diagnostic request evidence rather than a latency contract.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HealthCheckProfile {
    pub analysis_snapshot_decodes: usize,
}

impl LocalOperations {
    pub fn new(layout: RuntimeLayout) -> Self {
        Self {
            layout,
            analysis_selection: RefCell::default(),
            analysis_validations: RefCell::default(),
        }
    }
    pub fn layout(&self) -> &RuntimeLayout {
        &self.layout
    }

    pub fn initialize_runtime(&self) -> Result<(), Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        self.initialize_runtime_unlocked()
    }

    fn initialize_runtime_unlocked(&self) -> Result<(), Error> {
        self.layout.prepare_private_paths()?;
        let canonical = Store::open(self.layout.canonical_store())
            .map_err(|error| Error::with_source("cannot initialize canonical store", error))?;
        let candidates = CandidateStore::open(self.layout.candidate_store())
            .map_err(|error| Error::with_source("cannot initialize Candidate store", error))?;
        let privacy = PrivacyStore::open(self.layout.privacy_store())
            .map_err(|error| Error::with_source("cannot initialize privacy store", error))?;
        let guarded = GuardedStore::open(self.layout.guarded_store())?;
        let forgetting = ForgettingStore::open(&self.layout.forgetting_store())?;
        self.layout.enforce_private_store_files()?;
        drop((canonical, candidates, privacy, guarded, forgetting));
        Ok(())
    }

    pub fn initialize_project(
        &self,
        display_name: impl Into<String>,
        repository: Option<&Path>,
    ) -> Result<ProjectInitialization, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        self.initialize_runtime_unlocked()?;
        let mut canonical = self.open_canonical()?;
        let created = canonical
            .create_project(new_operation_id()?, display_name)
            .map_err(|error| Error::with_source("project initialization failed", error))?;
        let binding = repository
            .map(|path| self.bind_with_store(&mut canonical, created.value.id, None, path))
            .transpose()?;
        Ok(ProjectInitialization {
            project: created.value,
            binding,
        })
    }

    pub fn initialize_project_from_repository(
        &self,
        repository: &Path,
    ) -> Result<ProjectInitialization, Error> {
        let root = RepositoryRoot::open(repository).map_err(|error| {
            Error::with_source("repository initialization path is invalid", error)
        })?;
        let display_name = GitWorktreeLayout::resolve(root.canonical_path())
            .ok()
            .flatten()
            .and_then(|layout| layout.repository_name_hint())
            .or_else(|| {
                root.canonical_path()
                    .file_name()
                    .and_then(OsStr::to_str)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
            })
            .ok_or_else(|| {
                Error::new(
                    "canonical repository root has no non-empty UTF-8 basename for the Project display name",
                )
            })?;
        self.initialize_project(display_name, Some(root.canonical_path()))
    }

    pub fn bind_project(
        &self,
        project_id: ProjectId,
        expected_binding_revision: Option<u64>,
        repository: &Path,
    ) -> Result<BindingOutcome, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let mut canonical = self.open_canonical()?;
        self.bind_with_store(
            &mut canonical,
            project_id,
            expected_binding_revision,
            repository,
        )
    }

    pub fn resolve_project(&self, repository: &Path) -> Result<ProjectResolution, Error> {
        let root = RepositoryRoot::open(repository)
            .map_err(|error| Error::with_source("repository resolution path is invalid", error))?;
        let canonical_repository_path = root.canonical_path().to_path_buf();
        let canonical = match Store::open_read_only(self.layout.canonical_store()) {
            Ok(canonical) => canonical,
            Err(error) if error.kind() == volicord_context::ErrorKind::NotFound => {
                return Ok(ProjectResolution::NotFound {
                    canonical_repository_path,
                });
            }
            Err(error) => {
                return Err(Error::with_source(
                    "cannot open canonical store for Project resolution",
                    error,
                ));
            }
        };
        let Some(binding) = canonical
            .resolve_local_binding(&canonical_repository_path)
            .map_err(|error| Error::with_source("cannot resolve repository binding", error))?
        else {
            return Ok(ProjectResolution::NotFound {
                canonical_repository_path,
            });
        };
        let project = canonical
            .get_project(binding.project_id)
            .map_err(|error| Error::with_source("cannot read resolved Project", error))?;
        let layout = GitWorktreeLayout::resolve(root.canonical_path())
            .map_err(|error| Error::with_source("cannot observe repository identity", error))?;
        let coordinate = layout.as_ref().map(GitWorktreeLayout::coordinate);
        Ok(ProjectResolution::Found {
            project,
            binding: BindingOutcome {
                binding,
                clone_identity: coordinate
                    .as_ref()
                    .map(|value| value.clone_identity().to_owned()),
                worktree_identity: coordinate.map(|value| value.worktree_identity().to_owned()),
            },
        })
    }

    fn bind_with_store(
        &self,
        canonical: &mut Store,
        project_id: ProjectId,
        expected_binding_revision: Option<u64>,
        repository: &Path,
    ) -> Result<BindingOutcome, Error> {
        let root = RepositoryRoot::open(repository)
            .map_err(|error| Error::with_source("repository binding path is invalid", error))?;
        let layout = GitWorktreeLayout::resolve(root.canonical_path())
            .map_err(|error| Error::with_source("cannot observe repository identity", error))?;
        let coordinate = layout.as_ref().map(GitWorktreeLayout::coordinate);
        let result = canonical
            .bind_clone(
                new_operation_id()?,
                project_id,
                expected_binding_revision,
                root.canonical_path().to_path_buf(),
                Availability::Available,
            )
            .map_err(|error| Error::with_source("project binding failed", error))?;
        Ok(BindingOutcome {
            binding: result.value,
            clone_identity: coordinate
                .as_ref()
                .map(|value| value.clone_identity().to_owned()),
            worktree_identity: coordinate.map(|value| value.worktree_identity().to_owned()),
        })
    }

    pub fn health(&self, project_id: Option<ProjectId>) -> HealthReport {
        self.health_profiled(project_id).0
    }

    pub fn health_profiled(
        &self,
        project_id: Option<ProjectId>,
    ) -> (HealthReport, HealthCheckProfile) {
        self.health_read_profiled(project_id, true)
    }

    /// Store/recovery health without validating graph bodies. Graph diagnostics
    /// are explicitly not requested; use `health_profiled` for a full check.
    pub fn health_stores_profiled(
        &self,
        project_id: Option<ProjectId>,
    ) -> (HealthReport, HealthCheckProfile) {
        self.health_read_profiled(project_id, false)
    }

    fn health_read_profiled(
        &self,
        project_id: Option<ProjectId>,
        validate_analysis: bool,
    ) -> (HealthReport, HealthCheckProfile) {
        let mut issues = Vec::new();
        let mut profile = HealthCheckProfile::default();
        let _health_lock = match self.layout.acquire_health_lock() {
            Ok(lock) => lock,
            Err(error) => {
                issues.push(HealthIssue {
                    kind: HealthIssueKind::Failed,
                    scope: "runtime_access".into(),
                    detail: error.to_string(),
                });
                return (
                    HealthReport {
                        state: HealthState::Failed,
                        runtime_root: self.layout.root().to_path_buf(),
                        canonical_available: false,
                        candidate_available: false,
                        privacy_available: false,
                        guarded_available: false,
                        forgetting_available: false,
                        repository_available: None,
                        issues,
                    },
                    profile,
                );
            }
        };
        let canonical = open_health_store(&self.layout.canonical_store(), |path| Store::open(path));
        let candidates = open_health_store(&self.layout.candidate_store(), |path| {
            CandidateStore::open(path)
        });
        let privacy = open_health_store(&self.layout.privacy_store(), |path| {
            PrivacyStore::open(path)
        });
        let guarded = open_health_store(&self.layout.guarded_store(), |path| {
            GuardedStore::open(path)
        });
        let forgetting = open_health_store(&self.layout.forgetting_store(), ForgettingStore::open);
        let canonical_available = canonical.is_ok();
        let candidate_available = candidates.is_ok();
        let privacy_available = privacy.is_ok();
        let guarded_available = guarded.is_ok();
        let forgetting_available = forgetting.is_ok();
        if let Err(error) = &canonical {
            issues.push(HealthIssue {
                kind: classify_health_error(error),
                scope: "canonical".into(),
                detail: error.to_string(),
            });
        }
        if let Err(error) = &candidates {
            issues.push(HealthIssue {
                kind: classify_health_error(error),
                scope: "candidates".into(),
                detail: error.to_string(),
            });
        }
        if let Err(error) = &privacy {
            issues.push(HealthIssue {
                kind: classify_health_error(error),
                scope: "privacy".into(),
                detail: error.to_string(),
            });
        }
        if let Err(error) = &guarded {
            issues.push(HealthIssue {
                kind: classify_health_error(error),
                scope: "guarded_operations".into(),
                detail: error.to_string(),
            });
        }
        if let Err(error) = &forgetting {
            issues.push(HealthIssue {
                kind: classify_health_error(error),
                scope: "forgetting_operations".into(),
                detail: error.to_string(),
            });
        }
        if let Ok(store) = &forgetting {
            match store.incomplete(project_id) {
                Ok(operations) => {
                    for operation in operations {
                        issues.push(HealthIssue {
                            kind: HealthIssueKind::RepairRequired,
                            scope: format!("forgetting:{}", operation.operation_id),
                            detail: format!(
                                "canonical forgetting cleanup is {:?}; safe next action from the bound repository: volicord doctor repair --forgetting {} (or add --project {} when repository resolution is unavailable)",
                                operation.state, operation.operation_id, operation.project_id
                            ),
                        });
                    }
                }
                Err(error) => issues.push(HealthIssue {
                    kind: HealthIssueKind::Failed,
                    scope: "forgetting_operations".into(),
                    detail: error.to_string(),
                }),
            }
        }
        let repository_available = project_id.and_then(|id| match &canonical {
            Ok(store) => match store.get_local_binding(id) {
                Ok(binding) => {
                    let available = binding.absolute_path.is_dir();
                    if !available {
                        issues.push(HealthIssue {
                            kind: HealthIssueKind::Unavailable,
                            scope: "repository".into(),
                            detail: format!(
                                "bound repository {} is unavailable",
                                binding.absolute_path.display()
                            ),
                        });
                    }
                    Some(available)
                }
                Err(error) => {
                    issues.push(HealthIssue {
                        kind: HealthIssueKind::Unavailable,
                        scope: "repository_binding".into(),
                        detail: error.to_string(),
                    });
                    Some(false)
                }
            },
            Err(_) => None,
        });
        if let Some(project_id) = project_id.filter(|_| validate_analysis) {
            match self.check_analyses_profiled(project_id) {
                Ok((_, decodes)) => profile.analysis_snapshot_decodes = decodes,
                Err((error, decodes)) => {
                    profile.analysis_snapshot_decodes = decodes;
                    issues.push(HealthIssue {
                        kind: match error.analysis_storage_problem() {
                            AnalysisStorageProblem::Unavailable => HealthIssueKind::Unavailable,
                            AnalysisStorageProblem::Unsupported => HealthIssueKind::Unsupported,
                            AnalysisStorageProblem::Corrupt => HealthIssueKind::Corrupt,
                        },
                        scope: format!("derived_analysis:{project_id}"),
                        detail: error.to_string(),
                    });
                }
            }
        }
        let state = if !canonical_available {
            HealthState::Failed
        } else if issues.is_empty() {
            HealthState::Healthy
        } else {
            HealthState::Degraded
        };
        (
            HealthReport {
                state,
                runtime_root: self.layout.root().to_path_buf(),
                canonical_available,
                candidate_available,
                privacy_available,
                guarded_available,
                forgetting_available,
                repository_available,
                issues,
            },
            profile,
        )
    }

    pub fn analyze(
        &self,
        project_id: ProjectId,
        excluded_paths: Vec<String>,
    ) -> Result<LongOperationResult<AnalysisOutcome>, Error> {
        self.analyze_with_previous(project_id, excluded_paths, None)
    }

    fn analyze_with_previous(
        &self,
        project_id: ProjectId,
        excluded_paths: Vec<String>,
        previous: Option<&AnalysisSnapshot>,
    ) -> Result<LongOperationResult<AnalysisOutcome>, Error> {
        let operation_id = new_operation_id()?;
        let started_at = now_micros()?;
        let monotonic = Instant::now();
        let result = (|| {
            let prepared = self.prepare_analysis_basis(project_id, started_at)?;
            self.analyze_from_basis(
                operation_id,
                started_at,
                monotonic,
                prepared.root,
                prepared.requested_path,
                prepared.canonical,
                prepared.repository_source,
                prepared.repository_worktree,
                excluded_paths,
                false,
                None,
                previous,
            )
        })();
        self.finish_analysis_attempt(project_id, operation_id, result)
    }

    fn prepare_analysis_basis(
        &self,
        project_id: ProjectId,
        observed_at: TimestampMicros,
    ) -> Result<PreparedAnalysisBasis, Error> {
        let canonical = self.open_canonical()?;
        let binding = canonical.get_local_binding(project_id).map_err(|error| {
            Error::with_source("Project has no usable repository binding", error)
        })?;
        let root = RepositoryRoot::open(&binding.absolute_path)
            .map_err(|error| Error::with_source("bound repository is unavailable", error))?;
        drop(canonical);
        let repository_worktree = self.observe_repository_worktree(&root)?;
        let revision =
            repository_observation_basis(root.canonical_path(), observed_at.as_unix_micros())?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        let mut canonical = self.open_canonical()?;
        let project = canonical
            .get_project(project_id)
            .map_err(|error| Error::with_source("cannot refresh Project for analysis", error))?;
        let current_binding = canonical.get_local_binding(project_id).map_err(|error| {
            Error::with_source(
                "Project binding changed during repository observation",
                error,
            )
        })?;
        if current_binding.absolute_path != binding.absolute_path {
            return Err(Error::new(
                "Project binding changed during repository observation; analyze again",
            ));
        }
        let source = canonical
            .record_source(
                new_operation_id()?,
                project_id,
                SourceDraft {
                    expected_project_revision: project.revision,
                    payload: SourcePayload::RepositorySnapshot { revision },
                    actor: Principal {
                        kind: PrincipalKind::Repository,
                        identity: "local-repository-observer".into(),
                    },
                    observer: Some(Principal {
                        kind: PrincipalKind::Agent,
                        identity: "volicord-local-operations".into(),
                    }),
                    availability: Availability::Available,
                },
            )
            .map_err(|error| {
                Error::with_source("cannot record repository observation Source", error)
            })?;
        let basis = canonical
            .read_canonical_basis(project_id, CanonicalReadOptions::default())
            .map_err(|error| Error::with_source("cannot read canonical analysis basis", error))?;
        Ok(PreparedAnalysisBasis {
            root,
            requested_path: binding.absolute_path,
            canonical: basis,
            repository_source: source.value.id,
            repository_worktree,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn analyze_from_basis(
        &self,
        operation_id: OperationId,
        started_at: TimestampMicros,
        monotonic: Instant,
        root: RepositoryRoot,
        requested_path: PathBuf,
        basis: CanonicalReadBasis,
        repository_source: SourceId,
        repository_worktree: RepositoryWorktreeObservation,
        excluded_paths: Vec<String>,
        replace_existing: bool,
        known_problem_manifests: Option<&[PathBuf]>,
        previous: Option<&AnalysisSnapshot>,
    ) -> Result<LongOperationResult<AnalysisOutcome>, Error> {
        let grounding = CanonicalGrounding::from_read_basis(&basis).map_err(|error| {
            Error::with_source("canonical analysis grounding is invalid", error)
        })?;
        let mut inventory = InventoryRequest::new(
            root.canonical_path(),
            &grounding,
            repository_source,
            started_at.as_unix_micros(),
        )
        .map_err(|error| Error::with_source("cannot create repository inventory request", error))?
        .with_repository_worktree(repository_worktree);
        inventory.excluded_paths = excluded_paths;
        let mut structural = StructuralAnalysisRequest::new(inventory);
        if let Some(previous) = previous {
            structural = structural.with_previous(previous);
        }
        let (repository, analysis) =
            analyze_repository_semantics(SemanticAnalysisRequest::new(structural))
                .map_err(|error| Error::with_source("repository analysis failed", error))?;
        let stored = if replace_existing {
            self.replace_analysis(&analysis, known_problem_manifests)?
        } else {
            self.store_analysis(&analysis)?
        };
        let mut completed_scopes = Vec::new();
        let mut partial_scopes = Vec::new();
        let mut failed_scopes = Vec::new();
        let mut omitted_scopes = Vec::new();
        let mut unavailable_count = 0usize;
        let mut unsupported_count = 0usize;
        let mut stale_count = 0usize;
        for capability in &analysis.capabilities {
            let scope = format!(
                "{:?}:{:?}:{}",
                capability.capability, capability.language, capability.area.path
            );
            match capability.state {
                CapabilityState::Available => completed_scopes.push(scope),
                CapabilityState::Partial => partial_scopes.push(scope),
                CapabilityState::Failed => failed_scopes.push(scope),
                CapabilityState::Unavailable => {
                    unavailable_count += 1;
                    omitted_scopes.push(scope);
                }
                CapabilityState::Unsupported => {
                    unsupported_count += 1;
                    omitted_scopes.push(scope);
                }
                CapabilityState::Stale => {
                    stale_count += 1;
                    omitted_scopes.push(scope);
                }
            }
        }
        let state =
            if partial_scopes.is_empty() && failed_scopes.is_empty() && omitted_scopes.is_empty() {
                OperationState::Succeeded
            } else {
                OperationState::Partial
            };
        let capability_diagnostic = (state == OperationState::Partial).then(|| {
            format!(
                "repository analysis is partial: {} partial, {} failed, {unavailable_count} unavailable, {unsupported_count} unsupported, and {stale_count} stale capability scopes; inspect capability_reports and diagnostics for causes, usable remainder, and safe next actions",
                partial_scopes.len(),
                failed_scopes.len(),
            )
        });
        let diagnostic = match (
            capability_diagnostic,
            stored.maintenance_diagnostic.as_deref(),
        ) {
            (Some(capability), Some(maintenance)) => Some(format!("{capability}. {maintenance}")),
            (capability, maintenance) => capability.or_else(|| maintenance.map(str::to_owned)),
        };
        let duration = duration_micros(monotonic.elapsed());
        Ok(LongOperationResult {
            operation_id,
            requested_scope: vec![requested_path.display().to_string()],
            state,
            started_at_unix_micros: started_at.as_unix_micros(),
            ended_at_unix_micros: now_micros()?.as_unix_micros(),
            duration_micros: duration,
            progress: ProgressState {
                phase: "analysis_complete".into(),
                unit: None,
                completed: analysis.inventory.entries.len() as u64,
                total: Some(analysis.inventory.entries.len() as u64),
                active: false,
            },
            partial: PartialOutcome {
                completed_scopes,
                partial_scopes,
                failed_scopes,
                omitted_scopes,
            },
            value: Some(AnalysisOutcome {
                repository_observation_basis: repository.observation_equivalence_basis(&analysis),
                repository,
                analysis,
                stored_at: stored.path,
                detached_manifests: stored.detached_manifests,
                storage_maintenance_diagnostic: stored.maintenance_diagnostic,
            }),
            diagnostic,
        })
    }

    pub fn rebuild_analysis(
        &self,
        project_id: ProjectId,
        excluded_paths: Vec<String>,
    ) -> Result<LongOperationResult<AnalysisOutcome>, Error> {
        self.rebuild_analysis_after_inspection(project_id, excluded_paths, None)
    }

    fn rebuild_analysis_after_inspection(
        &self,
        project_id: ProjectId,
        excluded_paths: Vec<String>,
        known_problem_manifests: Option<&[PathBuf]>,
    ) -> Result<LongOperationResult<AnalysisOutcome>, Error> {
        let operation_id = new_operation_id()?;
        let started_at = now_micros()?;
        let monotonic = Instant::now();
        let prepared = self.prepare_analysis_basis(project_id, started_at)?;
        self.analyze_from_basis(
            operation_id,
            started_at,
            monotonic,
            prepared.root,
            prepared.requested_path,
            prepared.canonical,
            prepared.repository_source,
            prepared.repository_worktree,
            excluded_paths,
            true,
            known_problem_manifests,
            None,
        )
    }

    pub fn repair(
        &self,
        project_id: ProjectId,
        scope: impl Into<String>,
        excluded_paths: Vec<String>,
    ) -> Result<RepairOutcome, Error> {
        let scope = scope.into();
        if scope != "derived-analysis" {
            return Err(Error::new(format!(
                "unsupported repair scope {scope:?}; supported scope: derived-analysis"
            )));
        }
        let inspection = self.inspect_analyses(project_id)?;
        let analysis_count = inspection.count;
        let diagnosis = match inspection.issues.first() {
            Some((_, error)) => match error.analysis_storage_problem() {
                AnalysisStorageProblem::Unavailable => {
                    format!("derived analysis storage is unavailable: {error}")
                }
                AnalysisStorageProblem::Unsupported => {
                    format!("derived analysis format is unsupported: {error}")
                }
                AnalysisStorageProblem::Corrupt => format!("derived analysis is corrupt: {error}"),
            },
            None if analysis_count == 0 => "derived analysis is missing".to_owned(),
            None => {
                "derived analysis is readable; forced verification rebuild requested".to_owned()
            }
        };
        let problem_paths = inspection
            .issues
            .into_iter()
            .map(|(path, _)| path)
            .collect::<Vec<_>>();
        let operation = self.rebuild_analysis_after_inspection(
            project_id,
            excluded_paths,
            Some(&problem_paths),
        )?;
        Ok(RepairOutcome {
            kind: RepairKind::DerivedAnalysisRepair,
            affected_scope: format!("project:{project_id}:derived-analysis"),
            diagnosis,
            discarded_entries: operation
                .value
                .as_ref()
                .map_or(0, |value| value.detached_manifests),
            operation,
        })
    }

    pub fn reindex(
        &self,
        project_id: ProjectId,
        excluded_paths: Vec<String>,
    ) -> Result<RepairOutcome, Error> {
        let operation = self.rebuild_analysis(project_id, excluded_paths)?;
        Ok(RepairOutcome {
            kind: RepairKind::DerivedRebuild,
            affected_scope: format!("project:{project_id}:derived-analysis"),
            diagnosis: "forced derived-analysis reconstruction requested".into(),
            discarded_entries: operation
                .value
                .as_ref()
                .map_or(0, |value| value.detached_manifests),
            operation,
        })
    }

    pub fn run_child(
        &self,
        program: impl AsRef<OsStr>,
        arguments: impl IntoIterator<Item = OsString>,
        current_dir: Option<&Path>,
        requested_scope: Vec<String>,
        timeout: Duration,
        cancellation: CancellationFlag,
    ) -> Result<LongOperationResult<ChildProcessOutcome>, Error> {
        self.run_child_with_input(
            program,
            arguments,
            current_dir,
            requested_scope,
            timeout,
            cancellation,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn run_child_with_input(
        &self,
        program: impl AsRef<OsStr>,
        arguments: impl IntoIterator<Item = OsString>,
        current_dir: Option<&Path>,
        requested_scope: Vec<String>,
        timeout: Duration,
        cancellation: CancellationFlag,
        stdin: Option<Vec<u8>>,
    ) -> Result<LongOperationResult<ChildProcessOutcome>, Error> {
        self.initialize_runtime()?;
        let operation_id = new_operation_id()?;
        let started_at = now_micros()?;
        let operation_dir = self.layout.artifacts_dir().join(operation_id.to_string());
        volicord_local_platform::ensure_private_directory(&operation_dir).map_err(|error| {
            Error::with_source(
                "cannot create private child-process artifact directory",
                error,
            )
        })?;
        let mut request = ProcessRequest::new(
            program,
            operation_dir.join("stdout"),
            operation_dir.join("stderr"),
            timeout,
            Duration::from_secs(2),
        )
        .args(arguments)
        .cancellation(cancellation);
        if let Some(directory) = current_dir {
            request = request.current_dir(directory);
        }
        if let Some(stdin) = stdin {
            request = request.stdin_bytes(stdin);
        }
        let observation = match request.run() {
            Ok(value) => value,
            Err(error) => {
                return Ok(LongOperationResult {
                    operation_id,
                    requested_scope,
                    state: OperationState::Failed,
                    started_at_unix_micros: started_at.as_unix_micros(),
                    ended_at_unix_micros: now_micros()?.as_unix_micros(),
                    duration_micros: duration_micros(error.duration()),
                    progress: ProgressState {
                        phase: "spawn_failed".into(),
                        unit: None,
                        completed: 0,
                        total: None,
                        active: false,
                    },
                    partial: empty_partial(),
                    value: None,
                    diagnostic: Some(error.detail().to_owned()),
                });
            }
        };
        let state = process_state(&observation);
        let progress_phase = format!("{:?}", state).to_lowercase();
        let value = ChildProcessOutcome::from_observation(&observation);
        Ok(LongOperationResult {
            operation_id,
            requested_scope,
            state,
            started_at_unix_micros: started_at.as_unix_micros(),
            ended_at_unix_micros: now_micros()?.as_unix_micros(),
            duration_micros: duration_micros(observation.duration()),
            progress: ProgressState {
                phase: progress_phase,
                unit: None,
                completed: 1,
                total: Some(1),
                active: false,
            },
            partial: empty_partial(),
            value: Some(value),
            diagnostic: match observation.completion() {
                ProcessCompletion::ObservationFailed { detail, .. } => Some(detail.clone()),
                ProcessCompletion::Exited(_) => None,
            },
        })
    }

    pub fn export_bundle(
        &self,
        project_id: ProjectId,
        destination: &Path,
    ) -> Result<volicord_context::BundleExport, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let mut canonical = self.open_canonical()?;
        canonical
            .export_bundle_with_destination_check(project_id, destination, |path| {
                self.layout.check_bundle_destination(path)
            })
            .map_err(|error| Error::with_source("portable export failed", error))
    }

    pub fn import_bundle(&self, source: &Path) -> Result<volicord_context::BundleImport, Error> {
        let bundle = volicord_context::ValidatedBundle::read(source)
            .map_err(|error| Error::bundle_input("portable import failed", error))?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        self.initialize_runtime_unlocked()?;
        let mut canonical = self.open_canonical()?;
        canonical
            .import_validated_bundle(new_operation_id()?, bundle)
            .map(|result| result.value)
            .map_err(|error| Error::with_source("portable import failed", error))
    }

    pub fn compare_portable_bundle(
        &self,
        common_base: Option<&Path>,
        incoming: &Path,
    ) -> Result<BundleComparison, Error> {
        let incoming = volicord_context::ValidatedBundle::read(incoming)
            .map_err(|error| Error::bundle_input("portable comparison failed", error))?;
        let base = common_base
            .map(volicord_context::ValidatedBundle::read)
            .transpose()
            .map_err(|error| Error::bundle_input("portable comparison failed", error))?;
        self.open_canonical_read_only()?
            .compare_validated_bundle(base, incoming, None)
            .map_err(|error| Error::with_source("portable comparison failed", error))
    }

    pub fn merge_portable_bundle(
        &self,
        common_base: Option<&Path>,
        incoming: &Path,
        resolution: Option<MergeResolution>,
    ) -> Result<OperationResult<BundleMerge>, Error> {
        let input = volicord_context::BundleMergeInput::read(common_base, incoming, resolution)
            .map_err(|error| Error::bundle_input("portable merge failed", error))?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        self.open_canonical()?
            .merge_validated_bundle(new_operation_id()?, input, None)
            .map_err(|error| Error::with_source("portable merge failed", error))
    }

    /// Read a selected local identity without materializing canonical history.
    pub fn project_identity(&self, project: ProjectId) -> Result<volicord_context::Project, Error> {
        self.open_canonical_read_only()?
            .get_project(project)
            .map_err(|error| Error::with_source("Project identity unavailable", error))
    }

    /// Exact canonical Goal identity only; no history/analysis/publication read.
    /// Missing, forgotten, non-Goal and foreign identities are unavailable;
    /// storage/integrity failures remain errors instead of invented absence.
    pub fn work_identity_available(
        &self,
        project: ProjectId,
        work: ContextItemId,
    ) -> Result<bool, Error> {
        match self
            .open_canonical_read_only()?
            .get_context_item(project, work)
        {
            Ok(item) => Ok(item.role == ContextItemRole::Goal),
            Err(error)
                if matches!(
                    error.kind(),
                    volicord_context::ErrorKind::NotFound
                        | volicord_context::ErrorKind::WrongProject
                ) =>
            {
                Ok(false)
            }
            Err(error) => Err(Error::with_source("Work identity unavailable", error)),
        }
    }

    /// Local Runtime Project identities only; no cross-Project content projection.
    pub fn project_choices(&self, offset: usize) -> Result<Vec<volicord_context::Project>, Error> {
        self.open_canonical_read_only()?
            .project_choices(offset)
            .map_err(|error| Error::with_source("Project navigation unavailable", error))
    }

    pub fn canonical_basis(&self, project_id: ProjectId) -> Result<CanonicalReadBasis, Error> {
        // Inspection uses the existing read-only connection and bounded reader
        // contention policy. A writer's zero-wait durability initialization can
        // transiently reject simultaneous healthy Viewer/citation readers.
        self.open_canonical_read_only()?
            .read_canonical_basis(
                project_id,
                CanonicalReadOptions {
                    include_checkpoint_history: true,
                },
            )
            .map_err(|error| Error::with_source("canonical inspection failed", error))
    }

    pub fn candidate_basis(&self, project_id: ProjectId) -> Result<CandidateReadBasis, Error> {
        let invalidations = self.incomplete_committed_invalidations(project_id)?;
        CandidateStore::open(self.layout.candidate_store())
            .and_then(|store| store.read_basis_with_invalidations(project_id, &invalidations))
            .map_err(|error| Error::with_source("Candidate inspection failed", error))
    }

    pub fn submit_candidate(&self, draft: CandidateDraft) -> Result<SubmissionOutcome, Error> {
        self.initialize_runtime()?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        let _ = self.canonical_basis(draft.project_id)?;
        CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| store.submit(draft))
            .map_err(|error| Error::with_source("Candidate submission failed", error))
    }

    pub fn submit_materiality_question_candidate(
        &self,
        review_candidate_id: CandidateId,
        dimension_id: &str,
        draft: CandidateDraft,
    ) -> Result<SubmissionOutcome, Error> {
        self.initialize_runtime()?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        let _ = self.canonical_basis(draft.project_id)?;
        let review = CandidateStore::open(self.layout.candidate_store())
            .and_then(|store| store.get(draft.project_id, review_candidate_id))
            .map_err(|error| Error::with_source("Materiality Review lookup failed", error))?;
        let bound = bind_question_candidate_to_materiality(&review, dimension_id, draft)
            .map_err(|error| Error::with_source("Question Candidate binding failed", error))?;
        CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| store.submit(bound))
            .map_err(|error| Error::with_source("Candidate submission failed", error))
    }

    fn validate_exploratory_baseline_continuity(
        &self,
        project_id: ProjectId,
        goal_context_id: ContextItemId,
        baseline_id: AnalysisSnapshotId,
    ) -> Result<(), Error> {
        let candidates = self.candidate_basis(project_id)?;
        for candidate in &candidates.candidates {
            let Some(discovery) = candidate
                .content
                .as_ref()
                .and_then(|content| content.engineering_choice_discovery.as_ref())
            else {
                continue;
            };
            if discovery.goal_context_id != goal_context_id
                || discovery.baseline_analysis_snapshot_id == baseline_id
            {
                continue;
            }
            let review = candidates
                .candidates
                .iter()
                .filter_map(|record| {
                    record
                        .content
                        .as_ref()
                        .and_then(|content| content.materiality_review.as_ref())
                        .filter(|review| {
                            review.engineering_choice_discovery_candidate_id == candidate.id
                        })
                        .map(|review| (record, review))
                })
                .max_by_key(|(record, _)| (record.created_at, record.id));
            let blocked = if let Some((record, review)) = review {
                !review.late_work_authority_revisions.is_empty()
                    || self
                        .workflow_for_review_candidate(project_id, record.id)?
                        .stage
                        == WorkflowStage::ResearchOrPrototype
            } else {
                discovery.choices.iter().any(|choice| {
                    choice.evidence_state
                        != volicord_inquiry::EngineeringChoiceEvidenceState::Sufficient
                })
            };
            if blocked {
                return Err(Error::new(format!(
                    "research/prototype baseline cannot be replaced: retain original baseline {} and discovery {}; collect scratch/read-only evidence and revise the original Materiality Review before ordinary work",
                    discovery.baseline_analysis_snapshot_id, candidate.id
                )));
            }
        }
        Ok(())
    }

    pub fn draft_engineering_choice_discovery(
        &self,
        project_id: ProjectId,
        baseline_analysis_snapshot_id: AnalysisSnapshotId,
    ) -> Result<crate::EngineeringChoiceAuthoringBasis, Error> {
        let canonical = self.canonical_basis(project_id)?;
        let goal_id = current_goal_id(&canonical)
            .ok_or_else(|| Error::new("record a user-stated Goal before Discovery draft"))?;
        let goal = canonical
            .context_items
            .iter()
            .find(|item| item.id == goal_id)
            .ok_or_else(|| Error::new("current Goal is unavailable"))?
            .clone();
        let baseline =
            self.load_repository_change_basis(project_id, baseline_analysis_snapshot_id)?;
        self.validate_exploratory_baseline_continuity(project_id, goal_id, baseline.identity)?;
        let goal_sources = canonical
            .sources
            .iter()
            .filter(|basis| {
                goal.source_basis.contains(&basis.source.id)
                    && basis.freshness == volicord_context::SourceFreshness::Current
                    && basis.source.actor.kind == PrincipalKind::User
                    && matches!(
                        basis.source.payload,
                        SourcePayload::CurrentHostUserTurn { .. }
                    )
            })
            .map(|basis| basis.source.clone())
            .collect::<Vec<_>>();
        if goal.provenance_role != StatementProvenanceRole::UserStatement
            || goal.author.kind != PrincipalKind::User
            || goal_sources.is_empty()
            || goal_sources.len() != goal.source_basis.len()
        {
            return Err(Error::new(
                "Discovery draft requires current-host user Source grounding for its Goal",
            ));
        }
        let behavioral_context = canonical
            .context_items
            .into_iter()
            .filter(|item| {
                matches!(
                    item.role,
                    ContextItemRole::Learning
                        | ContextItemRole::Preference
                        | ContextItemRole::Constraint
                )
            })
            .collect();
        Ok(crate::EngineeringChoiceAuthoringBasis {
            project_id,
            goal,
            goal_sources,
            behavioral_context,
            baseline_analysis_snapshot_id: baseline.identity,
            repository_source_id: baseline.repository_source.identity(),
        })
    }

    pub fn record_engineering_choice_discovery(
        &self,
        draft: EngineeringChoiceDiscoveryDraft,
    ) -> Result<EngineeringChoiceDiscoveryOutcome, Error> {
        self.initialize_runtime()?;
        let baseline = self
            .load_repository_change_basis(draft.project_id, draft.baseline_analysis_snapshot_id)?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        self.validate_exploratory_baseline_continuity(
            draft.project_id,
            draft.goal_context_id,
            baseline.identity,
        )?;
        let canonical = self.canonical_basis(draft.project_id)?;
        let goal = canonical
            .context_items
            .iter()
            .find(|item| item.id == draft.goal_context_id)
            .ok_or_else(|| Error::new("Engineering Choice Discovery Goal Context was not found"))?;
        let mut source_basis = goal.source_basis.clone();
        source_basis.push(baseline.repository_source.identity());
        for choice in &draft.choices {
            source_basis.extend(choice.source_basis.iter().copied());
        }
        for review in &draft.material_boundary_review {
            source_basis.extend(review.source_basis.iter().copied());
        }
        for outcome in draft
            .interaction_review
            .iter()
            .flat_map(|review| &review.outcomes)
        {
            source_basis.extend(outcome.source_basis.iter().copied());
        }
        source_basis.sort_unstable();
        source_basis.dedup();
        let observed_at = SystemClock.now().map_err(|error| {
            Error::with_source("cannot timestamp Engineering Choice Discovery", error)
        })?;
        let candidate = CandidateDraft {
            project_id: draft.project_id,
            kind: CandidateKind::EngineeringChoiceDiscovery,
            collection_mode: CandidateCollectionMode::ExplicitUserDirected,
            origin: CandidateOrigin {
                actor: Principal {
                    kind: PrincipalKind::Agent,
                    identity: "codex".to_owned(),
                },
                subsystem: "inquiry".to_owned(),
                session: Some(draft.session.clone()),
                provenance_summary: "typed pre-work Engineering Choice Discovery".to_owned(),
            },
            collection_scope: CandidateCollectionScope {
                project_id: draft.project_id,
                session: Some(draft.session),
                source_operation: Some(draft.source_operation),
                candidate_kind: CandidateKind::EngineeringChoiceDiscovery,
            },
            observation_basis: CandidateObservationBasis {
                source_basis,
                repository_snapshot: Some(baseline.repository_snapshot.to_string()),
                analysis_snapshot: Some(baseline.identity.to_string()),
                execution: None,
                host_turn: None,
                other: Some(
                    "pre-work engineering choices and Source-grounded no-fork review".to_owned(),
                ),
            },
            observed_at,
            retention: CandidateRetention {
                retained_until: None,
                basis: "retain through bounded work and Checkpoint validation".to_owned(),
            },
            content: CandidateContent {
                bounded_summary: draft.summary,
                question: None,
                engineering_choice_discovery: Some(EngineeringChoiceDiscovery {
                    goal_context_id: draft.goal_context_id,
                    baseline_analysis_snapshot_id: baseline.identity,
                    choices: draft.choices,
                    material_boundary_review: draft.material_boundary_review,
                    interaction_review: draft.interaction_review,
                }),
                materiality_review: None,
                learning_deliberation: None,
            },
        };
        let stored = CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.submit_engineering_choice_discovery(candidate, &canonical, &baseline)
            })
            .map_err(|error| {
                Error::with_source(
                    format!("Engineering Choice Discovery failed: {error}"),
                    error,
                )
            })?;
        let SubmissionOutcome::Stored(record) = stored else {
            return Err(Error::new(
                "typed Engineering Choice Discovery was unexpectedly disabled",
            ));
        };
        Ok(EngineeringChoiceDiscoveryOutcome {
            discovery_candidate_id: record.id,
            goal_context_id: draft.goal_context_id,
            baseline_analysis_snapshot_id: baseline.identity,
        })
    }

    pub fn record_materiality_review(
        &self,
        draft: MaterialityReviewDraft,
    ) -> Result<MaterialityReviewOutcome, Error> {
        self.initialize_runtime()?;
        let baseline = self
            .load_repository_change_basis(draft.project_id, draft.baseline_analysis_snapshot_id)?;
        let excluded_paths = change_basis_excluded_paths(&baseline);
        let current = self.analyze_repository_change_basis(
            draft.project_id,
            excluded_paths,
            "Materiality Review analysis produced no usable snapshot",
        )?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        self.validate_exploratory_baseline_continuity(
            draft.project_id,
            draft.goal_context_id,
            baseline.identity,
        )?;
        let canonical = self.canonical_basis(draft.project_id)?;
        let discovery_candidate = CandidateStore::open(self.layout.candidate_store())
            .and_then(|store| {
                store.get(
                    draft.project_id,
                    draft.engineering_choice_discovery_candidate_id,
                )
            })
            .map_err(|error| {
                Error::with_source("Engineering Choice Discovery lookup failed", error)
            })?;
        let goal = canonical
            .context_items
            .iter()
            .find(|item| item.id == draft.goal_context_id)
            .ok_or_else(|| Error::new("Materiality Review Goal Context was not found"))?;
        let mut source_basis = goal.source_basis.clone();
        for context_id in &draft.behavioral_context_basis.context_item_ids {
            if let Some(item) = canonical
                .context_items
                .iter()
                .find(|item| item.id == *context_id)
            {
                source_basis.extend(item.source_basis.iter().copied());
            }
        }
        source_basis.push(baseline.repository_source.identity());
        source_basis.push(current.repository_source.identity());
        for dimension in &draft.dimensions {
            source_basis.extend(dimension.basis.source_basis.iter().copied());
        }
        if let LearningParticipation::Active {
            user_turn_source_id,
            ..
        } = &draft.learning_participation
        {
            source_basis.push(*user_turn_source_id);
        }
        source_basis.sort_unstable();
        source_basis.dedup();
        let observed_at = SystemClock
            .now()
            .map_err(|error| Error::with_source("cannot timestamp Materiality Review", error))?;
        let candidate = CandidateDraft {
            project_id: draft.project_id,
            kind: CandidateKind::MaterialityReview,
            collection_mode: CandidateCollectionMode::ExplicitUserDirected,
            origin: CandidateOrigin {
                actor: Principal {
                    kind: PrincipalKind::Agent,
                    identity: "codex".to_owned(),
                },
                subsystem: "inquiry".to_owned(),
                session: Some(draft.session.clone()),
                provenance_summary: "typed pre-work Materiality Review".to_owned(),
            },
            collection_scope: CandidateCollectionScope {
                project_id: draft.project_id,
                session: Some(draft.session),
                source_operation: Some(draft.source_operation),
                candidate_kind: CandidateKind::MaterialityReview,
            },
            observation_basis: CandidateObservationBasis {
                source_basis,
                repository_snapshot: Some(baseline.repository_snapshot.to_string()),
                analysis_snapshot: Some(baseline.identity.to_string()),
                execution: None,
                host_turn: None,
                other: Some("pre-work work-authority classification".to_owned()),
            },
            observed_at,
            retention: CandidateRetention {
                retained_until: None,
                basis: "retain through bounded work and Checkpoint validation".to_owned(),
            },
            content: CandidateContent {
                bounded_summary: draft.rationale.clone(),
                question: None,
                engineering_choice_discovery: None,
                materiality_review: Some(MaterialityReview {
                    goal_context_id: draft.goal_context_id,
                    baseline_analysis_snapshot_id: baseline.identity,
                    engineering_choice_discovery_candidate_id: discovery_candidate.id,
                    first_review_analysis_snapshot_id: current.identity,
                    current_review_analysis_snapshot_id: current.identity,
                    first_review_preceded_meaningful_mutation: false,
                    rationale: draft.rationale,
                    behavioral_context_basis: draft.behavioral_context_basis,
                    learning_participation: draft.learning_participation,
                    dimensions: draft.dimensions,
                    executable_work_scope: None,
                    pending_pre_write_reassessment: None,
                    late_work_authority_revisions: Vec::new(),
                    learning_value_revisions: Vec::new(),
                }),
                learning_deliberation: None,
            },
        };
        let stored = CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.submit_materiality_review(
                    candidate,
                    &canonical,
                    &baseline,
                    &current,
                    &discovery_candidate,
                )
            })
            .map_err(|error| {
                Error::with_source(format!("Materiality Review failed: {error}"), error)
            })?;
        let SubmissionOutcome::Stored(record) = stored else {
            return Err(Error::new(
                "typed Materiality Review was unexpectedly disabled",
            ));
        };
        Ok(MaterialityReviewOutcome {
            review_candidate_id: record.id,
            review_revision: record.revision,
            goal_context_id: draft.goal_context_id,
            baseline_analysis_snapshot_id: baseline.identity,
            review_analysis_snapshot_id: current.identity,
        })
    }

    pub fn revise_materiality_review(
        &self,
        draft: MaterialityReviewRevisionDraft,
    ) -> Result<MaterialityReviewOutcome, Error> {
        let existing = CandidateStore::open(self.layout.candidate_store())
            .and_then(|store| store.get(draft.project_id, draft.review_candidate_id))
            .map_err(|error| Error::with_source("Materiality Review lookup failed", error))?;
        let review = existing
            .content
            .as_ref()
            .and_then(|content| content.materiality_review.as_ref())
            .ok_or_else(|| Error::new("Materiality Review content is unavailable"))?;
        let discovery_candidate = CandidateStore::open(self.layout.candidate_store())
            .and_then(|store| {
                store.get(
                    draft.project_id,
                    review.engineering_choice_discovery_candidate_id,
                )
            })
            .map_err(|error| {
                Error::with_source("Engineering Choice Discovery lookup failed", error)
            })?;
        let baseline = self
            .load_repository_change_basis(draft.project_id, review.baseline_analysis_snapshot_id)?;
        let excluded_paths = change_basis_excluded_paths(&baseline);
        let current = self.analyze_repository_change_basis(
            draft.project_id,
            excluded_paths,
            "revised Materiality Review analysis produced no snapshot",
        )?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        let canonical = self.canonical_basis(draft.project_id)?;
        let record = CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.revise_materiality_review(
                    draft.project_id,
                    draft.review_candidate_id,
                    &canonical,
                    &baseline,
                    &current,
                    &discovery_candidate,
                    volicord_inquiry::MaterialityReviewRevision {
                        rationale: draft.rationale,
                        learning_participation: draft.learning_participation,
                        dimensions: draft.dimensions,
                        learning_value_revision_bases: draft.learning_value_revision_bases,
                    },
                )
            })
            .map_err(|error| {
                Error::with_source(
                    format!("Materiality Review revision failed: {error}"),
                    error,
                )
            })?;
        let review = record
            .content
            .as_ref()
            .and_then(|content| content.materiality_review.as_ref())
            .ok_or_else(|| Error::new("revised Materiality Review content is unavailable"))?;
        Ok(MaterialityReviewOutcome {
            review_candidate_id: record.id,
            review_revision: record.revision,
            goal_context_id: review.goal_context_id,
            baseline_analysis_snapshot_id: review.baseline_analysis_snapshot_id,
            review_analysis_snapshot_id: review.current_review_analysis_snapshot_id,
        })
    }

    pub fn bind_executable_work_scope(
        &self,
        project_id: ProjectId,
        goal_context_id: ContextItemId,
        baseline_analysis_snapshot_id: AnalysisSnapshotId,
        review_candidate_id: CandidateId,
        scope: ApplicabilityScope,
        coupled_artifact_review: CoupledArtifactReview,
    ) -> Result<MaterialityReviewOutcome, Error> {
        self.initialize_runtime()?;
        let existing = CandidateStore::open(self.layout.candidate_store())
            .and_then(|store| store.get(project_id, review_candidate_id))
            .map_err(|error| Error::with_source("Materiality Review lookup failed", error))?;
        let existing_review = existing
            .content
            .as_ref()
            .and_then(|content| content.materiality_review.as_ref())
            .ok_or_else(|| Error::new("Materiality Review content is unavailable"))?;
        if existing_review.goal_context_id != goal_context_id
            || existing_review.baseline_analysis_snapshot_id != baseline_analysis_snapshot_id
        {
            return Err(Error::new(
                "executable work scope Goal or baseline basis does not match",
            ));
        }
        let baseline =
            self.load_repository_change_basis(project_id, baseline_analysis_snapshot_id)?;
        let excluded_paths = change_basis_excluded_paths(&baseline);
        // The Review already published a fresh, Source-bound Analysis Snapshot.
        // A scope inspection immediately after Review needs a new publication only
        // when the repository observation or Git worktree state has changed.
        let reviewed = self.load_repository_change_basis(
            project_id,
            existing_review.current_review_analysis_snapshot_id,
        );
        let current = if let Ok(reviewed) = reviewed {
            let canonical = self.canonical_basis(project_id)?;
            let same_repository = self
                .observe_projection_repository(
                    &canonical,
                    reviewed.repository_source.identity(),
                    &reviewed.inventory.entries,
                )
                .is_ok_and(|observation| observation.identity == reviewed.repository_snapshot);
            let same_worktree = self
                .open_canonical()
                .and_then(|store| {
                    store.get_local_binding(project_id).map_err(|error| {
                        Error::with_source("repository binding is unavailable", error)
                    })
                })
                .and_then(|binding| {
                    let root = RepositoryRoot::open(&binding.absolute_path).map_err(|error| {
                        Error::with_source("bound repository is unavailable", error)
                    })?;
                    self.observe_repository_worktree(&root)
                })
                .is_ok_and(|observation| {
                    observation.is_available() && observation == reviewed.repository_worktree
                });
            if same_repository && same_worktree {
                reviewed
            } else {
                self.analyze_repository_change_basis(
                    project_id,
                    excluded_paths,
                    "executable-scope analysis produced no usable snapshot",
                )?
            }
        } else {
            self.analyze_repository_change_basis(
                project_id,
                excluded_paths,
                "executable-scope analysis produced no usable snapshot",
            )?
        };
        let _mutation = self.layout.acquire_mutation_lock()?;
        let canonical = self.canonical_basis(project_id)?;
        let record = CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.bind_executable_work_scope(
                    review_candidate_id,
                    &baseline,
                    &current,
                    scope,
                    coupled_artifact_review,
                    &canonical,
                )
            })
            .map_err(|error| Error::with_source("Executable work scope binding failed", error))?;
        let review = record
            .content
            .as_ref()
            .and_then(|content| content.materiality_review.as_ref())
            .ok_or_else(|| Error::new("Materiality Review content is unavailable"))?;
        Ok(MaterialityReviewOutcome {
            review_candidate_id: record.id,
            review_revision: record.revision,
            goal_context_id: review.goal_context_id,
            baseline_analysis_snapshot_id: review.baseline_analysis_snapshot_id,
            review_analysis_snapshot_id: current.identity,
        })
    }

    pub fn begin_learning_deliberation(
        &self,
        draft: LearningDeliberationDraft,
    ) -> Result<LearningDeliberationOutcome, Error> {
        self.initialize_runtime()?;
        let canonical = self.canonical_basis(draft.project_id)?;
        let candidates = self.candidate_basis(draft.project_id)?;
        let review_candidate = candidates
            .candidates
            .iter()
            .find(|candidate| candidate.id == draft.review_candidate_id)
            .cloned()
            .ok_or_else(|| Error::new("Learning Deliberation Materiality Review was not found"))?;
        let review = review_candidate
            .content
            .as_ref()
            .and_then(|content| content.materiality_review.as_ref())
            .ok_or_else(|| Error::new("Learning Deliberation Materiality Review is unavailable"))?;
        if let Some(existing) = candidates.candidates.iter().find(|candidate| {
            candidate.kind == CandidateKind::LearningDeliberation
                && matches!(
                    candidate.disposition,
                    CandidateDisposition::PendingOrRetained
                )
                && candidate.content.as_ref().is_some_and(|content| {
                    content
                        .learning_deliberation
                        .as_ref()
                        .is_some_and(|deliberation| {
                            deliberation.materiality_review_candidate_id == review_candidate.id
                                && deliberation.dimension_id == draft.dimension_id
                        })
                })
        }) {
            return learning_deliberation_outcome(existing);
        }
        let discovery_candidate = candidates
            .candidates
            .iter()
            .find(|candidate| candidate.id == review.engineering_choice_discovery_candidate_id)
            .cloned()
            .ok_or_else(|| Error::new("Learning Deliberation discovery basis was not found"))?;
        let discovery = discovery_candidate
            .content
            .as_ref()
            .and_then(|content| content.engineering_choice_discovery.as_ref())
            .ok_or_else(|| Error::new("Learning Deliberation discovery content is unavailable"))?;
        let dimension = review
            .dimensions
            .iter()
            .find(|dimension| dimension.dimension_id == draft.dimension_id)
            .ok_or_else(|| Error::new("Learning Deliberation dimension was not found"))?;
        if !matches!(
            dimension.disposition,
            MaterialityDisposition::AgentOwnedImplementationChoice
                | MaterialityDisposition::DelegatedImplementationChoice
        ) {
            return Err(Error::new(
                "Learning Deliberation applies only to an agent-owned choice",
            ));
        }
        let choices = discovery
            .choices
            .iter()
            .filter(|choice| dimension.discovered_choice_ids.contains(&choice.choice_id))
            .cloned()
            .collect::<Vec<_>>();
        let mut source_basis = dimension.basis.source_basis.clone();
        for choice in &choices {
            source_basis.extend(choice.source_basis.iter().copied());
        }
        if let LearningParticipation::Active {
            user_turn_source_id,
            ..
        } = review.learning_participation
        {
            source_basis.push(user_turn_source_id);
        }
        source_basis.sort_unstable();
        source_basis.dedup();
        let observed_at = SystemClock
            .now()
            .map_err(|error| Error::with_source("cannot timestamp Learning Deliberation", error))?;
        let candidate = CandidateDraft {
            project_id: draft.project_id,
            kind: CandidateKind::LearningDeliberation,
            collection_mode: CandidateCollectionMode::ExplicitUserDirected,
            origin: CandidateOrigin {
                actor: Principal {
                    kind: PrincipalKind::Agent,
                    identity: "codex".to_owned(),
                },
                subsystem: "inquiry".to_owned(),
                session: Some(draft.session.clone()),
                provenance_summary: "typed pre-work Learning Deliberation".to_owned(),
            },
            collection_scope: CandidateCollectionScope {
                project_id: draft.project_id,
                session: Some(draft.session),
                source_operation: Some(draft.source_operation),
                candidate_kind: CandidateKind::LearningDeliberation,
            },
            observation_basis: CandidateObservationBasis {
                source_basis,
                repository_snapshot: None,
                analysis_snapshot: Some(review.baseline_analysis_snapshot_id.to_string()),
                execution: None,
                host_turn: None,
                other: Some("explicit learning participation before affected work".into()),
            },
            observed_at,
            retention: CandidateRetention {
                retained_until: None,
                basis: "retain through bounded work and learning-aware Checkpoint validation"
                    .into(),
            },
            content: CandidateContent {
                bounded_summary: draft.problem.clone(),
                question: None,
                engineering_choice_discovery: None,
                materiality_review: None,
                learning_deliberation: Some(LearningDeliberation {
                    goal_context_id: review.goal_context_id,
                    baseline_analysis_snapshot_id: review.baseline_analysis_snapshot_id,
                    engineering_choice_discovery_candidate_id: discovery_candidate.id,
                    materiality_review_candidate_id: review_candidate.id,
                    dimension_id: draft.dimension_id,
                    discovered_choice_ids: dimension.discovered_choice_ids.clone(),
                    affected_scope: dimension.affected_scope.clone(),
                    problem: draft.problem,
                    established_facts: draft.established_facts,
                    choices,
                    rounds: Vec::new(),
                    state: LearningDeliberationState::AwaitingInitialResponse,
                }),
            },
        };
        let _mutation = self.layout.acquire_mutation_lock()?;
        let stored = CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.submit_learning_deliberation(
                    candidate,
                    &canonical,
                    &discovery_candidate,
                    &review_candidate,
                )
            })
            .map_err(|error| Error::with_source("Learning Deliberation failed", error))?;
        let SubmissionOutcome::Stored(record) = stored else {
            return Err(Error::new(
                "typed Learning Deliberation was unexpectedly disabled",
            ));
        };
        learning_deliberation_outcome(&record)
    }

    /// Returns one bounded Candidate record for a directly coupled adapter.
    /// Domain validation and lifecycle transitions remain owned by Inquiry;
    /// adapters use this read only to construct self-guiding representations.
    pub fn inspect_workflow_candidate(
        &self,
        project_id: ProjectId,
        candidate_id: CandidateId,
    ) -> Result<CandidateRecord, Error> {
        CandidateStore::open(self.layout.candidate_store())
            .and_then(|store| store.get(project_id, candidate_id))
            .map_err(|error| Error::with_source("Workflow Candidate lookup failed", error))
    }

    pub fn record_learning_response(
        &self,
        draft: LearningResponseDraft,
    ) -> Result<LearningDeliberationOutcome, Error> {
        self.record_learning_response_with_origin(draft, Default::default())
    }

    pub fn record_learning_response_with_origin(
        &self,
        draft: LearningResponseDraft,
        origin: volicord_context::CurrentHostResponseOrigin,
    ) -> Result<LearningDeliberationOutcome, Error> {
        let source = self.create_user_source(
            draft.project_id,
            draft.host,
            draft.session,
            draft.user_turn,
            origin,
        )?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        let canonical = self.canonical_basis(draft.project_id)?;
        let record = CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.record_learning_response(
                    draft.project_id,
                    draft.deliberation_candidate_id,
                    &canonical,
                    source.id,
                    draft.response,
                    draft.user_rationale,
                )
            })
            .map_err(|error| Error::with_source("Learning response failed", error))?;
        learning_deliberation_outcome(&record)
    }

    pub fn provide_learning_feedback(
        &self,
        draft: LearningFeedbackDraft,
    ) -> Result<LearningDeliberationOutcome, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let record = CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.provide_learning_feedback(
                    draft.project_id,
                    draft.deliberation_candidate_id,
                    draft.feedback,
                    draft.recommendation,
                )
            })
            .map_err(|error| Error::with_source("Learning feedback failed", error))?;
        learning_deliberation_outcome(&record)
    }

    pub fn complete_learning_deliberation(
        &self,
        project_id: ProjectId,
        deliberation_candidate_id: CandidateId,
    ) -> Result<LearningDeliberationOutcome, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let record = CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.complete_learning_deliberation(project_id, deliberation_candidate_id)
            })
            .map_err(|error| Error::with_source("Learning completion failed", error))?;
        learning_deliberation_outcome(&record)
    }

    pub fn reconsider_learning_deliberation(
        &self,
        draft: LearningReconsiderationDraft,
    ) -> Result<LearningDeliberationOutcome, Error> {
        let source = self.create_user_source(
            draft.project_id,
            draft.host,
            draft.session,
            draft.user_turn,
            Default::default(),
        )?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        let canonical = self.canonical_basis(draft.project_id)?;
        let record = CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.reconsider_learning_deliberation(
                    draft.project_id,
                    draft.deliberation_candidate_id,
                    &canonical,
                    source.id,
                    draft.rationale,
                )
            })
            .map_err(|error| Error::with_source("Learning reconsideration failed", error))?;
        learning_deliberation_outcome(&record)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn work_readiness(
        &self,
        project_id: ProjectId,
        goal_context_id: ContextItemId,
        baseline_analysis_snapshot_id: AnalysisSnapshotId,
        review_candidate_id: CandidateId,
        paths: Vec<String>,
        components: Vec<String>,
        work_contexts: Vec<String>,
        met_revisit_triggers: Vec<String>,
    ) -> Result<WorkAuthorityResult, Error> {
        let canonical = self.canonical_basis(project_id)?;
        let candidate = CandidateStore::open(self.layout.candidate_store())
            .and_then(|store| store.get(project_id, review_candidate_id))
            .map_err(|error| Error::with_source("Materiality Review lookup failed", error))?;
        let discovery_candidate_id = candidate
            .content
            .as_ref()
            .and_then(|content| content.materiality_review.as_ref())
            .map(|review| review.engineering_choice_discovery_candidate_id)
            .ok_or_else(|| Error::new("Materiality Review content is unavailable"))?;
        let discovery_candidate = CandidateStore::open(self.layout.candidate_store())
            .and_then(|store| store.get(project_id, discovery_candidate_id))
            .map_err(|error| {
                Error::with_source("Engineering Choice Discovery lookup failed", error)
            })?;
        let candidate_basis = self.candidate_basis(project_id)?;
        let current_assumptions = canonical
            .context_items
            .iter()
            .filter(|item| item.role == ContextItemRole::Assumption)
            .map(|item| item.statement.clone())
            .collect();
        Ok(evaluate_work_authority(
            &canonical,
            WorkAuthorityCandidateBasis {
                review: Some(&candidate),
                discovery: Some(&discovery_candidate),
                learning_deliberations: &candidate_basis.candidates,
            },
            project_id,
            goal_context_id,
            baseline_analysis_snapshot_id,
            &ApplicabilityQuery {
                project_id,
                paths,
                components,
                work_contexts,
                current_assumptions,
                met_revisit_triggers,
            },
        ))
    }

    pub fn workflow_project_not_found() -> WorkflowDirective {
        WorkflowDirective {
            stage: WorkflowStage::ProjectInitialization,
            disposition: WorkflowDisposition::ProjectNotFound,
            required_next_action: Some(workflow_action("project_initialize", None)),
            blocks_ordinary_work: true,
            reason: "no Project is bound to this repository; initialize it explicitly".into(),
            satisfied_basis_identities: Vec::new(),
            unresolved_requirements: vec![workflow_requirement(
                None,
                "an explicitly initialized and bound Project is required",
                Vec::new(),
            )],
        }
    }

    pub fn workflow_project_found(project_id: ProjectId) -> WorkflowDirective {
        WorkflowDirective {
            stage: WorkflowStage::Recall,
            disposition: WorkflowDisposition::RecallRequired,
            required_next_action: Some(workflow_action("recall", None)),
            blocks_ordinary_work: true,
            reason: "the existing Project was resolved; recover its current context before repository work"
                .into(),
            satisfied_basis_identities: vec![workflow_basis("project", project_id.to_string())],
            unresolved_requirements: vec![workflow_requirement(
                None,
                "bounded read-only Recall has not completed in this host session",
                Vec::new(),
            )],
        }
    }

    pub fn workflow_after_initialization(project_id: ProjectId) -> WorkflowDirective {
        WorkflowDirective {
            stage: WorkflowStage::Goal,
            disposition: WorkflowDisposition::GoalRequired,
            required_next_action: Some(workflow_action("context_record", None)),
            blocks_ordinary_work: true,
            reason: "the new Project requires the exact current-host user Goal".into(),
            satisfied_basis_identities: vec![workflow_basis("project", project_id.to_string())],
            unresolved_requirements: vec![workflow_requirement(
                None,
                "record one verbatim Goal Context from the current user turn",
                Vec::new(),
            )],
        }
    }

    pub fn workflow_after_goal(
        project_id: ProjectId,
        goal_context_id: ContextItemId,
    ) -> WorkflowDirective {
        baseline_required(project_id, goal_context_id)
    }

    pub fn workflow_after_checkpoint(
        project_id: ProjectId,
        checkpoint_id: CheckpointId,
        goal_context_id: ContextItemId,
        baseline_analysis_snapshot_id: AnalysisSnapshotId,
    ) -> WorkflowDirective {
        WorkflowDirective {
            stage: WorkflowStage::Checkpoint,
            disposition: WorkflowDisposition::CheckpointRecorded,
            required_next_action: None,
            blocks_ordinary_work: false,
            reason: "the grounded Checkpoint was recorded from resolved work authority".into(),
            satisfied_basis_identities: vec![
                workflow_basis("project", project_id.to_string()),
                workflow_basis("goal_context", goal_context_id.to_string()),
                workflow_basis(
                    "baseline_analysis_snapshot",
                    baseline_analysis_snapshot_id.to_string(),
                ),
                workflow_basis("checkpoint", checkpoint_id.to_string()),
            ],
            unresolved_requirements: Vec::new(),
        }
    }

    pub fn workflow_after_recall(&self, project_id: ProjectId) -> Result<WorkflowDirective, Error> {
        let canonical = self.canonical_basis(project_id)?;
        let Some(goal_context_id) = current_goal_id(&canonical) else {
            return Ok(Self::workflow_after_initialization(project_id));
        };
        Ok(baseline_required(project_id, goal_context_id))
    }

    pub fn workflow_after_analysis(
        &self,
        project_id: ProjectId,
        baseline_analysis_snapshot_id: AnalysisSnapshotId,
    ) -> Result<WorkflowDirective, Error> {
        let canonical = self.canonical_basis(project_id)?;
        let Some(goal_context_id) = current_goal_id(&canonical) else {
            return Ok(Self::workflow_after_initialization(project_id));
        };
        self.workflow_for_work_basis(
            project_id,
            goal_context_id,
            baseline_analysis_snapshot_id,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )
    }

    pub fn workflow_after_work_observation(
        &self,
        project_id: ProjectId,
        goal_context_id: ContextItemId,
        observation_id: AnalysisSnapshotId,
    ) -> Result<WorkflowDirective, Error> {
        self.workflow_from_retained_baseline(project_id, goal_context_id, Some(observation_id))
    }

    pub fn workflow_after_work_continuation(
        &self,
        project_id: ProjectId,
        goal_context_id: ContextItemId,
    ) -> Result<WorkflowDirective, Error> {
        self.workflow_from_retained_baseline(project_id, goal_context_id, None)
    }

    fn workflow_from_retained_baseline(
        &self,
        project_id: ProjectId,
        goal_context_id: ContextItemId,
        observation_id: Option<AnalysisSnapshotId>,
    ) -> Result<WorkflowDirective, Error> {
        let candidates = self.candidate_basis(project_id)?;
        let baselines = candidates
            .candidates
            .iter()
            .filter(|candidate| {
                candidate.kind == CandidateKind::MaterialityReview
                    && candidate.disposition == CandidateDisposition::PendingOrRetained
            })
            .filter_map(|candidate| candidate.content.as_ref()?.materiality_review.as_ref())
            .filter(|review| {
                review.goal_context_id == goal_context_id
                    && review.first_review_preceded_meaningful_mutation
            })
            .map(|review| review.baseline_analysis_snapshot_id)
            .collect::<BTreeSet<_>>();
        if baselines.len() > 1 {
            let mut workflow = baseline_required(project_id, goal_context_id);
            workflow.required_next_action = Some(workflow_action("candidate_inspect", None));
            workflow.reason = "multiple retained pre-work baselines exist for this Work; inspect the exact Review for the intended work scope before proceeding".into();
            workflow.unresolved_requirements = vec![workflow_requirement(
                None,
                "select the existing Review and use its exact Goal and baseline",
                baselines
                    .into_iter()
                    .map(|id| workflow_basis("retained_pre_work_baseline", id.to_string()))
                    .collect(),
            )];
            return Ok(workflow);
        }
        let Some(baseline_analysis_snapshot_id) = baselines.first().copied().or(observation_id)
        else {
            return Ok(baseline_required(project_id, goal_context_id));
        };
        let scope = checkpoint_review_candidate(
            &candidates.candidates,
            goal_context_id,
            baseline_analysis_snapshot_id,
        )
        .and_then(|candidate| candidate.content.as_ref()?.materiality_review.as_ref())
        .filter(|review| {
            review.goal_context_id == goal_context_id
                && review.baseline_analysis_snapshot_id == baseline_analysis_snapshot_id
        })
        .and_then(|review| review.executable_work_scope.as_ref())
        .map(|binding| binding.scope.clone())
        .unwrap_or_default();
        self.workflow_for_work_basis(
            project_id,
            goal_context_id,
            baseline_analysis_snapshot_id,
            scope.paths,
            scope.components,
            scope.work_contexts,
            Vec::new(),
        )
    }

    pub fn workflow_for_review_candidate(
        &self,
        project_id: ProjectId,
        review_candidate_id: CandidateId,
    ) -> Result<WorkflowDirective, Error> {
        let review = CandidateStore::open(self.layout.candidate_store())
            .and_then(|store| store.get(project_id, review_candidate_id))
            .map_err(|error| Error::with_source("Materiality Review lookup failed", error))?;
        let review = review
            .content
            .as_ref()
            .and_then(|content| content.materiality_review.as_ref())
            .ok_or_else(|| Error::new("Materiality Review content is unavailable"))?;
        self.workflow_for_work_basis(
            project_id,
            review.goal_context_id,
            review.baseline_analysis_snapshot_id,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        )
    }

    pub fn workflow_for_question_candidate(
        &self,
        project_id: ProjectId,
        question_candidate_id: CandidateId,
    ) -> Result<WorkflowDirective, Error> {
        let candidates = self.candidate_basis(project_id)?;
        let question_candidate = candidates
            .candidates
            .iter()
            .find(|candidate| candidate.id == question_candidate_id)
            .ok_or_else(|| Error::new("Question Candidate was not found"))?;
        let question = question_candidate
            .content
            .as_ref()
            .and_then(|content| content.question.as_ref())
            .ok_or_else(|| Error::new("Question Candidate content is unavailable"))?;
        let dimension_ids = question
            .affected_scope
            .iter()
            .filter_map(|scope| scope.strip_prefix("work-authority:"))
            .collect::<BTreeSet<_>>();
        let review_candidate = candidates
            .candidates
            .iter()
            .filter(|candidate| candidate.kind == CandidateKind::MaterialityReview)
            .filter(|candidate| {
                candidate
                    .content
                    .as_ref()
                    .and_then(|content| content.materiality_review.as_ref())
                    .is_some_and(|review| {
                        review.dimensions.iter().any(|dimension| {
                            dimension_ids.contains(dimension.dimension_id.as_str())
                        })
                    })
            })
            .max_by_key(|candidate| (candidate.created_at, candidate.id))
            .ok_or_else(|| Error::new("Question Candidate has no Materiality Review basis"))?;
        self.workflow_for_review_candidate(project_id, review_candidate.id)
    }

    pub fn workflow_for_question(
        &self,
        project_id: ProjectId,
        question_id: volicord_context::QuestionId,
        frontier_presented: bool,
    ) -> Result<WorkflowDirective, Error> {
        let candidates = self.candidate_basis(project_id)?;
        let candidate = candidates
            .candidates
            .iter()
            .find(|candidate| candidate.promotion_target == Some(question_id))
            .ok_or_else(|| Error::new("Question has no review-derived Candidate basis"))?;
        let mut directive = self.workflow_for_question_candidate(project_id, candidate.id)?;
        if frontier_presented
            && directive.stage == WorkflowStage::Inquiry
            && directive.disposition == WorkflowDisposition::UserResponseRequired
        {
            directive.stage = WorkflowStage::Decision;
            directive.required_next_action = Some(workflow_action("decision_record", None));
            directive.reason =
                "the current Question revision is presented; obtain the explicit current-host user response"
                    .into();
        }
        Ok(directive)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn workflow_for_work_basis(
        &self,
        project_id: ProjectId,
        goal_context_id: ContextItemId,
        baseline_analysis_snapshot_id: AnalysisSnapshotId,
        paths: Vec<String>,
        components: Vec<String>,
        work_contexts: Vec<String>,
        met_revisit_triggers: Vec<String>,
    ) -> Result<WorkflowDirective, Error> {
        let canonical = self.canonical_basis(project_id)?;
        let candidates = self.candidate_basis(project_id)?;
        let latest_discovery = candidates
            .candidates
            .iter()
            .filter(|candidate| {
                candidate.kind == CandidateKind::EngineeringChoiceDiscovery
                    && matches!(
                        candidate.disposition,
                        CandidateDisposition::PendingOrRetained
                    )
                    && candidate
                        .content
                        .as_ref()
                        .and_then(|content| content.engineering_choice_discovery.as_ref())
                        .is_some_and(|discovery| {
                            discovery.goal_context_id == goal_context_id
                                && discovery.baseline_analysis_snapshot_id
                                    == baseline_analysis_snapshot_id
                        })
            })
            .max_by_key(|candidate| (candidate.created_at, candidate.id));
        let Some(latest_discovery) = latest_discovery else {
            return Ok(WorkflowDirective {
                stage: WorkflowStage::EngineeringChoiceDiscovery,
                disposition: WorkflowDisposition::EngineeringChoiceDiscoveryRequired,
                required_next_action: Some(workflow_action(
                    "engineering_choice_discovery",
                    Some("draft"),
                )),
                blocks_ordinary_work: true,
                reason: "discover meaningful engineering forks before classifying their authority"
                    .into(),
                satisfied_basis_identities: vec![
                    workflow_basis("project", project_id.to_string()),
                    workflow_basis("goal_context", goal_context_id.to_string()),
                    workflow_basis(
                        "baseline_analysis_snapshot",
                        baseline_analysis_snapshot_id.to_string(),
                    ),
                ],
                unresolved_requirements: vec![workflow_requirement(
                    None,
                    "a typed Engineering Choice Discovery Candidate is required",
                    Vec::new(),
                )],
            });
        };
        // Discovery advances the semantic frontier. A retained review of an older
        // discovery cannot replace it, including while pre-write reassessment is pending.
        let review_candidate = candidates
            .candidates
            .iter()
            .filter(|candidate| {
                candidate.kind == CandidateKind::MaterialityReview
                    && matches!(
                        candidate.disposition,
                        CandidateDisposition::PendingOrRetained
                    )
                    && candidate
                        .content
                        .as_ref()
                        .and_then(|content| content.materiality_review.as_ref())
                        .is_some_and(|review| {
                            review.goal_context_id == goal_context_id
                                && review.baseline_analysis_snapshot_id
                                    == baseline_analysis_snapshot_id
                                && review.engineering_choice_discovery_candidate_id
                                    == latest_discovery.id
                        })
            })
            .max_by_key(|candidate| (candidate.created_at, candidate.id));
        let current_assumptions = canonical
            .context_items
            .iter()
            .filter(|item| item.role == ContextItemRole::Assumption)
            .map(|item| item.statement.clone())
            .collect();
        let authority = evaluate_work_authority(
            &canonical,
            WorkAuthorityCandidateBasis {
                review: review_candidate,
                discovery: Some(latest_discovery),
                learning_deliberations: &candidates.candidates,
            },
            project_id,
            goal_context_id,
            baseline_analysis_snapshot_id,
            &ApplicabilityQuery {
                project_id,
                paths,
                components,
                work_contexts,
                current_assumptions,
                met_revisit_triggers,
            },
        );
        Ok(workflow_from_authority(&canonical, &candidates, authority))
    }

    pub fn attach_candidate_repository_research(
        &self,
        project_id: ProjectId,
        candidate_id: CandidateId,
        draft: CandidateRepositoryResearchDraft,
    ) -> Result<CandidateRecord, Error> {
        let canonical = self.canonical_basis(project_id)?;
        let analysis = self.load_analyses(project_id)?.pop().ok_or_else(|| {
            Error::new("Candidate repository research requires a current Analysis Snapshot")
        })?;
        let basis = RepositoryResearchBasis {
            repository_snapshot: analysis.repository_snapshot.to_string(),
            analysis_snapshot: Some(analysis.identity.to_string()),
            capability: draft.capability,
            coverage: draft.coverage,
            freshness: draft.freshness,
            source_basis: draft.source_basis,
            sufficient: draft.sufficient,
            limits: draft.limits,
        };
        let _mutation = self.layout.acquire_mutation_lock()?;
        CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.attach_repository_research(
                    project_id,
                    candidate_id,
                    &canonical,
                    &analysis,
                    basis,
                )
            })
            .map_err(|error| Error::with_source("Candidate research attachment failed", error))
    }

    pub fn mark_candidate_ready_to_ask(
        &self,
        project_id: ProjectId,
        candidate_id: CandidateId,
    ) -> Result<CandidateRecord, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let _ = self.canonical_basis(project_id)?;
        CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.set_research_state(
                    project_id,
                    candidate_id,
                    volicord_context::QuestionResearchState::ReadyToAsk,
                )
            })
            .map_err(|error| Error::with_source("Candidate research transition failed", error))
    }

    pub fn promote_question_candidate(
        &self,
        project_id: ProjectId,
        candidate_id: CandidateId,
    ) -> Result<PromotionResult, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        if self
            .candidate_basis(project_id)?
            .withheld_for_canonical_forgetting
            .contains(&candidate_id)
        {
            return Err(Error::new(
                "Question Candidate promotion is blocked while related canonical forgetting requires repair",
            ));
        }
        let mut canonical = self.open_canonical()?;
        let basis = canonical
            .read_canonical_basis(
                project_id,
                CanonicalReadOptions {
                    include_checkpoint_history: true,
                },
            )
            .map_err(|error| Error::with_source("canonical inspection failed", error))?;
        CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| {
                store.promote_question(&mut canonical, &basis, project_id, candidate_id)
            })
            .map_err(|error| Error::with_source("Question Candidate promotion failed", error))
    }

    pub fn dismiss_candidate(
        &self,
        project_id: ProjectId,
        candidate_id: CandidateId,
        reason: impl Into<String>,
    ) -> Result<CandidateRecord, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let _ = self.canonical_basis(project_id)?;
        CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| store.dismiss(project_id, candidate_id, reason))
            .map_err(|error| Error::with_source("Candidate dismissal failed", error))
    }

    pub fn delete_candidate(
        &self,
        project_id: ProjectId,
        candidate_id: CandidateId,
        basis: impl Into<String>,
    ) -> Result<CandidateRecord, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let _ = self.canonical_basis(project_id)?;
        CandidateStore::open(self.layout.candidate_store())
            .and_then(|mut store| store.delete_candidate(project_id, candidate_id, basis))
            .map_err(|error| Error::with_source("Candidate deletion failed", error))
    }

    pub fn privacy_status(&self, project_id: ProjectId) -> Result<ProjectPrivacyInspection, Error> {
        let invalidations = self.incomplete_committed_invalidations(project_id)?;
        PrivacyStore::open(self.layout.privacy_store())
            .and_then(|store| store.inspect_project_with_invalidations(project_id, &invalidations))
            .map(|mut inspection| {
                // Generic Project inspection does not grant Work Source body access.
                // The exact scoped reader revalidates these copies independently.
                for record in &mut inspection.managed_derived {
                    if record.kind == volicord_privacy::ManagedDerivedKind::SourceObservation {
                        record.content = None;
                    }
                }
                inspection
            })
            .map_err(|error| Error::with_source("privacy inspection failed", error))
    }

    pub fn enable_provider(
        &self,
        policy: ProviderOptInPolicy,
        intent: ProviderIntentProvenance,
    ) -> Result<ProviderOptInEvent, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let canonical = self.canonical_basis(policy.project_id)?;
        let mut privacy = PrivacyStore::open(self.layout.privacy_store())
            .map_err(|error| Error::with_source("cannot open privacy store", error))?;
        privacy
            .enable(&canonical, policy, intent)
            .map_err(|error| Error::with_source("provider opt-in failed", error))
    }

    pub fn disable_provider(
        &self,
        project_id: ProjectId,
        intent: ProviderIntentProvenance,
    ) -> Result<ProviderOptInEvent, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let canonical = self.canonical_basis(project_id)?;
        let mut privacy = PrivacyStore::open(self.layout.privacy_store())
            .map_err(|error| Error::with_source("cannot open privacy store", error))?;
        privacy
            .disable(&canonical, project_id, intent)
            .map_err(|error| Error::with_source("provider disable failed", error))
    }

    pub fn revoke_provider(
        &self,
        project_id: ProjectId,
        intent: ProviderIntentProvenance,
    ) -> Result<ProviderOptInEvent, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let canonical = self.canonical_basis(project_id)?;
        let mut privacy = PrivacyStore::open(self.layout.privacy_store())
            .map_err(|error| Error::with_source("cannot open privacy store", error))?;
        privacy
            .revoke(&canonical, project_id, intent)
            .map_err(|error| Error::with_source("provider revoke failed", error))
    }

    pub fn prepare_guarded_provider_operation(
        &self,
        draft: BackgroundProviderOperationDraft,
    ) -> Result<GuardedProviderPreparationOutcome, Error> {
        self.initialize_runtime()?;
        if draft.source_paths.is_empty() {
            return Err(Error::new(
                "background provider operation requires at least one explicit source path",
            ));
        }
        if draft.source_paths.len() > BACKGROUND_SOURCE_COUNT_LIMIT {
            return Err(Error::new(format!(
                "background request exceeds the {BACKGROUND_SOURCE_COUNT_LIMIT} Source limit"
            )));
        }
        let unique_paths = draft.source_paths.iter().collect::<BTreeSet<_>>();
        if unique_paths.len() != draft.source_paths.len() {
            return Err(Error::new(
                "background provider source paths must not contain duplicates",
            ));
        }
        let canonical = self.canonical_basis(draft.project_id)?;
        let binding = self
            .open_canonical()?
            .get_local_binding(draft.project_id)
            .map_err(|error| {
                Error::with_source("Project has no usable repository binding", error)
            })?;
        let root = RepositoryRoot::open(&binding.absolute_path)
            .map_err(|error| Error::with_source("bound repository is unavailable", error))?;
        let analysis = self.load_analyses(draft.project_id)?.pop().ok_or_else(|| {
            Error::new("background semantic preparation requires a current local Analysis Snapshot")
        })?;
        let mut sources = Vec::with_capacity(draft.source_paths.len());
        let mut remaining = BACKGROUND_REQUEST_BYTE_LIMIT;
        for locator in &draft.source_paths {
            let source = background_source(&root, &analysis, locator, remaining)?;
            remaining -= source.body.len();
            sources.push(source);
        }

        let _mutation = self.layout.acquire_mutation_lock()?;
        let mut privacy = PrivacyStore::open(self.layout.privacy_store())
            .map_err(|error| Error::with_source("cannot open privacy store", error))?;
        let preparation = privacy
            .prepare_background_request(BackgroundSemanticRequest {
                project_id: draft.project_id,
                repository_snapshot: analysis.repository_snapshot,
                analysis_snapshot: analysis.identity,
                provider: draft.provider,
                model: draft.model,
                purpose: draft.purpose,
                requested_capability: draft.requested_capability,
                requested_source_scopes: draft.source_paths,
                sources,
            })
            .map_err(|error| {
                Error::with_source("background provider request preparation failed", error)
            })?;
        let authorized = match preparation {
            PreparationOutcome::Ready(value) => value,
            PreparationOutcome::Rejected(record) => {
                return Ok(GuardedProviderPreparationOutcome::Rejected(Box::new(
                    record,
                )))
            }
        };
        let provider_request = authorized.record().clone();
        let candidate = self.create_guarded_request_unlocked(GuardedEffectDraft {
            project_id: draft.project_id,
            exact_action: "transmit_source_for_background_semantic_processing".into(),
            target: format!(
                "provider:{}/model:{}",
                provider_request.provider, provider_request.model
            ),
            expected_effect: format!(
                "transmit {} privacy-filtered source file(s) for {} using provider request {}",
                provider_request
                    .manifest
                    .iter()
                    .filter(|entry| {
                        entry.scope_outcome == volicord_privacy::ScopeOutcome::Included
                    })
                    .count(),
                provider_request.purpose,
                provider_request.id
            ),
            risk: GuardedRisk {
                category: GuardedEffectCategory::PersonalDataOrSourceCodeExternalTransmission,
                concrete_consequence:
                    "the authorized, filtered source manifest may leave the local environment"
                        .into(),
            },
            scope: provider_guarded_scope(&provider_request),
            expires_at: draft.expires_at,
            requesting_provenance: draft.requesting_provenance,
        })?;
        if canonical.project.id != candidate.project_id {
            return Err(Error::new(
                "prepared provider request changed Project before Guarded creation",
            ));
        }
        Ok(GuardedProviderPreparationOutcome::Ready(Box::new(
            GuardedProviderPreparation {
                candidate,
                provider_request,
                authorized: Some(authorized),
            },
        )))
    }

    pub fn dispatch_guarded_provider(
        &self,
        preparation: &mut GuardedProviderPreparation,
        request_revision: u64,
        effect_fingerprint: &str,
        provider: &mut dyn BackgroundSemanticProvider,
    ) -> Result<GuardedOperationResult, Error> {
        use volicord_privacy::BackgroundDispatchStart;

        let mut expectation = DispatchExpectation::from(&preparation.candidate);
        expectation.effect_fingerprint = effect_fingerprint.to_owned();
        let request_identity = preparation.candidate.confirmation_request_identity;
        let (consumed, started) = {
            let _mutation = self.layout.acquire_mutation_lock()?;
            let request = self.guarded_request(request_identity)?;
            let canonical = self.canonical_basis(request.project_id)?;
            let mut privacy = PrivacyStore::open(self.layout.privacy_store())
                .map_err(|error| Error::with_source("cannot open privacy store", error))?;
            let mut guarded = GuardedStore::open(self.layout.guarded_store())?;
            let consumed = match guarded.begin_dispatch(
                request_identity,
                request_revision,
                &expectation,
                &canonical,
                now_micros()?,
            )? {
                GuardedDispatchStart::Rejected(record) => return Ok(record),
                GuardedDispatchStart::Consumed(consumed) => consumed,
            };
            let authorized = (consumed.effect().effect_fingerprint
                == preparation.candidate.effect_fingerprint)
                .then(|| preparation.authorized.take())
                .flatten();
            let result = authorized.map(|authorized| {
                let current = authorized.sources_available(&canonical);
                privacy.begin_background_dispatch(authorized, provider, current)
            });
            match result {
                Some(Ok(BackgroundDispatchStart::Started(started))) => (*consumed, started),
                Some(Ok(BackgroundDispatchStart::Rejected(record))) => {
                    return guarded.finish_dispatch(
                        *consumed,
                        provider_request_observation(&record),
                        now_micros()?,
                    )
                }
                Some(Err(error)) => {
                    return guarded.finish_dispatch(
                        *consumed,
                        provider_start_failure(error),
                        now_micros()?,
                    )
                }
                None => {
                    return guarded.finish_dispatch(
                        *consumed,
                        DispatchObservation::NotDispatched {
                            diagnostic: "no live provider authorization bound to this exact effect"
                                .into(),
                        },
                        now_micros()?,
                    )
                }
            }
        };
        let observation = started.invoke(provider);
        let completed_at = now_micros()?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        let project = consumed.effect().project_id;
        let authority_current = self
            .canonical_basis(project)
            .is_ok_and(|canonical| observation.sources_available(&canonical))
            && self.select_analysis(project).is_ok_and(|selected| {
                selected
                    .is_some_and(|(header, _)| header.identity == observation.analysis_snapshot())
            });
        let mut privacy = PrivacyStore::open(self.layout.privacy_store()).map_err(|error| {
            Error::with_source(
                "cannot reopen privacy store after provider invocation",
                error,
            )
        })?;
        let outcome = provider_completion_observation(
            privacy.complete_background_dispatch(observation, authority_current),
        );
        GuardedStore::open(self.layout.guarded_store())?.finish_dispatch(
            consumed,
            outcome,
            completed_at,
        )
    }

    pub fn dispatch_guarded_provider_with_configured_adapter(
        &self,
        preparation: &mut GuardedProviderPreparation,
        request_revision: u64,
        effect_fingerprint: &str,
    ) -> Result<GuardedOperationResult, Error> {
        let mut provider = CodexCliSemanticProvider::new(
            ProviderIdentity {
                provider: preparation.provider_request.provider.clone(),
                model: preparation.provider_request.model.clone(),
            },
            CodexCliProviderConfig::production(self.layout.artifacts_dir()),
        );
        self.dispatch_guarded_provider(
            preparation,
            request_revision,
            effect_fingerprint,
            &mut provider,
        )
    }

    pub fn guarded_operation(
        &self,
        operation: GuardedOperationId,
    ) -> Result<GuardedOperationResult, Error> {
        GuardedStore::open(self.layout.guarded_store())?.operation(operation)
    }

    pub fn inspect_guarded_provider_operation(
        &self,
        project_id: ProjectId,
        operation_id: GuardedOperationId,
        provider_request_id: ProviderRequestId,
    ) -> Result<GuardedProviderInspection, Error> {
        let operation = self.guarded_operation(operation_id)?;
        let request = GuardedStore::open(self.layout.guarded_store())?.request(
            operation.confirmation_request_identity,
            operation.request_revision,
        )?;
        if request.project_id != project_id {
            return Err(Error::new(
                "Guarded provider operation belongs to another Project",
            ));
        }
        let provider_request = PrivacyStore::open(self.layout.privacy_store())
            .and_then(|store| store.provider_request(project_id, provider_request_id))
            .map_err(|error| Error::with_source("provider request inspection failed", error))?;
        if !request
            .scope
            .contains(&format!("provider_request:{}", provider_request.id))
        {
            return Err(Error::new(
                "provider request is not bound to the inspected Guarded operation",
            ));
        }
        Ok(GuardedProviderInspection {
            request,
            operation,
            provider_request,
        })
    }

    pub fn memory_inspection(
        &self,
        project_id: ProjectId,
    ) -> Result<MemoryInspectionProjection, Error> {
        let canonical = self.canonical_basis(project_id)?;
        let (basis, failure) = self.read_projection_candidates(project_id);
        Ok(build_memory_inspection(
            &canonical,
            projection_candidates(basis.as_ref(), failure),
            CandidateContentAccess::AllowBoundedSummary,
            now_micros()?,
            ProjectionBound::default(),
        ))
    }

    fn read_projection_candidates(
        &self,
        project_id: ProjectId,
    ) -> (
        Option<CandidateReadBasis>,
        Option<CandidateDependencyFailure>,
    ) {
        let mut candidate_basis = None;
        let candidate_failure;
        match self.incomplete_committed_invalidations(project_id) {
            Ok(invalidations) => {
                match CandidateStore::open(self.layout.candidate_store()).and_then(|store| {
                    store.read_basis_with_invalidations(project_id, &invalidations)
                }) {
                    Ok(basis) => {
                        candidate_basis = Some(basis);
                        candidate_failure = (!invalidations.is_empty()).then(|| {
                            CandidateDependencyFailure {
                                kind: CandidateDependencyFailureKind::RepairRequired,
                                affected_scope: "candidate_inspection".to_owned(),
                                reason: format!(
                                    "Candidate data is partially unavailable while {} canonical forgetting operation(s) require repair",
                                    invalidations.len()
                                ),
                            }
                        });
                    }
                    Err(error) => {
                        candidate_failure = Some(CandidateDependencyFailure {
                            kind: candidate_dependency_failure_from_inquiry(error.kind()),
                            affected_scope: "candidate_inspection".to_owned(),
                            reason: error.to_string(),
                        });
                    }
                }
            }
            Err(error) => {
                candidate_failure = Some(CandidateDependencyFailure {
                    kind: candidate_dependency_failure_from_error(&error),
                    affected_scope: "candidate_inspection".to_owned(),
                    reason: error.to_string(),
                });
            }
        }
        (candidate_basis, candidate_failure)
    }

    pub fn project_projection(&self, project_id: ProjectId) -> Result<ProjectProjection, Error> {
        self.project_projection_profiled(project_id)
            .map(|(projection, _profile)| projection)
    }

    pub fn project_projection_profiled(
        &self,
        project_id: ProjectId,
    ) -> Result<(ProjectProjection, ProjectProjectionProfile), Error> {
        self.project_projection_selected_profiled(
            project_id,
            volicord_projections::WorkSelector::LatestWork,
        )
    }

    pub fn project_projection_selected(
        &self,
        project_id: ProjectId,
        selection: volicord_projections::WorkSelector,
    ) -> Result<ProjectProjection, Error> {
        self.project_projection_selected_profiled(project_id, selection)
            .map(|(projection, _)| projection)
    }

    pub fn project_projection_selected_profiled(
        &self,
        project_id: ProjectId,
        selection: volicord_projections::WorkSelector,
    ) -> Result<(ProjectProjection, ProjectProjectionProfile), Error> {
        self.project_projection_detail_profiled(
            project_id,
            selection,
            volicord_projections::ProjectionDetail::default(),
        )
    }

    pub fn project_projection_detail_profiled(
        &self,
        project_id: ProjectId,
        selection: volicord_projections::WorkSelector,
        detail: volicord_projections::ProjectionDetail,
    ) -> Result<(ProjectProjection, ProjectProjectionProfile), Error> {
        self.project_projection_read_profiled(
            project_id,
            selection,
            detail,
            volicord_projections::ProjectionReadRequirements::default(),
        )
    }

    /// One canonical basis with explicitly requested materialization. Metadata
    /// retains coverage/freshness on thin reads; no analyzer runs on this path.
    pub fn project_projection_read_profiled(
        &self,
        project_id: ProjectId,
        selection: volicord_projections::WorkSelector,
        detail: volicord_projections::ProjectionDetail,
        requirements: volicord_projections::ProjectionReadRequirements,
    ) -> Result<(ProjectProjection, ProjectProjectionProfile), Error> {
        self.project_reader_projection_profiled(
            project_id,
            selection,
            detail,
            requirements,
            ReaderCatalogue::None,
            false,
        )
    }

    /// Live Reader output adds page witnesses for citation fetches to the
    /// normal retained projection, without expanding the permitted read scope.
    pub fn project_live_reader_projection_profiled(
        &self,
        project_id: ProjectId,
        selection: volicord_projections::WorkSelector,
        detail: volicord_projections::ProjectionDetail,
        requirements: volicord_projections::ProjectionReadRequirements,
    ) -> Result<(ProjectProjection, ProjectProjectionProfile), Error> {
        self.project_reader_projection_profiled(
            project_id,
            selection,
            detail,
            requirements,
            ReaderCatalogue::None,
            true,
        )
    }

    /// Prepare the bounded offline articles and their catalogue from one canonical read.
    pub fn project_viewer_snapshot_profiled(
        &self,
        project_id: ProjectId,
        language: &str,
        overview_limit: usize,
    ) -> Result<(ProjectProjection, ProjectProjectionProfile), Error> {
        self.project_reader_projection_profiled(
            project_id,
            volicord_projections::WorkSelector::LatestWork,
            Default::default(),
            volicord_projections::ProjectionReadRequirements {
                code: false,
                inspection: true,
            },
            ReaderCatalogue::Snapshot {
                language,
                overview_limit,
            },
            false,
        )
    }

    pub fn project_catalogue_projection_profiled(
        &self,
        project_id: ProjectId,
        query: &volicord_projections::WorkCatalogueQuery,
        language: &str,
    ) -> Result<(ProjectProjection, ProjectProjectionProfile), Error> {
        self.catalogue_projection_profiled(project_id, query, language, false)
    }

    /// Overview adds only the selected-language repository publication to the
    /// thin catalogue. It shares normal publication/lifecycle revalidation;
    /// Work articles and other-language repository bodies remain unread.
    pub fn project_overview_projection_profiled(
        &self,
        project_id: ProjectId,
        query: &volicord_projections::WorkCatalogueQuery,
        language: &str,
    ) -> Result<(ProjectProjection, ProjectProjectionProfile), Error> {
        self.catalogue_projection_profiled(project_id, query, language, true)
    }

    fn catalogue_projection_profiled(
        &self,
        project_id: ProjectId,
        query: &volicord_projections::WorkCatalogueQuery,
        language: &str,
        repository_introduction: bool,
    ) -> Result<(ProjectProjection, ProjectProjectionProfile), Error> {
        query.validate().map_err(Error::new)?;
        if language.is_empty() || language.len() > 128 || language.chars().any(char::is_control) {
            return Err(Error::new("invalid content language"));
        }
        let _inspection = self.layout.acquire_health_lock()?;
        self.project_reader_projection_profiled(
            project_id,
            volicord_projections::WorkSelector::LatestWork,
            volicord_projections::ProjectionDetail {
                catalogue_only: true,
                ..Default::default()
            },
            volicord_projections::ProjectionReadRequirements {
                code: false,
                inspection: false,
            },
            ReaderCatalogue::Live {
                query,
                language,
                repository_introduction,
            },
            false,
        )
    }

    fn project_reader_projection_profiled(
        &self,
        project_id: ProjectId,
        selection: volicord_projections::WorkSelector,
        detail: volicord_projections::ProjectionDetail,
        requirements: volicord_projections::ProjectionReadRequirements,
        catalogue: ReaderCatalogue<'_>,
        citation_pages: bool,
    ) -> Result<(ProjectProjection, ProjectProjectionProfile), Error> {
        let total_started = Instant::now();
        let canonical_started = Instant::now();
        let canonical = self.canonical_basis(project_id)?;
        selection
            .resolve(&canonical)
            .map_err(|error| Error::with_source("Work selection failed", error))?;
        let canonical_read = canonical_started.elapsed();
        let analysis_started = Instant::now();
        let mut comparisons = crate::explanation::ExplanationRepositoryComparisons::default();
        let read_catalogue = !matches!(catalogue, ReaderCatalogue::None);
        let (
            analyses,
            metadata,
            analysis_issues,
            analysis_snapshot_decodes,
            analysis_metadata_decodes,
        ) = if requirements.code {
            let (analyses, issues, decodes) = self.load_projection_analyses(project_id, &canonical);
            (analyses, Vec::new(), issues, decodes, 0)
        } else {
            let (result, decodes) = self.load_recall_metadata_profiled(
                project_id,
                &canonical,
                read_catalogue.then_some(&mut comparisons),
            );
            let (metadata, issues) = match result {
                Ok(values) => (values, Vec::new()),
                Err(error) => (Vec::new(), vec![analysis_read_issue(project_id, &error)]),
            };
            (Vec::new(), metadata, issues, 0, decodes)
        };
        let repository_analysis_read = analysis_started.elapsed();
        let analysis_refs = analyses.iter().collect::<Vec<_>>();
        let candidate_started = Instant::now();
        let (candidate_basis, candidate_failure) = if requirements.inspection {
            self.read_projection_candidates(project_id)
        } else {
            (None, None)
        };
        let candidate_read = if requirements.inspection {
            candidate_started.elapsed()
        } else {
            Duration::ZERO
        };
        let candidates = projection_candidates(candidate_basis.as_ref(), candidate_failure);
        let projection_started = Instant::now();
        let mut projection = build_project_projection(ProjectProjectionInputs {
            requirements,
            metadata: &metadata.iter().collect::<Vec<_>>(),
            detail,
            selection,
            analysis_issues: &analysis_issues,
            canonical: &canonical,
            analyses: &analysis_refs,
            applicability: empty_applicability(project_id),
            candidates,
            candidate_content_access: CandidateContentAccess::AllowBoundedSummary,
            observed_at: now_micros()?,
            bound: ProjectionBound::default(),
        })
        .map_err(|error| Error::with_source("Work selection failed", error))?;
        self.attach_analysis_attempt(project_id, &mut projection.repository_analysis);
        let explanation_basis_preparations = if let ReaderCatalogue::Live {
            query,
            language,
            repository_introduction,
        } = catalogue
        {
            projection.work_catalogue = Some(self.work_catalogue_from(
                &canonical,
                query,
                language,
                &mut comparisons,
                None,
            )?);
            if repository_introduction {
                self.attach_repository_introduction(
                    &canonical,
                    &mut projection,
                    language,
                    &metadata,
                    &mut comparisons,
                )
            } else {
                0
            }
        } else {
            self.attach_work_verification(&canonical, &mut projection);
            let preparations =
                self.attach_explanations(&canonical, &mut projection, citation_pages);
            if let ReaderCatalogue::Snapshot {
                language,
                overview_limit,
            } = catalogue
            {
                let overview = &projection.work_overview;
                let mut exported = BTreeMap::new();
                for work in projection
                    .work_history
                    .iter()
                    .chain(projection.selected_work.iter())
                    .chain(
                        [
                            &overview.current.items,
                            &overview.completed.items,
                            &overview.remaining.items,
                            &overview.next_steps.items,
                        ]
                        .into_iter()
                        .flat_map(|items| items.iter().take(overview_limit)),
                    )
                {
                    exported.entry(work.work_item_id).or_insert(work);
                }
                projection.work_catalogue = Some(self.work_catalogue_from(
                    &canonical,
                    &Default::default(),
                    language,
                    &mut comparisons,
                    Some(&exported),
                )?);
            }
            preparations
        };
        let projection_build = projection_started.elapsed();
        let work_read_cost = projection.work_read_cost;
        Ok((
            projection,
            ProjectProjectionProfile {
                canonical_read,
                repository_analysis_read,
                analysis_snapshot_decodes,
                analysis_metadata_decodes,
                catalogue_inventory_observations: if read_catalogue {
                    comparisons.inventory_observations()
                } else {
                    0
                },
                candidate_reads: usize::from(requirements.inspection),
                candidate_read,
                projection_build,
                work_read_cost,
                explanation_basis_preparations,
                total: total_started.elapsed(),
            },
        ))
    }

    pub fn recall(&self, project_id: ProjectId) -> Result<ResumeBrief, Error> {
        self.project_projection_read_profiled(
            project_id,
            volicord_projections::WorkSelector::LatestWork,
            volicord_projections::ProjectionDetail::default(),
            volicord_projections::ProjectionReadRequirements {
                code: false,
                inspection: false,
            },
        )
        .map(|(projection, _)| projection.resume)
    }

    /// Build the projection and four documents in one coordinated read. The
    /// inspection lock prevents canonical/explanation mutation from the initial
    /// read through grounding validation and generation. No external projection
    /// or persistent freshness receipt can enter this request-local boundary.
    pub fn project_documents_read_profiled(
        &self,
        project_id: ProjectId,
        selection: volicord_projections::WorkSelector,
        detail: volicord_projections::ProjectionDetail,
        request: &DocumentRequest,
    ) -> Result<
        (
            ProjectProjection,
            ProjectProjectionProfile,
            DocumentSet,
            Duration,
        ),
        Error,
    > {
        let lock_started = Instant::now();
        let _inspection = self.layout.acquire_health_lock()?;
        let lock_duration = lock_started.elapsed();
        let (projection, mut profile) = self.project_projection_read_profiled(
            project_id,
            selection,
            detail,
            volicord_projections::ProjectionReadRequirements::default(),
        )?;
        profile.canonical_read += lock_duration;
        profile.total += lock_duration;
        let document_started = Instant::now();
        // The shared generator validates full inputs, every claim's grounding,
        // request language and all output bounds. The coordinated read keeps the
        // canonical and freshly matched explanation basis current throughout;
        // reloading those same stores cannot supply a newer mutation here.
        let documents = generate_documents(&projection, request)
            .map_err(|error| Error::with_source("document generation failed", error))?;
        let document_duration = document_started.elapsed();
        Ok((projection, profile, documents, document_duration))
    }

    pub fn documents(
        &self,
        project_id: ProjectId,
        request: &DocumentRequest,
    ) -> Result<DocumentSet, Error> {
        self.project_documents_read_profiled(
            project_id,
            volicord_projections::WorkSelector::LatestWork,
            volicord_projections::ProjectionDetail::default(),
            request,
        )
        .map(|(_, _, documents, _)| documents)
    }

    pub fn documents_from_projection(
        &self,
        projection: &ProjectProjection,
        request: &DocumentRequest,
    ) -> Result<DocumentSet, Error> {
        let documents = generate_documents(projection, request)
            .map_err(|error| Error::with_source("document generation failed", error))?;
        let mut explanations = Vec::new();
        for d in [
            &documents.project_architecture_guide,
            &documents.decision_report,
            &documents.implementation_plan,
            &documents.handoff_resume,
        ] {
            for provenance in &d.metadata.explanations {
                if !explanations.contains(provenance) {
                    explanations.push(provenance.clone());
                }
            }
        }
        // One final current-basis check for the coherent set. Deletion during
        // generation is rejected before any newly generated content is served.
        let _inspection = self.layout().acquire_health_lock()?;
        self.validate_read_publication(
            projection.overview.project_id,
            &projection.canonical_read_fingerprint,
            &explanations,
            &[],
        )?;
        Ok(documents)
    }

    pub fn document_narrative_plan(
        &self,
        project_id: ProjectId,
        request: &DocumentRequest,
        kind: DocumentKind,
    ) -> Result<NarrativePlan, Error> {
        let projection = self.project_projection(project_id)?;
        prepare_narrative_plan(&projection, request, kind)
            .map_err(|error| Error::with_source("narrative plan generation failed", error))
    }

    pub fn realize_document_narrative(
        &self,
        project_id: ProjectId,
        request: &DocumentRequest,
        kind: DocumentKind,
        realization: &NarrativeRealization,
    ) -> Result<GeneratedDocument, Error> {
        let projection = self.project_projection(project_id)?;
        realize_narrative(&projection, request, kind, realization)
            .map_err(|error| Error::with_source("narrative realization failed", error))
    }

    pub fn publish_document(
        &self,
        document: &GeneratedDocument,
        format: OutputFormat,
        destination: &Path,
    ) -> Result<PublicationOutcome, Error> {
        let _mutation = self.document_publication_guard(document)?;
        let artifact = match format {
            OutputFormat::Markdown => &document.markdown,
            OutputFormat::Html => &document.html,
        };
        publish_bytes_no_replace(destination, artifact.content.as_bytes())
    }

    pub fn publish_document_with_audit(
        &self,
        document: &GeneratedDocument,
        destination: &Path,
    ) -> Result<PublicationOutcome, Error> {
        let _mutation = self.document_publication_guard(document)?;
        if matches!(
            document.metadata.narrative_realization,
            volicord_projections::NarrativeRealizationState::Unavailable { .. }
        ) {
            return Err(Error::new("document narrative is unavailable"));
        }
        let audit = document
            .markdown_audit_json()
            .map_err(|error| Error::with_source("document audit generation failed", error))?;
        let markdown_name = format!("{}.md", document.metadata.document_kind.slug());
        publish_document_directory(
            destination,
            [
                (&markdown_name, document.markdown.content.as_bytes()),
                ("audit.json", &audit),
            ],
        )
    }

    fn document_publication_guard(
        &self,
        document: &GeneratedDocument,
    ) -> Result<volicord_local_platform::MutationLockGuard, Error> {
        let mutation = self.layout.acquire_mutation_lock()?;
        self.validate_read_publication(
            document.metadata.project_id,
            &document.metadata.canonical_read_fingerprint,
            &document.metadata.explanations,
            &[],
        )?;
        Ok(mutation)
    }

    /// Publishes one already-rendered, read-only Viewer snapshot to an exact
    /// user destination. This operation owns only atomic no-replace local
    /// publication; it does not interpret the HTML or mutate Project state.
    pub fn publish_viewer_snapshot(
        &self,
        html: &str,
        destination: &Path,
        project: ProjectId,
        canonical_read_fingerprint: &str,
        explanations: &[volicord_projections::ExplanationProvenance],
        verification_basis: &[volicord_projections::WorkVerificationBasis],
    ) -> Result<PublicationOutcome, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        self.validate_read_publication(
            project,
            canonical_read_fingerprint,
            explanations,
            verification_basis,
        )?;
        publish_bytes_no_replace(destination, html.as_bytes())
    }

    pub fn inquiry_frontier(
        &self,
        project_id: ProjectId,
        material_scope: Vec<String>,
    ) -> Result<FrontierRead, Error> {
        let canonical = self.canonical_basis(project_id)?;
        Ok(compute_frontier(
            &canonical,
            &InquiryScope {
                project_id,
                material_scope,
            },
        ))
    }

    pub fn record_inquiry_responses(
        &self,
        project_id: ProjectId,
        responses: Vec<BatchResponseItem>,
    ) -> Result<BatchResponseResult, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let mut canonical = self.open_canonical()?;
        let basis = self.canonical_basis(project_id)?;
        let candidates = self.candidate_basis(project_id)?;
        for response in &responses {
            volicord_inquiry::validate_question_authority(
                &basis,
                &candidates.candidates,
                response.response.displayed.question_id,
            )
            .map_err(|error| {
                Error::with_source("Question no longer has independent user authority", error)
            })?;
        }
        Ok(record_response_batch(&mut canonical, project_id, responses))
    }

    /// Close a displaced formulation only after a replacement has its own
    /// recorded user decision for the same Work. No user decision is inferred
    /// for the older formulation.
    pub fn supersede_work_question(
        &self,
        project: ProjectId,
        question: volicord_context::QuestionId,
        revision: u64,
        replacement: DecisionId,
        reason: String,
        actor: Principal,
    ) -> Result<OperationResult<volicord_context::Question>, Error> {
        if actor.kind != PrincipalKind::Agent
            || reason.trim().is_empty()
            || reason.len() > 4096
            || reason.contains('\0')
        {
            return Err(Error::new(
                "Question supersession needs a bounded agent rationale",
            ));
        }
        let _mutation = self.layout.acquire_mutation_lock()?;
        let basis = self.canonical_basis(project)?;
        let decision = basis
            .active_decisions
            .iter()
            .find(|entry| entry.decision.id == replacement)
            .map(|entry| &entry.decision)
            .ok_or_else(|| {
                Error::new("replacement must be a current recorded Decision in this Project")
            })?;
        let volicord_context::DecisionWorkScope::WorkItem(work) = decision.work_scope else {
            return Err(Error::new(
                "replacement Decision must identify the exact Work",
            ));
        };
        if question == decision.question_id {
            return Err(Error::new("a Question cannot supersede itself"));
        }
        let mut store = self.open_canonical()?;
        let prior = store
            .get_question(project, question)
            .map_err(|error| Error::with_source("earlier Question unavailable", error))?;
        if prior.revision != revision {
            return Err(Error::new("earlier Question revision changed"));
        }
        let candidates = self.candidate_basis(project)?;
        let same_work = candidates
            .candidates
            .iter()
            .filter_map(|candidate| candidate.content.as_ref()?.materiality_review.as_ref())
            .filter(|review| review.goal_context_id == work)
            .flat_map(|review| &review.dimensions)
            .any(|dimension| {
                prior
                    .material_scope
                    .contains(&materiality_scope_token(&dimension.dimension_id))
            });
        if !same_work {
            return Err(Error::new(
                "earlier Question is not bound by Materiality to the replacement Decision's Work",
            ));
        }
        if prior
            .terminal_disposition
            .as_ref()
            .is_some_and(|disposition| {
                disposition.outcome == volicord_context::QuestionTerminalOutcome::Superseded
                    && disposition.replacement_question_id == Some(decision.question_id)
                    && disposition.source_basis == [decision.user_turn_source_id]
                    && disposition.reason == reason
            })
        {
            return Ok(OperationResult {
                value: prior,
                replayed: true,
            });
        }
        store
            .dispose_question(
                new_operation_id()?,
                project,
                volicord_context::QuestionDispositionDraft {
                    expected_project_revision: basis.project.revision,
                    question_id: question,
                    question_revision: revision,
                    outcome: volicord_context::NonUserQuestionOutcome::Superseded,
                    source_basis: vec![decision.user_turn_source_id],
                    reason,
                    replacement_question_id: Some(decision.question_id),
                    revisit_basis: Vec::new(),
                    actor,
                },
            )
            .map_err(|error| Error::with_source("Question supersession failed", error))
    }

    pub fn record_user_source(
        &self,
        project_id: ProjectId,
        host: String,
        session: String,
        turn: String,
    ) -> Result<CanonicalMutationOutcome, Error> {
        self.record_user_source_with_origin(project_id, host, session, turn, Default::default())
    }

    pub fn record_user_source_with_origin(
        &self,
        project_id: ProjectId,
        host: String,
        session: String,
        turn: String,
        origin: volicord_context::CurrentHostResponseOrigin,
    ) -> Result<CanonicalMutationOutcome, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let source = self.create_user_source(project_id, host, session, turn, origin)?;
        Ok(CanonicalMutationOutcome {
            record_kind: "source".into(),
            identity: source.id.to_string(),
            revision: Some(1),
            replayed: false,
        })
    }

    pub fn transition_work(
        &self,
        project_id: ProjectId,
        transition: crate::WorkTransition,
    ) -> Result<crate::UserContextRecordingOutcome, Error> {
        match transition {
            crate::WorkTransition::StartNew {
                host,
                session,
                user_turn,
                statement,
            } => self.record_current_host_user_context(
                project_id,
                host,
                session,
                user_turn,
                ContextItemRole::Goal,
                statement,
            ),
            crate::WorkTransition::Continue { goal_context_id } => {
                let canonical = self.canonical_basis(project_id)?;
                if current_goal_id(&canonical) != Some(goal_context_id) {
                    return Err(Error::new(
                        "continue requires the exact currently recalled Goal identity",
                    ));
                }
                let goal = canonical
                    .context_items
                    .iter()
                    .find(|item| item.id == goal_context_id)
                    .ok_or_else(|| Error::new("continued Goal is unavailable"))?;
                let source_id = goal
                    .source_basis
                    .first()
                    .copied()
                    .ok_or_else(|| Error::new("continued Goal has no Source basis"))?;
                Ok(crate::UserContextRecordingOutcome {
                    source_id,
                    context_item_id: goal.id,
                    context_item_revision: goal.revision,
                    role: ContextItemRole::Goal,
                })
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_current_host_user_context(
        &self,
        project_id: ProjectId,
        host: String,
        session: String,
        user_turn: String,
        role: ContextItemRole,
        statement: String,
    ) -> Result<UserContextRecordingOutcome, Error> {
        if !user_turn.contains(&statement) {
            return Err(Error::new(
                "user Context statement must occur verbatim in the caller-supplied current-host user turn",
            ));
        }
        let _mutation = self.layout.acquire_mutation_lock()?;
        let source =
            self.create_user_source(project_id, host, session, user_turn, Default::default())?;
        let mut canonical = self.open_canonical()?;
        let project = canonical
            .get_project(project_id)
            .map_err(|error| Error::with_source("cannot read Project", error))?;
        let item = canonical
            .record_context_item(
                new_operation_id()?,
                project_id,
                ContextItemDraft {
                    expected_project_revision: project.revision,
                    role,
                    statement,
                    provenance_role: StatementProvenanceRole::UserStatement,
                    author: Principal {
                        kind: PrincipalKind::User,
                        identity: "current-host-user".into(),
                    },
                    source_basis: vec![source.id],
                    applicability: Default::default(),
                },
            )
            .map_err(|error| Error::with_source("user Context recording failed", error))?
            .value;
        Ok(UserContextRecordingOutcome {
            source_id: source.id,
            context_item_id: item.id,
            context_item_revision: item.revision,
            role: item.role,
        })
    }

    pub fn create_guarded_request(
        &self,
        draft: GuardedEffectDraft,
    ) -> Result<GuardedEffectCandidate, Error> {
        self.initialize_runtime()?;
        let _mutation = self.layout.acquire_mutation_lock()?;
        self.create_guarded_request_unlocked(draft)
    }

    fn create_guarded_request_unlocked(
        &self,
        draft: GuardedEffectDraft,
    ) -> Result<GuardedEffectCandidate, Error> {
        GuardedStore::open(self.layout.guarded_store())?.create_request(draft, now_micros()?)
    }

    pub fn revise_guarded_request(
        &self,
        request: ConfirmationRequestId,
        expected_revision: u64,
        draft: GuardedEffectDraft,
    ) -> Result<GuardedEffectCandidate, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        GuardedStore::open(self.layout.guarded_store())?.revise_request(
            request,
            expected_revision,
            draft,
            now_micros()?,
        )
    }

    pub fn guarded_request(
        &self,
        request: ConfirmationRequestId,
    ) -> Result<GuardedEffectCandidate, Error> {
        GuardedStore::open(self.layout.guarded_store())?.current_request(request)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_confirmation(
        &self,
        request_identity: ConfirmationRequestId,
        request_revision: u64,
        effect_fingerprint: &str,
        decision: ConfirmationDecision,
        host: String,
        session: String,
        user_turn: String,
    ) -> Result<ConfirmationResponse, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let mut guarded = GuardedStore::open(self.layout.guarded_store())?;
        let request = guarded.current_request(request_identity)?;
        if request.request_revision != request_revision
            || request.effect_fingerprint != effect_fingerprint
        {
            return Err(Error::new(
                "confirmation does not match the current logical request identity, revision, and fingerprint",
            ));
        }
        if guarded
            .response(request_identity, request_revision)?
            .is_some()
        {
            return Err(Error::new(
                "a confirmation response already exists for this exact request revision",
            ));
        }
        let source = self.create_user_source(
            request.project_id,
            host,
            session,
            user_turn,
            Default::default(),
        )?;
        let response =
            ConfirmationResponse::exact_for(&request, decision, source.id, now_micros()?)?;
        guarded.record_response(response)
    }

    pub fn dispatch_guarded(
        &self,
        request_identity: ConfirmationRequestId,
        request_revision: u64,
        expectation: &DispatchExpectation,
        dispatcher: &mut dyn GuardedEffectDispatcher,
    ) -> Result<GuardedOperationResult, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let request = self.guarded_request(request_identity)?;
        let canonical = self.canonical_basis(request.project_id)?;
        GuardedStore::open(self.layout.guarded_store())?.dispatch(
            request_identity,
            request_revision,
            expectation,
            &canonical,
            now_micros()?,
            dispatcher,
        )
    }

    pub fn correct_context_item(
        &self,
        project_id: ProjectId,
        item_id: ContextItemId,
        draft: ContextItemCorrectionDraft,
    ) -> Result<CanonicalMutationOutcome, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let mut canonical = self.open_canonical()?;
        let result = canonical
            .correct_context_item(new_operation_id()?, project_id, item_id, draft)
            .map_err(|error| Error::with_source("Context Item correction failed", error))?;
        Ok(CanonicalMutationOutcome {
            record_kind: "context_item".into(),
            identity: result.value.id.to_string(),
            revision: Some(result.value.revision),
            replayed: result.replayed,
        })
    }

    pub fn correct_decision(
        &self,
        project_id: ProjectId,
        decision_id: DecisionId,
        draft: DecisionCorrectionDraft,
    ) -> Result<CanonicalMutationOutcome, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let mut canonical = self.open_canonical()?;
        let result = canonical
            .correct_decision(new_operation_id()?, project_id, decision_id, draft)
            .map_err(|error| Error::with_source("Decision correction failed", error))?;
        Ok(CanonicalMutationOutcome {
            record_kind: "decision".into(),
            identity: result.value.id.to_string(),
            revision: Some(result.value.revision),
            replayed: result.replayed,
        })
    }

    pub fn supersede_decision(
        &self,
        project_id: ProjectId,
        draft: DecisionSupersessionDraft,
    ) -> Result<CanonicalMutationOutcome, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        self.supersede_decision_unlocked(project_id, draft)
    }

    fn supersede_decision_unlocked(
        &self,
        project_id: ProjectId,
        draft: DecisionSupersessionDraft,
    ) -> Result<CanonicalMutationOutcome, Error> {
        let mut canonical = self.open_canonical()?;
        let result = canonical
            .supersede_decision(new_operation_id()?, project_id, draft)
            .map_err(|error| Error::with_source("Decision supersession failed", error))?;
        Ok(CanonicalMutationOutcome {
            record_kind: "decision".into(),
            identity: result.value.id.to_string(),
            revision: Some(result.value.revision),
            replayed: result.replayed,
        })
    }

    pub fn supersede_decision_choice(
        &self,
        project_id: ProjectId,
        previous_decision_id: DecisionId,
        user_source_id: SourceId,
        alternative_key: String,
        user_rationale: Option<String>,
    ) -> Result<CanonicalMutationOutcome, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let canonical = self.canonical_basis(project_id)?;
        let previous = canonical
            .active_decisions
            .iter()
            .chain(canonical.superseded_decisions.iter())
            .find(|lifecycle| lifecycle.decision.id == previous_decision_id)
            .ok_or_else(|| Error::new("previous Decision was not found"))?;
        self.supersede_decision_unlocked(
            project_id,
            DecisionSupersessionDraft {
                expected_project_revision: canonical.project.revision,
                previous_decision_id,
                user_turn_source: UserTurnSource::Existing(user_source_id),
                choice: DecisionChoice::Alternative { alternative_key },
                user_rationale,
                applicability: previous.decision.applicability.clone(),
                assumptions: previous.decision.assumptions.clone(),
                revisit_triggers: previous.decision.revisit_triggers.clone(),
            },
        )
    }

    pub fn forget_record(
        &self,
        project_id: ProjectId,
        record: CanonicalRecordId,
        authorization: SourceId,
    ) -> Result<ForgettingOutcome, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        self.initialize_runtime_unlocked()?;
        let requested_operation = new_operation_id()?;
        let observed_at = now_micros()?.as_unix_micros();
        let mut forgetting = self.open_forgetting()?;
        let mut operation = forgetting.prepare(
            requested_operation,
            project_id,
            record,
            authorization,
            observed_at,
        )?;
        let replayed = operation.operation_id != requested_operation
            || operation.state != ForgettingState::Prepared;
        if operation.state == ForgettingState::Completed {
            return Ok(forgetting_outcome(&operation, true, None));
        }

        let mut canonical = self.open_canonical()?;
        let canonical_result = match operation.record {
            CanonicalRecordId::Source(id) => canonical.forget_source(
                operation.operation_id,
                project_id,
                id,
                operation.authorization_source_id,
            ),
            CanonicalRecordId::Question(id) => canonical.forget_question(
                operation.operation_id,
                project_id,
                id,
                operation.authorization_source_id,
            ),
            CanonicalRecordId::Decision(id) => canonical.forget_decision(
                operation.operation_id,
                project_id,
                id,
                operation.authorization_source_id,
            ),
            CanonicalRecordId::ContextItem(id) => canonical.forget_context_item(
                operation.operation_id,
                project_id,
                id,
                operation.authorization_source_id,
            ),
            CanonicalRecordId::Checkpoint(id) => canonical.forget_checkpoint(
                operation.operation_id,
                project_id,
                id,
                operation.authorization_source_id,
            ),
            CanonicalRecordId::Project(_) => {
                return Err(Error::new(
                    "Project forgetting is not exposed by the Canonical Context owner",
                ))
            }
        };
        match canonical_result {
            Ok(_) => {
                operation = forgetting.mark_canonical_committed(
                    operation.operation_id,
                    now_micros()?.as_unix_micros(),
                )?;
            }
            Err(error) => match canonical.get_tombstone(project_id, operation.record) {
                Ok(_) => {
                    operation = forgetting.mark_repair_required(
                        operation.operation_id,
                        false,
                        false,
                        false,
                        now_micros()?.as_unix_micros(),
                    )?;
                    return Ok(forgetting_outcome(
                        &operation,
                        replayed,
                        Some(format!(
                            "canonical content is forgotten, but reconciliation failed: {error}"
                        )),
                    ));
                }
                Err(tombstone_error)
                    if tombstone_error.kind() == volicord_context::ErrorKind::NotFound =>
                {
                    return Err(Error::with_source("canonical forgetting failed", error));
                }
                Err(tombstone_error) => {
                    return Err(Error::with_source(
                        "canonical forgetting commit state is indeterminate",
                        tombstone_error,
                    ));
                }
            },
        }
        drop(canonical);

        let invalidation = operation.invalidation();
        let mut candidates = match CandidateStore::open(self.layout.candidate_store()) {
            Ok(store) => store,
            Err(error) => {
                return mark_forgetting_repair_required(
                    &mut forgetting,
                    operation,
                    replayed,
                    false,
                    false,
                    format!("cannot open Candidate store: {error}"),
                )
            }
        };
        let mut privacy = match PrivacyStore::open(self.layout.privacy_store()) {
            Ok(store) => store,
            Err(error) => {
                return mark_forgetting_repair_required(
                    &mut forgetting,
                    operation,
                    replayed,
                    false,
                    false,
                    format!("cannot open privacy store: {error}"),
                )
            }
        };
        let cleanup_basis = format!("forgetting-operation:{}", operation.operation_id);
        if let Err(error) =
            privacy.apply_canonical_forgetting(&mut candidates, &invalidation, cleanup_basis)
        {
            let candidate_complete = candidates
                .verify_canonical_forgetting(&invalidation)
                .unwrap_or(false);
            let derived_complete = privacy
                .verify_canonical_forgetting(&invalidation)
                .unwrap_or(false);
            return mark_forgetting_repair_required(
                &mut forgetting,
                operation,
                replayed,
                candidate_complete,
                derived_complete,
                format!("related local cleanup is incomplete: {error}"),
            );
        }
        let candidate_complete = match candidates.verify_canonical_forgetting(&invalidation) {
            Ok(complete) => complete,
            Err(error) => {
                return mark_forgetting_repair_required(
                    &mut forgetting,
                    operation,
                    replayed,
                    false,
                    false,
                    format!("cannot verify Candidate forgetting: {error}"),
                )
            }
        };
        let derived_complete = match privacy.verify_canonical_forgetting(&invalidation) {
            Ok(complete) => complete,
            Err(error) => {
                return mark_forgetting_repair_required(
                    &mut forgetting,
                    operation,
                    replayed,
                    candidate_complete,
                    false,
                    format!("cannot verify managed Derived forgetting: {error}"),
                )
            }
        };
        if !candidate_complete || !derived_complete {
            return mark_forgetting_repair_required(
                &mut forgetting,
                operation,
                replayed,
                candidate_complete,
                derived_complete,
                "related local cleanup postconditions are incomplete".into(),
            );
        }
        operation =
            forgetting.mark_completed(operation.operation_id, now_micros()?.as_unix_micros())?;
        Ok(forgetting_outcome(&operation, replayed, None))
    }

    pub fn repair_forgetting(
        &self,
        project_id: ProjectId,
        operation_id: OperationId,
    ) -> Result<ForgettingOutcome, Error> {
        self.initialize_runtime()?;
        let operation = self.open_forgetting()?.get(operation_id)?;
        if operation.project_id != project_id {
            return Err(Error::new(
                "forgetting repair operation belongs to a different Project",
            ));
        }
        let outcome = self.forget_record(
            project_id,
            operation.record,
            operation.authorization_source_id,
        )?;
        if outcome.operation_id != operation_id {
            return Err(Error::new(
                "forgetting repair resolved a different durable operation",
            ));
        }
        Ok(outcome)
    }

    pub fn record_checkpoint(
        &self,
        _project_id: ProjectId,
        _draft: CheckpointDraft,
    ) -> Result<CanonicalMutationOutcome, Error> {
        Err(Error::new(
            "ungrounded Checkpoint recording is unavailable; a meaningful Checkpoint requires the current Goal, exact pre-work Analysis Snapshot, and resolved work authority",
        ))
    }

    pub fn record_grounded_checkpoint(
        &self,
        draft: GroundedCheckpointDraft,
    ) -> Result<GroundedCheckpointOutcome, Error> {
        validate_verification_drafts(&draft.verification)?;
        let boundary_valid = match draft.kind {
            volicord_context::CheckpointKind::Completion => {
                draft.work_state == volicord_context::WorkState::Completed
                    && draft.handoff_to.is_none()
            }
            volicord_context::CheckpointKind::Pause => {
                draft.work_state == volicord_context::WorkState::Paused
                    && draft.handoff_to.is_none()
            }
            volicord_context::CheckpointKind::Handoff => draft.handoff_to.is_some(),
        };
        if !boundary_valid {
            return Err(Error::new(
                "Checkpoint kind, work state, and handoff target are inconsistent",
            ));
        }
        let initial_canonical = self.canonical_basis(draft.project_id)?;
        let goal = initial_canonical
            .context_items
            .iter()
            .find(|item| item.id == draft.goal_context_id)
            .ok_or_else(|| Error::new("Checkpoint Goal Context was not found in the Project"))?
            .clone();
        if goal.role != ContextItemRole::Goal
            || goal.provenance_role != StatementProvenanceRole::UserStatement
            || goal.author.kind != PrincipalKind::User
        {
            return Err(Error::new(
                "Checkpoint goal must reference a current user-stated Goal Context Item",
            ));
        }
        for source_id in &goal.source_basis {
            let source = initial_canonical
                .sources
                .iter()
                .find(|basis| basis.source.id == *source_id)
                .ok_or_else(|| Error::new("Checkpoint Goal Context Source is unavailable"))?;
            if source.freshness != volicord_context::SourceFreshness::Current
                || source.source.actor.kind != PrincipalKind::User
                || !matches!(
                    source.source.payload,
                    SourcePayload::CurrentHostUserTurn { .. }
                )
            {
                return Err(Error::new(
                    "Checkpoint Goal Context is not grounded by a current-host user Source",
                ));
            }
        }

        for verification in &draft.verification {
            crate::check_capture::validate_terminal_capture(
                &initial_canonical,
                draft.goal_context_id,
                verification,
            )?;
        }

        let mut unique_decisions = BTreeSet::new();
        for decision_id in &draft.applied_decisions {
            if !unique_decisions.insert(*decision_id) {
                return Err(Error::new("Checkpoint applied Decision IDs must be unique"));
            }
            if !initial_canonical
                .active_decisions
                .iter()
                .any(|lifecycle| lifecycle.decision.id == *decision_id)
            {
                return Err(Error::new(
                    "Checkpoint applied Decision is not current in this Project",
                ));
            }
        }

        for lifecycle in &initial_canonical.active_decisions {
            if unique_decisions.contains(&lifecycle.decision.id) {
                volicord_context::validate_checkpoint_decision_work_scope(
                    Some(draft.goal_context_id),
                    &lifecycle.decision,
                )
                .map_err(|error| Error::with_source("Checkpoint recording failed", error))?;
            }
        }

        let baseline = self
            .load_repository_change_basis(draft.project_id, draft.baseline_analysis_snapshot_id)?;
        let excluded_paths = change_basis_excluded_paths(&baseline);
        let current_analysis = self.analyze_repository_change_basis(
            draft.project_id,
            excluded_paths,
            "current repository analysis completed without a usable snapshot",
        )?;
        let repository_work = RepositoryWorkBasis {
            baseline: &baseline,
            current: &current_analysis,
        };
        let (pre_existing_dirty_paths, changed_paths) =
            match attribute_repository_changes(draft.project_id, &repository_work) {
                ChangeAttribution::Attributed {
                    pre_existing_paths,
                    changed_paths,
                } => (pre_existing_paths, changed_paths),
                ChangeAttribution::Unavailable { reason, .. } => return Err(Error::new(reason)),
            };

        let current_assumptions = initial_canonical
            .context_items
            .iter()
            .filter(|item| item.role == ContextItemRole::Assumption)
            .map(|item| item.statement.clone())
            .collect::<Vec<_>>();
        let applicability = ApplicabilityQuery {
            project_id: draft.project_id,
            paths: changed_paths.clone(),
            components: draft.decision_components.clone(),
            work_contexts: draft.work_contexts.clone(),
            current_assumptions,
            met_revisit_triggers: draft.met_revisit_triggers.clone(),
        };
        for decision_id in &draft.applied_decisions {
            let lifecycle = initial_canonical
                .active_decisions
                .iter()
                .find(|lifecycle| lifecycle.decision.id == *decision_id)
                .ok_or_else(|| Error::new("Checkpoint applied Decision is not current"))?;
            let evaluation =
                evaluate_decision_applicability(&initial_canonical, lifecycle, &applicability);
            if evaluation.state != DecisionApplicabilityState::ReusableCurrent {
                return Err(Error::new(format!(
                    "Checkpoint applied Decision {} is not currently applicable: {:?}",
                    decision_id, evaluation.issues
                )));
            }
        }

        // Repository observation and analysis may be long-running. Serialize
        // only the final durable Source and Checkpoint publication.
        let _mutation = self.layout.acquire_mutation_lock()?;
        let authority_canonical = self.canonical_basis(draft.project_id)?;
        let candidate_basis = self.candidate_basis(draft.project_id)?;
        let review_candidate = checkpoint_review_candidate(
            &candidate_basis.candidates,
            draft.goal_context_id,
            draft.baseline_analysis_snapshot_id,
        );
        let discovery_candidate = review_candidate
            .and_then(|candidate| candidate.content.as_ref())
            .and_then(|content| content.materiality_review.as_ref())
            .and_then(|review| {
                candidate_basis.candidates.iter().find(|candidate| {
                    candidate.id == review.engineering_choice_discovery_candidate_id
                })
            });
        let authority = evaluate_work_authority(
            &authority_canonical,
            WorkAuthorityCandidateBasis {
                review: review_candidate,
                discovery: discovery_candidate,
                learning_deliberations: &candidate_basis.candidates,
            },
            draft.project_id,
            draft.goal_context_id,
            draft.baseline_analysis_snapshot_id,
            &applicability,
        );
        if authority.disposition != WorkAuthorityDisposition::ReadyForWork {
            if let Some(mismatch) = authority.scope_mismatch.clone() {
                let review_candidate_id = authority.review_candidate_id;
                let review_revision = authority.review_revision;
                let workflow = workflow_from_authority(
                    &authority_canonical,
                    &candidate_basis,
                    authority.clone(),
                );
                return Err(Error::with_checkpoint_scope_violation(
                    format!(
                        "Checkpoint work authority is not resolved: {}",
                        authority.reason
                    ),
                    crate::CheckpointScopeViolation {
                        mismatch,
                        review_candidate_id,
                        review_revision,
                        workflow,
                    },
                ));
            }
            return Err(Error::new(format!(
                "Checkpoint work authority is not resolved: {}",
                authority.reason
            )));
        }
        for verification in &draft.verification {
            crate::check_capture::validate_terminal_capture(
                &authority_canonical,
                draft.goal_context_id,
                verification,
            )?;
        }
        let required_decisions = authority
            .satisfied_requirements
            .iter()
            .flat_map(|requirement| requirement.decision_basis.iter().copied())
            .collect::<BTreeSet<_>>();
        if !required_decisions.is_subset(&unique_decisions) {
            return Err(Error::new(format!(
                "Checkpoint must name every Decision in its resolved work-authority basis: {:?}",
                required_decisions
                    .difference(&unique_decisions)
                    .collect::<Vec<_>>()
            )));
        }
        let compatibility_required = discovery_candidate
            .and_then(|candidate| candidate.content.as_ref())
            .and_then(|content| content.engineering_choice_discovery.as_ref())
            .is_some_and(|discovery| {
                discovery.choices.iter().any(|choice| {
                    choice
                        .effect_categories
                        .contains(&volicord_inquiry::EngineeringEffectCategory::Compatibility)
                })
            });
        let compatibility_notes = volicord_inquiry::compatibility_verification_notes(
            &draft.verification_basis,
            &draft
                .verification
                .iter()
                .map(|fact| fact.state)
                .collect::<Vec<_>>(),
            &repository_work,
            compatibility_required,
            draft.work_state == volicord_context::WorkState::Completed,
        )
        .map_err(|error| {
            Error::with_source(format!("compatibility review failed: {error}"), error)
        })?;
        let verification_outcomes = draft
            .verification
            .iter()
            .zip(compatibility_notes)
            .map(|(fact, notes)| {
                if notes.is_empty() {
                    return Ok(fact.outcome.clone());
                }
                let outcome = format!(
                    "{}\n{}",
                    fact.outcome.as_deref().unwrap_or_default(),
                    notes.join("\n")
                );
                if outcome.len() > 16_384 {
                    return Err(Error::new(
                        "compatibility verification outcome exceeds the bounded evidence limit",
                    ));
                }
                Ok(Some(outcome))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let mut verification = Vec::with_capacity(draft.verification.len());
        let mut verification_source_ids = Vec::new();
        for (fact, outcome) in draft.verification.iter().zip(verification_outcomes) {
            if fact.state == VerificationState::NotRun {
                verification.push(VerificationFact {
                    scoped_run: None,
                    state: VerificationState::NotRun,
                    source_id: None,
                    outcome: None,
                });
                continue;
            }
            let source = self.record_command_source(draft.project_id, fact)?;
            verification_source_ids.push(source.id);
            verification.push(VerificationFact {
                scoped_run: None,
                state: fact.state,
                source_id: Some(source.id),
                outcome,
            });
        }

        let canonical = self.canonical_basis(draft.project_id)?;
        let evaluation = evaluate_checkpoint_candidate(
            &canonical,
            CheckpointCandidate {
                project_id: draft.project_id,
                work_item_id: Some(draft.goal_context_id),
                kind: draft.kind,
                goal: goal.statement,
                work_state: draft.work_state,
                state_change: draft.state_change,
                repository_work: Some(repository_work),
                supporting_sources: goal.source_basis,
                applied_decisions: draft.applied_decisions.clone(),
                verification,
                user_review: UserReviewFact {
                    state: UserReviewState::NotRequested,
                    source_id: None,
                },
                user_acceptance: UserAcceptanceFact {
                    state: UserAcceptanceState::NotRequested,
                    source_id: None,
                },
                known_limits: draft.known_limits,
                non_goals: draft.non_goals,
                next_step: draft.next_step,
                handoff_to: draft.handoff_to,
                status_only: false,
            },
        );
        if let CheckpointEvaluation::Rejected { detail, .. } = &evaluation {
            return Err(Error::new(format!(
                "source-grounded Checkpoint was rejected: {detail}"
            )));
        }
        let mut store = self.open_canonical()?;
        let checkpoint = persist_evaluated_checkpoint(
            &mut store,
            new_operation_id()?,
            draft.project_id,
            evaluation,
        )
        .map_err(|error| Error::with_source("Checkpoint recording failed", error))?
        .value;
        Ok(GroundedCheckpointOutcome {
            checkpoint_id: checkpoint.id,
            checkpoint_revision: checkpoint.revision,
            goal_context_id: draft.goal_context_id,
            baseline_analysis_snapshot_id: baseline.identity,
            current_analysis_snapshot_id: current_analysis.identity,
            baseline_repository_snapshot_id: baseline.repository_snapshot,
            current_repository_snapshot_id: current_analysis.repository_snapshot,
            current_repository_source_id: current_analysis.repository_source.identity(),
            pre_existing_dirty_paths,
            changed_paths: checkpoint.changed_paths,
            applied_decisions: checkpoint.applied_decisions,
            verification_source_ids,
        })
    }

    fn record_command_source(
        &self,
        project_id: ProjectId,
        draft: &CommandVerificationDraft,
    ) -> Result<volicord_context::Source, Error> {
        let mut canonical = self.open_canonical()?;
        let project = canonical
            .get_project(project_id)
            .map_err(|error| Error::with_source("cannot read Project", error))?;
        canonical
            .record_source(
                new_operation_id()?,
                project_id,
                SourceDraft {
                    expected_project_revision: project.revision,
                    payload: SourcePayload::CommandExecution {
                        capture_fingerprint: None,
                        command_label: draft.command_label.clone().ok_or_else(|| {
                            Error::new("executed verification needs a command label")
                        })?,
                        invocation_fingerprint: command_invocation_fingerprint(
                            draft.command_invocation.as_deref().ok_or_else(|| {
                                Error::new(
                                    "executed verification needs the exact command invocation",
                                )
                            })?,
                        ),
                        outcome: CommandOutcome {
                            exit_code: draft.exit_code,
                            termination: draft.termination.ok_or_else(|| {
                                Error::new("executed verification needs a command termination")
                            })?,
                        },
                    },
                    actor: Principal {
                        kind: PrincipalKind::Command,
                        identity: "current-host-reported-command".into(),
                    },
                    observer: Some(Principal {
                        kind: PrincipalKind::Agent,
                        identity: "codex".into(),
                    }),
                    availability: Availability::Available,
                },
            )
            .map(|result| result.value)
            .map_err(|error| Error::with_source("cannot record verification Source", error))
    }

    pub(crate) fn open_canonical(&self) -> Result<Store, Error> {
        self.open_canonical_with_clock(SystemClock)
    }

    pub(crate) fn open_canonical_with_clock(
        &self,
        clock: impl Clock + 'static,
    ) -> Result<Store, Error> {
        let path = self.layout.canonical_store();
        let store = Store::open_with(&path, volicord_context::SystemIdGenerator, clock)
            .map_err(|error| Error::with_source("cannot open canonical store", error))?;
        volicord_local_platform::ensure_private_file(&path)
            .map_err(|error| Error::with_source("canonical store is not private", error))?;
        Ok(store)
    }

    pub(crate) fn open_canonical_read_only(&self) -> Result<Store, Error> {
        let path = self.layout.canonical_store();
        let store = Store::open_read_only(&path)
            .map_err(|error| Error::with_source("cannot read canonical store", error))?;
        volicord_local_platform::ensure_private_file(&path)
            .map_err(|error| Error::with_source("canonical store is not private", error))?;
        Ok(store)
    }

    fn open_forgetting(&self) -> Result<ForgettingStore, Error> {
        let path = self.layout.forgetting_store();
        let store = ForgettingStore::open(&path)?;
        volicord_local_platform::ensure_private_file(&path)
            .map_err(|error| Error::with_source("forgetting store is not private", error))?;
        Ok(store)
    }

    pub(crate) fn incomplete_committed_invalidations(
        &self,
        project_id: ProjectId,
    ) -> Result<Vec<CanonicalInvalidation>, Error> {
        let path = self.layout.forgetting_store();
        let reader = ForgettingStore::open_read_only(&path)?;
        volicord_local_platform::ensure_private_file(&path).map_err(|error| {
            Error::with_source("forgetting operation store is not private", error)
        })?;
        let operations = reader.incomplete(Some(project_id))?;
        if operations.is_empty() {
            return Ok(Vec::new());
        }
        let canonical = self.open_canonical_read_only()?;
        let mut invalidations = Vec::new();
        for operation in operations {
            match canonical.get_tombstone(project_id, operation.record) {
                Ok(_) => invalidations.push(operation.invalidation()),
                Err(error) if error.kind() == volicord_context::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(Error::with_source(
                        "cannot establish canonical forgetting read barrier",
                        error,
                    ))
                }
            }
        }
        Ok(invalidations)
    }

    fn create_user_source(
        &self,
        project_id: ProjectId,
        host: String,
        session: String,
        turn: String,
        origin: volicord_context::CurrentHostResponseOrigin,
    ) -> Result<volicord_context::Source, Error> {
        let mut canonical = self.open_canonical()?;
        let project = canonical
            .get_project(project_id)
            .map_err(|error| Error::with_source("cannot read Project", error))?;
        canonical
            .record_source(
                new_operation_id()?,
                project_id,
                SourceDraft {
                    expected_project_revision: project.revision,
                    payload: SourcePayload::CurrentHostUserTurn {
                        host: host.clone(),
                        session,
                        turn,
                    },
                    actor: Principal {
                        kind: PrincipalKind::User,
                        identity: origin.principal_identity().into(),
                    },
                    observer: Some(Principal {
                        kind: PrincipalKind::Agent,
                        identity: host,
                    }),
                    availability: Availability::Available,
                },
            )
            .map(|result| result.value)
            .map_err(|error| Error::with_source("cannot record current-host user Source", error))
    }

    fn store_analysis(&self, analysis: &AnalysisSnapshot) -> Result<StoredAnalysis, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let directory = self
            .layout
            .analysis_project_dir(analysis.project.identity());
        volicord_local_platform::ensure_private_directory(&directory).map_err(|error| {
            Error::with_source("cannot create private Project analysis directory", error)
        })?;
        let path = directory.join(format!("{}.json", analysis.identity));
        publish_analysis(&path, analysis, None)?;
        Ok(StoredAnalysis::after_publication(
            path,
            0,
            collect_orphan_analysis_files(&directory, analysis.project.identity()),
        ))
    }

    fn replace_analysis(
        &self,
        analysis: &AnalysisSnapshot,
        known_problem_manifests: Option<&[PathBuf]>,
    ) -> Result<StoredAnalysis, Error> {
        let _mutation = self.layout.acquire_mutation_lock()?;
        let project_id = analysis.project.identity();
        let destination = self.layout.analysis_project_dir(project_id);
        volicord_local_platform::ensure_private_directory(&destination).map_err(|error| {
            Error::with_source("cannot create private Project analysis directory", error)
        })?;
        let file_name = format!("{}.json", analysis.identity);
        let path = destination.join(&file_name);
        let quarantine = destination.join("quarantine");
        publish_analysis(&path, analysis, Some(&quarantine))?;
        let mut detached_manifests = 0;
        let maintenance = match Self::detach_invalid_analyses(
            &destination,
            &path,
            project_id,
            known_problem_manifests,
            &mut detached_manifests,
        ) {
            Ok(()) => collect_orphan_analysis_files(&destination, project_id),
            Err(error) => vec![error],
        };
        Ok(StoredAnalysis::after_publication(
            path,
            detached_manifests,
            maintenance,
        ))
    }

    fn detach_invalid_analyses(
        destination: &Path,
        published: &Path,
        project_id: ProjectId,
        known_problem_manifests: Option<&[PathBuf]>,
        detached_manifests: &mut u64,
    ) -> Result<(), Error> {
        // A repair publishes a complete new root first. Readable immutable history is retained;
        // Only stable, invalid or unsupported manifests are then detached.
        let listed;
        let candidates = match known_problem_manifests {
            Some(candidates) => candidates,
            None => {
                listed = analysis_manifest_paths(destination)?;
                &listed
            }
        };
        let mut failure = None;
        for candidate in candidates {
            if candidate == published || analysis_manifest_name(candidate).is_none() {
                continue;
            }
            let Err(invalid) = validate_analysis(candidate, project_id) else {
                continue;
            };
            match invalid.detach() {
                Ok(()) => *detached_manifests += 1,
                Err(error) => {
                    failure.get_or_insert(error);
                }
            }
        }
        if *detached_manifests > 0 {
            if let Err(error) =
                fs::File::open(destination).and_then(|directory| directory.sync_all())
            {
                failure.get_or_insert_with(|| {
                    Error::with_source("cannot synchronize detached Analysis manifests", error)
                });
            }
        }
        failure.map_or(Ok(()), Err)
    }

    pub(crate) fn observe_projection_repository(
        &self,
        canonical: &CanonicalReadBasis,
        source: SourceId,
        entries: &[InventoryEntry],
    ) -> Result<volicord_repository_intelligence::RepositorySnapshot, Error> {
        self.observe_projection_inventory(canonical, source, entries)
            .map(|(repository, _)| repository)
    }

    pub(crate) fn observe_reader_inventory(
        &self,
        canonical: &CanonicalReadBasis,
        source: SourceId,
        entries: &[InventoryEntry],
    ) -> Result<volicord_repository_intelligence::ReaderInventoryObservation, Error> {
        self.observe_projection_inventory(canonical, source, entries)
            .map(|(repository, current)| repository.reader_observation(&current))
    }

    pub(crate) fn observe_projection_inventory(
        &self,
        canonical: &CanonicalReadBasis,
        source: SourceId,
        entries: &[InventoryEntry],
    ) -> Result<
        (
            volicord_repository_intelligence::RepositorySnapshot,
            Vec<InventoryEntry>,
        ),
        Error,
    > {
        let store = Store::open_read_only(self.layout.canonical_store())
            .map_err(|error| Error::with_source("cannot inspect repository binding", error))?;
        let binding = store
            .get_local_binding(canonical.project.id)
            .map_err(|error| Error::with_source("repository binding is unavailable", error))?;
        let root = volicord_local_platform::RepositoryRoot::open(&binding.absolute_path)
            .map_err(|error| Error::with_source("repository unavailable", error))?;
        if binding.availability != Availability::Available
            || root.canonical_path() != binding.absolute_path
        {
            return Err(Error::new("repository binding unavailable or redirected"));
        }
        let grounding = CanonicalGrounding::from_read_basis(canonical)
            .map_err(|error| Error::with_source("canonical grounding is unavailable", error))?;
        let mut request = InventoryRequest::new(
            root.canonical_path(),
            &grounding,
            source,
            now_micros()?.as_unix_micros(),
        )
        .map_err(|error| Error::with_source("repository Source is unavailable", error))?;
        request.excluded_paths = projection_exclusions(entries);
        let (repository, inventory) =
            volicord_repository_intelligence::inventory_repository(request).map_err(|error| {
                Error::with_source("current repository observation failed", error)
            })?;
        if inventory.diagnostics.iter().any(|diagnostic| {
            matches!(
                diagnostic.severity,
                volicord_repository_intelligence::DiagnosticSeverity::Error
                    | volicord_repository_intelligence::DiagnosticSeverity::Warning
            )
        }) {
            return Err(Error::new("current repository inventory is incomplete"));
        }
        Ok((repository, inventory.inventory.entries))
    }

    fn load_projection_analyses(
        &self,
        project_id: ProjectId,
        canonical: &CanonicalReadBasis,
    ) -> (
        Vec<AnalysisSnapshot>,
        Vec<volicord_projections::ProjectionIssue>,
        usize,
    ) {
        match self.load_analyses_profiled(project_id) {
            Ok((mut analyses, decodes)) => {
                for analysis in &mut analyses {
                    let observed = self
                        .observe_projection_repository(
                            canonical,
                            analysis.repository_source.identity(),
                            &analysis.inventory.entries,
                        )
                        .ok();
                    analysis.observe_repository_freshness(observed.as_ref());
                }
                (analyses, Vec::new(), decodes)
            }
            Err((error, decodes)) => (
                Vec::new(),
                vec![analysis_read_issue(project_id, &error)],
                decodes,
            ),
        }
    }

    pub(crate) fn analysis_paths(&self, project_id: ProjectId) -> Result<Vec<PathBuf>, Error> {
        analysis_manifest_paths(&self.layout.analysis_project_dir(project_id))
    }

    fn check_analyses_profiled(
        &self,
        project_id: ProjectId,
    ) -> Result<(usize, usize), (Error, usize)> {
        let inspection = self
            .inspect_analyses(project_id)
            .map_err(|error| (error, 0))?;
        if let Some((_, error)) = inspection.issues.into_iter().next() {
            return Err((error, inspection.decodes));
        }
        Ok((inspection.count, inspection.decodes))
    }

    fn inspect_analyses(&self, project_id: ProjectId) -> Result<AnalysisInspection, Error> {
        let paths = self.analysis_paths(project_id)?;
        let mut issues = Vec::new();
        let mut decodes = 0;
        let mut pending = AnalysisValidationCache::default();
        for path in &paths {
            if self.analysis_validations.borrow_mut().is_current(path) {
                continue;
            }
            decodes += 1;
            match validate_analysis(path, project_id) {
                Ok(receipt) => pending.remember(path.clone(), receipt),
                Err(failure) => issues.push((path.clone(), failure.error)),
            }
        }
        self.analysis_validations
            .borrow_mut()
            .remember_audit(pending);
        Ok(AnalysisInspection {
            count: paths.len(),
            issues,
            decodes,
        })
    }

    fn select_analysis(
        &self,
        project_id: ProjectId,
    ) -> Result<Option<(AnalysisHeader, PathBuf)>, Error> {
        self.analysis_selection
            .borrow_mut()
            .latest(project_id, self.analysis_paths(project_id)?)
    }

    fn load_analyses(&self, project_id: ProjectId) -> Result<Vec<AnalysisSnapshot>, Error> {
        self.load_analyses_profiled(project_id)
            .map(|(values, _)| values)
            .map_err(|(error, _)| error)
    }

    fn load_analyses_profiled(
        &self,
        project_id: ProjectId,
    ) -> Result<(Vec<AnalysisSnapshot>, usize), (Error, usize)> {
        let Some((header, path)) = self.select_analysis(project_id).map_err(|e| (e, 0))? else {
            return Ok((Vec::new(), 0));
        };
        let (value, receipt) = AnalysisValidationReceipt::read(&path, project_id, |manifest| {
            let value = read_analysis_with_cache(&path, manifest)?;
            if !header.matches(&value) {
                return Err(Error::new("Analysis Snapshot changed during selection")
                    .with_analysis_storage_unavailable());
            }
            Ok(value)
        })
        .map_err(|failure| (failure.error, 1))?;
        self.analysis_validations
            .borrow_mut()
            .remember(path, receipt);
        Ok((vec![value], 1))
    }

    fn load_recall_metadata_profiled(
        &self,
        project_id: ProjectId,
        canonical: &CanonicalReadBasis,
        comparisons: Option<&mut crate::explanation::ExplanationRepositoryComparisons>,
    ) -> (Result<Vec<AnalysisMetadata>, Error>, usize) {
        let mut decodes = 0;
        let result = (|| {
            let Some((header, path)) = self.select_analysis(project_id)? else {
                return Ok(Vec::new());
            };
            let manifest = read_project_manifest(&path, project_id)?;
            decodes += 1;
            let mut value = crate::analysis_io::read_metadata(&path, &manifest)?;
            if value.project.identity() != project_id
                || value.identity != header.identity
                || value.generated_at_unix_micros != header.generated_at_unix_micros
            {
                return Err(Error::new(
                    "Analysis Snapshot metadata changed during selection",
                ));
            }
            let observation = self
                .observe_reader_inventory(
                    canonical,
                    value.repository_source.identity(),
                    &value.inventory.entries,
                )
                .ok();
            value.observe_repository_freshness(
                observation
                    .as_ref()
                    .map(|observation| &observation.repository),
            );
            if let Some(comparisons) = comparisons {
                comparisons.observe(&value, observation);
            }
            Ok(vec![value])
        })();
        (result, decodes)
    }

    fn analyze_repository_change_basis(
        &self,
        project_id: ProjectId,
        excluded_paths: Vec<String>,
        unavailable: &'static str,
    ) -> Result<RepositoryChangeBasis, Error> {
        // The persisted snapshot remains complete. Only the observation fields
        // needed by Work consumers survive this request-owned analysis result.
        Ok(self
            .analyze(project_id, excluded_paths)?
            .value
            .ok_or_else(|| Error::new(unavailable))?
            .analysis
            .change_basis()
            .into_owned())
    }

    fn load_repository_change_basis(
        &self,
        project_id: ProjectId,
        analysis_id: AnalysisSnapshotId,
    ) -> Result<RepositoryChangeBasis, Error> {
        let path = self
            .layout
            .analysis_project_dir(project_id)
            .join(format!("{analysis_id}.json"));
        let value = crate::analysis_io::read_repository_change_basis(&path)?;
        if value.identity != analysis_id || value.project.identity() != project_id {
            return Err(Error::new(
                "baseline Analysis Snapshot identity or Project binding is incompatible",
            ));
        }
        Ok(value)
    }

    pub(crate) fn load_analysis_snapshot(
        &self,
        project_id: ProjectId,
        analysis_id: AnalysisSnapshotId,
    ) -> Result<AnalysisSnapshot, Error> {
        let path = self
            .layout
            .analysis_project_dir(project_id)
            .join(format!("{analysis_id}.json"));
        let value = read_analysis(&path)?;
        if value.identity != analysis_id || value.project.identity() != project_id {
            return Err(Error::new(
                "baseline Analysis Snapshot identity or Project binding is incompatible",
            ));
        }
        Ok(value)
    }
}

fn analysis_read_issue(
    project_id: ProjectId,
    error: &Error,
) -> volicord_projections::ProjectionIssue {
    volicord_projections::ProjectionIssue {
        kind: volicord_projections::ProjectionIssueKind::FailedCapability,
        identity: project_id.to_string(), affected_scope: "derived_analysis".into(),
        reason: format!("Stored analysis is unavailable: {error}. Canonical memory remains readable; run volicord doctor repair from the bound repository."), omitted_count: 0,
    }
}

fn validate_analysis(
    path: &Path,
    project: ProjectId,
) -> Result<AnalysisValidationReceipt, AnalysisValidationFailure> {
    AnalysisValidationReceipt::read(path, project, |manifest| {
        audit_analysis_from_manifest(path, manifest)
    })
    .map(|(_, receipt)| receipt)
}

fn candidate_dependency_failure_from_inquiry(
    kind: volicord_inquiry::ErrorKind,
) -> CandidateDependencyFailureKind {
    match kind {
        volicord_inquiry::ErrorKind::UnsupportedVersion => {
            CandidateDependencyFailureKind::Unsupported
        }
        volicord_inquiry::ErrorKind::CorruptState => CandidateDependencyFailureKind::Corrupt,
        volicord_inquiry::ErrorKind::StorageUnavailable | volicord_inquiry::ErrorKind::NotFound => {
            CandidateDependencyFailureKind::Unavailable
        }
        _ => CandidateDependencyFailureKind::Failed,
    }
}

fn candidate_dependency_failure_from_error(error: &Error) -> CandidateDependencyFailureKind {
    let mut current: Option<&(dyn StdError + 'static)> = Some(error);
    while let Some(cause) = current {
        if let Some(candidate) = cause.downcast_ref::<volicord_inquiry::Error>() {
            return candidate_dependency_failure_from_inquiry(candidate.kind());
        }
        if let Some(canonical) = cause.downcast_ref::<volicord_context::Error>() {
            return match canonical.kind() {
                volicord_context::ErrorKind::UnsupportedVersion => {
                    CandidateDependencyFailureKind::Unsupported
                }
                volicord_context::ErrorKind::CorruptState => {
                    CandidateDependencyFailureKind::Corrupt
                }
                volicord_context::ErrorKind::RepairRequired => {
                    CandidateDependencyFailureKind::RepairRequired
                }
                volicord_context::ErrorKind::StorageUnavailable
                | volicord_context::ErrorKind::NotFound => {
                    CandidateDependencyFailureKind::Unavailable
                }
                _ => CandidateDependencyFailureKind::Failed,
            };
        }
        current = cause.source();
    }
    CandidateDependencyFailureKind::Failed
}

fn validate_verification_drafts(values: &[CommandVerificationDraft]) -> Result<(), Error> {
    for value in values {
        if value.state == VerificationState::NotRun {
            if value.captured_source_id.is_some()
                || value.command_label.is_some()
                || value.command_invocation.is_some()
                || value.exit_code.is_some()
                || value.termination.is_some()
                || value.outcome.is_some()
            {
                return Err(Error::new(
                    "not-run verification cannot claim command execution or an outcome",
                ));
            }
            continue;
        }
        let label = value
            .command_label
            .as_deref()
            .ok_or_else(|| Error::new("executed verification needs a command label"))?;
        if label.is_empty() || label.chars().count() > 1_024 {
            return Err(Error::new(
                "verification command label must contain 1 to 1024 characters",
            ));
        }
        let invocation = value.command_invocation.as_deref().ok_or_else(|| {
            Error::new("executed verification needs the exact command invocation")
        })?;
        if invocation.is_empty() || invocation.len() > 16_384 {
            return Err(Error::new(
                "verification command invocation must contain 1 to 16384 UTF-8 bytes",
            ));
        }
        let outcome = value
            .outcome
            .as_deref()
            .ok_or_else(|| Error::new("executed verification needs an outcome"))?;
        if outcome.is_empty() || outcome.chars().count() > 16_384 {
            return Err(Error::new(
                "verification outcome must contain 1 to 16384 characters",
            ));
        }
        let termination = value
            .termination
            .ok_or_else(|| Error::new("executed verification needs a command termination"))?;
        match termination {
            volicord_context::CommandTermination::Exited if value.exit_code.is_none() => {
                return Err(Error::new(
                    "an exited verification command requires its actual exit code",
                ));
            }
            volicord_context::CommandTermination::Signaled
            | volicord_context::CommandTermination::SpawnFailed
            | volicord_context::CommandTermination::Indeterminate
                if value.exit_code.is_some() =>
            {
                return Err(Error::new(
                    "a non-exited verification command cannot claim an exit code",
                ));
            }
            _ => {}
        }
        if value.state == VerificationState::Passed
            && !(termination == volicord_context::CommandTermination::Exited
                && value.exit_code == Some(0))
        {
            return Err(Error::new(
                "passed verification requires an executed command that exited with code 0",
            ));
        }
        if value.state == VerificationState::Failed
            && termination == volicord_context::CommandTermination::Exited
            && value.exit_code == Some(0)
        {
            return Err(Error::new(
                "failed verification cannot claim a command that exited with code 0",
            ));
        }
    }
    Ok(())
}

fn command_invocation_fingerprint(invocation: &str) -> String {
    format!("sha256:{:x}", Sha256::digest(invocation.as_bytes()))
}

fn background_source(
    root: &RepositoryRoot,
    analysis: &AnalysisSnapshot,
    locator: &str,
    remaining: usize,
) -> Result<BackgroundSource, Error> {
    let resolved = root
        .resolve(locator)
        .map_err(|error| Error::with_source("background source path is invalid", error))?;
    if resolved.state() != RepositoryPathState::Existing || resolved.traversed_symlink() {
        return Err(Error::new(format!(
            "background source {locator:?} must be an existing non-symlink repository file"
        )));
    }
    let entry = analysis
        .inventory
        .entries
        .iter()
        .find(|entry| entry.area.path == locator && entry.entry_kind == EntryKind::File)
        .ok_or_else(|| {
            Error::new(format!(
                "background source {locator:?} is not a file in the current Analysis Snapshot"
            ))
        })?;
    if !entry
        .classifications
        .contains(&InventoryClassification::Included)
    {
        return Err(Error::new(format!(
            "background source {locator:?} is not included in the current Analysis Snapshot"
        )));
    }
    let limit = remaining.min(BACKGROUND_SOURCE_BYTE_LIMIT);
    let limit_message = if remaining < BACKGROUND_SOURCE_BYTE_LIMIT {
        format!(
            "background request exceeds the {BACKGROUND_REQUEST_BYTE_LIMIT} byte Source-body limit"
        )
    } else {
        format!("background Source {locator:?} exceeds the {BACKGROUND_SOURCE_BYTE_LIMIT} byte file limit")
    };
    if entry.size_bytes.is_some_and(|size| size > limit as u64) {
        return Err(Error::new(limit_message));
    }
    let bytes = root
        .read_bounded_regular_file(resolved.relative(), limit)
        .map_err(|error| {
            Error::with_source(
                format!("cannot read background Source {locator:?} within the {limit} byte budget"),
                error,
            )
        })?;
    let content_sha256 = format!("{:x}", Sha256::digest(&bytes));
    if entry.content_sha256.as_deref() != Some(content_sha256.as_str()) {
        return Err(Error::new(format!(
            "background source {locator:?} changed after the current Analysis Snapshot; analyze again before preparing transmission"
        )));
    }
    let body = String::from_utf8(bytes)
        .map_err(|error| Error::with_source("background source is not UTF-8 text", error))?;
    Ok(BackgroundSource {
        source: analysis.repository_source.clone(),
        locator: locator.to_owned(),
        class: provider_source_class(entry),
        body,
    })
}

fn provider_source_class(entry: &InventoryEntry) -> SourceClass {
    if entry
        .classifications
        .contains(&InventoryClassification::Binary)
    {
        SourceClass::Binary
    } else if entry
        .classifications
        .contains(&InventoryClassification::Generated)
    {
        SourceClass::Generated
    } else if entry
        .classifications
        .contains(&InventoryClassification::Vendor)
    {
        SourceClass::Vendor
    } else if entry
        .classifications
        .contains(&InventoryClassification::Configuration)
        || entry
            .classifications
            .contains(&InventoryClassification::Manifest)
        || entry
            .classifications
            .contains(&InventoryClassification::WorkspaceManifest)
    {
        SourceClass::Configuration
    } else if entry
        .classifications
        .contains(&InventoryClassification::Document)
    {
        SourceClass::Document
    } else {
        SourceClass::Source
    }
}

fn provider_guarded_scope(record: &ProviderRequestRecord) -> Vec<String> {
    let mut scope = vec![
        format!("provider_request:{}", record.id),
        format!("repository_snapshot:{}", record.repository_snapshot),
        format!("analysis_snapshot:{}", record.analysis_snapshot),
        format!("purpose:{}", record.purpose),
        format!("capability:{}", record.requested_capability),
    ];
    scope.extend(record.manifest.iter().map(|entry| {
        format!(
            "source:{};class:{};scope:{};filter:{};original_bytes:{};filtered_lines:{}",
            entry.locator,
            source_class_slug(entry.class),
            scope_outcome_slug(entry.scope_outcome),
            filter_outcome_slug(entry.filter_outcome),
            entry.original_bytes,
            entry.filtered_line_count,
        )
    }));
    scope
}

const fn source_class_slug(class: SourceClass) -> &'static str {
    match class {
        SourceClass::Source => "source",
        SourceClass::Generated => "generated",
        SourceClass::Vendor => "vendor",
        SourceClass::Binary => "binary",
        SourceClass::Configuration => "configuration",
        SourceClass::Document => "document",
    }
}

const fn scope_outcome_slug(outcome: volicord_privacy::ScopeOutcome) -> &'static str {
    match outcome {
        volicord_privacy::ScopeOutcome::Included => "included",
        volicord_privacy::ScopeOutcome::Excluded => "excluded",
        volicord_privacy::ScopeOutcome::OutsideRequestedScope => "outside_requested_scope",
        volicord_privacy::ScopeOutcome::OutsideOptInScope => "outside_opt_in_scope",
    }
}

const fn filter_outcome_slug(outcome: volicord_privacy::FilterOutcome) -> &'static str {
    match outcome {
        volicord_privacy::FilterOutcome::NotApplied => "not_applied",
        volicord_privacy::FilterOutcome::NoMatch => "no_match",
        volicord_privacy::FilterOutcome::Filtered => "filtered",
    }
}

fn empty_applicability(project_id: ProjectId) -> ApplicabilityQuery {
    ApplicabilityQuery {
        project_id,
        paths: Vec::new(),
        components: Vec::new(),
        work_contexts: Vec::new(),
        current_assumptions: Vec::new(),
        met_revisit_triggers: Vec::new(),
    }
}

fn empty_partial() -> PartialOutcome {
    PartialOutcome {
        completed_scopes: Vec::new(),
        partial_scopes: Vec::new(),
        failed_scopes: Vec::new(),
        omitted_scopes: Vec::new(),
    }
}

fn process_state(observation: &volicord_local_platform::ProcessObservation) -> OperationState {
    if observation.stop_trigger() == Some(ProcessStopTrigger::Timeout) {
        return OperationState::TimedOut;
    }
    if observation.stop_trigger() == Some(ProcessStopTrigger::Cancellation) {
        return OperationState::Cancelled;
    }
    if matches!(observation.cleanup(), ProcessTreeCleanup::Incomplete { .. }) {
        return OperationState::Indeterminate;
    }
    if observation.succeeded() {
        return OperationState::Succeeded;
    }
    match observation.completion() {
        ProcessCompletion::Exited(
            ProcessTermination::ExitCode(0) | ProcessTermination::Unknown,
        )
        | ProcessCompletion::ObservationFailed {
            termination: ProcessTermination::Unknown,
            ..
        } => OperationState::Indeterminate,
        ProcessCompletion::Exited(_) | ProcessCompletion::ObservationFailed { .. } => {
            OperationState::Failed
        }
    }
}

fn publish_analysis(
    destination: &Path,
    analysis: &AnalysisSnapshot,
    quarantine: Option<&Path>,
) -> Result<PublicationOutcome, Error> {
    let project_directory = destination
        .parent()
        .ok_or_else(|| Error::new("Analysis destination has no Project directory"))?;
    // Both encoders read the same immutable snapshot. The optional cache is
    // staged privately while the durable graph is encoded. Its name only
    // becomes visible after all mandatory blobs have been published.
    let (encoded, staged_cache) = std::thread::scope(|scope| {
        let cache_worker = std::thread::Builder::new()
            .name("analysis-read-cache".into())
            .spawn_scoped(scope, || stage_analysis_cache(project_directory, analysis));
        let encoded = crate::analysis_io::reusable_base_values(
            project_directory,
            analysis.project.identity(),
        )
        .and_then(|base_values| encode_analysis(analysis, base_values));
        let cache = match cache_worker {
            Ok(worker) => worker.join().ok().and_then(Result::ok),
            Err(_) if encoded.is_ok() => stage_analysis_cache(project_directory, analysis).ok(),
            Err(_) => None,
        };
        Ok::<_, Error>((encoded?, cache))
    })?;
    let blob_directory = crate::analysis_io::blob_dir(destination)?;
    volicord_local_platform::ensure_private_directory(&blob_directory).map_err(|error| {
        Error::with_source("cannot create private Analysis blob directory", error)
    })?;
    for (hash, shape) in &encoded.shapes {
        publish_content_blob(
            &blob_directory.join(format!("{hash}.shape")),
            shape,
            quarantine,
        )?;
    }
    publish_content_blob(
        &blob_directory.join(format!("{}.values", encoded.values_hash)),
        &encoded.values,
        quarantine,
    )?;
    publish_content_blob(
        &blob_directory.join(format!("{}.metadata", encoded.metadata_hash)),
        &encoded.metadata,
        quarantine,
    )?;
    let mut manifest = encoded.into_manifest();
    manifest.cache_sha256 = staged_cache.and_then(|(stage, file)| {
        install_analysis_cache(project_directory, analysis.identity, stage, file).ok()
    });
    publish_bytes_no_replace(destination, &manifest.encode()?)
}

fn stage_analysis_cache(
    project_directory: &Path,
    analysis: &AnalysisSnapshot,
) -> Result<(PublicationStage, fs::File), Error> {
    let cache_directory = project_directory.join("cache");
    volicord_local_platform::ensure_private_directory(&cache_directory).map_err(|error| {
        Error::with_source("cannot create private Analysis cache directory", error)
    })?;
    let (stage, mut file) = PublicationStage::create_file(&cache_directory)?;
    write_analysis_cache(&mut file, analysis)?;
    file.sync_all()
        .map_err(|error| Error::with_source("cannot synchronize Analysis read cache", error))?;
    Ok((stage, file))
}

fn install_analysis_cache(
    project_directory: &Path,
    identity: AnalysisSnapshotId,
    stage: PublicationStage,
    mut file: fs::File,
) -> Result<String, Error> {
    file.rewind()
        .map_err(|error| Error::with_source("cannot rewind Analysis read cache", error))?;
    let hash = digest_reader(&mut file)
        .map_err(|error| Error::with_source("cannot hash Analysis read cache", error))?;
    drop(file);
    let destination = analysis_cache_path(project_directory, identity, &hash);
    if stage.install_outcome(&destination)? == NoReplacePublicationOutcome::DestinationExists
        && digest_file(&destination)? != hash
    {
        return Err(Error::new(
            "Analysis read cache content identity is corrupt",
        ));
    }
    Ok(hash)
}

enum ExistingAnalysisBlob {
    Missing,
    Verified,
    Damaged(fs::Metadata),
}

fn publish_content_blob(
    destination: &Path,
    bytes: &[u8],
    quarantine: Option<&Path>,
) -> Result<(), Error> {
    let existing = inspect_analysis_blob(destination, bytes)?;
    if matches!(existing, ExistingAnalysisBlob::Verified) {
        return Ok(());
    }
    if matches!(existing, ExistingAnalysisBlob::Damaged(_)) && quarantine.is_none() {
        return Err(Error::new("Analysis content-addressed blob collision"));
    }
    let parent = destination
        .parent()
        .ok_or_else(|| Error::new("Analysis blob has no parent"))?;
    let (stage, mut file) = PublicationStage::create_file(parent)?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|error| Error::with_source("cannot write staged Analysis blob", error))?;
    if let (ExistingAnalysisBlob::Damaged(original), Some(quarantine)) = (existing, quarantine) {
        file.rewind()
            .map_err(|error| Error::with_source("cannot rewind staged Analysis blob", error))?;
        if !verify_analysis_blob_bytes(file, bytes)? {
            return Err(Error::new("staged replacement Analysis blob changed"));
        }
        return stage.replace_damaged_blob(destination, &original, quarantine);
    }
    drop(file);
    if stage.install_outcome(destination)? == NoReplacePublicationOutcome::DestinationExists
        && !matches!(
            inspect_analysis_blob(destination, bytes)?,
            ExistingAnalysisBlob::Verified
        )
    {
        return Err(Error::new(
            "Analysis content-addressed blob changed during publication",
        ));
    }
    Ok(())
}

fn inspect_analysis_blob(path: &Path, bytes: &[u8]) -> Result<ExistingAnalysisBlob, Error> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(ExistingAnalysisBlob::Missing)
        }
        Err(error) => {
            return Err(Error::with_source(
                "cannot inspect existing Analysis blob",
                error,
            ))
        }
    };
    if metadata.is_dir() {
        return Err(Error::new(
            "Analysis content-addressed blob path is a directory",
        ));
    }
    if !metadata.is_file() {
        return Ok(ExistingAnalysisBlob::Damaged(metadata));
    }
    let file = volicord_local_platform::open_regular_file(path)
        .map_err(|error| Error::with_source("cannot open existing Analysis blob", error))?;
    let opened = file
        .metadata()
        .map_err(|error| Error::with_source("cannot identify existing Analysis blob", error))?;
    if !same_filesystem_entry(&metadata, &opened) {
        return Err(Error::new("Analysis blob changed before verification"));
    }
    if verify_analysis_blob_bytes(file, bytes)? {
        Ok(ExistingAnalysisBlob::Verified)
    } else {
        Ok(ExistingAnalysisBlob::Damaged(metadata))
    }
}

fn verify_analysis_blob_bytes(mut file: fs::File, expected: &[u8]) -> Result<bool, Error> {
    let read_error = |error| Error::with_source("cannot verify existing Analysis blob", error);
    if file.metadata().map_err(read_error)?.len() != expected.len() as u64 {
        return Ok(false);
    }
    let mut buffer = [0; 64 * 1024];
    for chunk in expected.chunks(buffer.len()) {
        file.read_exact(&mut buffer[..chunk.len()])
            .map_err(read_error)?;
        if buffer[..chunk.len()] != *chunk {
            return Ok(false);
        }
    }
    Ok(file.read(&mut buffer[..1]).map_err(read_error)? == 0)
}

struct StoredAnalysis {
    path: PathBuf,
    detached_manifests: u64,
    maintenance_diagnostic: Option<String>,
}

impl StoredAnalysis {
    fn after_publication(path: PathBuf, detached_manifests: u64, maintenance: Vec<Error>) -> Self {
        let maintenance_diagnostic = (!maintenance.is_empty()).then(|| {
            let failures = maintenance
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>();
            format!(
                "Analysis published with incomplete storage maintenance: {}",
                failures.join("\n")
            )
        });
        Self {
            path,
            detached_manifests,
            maintenance_diagnostic,
        }
    }
}

fn collect_orphan_analysis_files(project_directory: &Path, project_id: ProjectId) -> Vec<Error> {
    let mut reachable = BTreeSet::new();
    let mut cached = BTreeMap::new();
    let mut uncertain_cache_owners = BTreeSet::new();
    let mut reachability_error = None;
    let paths = match analysis_manifest_paths(project_directory) {
        Ok(paths) => paths,
        Err(error) => return vec![error],
    };
    for path in paths {
        match read_project_manifest(&path, project_id) {
            Ok(manifest) => {
                cached.insert(
                    (manifest.generated_at_unix_micros, manifest.identity),
                    manifest.cache_path(project_directory),
                );
                reachable.extend(manifest.blob_names());
            }
            Err(error) => {
                // Durable blobs may be shared by any snapshot. Cache names bind
                // to one identity, so other snapshots can still be pruned.
                reachability_error.get_or_insert_with(|| {
                    Error::with_source("cannot establish Analysis blob reachability", error)
                });
                if let Some(identity) = analysis_manifest_name(&path) {
                    uncertain_cache_owners.insert(identity.to_owned());
                }
                if let Ok(header) = AnalysisHeader::read(&path, project_id) {
                    cached.insert((header.generated_at_unix_micros, header.identity), None);
                }
            }
        }
    }
    let retained_caches: BTreeSet<_> = cached
        .values()
        .take(1)
        .chain(cached.values().rev().take(1))
        .flatten()
        .collect();
    let blobs = reachability_error.map_or_else(
        || {
            collect_managed_analysis_files(project_directory, AnalysisArea::Blobs, |name| {
                !reachable.contains(name)
            })
        },
        Err,
    );
    let cache_directory = project_directory.join(AnalysisArea::Cache.name());
    let caches = collect_managed_analysis_files(project_directory, AnalysisArea::Cache, |name| {
        !name
            .split_once('-')
            .is_some_and(|(owner, _)| uncertain_cache_owners.contains(owner))
            && !retained_caches.contains(&cache_directory.join(name))
    });
    [blobs, caches]
        .into_iter()
        .filter_map(Result::err)
        .collect()
}

fn collect_managed_analysis_files(
    project_directory: &Path,
    area: AnalysisArea,
    is_orphan: impl Fn(&str) -> bool,
) -> Result<(), Error> {
    let directory = project_directory.join(area.name());
    let problem = |error| {
        Error::with_source(
            format!("cannot collect Analysis files in {}", directory.display()),
            error,
        )
    };
    match fs::symlink_metadata(&directory) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(problem(error)),
        Ok(metadata) if !metadata.is_dir() => {
            return Err(Error::new(format!(
                "Analysis storage is not a directory: {}",
                directory.display()
            )))
        }
        Ok(_) => {}
    }
    let mut error = None;
    for entry in fs::read_dir(&directory).map_err(problem)? {
        let result = (|| {
            let entry = entry?;
            if entry.file_name().to_str().is_some_and(|name| {
                area.managed_file(name)
                    .is_some_and(|kind| kind == ManagedAnalysisFile::Stage || is_orphan(name))
            }) {
                if !entry.file_type()?.is_file() {
                    return Err(std::io::Error::other(format!(
                        "managed Analysis path is not a regular file: {}",
                        entry.path().display()
                    )));
                }
                fs::remove_file(entry.path())?;
            }
            Ok(())
        })();
        if let Err(issue) = result {
            error.get_or_insert_with(|| problem(issue));
        }
    }
    error.map_or(Ok(()), Err)
}

pub(crate) fn publish_bytes_no_replace(
    destination: &Path,
    bytes: &[u8],
) -> Result<PublicationOutcome, Error> {
    publish_with(destination, |file| file.write_all(bytes))
}

fn publish_document_directory(
    destination: &Path,
    members: [(&str, &[u8]); 2],
) -> Result<PublicationOutcome, Error> {
    if !destination.is_absolute() {
        return Err(Error::new("publication destination must be absolute"));
    }
    let parent = destination
        .parent()
        .ok_or_else(|| Error::new("publication destination has no parent"))?;
    fs::create_dir_all(parent)
        .map_err(|error| Error::with_source("cannot create publication directory", error))?;
    let staging = parent.join(format!(".volicord-publish-{}.tmp", new_operation_id()?));
    let mut builder = fs::DirBuilder::new();
    #[cfg(target_os = "linux")]
    builder.mode(0o700);
    builder
        .create(&staging)
        .map_err(|error| Error::with_source("cannot create staged document directory", error))?;
    let stage = PublicationStage::open(staging)?;
    let mut size = 0;
    for (name, bytes) in members {
        let mut options = OpenOptions::new();
        options.create_new(true).write(true);
        #[cfg(target_os = "linux")]
        options.mode(0o600);
        let mut file = options
            .open(stage.path.join(name))
            .map_err(|error| Error::with_source("cannot create staged document file", error))?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|error| Error::with_source("cannot write staged document file", error))?;
        size += bytes.len() as u64;
    }
    fs::File::open(&stage.path)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| Error::with_source("cannot synchronize staged documents", error))?;
    stage.install(destination, size)
}

fn publish_with(
    destination: &Path,
    write: impl FnOnce(&mut fs::File) -> std::io::Result<()>,
) -> Result<PublicationOutcome, Error> {
    if !destination.is_absolute() {
        return Err(Error::new("publication destination must be absolute"));
    }
    let parent = destination
        .parent()
        .ok_or_else(|| Error::new("publication destination has no parent"))?;
    fs::create_dir_all(parent)
        .map_err(|error| Error::with_source("cannot create publication directory", error))?;
    let (stage, mut file) = PublicationStage::create_file(parent)?;
    write(&mut file)
        .and_then(|_| file.sync_all())
        .map_err(|error| {
            Error::with_source("cannot durably write publication temporary file", error)
        })?;
    let bytes = file
        .metadata()
        .map_err(|error| Error::with_source("cannot inspect publication size", error))?
        .len();
    drop(file);
    stage.install(destination, bytes)
}

struct PublicationStage {
    path: PathBuf,
    identity: fs::Metadata,
    cleanup_required: bool,
}

impl PublicationStage {
    fn create_file(parent: &Path) -> Result<(Self, fs::File), Error> {
        let path = parent.join(format!(".volicord-publish-{}.tmp", new_operation_id()?));
        let mut options = OpenOptions::new();
        options.create_new(true).read(true).write(true);
        #[cfg(target_os = "linux")]
        options.mode(0o600);
        let file = options.open(&path).map_err(|error| {
            Error::with_source("cannot create publication temporary file", error)
        })?;
        let identity = file.metadata().map_err(|error| {
            Error::with_source("cannot identify publication temporary file", error)
        })?;
        Ok((
            Self {
                path,
                identity,
                cleanup_required: true,
            },
            file,
        ))
    }

    fn open(path: PathBuf) -> Result<Self, Error> {
        let identity = fs::symlink_metadata(&path).map_err(|error| {
            Error::with_source("cannot identify staged publication directory", error)
        })?;
        Ok(Self {
            path,
            identity,
            cleanup_required: true,
        })
    }

    fn install(self, destination: &Path, bytes: u64) -> Result<PublicationOutcome, Error> {
        publication_outcome(destination, bytes, self.install_outcome(destination)?)
    }

    fn install_outcome(mut self, destination: &Path) -> Result<NoReplacePublicationOutcome, Error> {
        if !self.owns_entry() {
            return Err(Error::new("staged publication entry changed"));
        }
        let result = if self.identity.is_dir() {
            volicord_local_platform::publish_directory_no_replace(&self.path, destination)
        } else {
            publish_file_no_replace(&self.path, destination)
        };
        self.cleanup_required = match &result {
            Ok(NoReplacePublicationOutcome::Published { .. }) => false,
            Err(error) => error.effect() == NoReplacePublicationEffect::NamesUnchanged,
            Ok(NoReplacePublicationOutcome::DestinationExists) => true,
        };
        result.map_err(|error| Error::with_source("no-replace publication failed", error))
    }

    fn replace_damaged_blob(
        self,
        destination: &Path,
        damaged: &fs::Metadata,
        quarantine: &Path,
    ) -> Result<(), Error> {
        let original_is_named = |path: &Path| {
            fs::symlink_metadata(path)
                .is_ok_and(|metadata| same_filesystem_entry(&metadata, damaged))
        };
        if !self.owns_entry() || !original_is_named(destination) {
            return Err(Error::new("Analysis blob changed before repair"));
        }
        volicord_local_platform::ensure_private_directory(quarantine).map_err(|error| {
            Error::with_source("cannot prepare Analysis blob quarantine", error)
        })?;
        let name = destination
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or_else(|| Error::new("damaged Analysis blob has no file name"))?;
        let saved = quarantine.join(format!("{}-{name}", new_operation_id()?));
        fs::hard_link(destination, &saved).map_err(|error| {
            Error::with_source("cannot isolate the damaged Analysis blob", error)
        })?;
        if !original_is_named(&saved) {
            return Err(Error::new("Analysis blob changed while being isolated"));
        }
        fs::File::open(quarantine)
            .and_then(|directory| directory.sync_all())
            .map_err(|error| {
                Error::with_source("cannot synchronize isolated Analysis blob", error)
            })?;
        if !self.owns_entry() || !original_is_named(destination) {
            return Err(Error::new("Analysis blob changed before replacement"));
        }
        fs::rename(&self.path, destination).map_err(|error| {
            Error::with_source("cannot replace the damaged Analysis blob", error)
        })?;
        let parent = destination
            .parent()
            .ok_or_else(|| Error::new("Analysis blob has no parent"))?;
        fs::File::open(parent)
            .and_then(|directory| directory.sync_all())
            .map_err(|error| {
                Error::with_source("cannot synchronize the repaired Analysis blob", error)
            })
    }

    fn owns_entry(&self) -> bool {
        fs::symlink_metadata(&self.path)
            .is_ok_and(|named| same_filesystem_entry(&named, &self.identity))
    }
}

fn same_filesystem_entry(left: &fs::Metadata, right: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    left.dev() == right.dev() && left.ino() == right.ino()
}

impl Drop for PublicationStage {
    fn drop(&mut self) {
        if self.cleanup_required && self.owns_entry() {
            if self.identity.is_dir() {
                let _ = fs::remove_dir_all(&self.path);
            } else {
                let _ = fs::remove_file(&self.path);
            }
        }
    }
}

fn publication_outcome(
    destination: &Path,
    bytes: u64,
    outcome: NoReplacePublicationOutcome,
) -> Result<PublicationOutcome, Error> {
    let durability = match outcome {
        NoReplacePublicationOutcome::DestinationExists => {
            return Err(Error::new("publication destination already exists"));
        }
        NoReplacePublicationOutcome::Published {
            durability: DirectoryEntryDurability::ParentSynchronized,
        } => "parent_synchronized",
        NoReplacePublicationOutcome::Published {
            durability: DirectoryEntryDurability::ParentSynchronizationFailed,
        } => "parent_synchronization_failed",
        NoReplacePublicationOutcome::Published {
            durability: DirectoryEntryDurability::NotApplicable,
        } => "not_applicable",
    };
    Ok(PublicationOutcome {
        destination: destination.to_path_buf(),
        bytes,
        durability: durability.into(),
    })
}

pub(crate) fn projection_exclusions(entries: &[InventoryEntry]) -> Vec<String> {
    entries
        .iter()
        .filter(|entry| {
            entry
                .classifications
                .contains(&InventoryClassification::Excluded)
        })
        .map(|entry| entry.area.path.clone())
        .collect()
}

fn repository_observation_basis(root: &Path, observed_at: i64) -> Result<String, Error> {
    let layout = GitWorktreeLayout::resolve(root)
        .map_err(|error| Error::with_source("cannot resolve repository coordinate", error))?;
    let coordinate = layout
        .map(|value| {
            format!(
                "{}:{}",
                value.coordinate().clone_identity(),
                value.coordinate().worktree_identity()
            )
        })
        .unwrap_or_else(|| "non-git-repository".into());
    let mut digest = Sha256::new();
    digest.update((coordinate.len() as u64).to_be_bytes());
    digest.update(coordinate.as_bytes());
    Ok(format!(
        "local-observation:sha256:{:x}:at:{observed_at}",
        digest.finalize()
    ))
}

pub(crate) fn new_operation_id() -> Result<OperationId, Error> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|error| Error::with_source("operating-system randomness is unavailable", error))?;
    Ok(OperationId::from_bytes(bytes))
}

pub(crate) fn now_micros() -> Result<TimestampMicros, Error> {
    SystemClock
        .now()
        .map_err(|error| Error::with_source("system clock is unavailable", error))
}

fn duration_micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

fn classify_context_error(kind: volicord_context::ErrorKind) -> HealthIssueKind {
    match kind {
        volicord_context::ErrorKind::UnsupportedVersion => HealthIssueKind::Unsupported,
        volicord_context::ErrorKind::CorruptState => HealthIssueKind::Corrupt,
        volicord_context::ErrorKind::RepairRequired => HealthIssueKind::RepairRequired,
        volicord_context::ErrorKind::StorageUnavailable | volicord_context::ErrorKind::NotFound => {
            HealthIssueKind::Unavailable
        }
        _ => HealthIssueKind::Failed,
    }
}

fn open_health_store<T, E: StdError + Send + Sync + 'static>(
    path: &Path,
    open: impl FnOnce(&Path) -> Result<T, E>,
) -> Result<T, Error> {
    let secure = || {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let mut name = path.as_os_str().to_os_string();
            name.push(suffix);
            let file = PathBuf::from(name);
            match fs::symlink_metadata(&file) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(Error::with_source("cannot inspect store file", error)),
                Ok(_) => volicord_local_platform::ensure_private_file(&file)
                    .map_err(|error| Error::with_source("store file is not private", error))?,
            }
        }
        Ok(())
    };
    secure()?;
    let result = open(path).map_err(|error| Error::with_source(error.to_string(), error));
    secure()?;
    result
}

fn classify_health_error(error: &Error) -> HealthIssueKind {
    let mut cause: Option<&(dyn StdError + 'static)> = Some(error);
    while let Some(value) = cause {
        if let Some(error) = value.downcast_ref::<volicord_context::Error>() {
            return classify_context_error(error.kind());
        }
        if let Some(error) = value.downcast_ref::<volicord_inquiry::Error>() {
            return match error.kind() {
                volicord_inquiry::ErrorKind::UnsupportedVersion => HealthIssueKind::Unsupported,
                volicord_inquiry::ErrorKind::CorruptState => HealthIssueKind::Corrupt,
                volicord_inquiry::ErrorKind::StorageUnavailable
                | volicord_inquiry::ErrorKind::NotFound => HealthIssueKind::Unavailable,
                _ => HealthIssueKind::Failed,
            };
        }
        if let Some(error) = value.downcast_ref::<volicord_privacy::Error>() {
            return match error.kind() {
                volicord_privacy::ErrorKind::CorruptState => HealthIssueKind::Corrupt,
                volicord_privacy::ErrorKind::StorageUnavailable
                | volicord_privacy::ErrorKind::NotFound => HealthIssueKind::Unavailable,
                _ => HealthIssueKind::Failed,
            };
        }
        cause = value.source();
    }
    HealthIssueKind::Failed
}

fn canonical_record_parts(record: CanonicalRecordId) -> (String, String) {
    let kind = match record {
        CanonicalRecordId::Project(_) => "project",
        CanonicalRecordId::Source(_) => "source",
        CanonicalRecordId::Question(_) => "question",
        CanonicalRecordId::Decision(_) => "decision",
        CanonicalRecordId::ContextItem(_) => "context_item",
        CanonicalRecordId::Checkpoint(_) => "checkpoint",
    };
    let mut identity = String::with_capacity(32);
    for byte in record.as_bytes() {
        use std::fmt::Write as _;
        let _ = write!(identity, "{byte:02x}");
    }
    (kind.to_owned(), identity)
}

fn mark_forgetting_repair_required(
    forgetting: &mut ForgettingStore,
    operation: ForgettingOperationRecord,
    replayed: bool,
    candidate_cleanup_completed: bool,
    managed_derived_cleanup_completed: bool,
    diagnostic: String,
) -> Result<ForgettingOutcome, Error> {
    let operation = forgetting.mark_repair_required(
        operation.operation_id,
        candidate_cleanup_completed,
        managed_derived_cleanup_completed,
        false,
        now_micros()?.as_unix_micros(),
    )?;
    Ok(forgetting_outcome(&operation, replayed, Some(diagnostic)))
}

fn forgetting_outcome(
    operation: &ForgettingOperationRecord,
    replayed: bool,
    diagnostic: Option<String>,
) -> ForgettingOutcome {
    let (record_kind, identity) = canonical_record_parts(operation.record);
    ForgettingOutcome {
        operation_id: operation.operation_id,
        record_kind,
        identity,
        state: operation.state,
        canonical_committed: operation.state != ForgettingState::Prepared,
        candidate_cleanup_completed: operation.candidate_cleanup_completed,
        managed_derived_cleanup_completed: operation.managed_derived_cleanup_completed,
        residue_verified: operation.residue_verified,
        replayed,
        provider_deletion: ProviderDeletionOutcome::NotRequested,
        diagnostic,
    }
}

pub(crate) fn parse_identity(value: &str) -> Result<[u8; 16], Error> {
    volicord_context::decode_hex_identity(value).map_err(|error| Error::new(error.to_string()))
}

pub(crate) fn select_document(set: &DocumentSet, kind: DocumentKind) -> &GeneratedDocument {
    match kind {
        DocumentKind::ProjectArchitectureGuide => &set.project_architecture_guide,
        DocumentKind::DecisionReport => &set.decision_report,
        DocumentKind::ImplementationPlan => &set.implementation_plan,
        DocumentKind::HandoffResume => &set.handoff_resume,
    }
}

fn current_goal_id(canonical: &CanonicalReadBasis) -> Option<ContextItemId> {
    canonical
        .context_items
        .iter()
        .filter(|item| item.role == ContextItemRole::Goal)
        .max_by_key(|item| (item.recorded_at, item.id))
        .map(|item| item.id)
}

fn baseline_required(project_id: ProjectId, goal_context_id: ContextItemId) -> WorkflowDirective {
    WorkflowDirective {
        stage: WorkflowStage::RepositoryBaseline,
        disposition: WorkflowDisposition::BaselineRequired,
        required_next_action: Some(workflow_action("repository_analyze", None)),
        blocks_ordinary_work: true,
        reason: "capture a fresh pre-work repository Analysis Snapshot for this bounded work"
            .into(),
        satisfied_basis_identities: vec![
            workflow_basis("project", project_id.to_string()),
            workflow_basis("goal_context", goal_context_id.to_string()),
        ],
        unresolved_requirements: vec![workflow_requirement(
            None,
            "an exact pre-work Analysis Snapshot must be retained before ordinary repository work",
            Vec::new(),
        )],
    }
}

fn learning_deliberation_outcome(
    record: &CandidateRecord,
) -> Result<LearningDeliberationOutcome, Error> {
    let state = record
        .content
        .as_ref()
        .and_then(|content| content.learning_deliberation.as_ref())
        .map(|deliberation| deliberation.state.clone())
        .ok_or_else(|| Error::new("Learning Deliberation content is unavailable"))?;
    Ok(LearningDeliberationOutcome {
        deliberation_candidate_id: record.id,
        revision: record.revision,
        state,
    })
}

// Shared by the ready workflow projection and Codex SessionStart so readiness
// carries its continuation boundary wherever the active agent encounters it.
fn change_basis_excluded_paths(baseline: &RepositoryChangeBasis) -> Vec<String> {
    baseline
        .inventory
        .entries
        .iter()
        .filter(|entry| {
            entry
                .classifications
                .contains(&InventoryClassification::Excluded)
        })
        .map(|entry| entry.area.path.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn checkpoint_review_candidate(
    candidates: &[CandidateRecord],
    goal: ContextItemId,
    baseline: AnalysisSnapshotId,
) -> Option<&CandidateRecord> {
    candidates
        .iter()
        .filter(|candidate| {
            candidate.kind == CandidateKind::MaterialityReview
                && matches!(
                    candidate.disposition,
                    CandidateDisposition::PendingOrRetained
                )
                && candidate.content.is_some()
        })
        .max_by_key(|candidate| {
            let exact = candidate
                .content
                .as_ref()
                .and_then(|content| content.materiality_review.as_ref())
                .is_some_and(|review| {
                    review.goal_context_id == goal
                        && review.baseline_analysis_snapshot_id == baseline
                });
            // A nonmatching candidate remains available to explain the Goal or
            // baseline mismatch when no exact basis exists.
            (exact, candidate.created_at, candidate.id)
        })
}

pub(crate) const WORK_AUTHORITY_CONTINUATION: &str = "ready_for_work covers only current authority and bound executable scope. Check each new path, component, work context, or coupled artifact. Bind uncovered scope with materiality_review inspect before its first affected write. New material outcomes require Discovery/Materiality reevaluation. If Review/Discovery authority changes or binding becomes stale/invalid, stop affected writes and follow workflow.required_next_action until unblocked. Keep the original baseline: post-work analysis cannot replace pre-work authority or certify earlier writes. Covered edits need no new review.";

fn workflow_from_authority(
    canonical: &CanonicalReadBasis,
    candidates: &CandidateReadBasis,
    authority: WorkAuthorityResult,
) -> WorkflowDirective {
    let mut satisfied_basis_identities = vec![
        workflow_basis("project", authority.project_id.to_string()),
        workflow_basis("goal_context", authority.goal_context_id.to_string()),
        workflow_basis(
            "baseline_analysis_snapshot",
            authority.baseline_analysis_snapshot_id.to_string(),
        ),
    ];
    if let Some(candidate_id) = authority.review_candidate_id {
        satisfied_basis_identities.push(workflow_basis(
            "materiality_review_candidate",
            candidate_id.to_string(),
        ));
    }
    if let Some(candidate_id) = authority.engineering_choice_discovery_candidate_id {
        satisfied_basis_identities.push(workflow_basis(
            "engineering_choice_discovery_candidate",
            candidate_id.to_string(),
        ));
    }
    for candidate_id in &authority.learning_deliberation_candidate_ids {
        satisfied_basis_identities.push(workflow_basis(
            "learning_deliberation_candidate",
            candidate_id.to_string(),
        ));
    }
    for decision_id in authority
        .satisfied_requirements
        .iter()
        .flat_map(|requirement| requirement.decision_basis.iter())
    {
        satisfied_basis_identities.push(workflow_basis("decision", decision_id.to_string()));
    }
    satisfied_basis_identities
        .sort_by(|left, right| (&left.kind, &left.identity).cmp(&(&right.kind, &right.identity)));
    satisfied_basis_identities.dedup();

    let unresolved_requirements = authority
        .unresolved_requirements
        .iter()
        .map(|requirement| {
            workflow_requirement(
                requirement.dimension_id.clone(),
                requirement.reason.clone(),
                requirement
                    .decision_basis
                    .iter()
                    .map(|id| workflow_basis("decision", id.to_string()))
                    .collect(),
            )
        })
        .collect::<Vec<_>>();

    let authority_next_action = authority.next_action;
    let (stage, disposition, required_next_action) = match authority.disposition {
        WorkAuthorityDisposition::ReviewMissing => (
            WorkflowStage::MaterialityReview,
            WorkflowDisposition::ReviewMissing,
            Some(workflow_action("materiality_review", Some("record"))),
        ),
        WorkAuthorityDisposition::ReviewInvalid
            if authority_next_action
                == Some(
                    volicord_inquiry::WorkAuthorityAction::ReassessEngineeringChoiceDiscovery,
                ) =>
        {
            (
                WorkflowStage::EngineeringChoiceDiscovery,
                WorkflowDisposition::EngineeringChoiceDiscoveryRequired,
                Some(workflow_action(
                    "engineering_choice_discovery",
                    Some("draft"),
                )),
            )
        }
        WorkAuthorityDisposition::ReviewInvalid => (
            WorkflowStage::MaterialityReview,
            WorkflowDisposition::ReviewInvalid,
            Some(workflow_action(
                "materiality_review",
                Some(
                    if authority_next_action
                        == Some(volicord_inquiry::WorkAuthorityAction::BindExecutableWorkScope)
                    {
                        "inspect"
                    } else {
                        "revise"
                    },
                ),
            )),
        ),
        WorkAuthorityDisposition::ExecutableScopeRequired => (
            WorkflowStage::MaterialityReview,
            WorkflowDisposition::ExecutableScopeRequired,
            Some(workflow_action("materiality_review", Some("inspect"))),
        ),
        WorkAuthorityDisposition::ResearchRequired => (
            WorkflowStage::ResearchOrPrototype,
            WorkflowDisposition::ResearchRequired,
            Some(workflow_action("materiality_review", Some("revise"))),
        ),
        WorkAuthorityDisposition::QuestionRequired => question_workflow(
            canonical,
            candidates,
            authority.review_candidate_id,
            &authority.unresolved_requirements,
        ),
        WorkAuthorityDisposition::LearningDeliberationPending => (
            WorkflowStage::LearningDeliberation,
            WorkflowDisposition::LearningDeliberationPending,
            Some(workflow_action(
                "learning_deliberation",
                Some("begin_or_continue"),
            )),
        ),
        WorkAuthorityDisposition::ReadyForWork => (
            WorkflowStage::ReadyForWork,
            WorkflowDisposition::ReadyForWork,
            Some(workflow_action("checkpoint_record", None)),
        ),
    };
    WorkflowDirective {
        stage,
        disposition,
        required_next_action,
        blocks_ordinary_work: authority.blocking,
        reason: if authority.disposition == WorkAuthorityDisposition::ReadyForWork {
            format!("{}. {WORK_AUTHORITY_CONTINUATION}", authority.reason)
        } else {
            authority.reason
        },
        satisfied_basis_identities,
        unresolved_requirements,
    }
}

fn question_workflow(
    canonical: &CanonicalReadBasis,
    candidates: &CandidateReadBasis,
    review_candidate_id: Option<CandidateId>,
    unresolved: &[volicord_inquiry::WorkAuthorityRequirement],
) -> (WorkflowStage, WorkflowDisposition, Option<WorkflowAction>) {
    let dimension_ids = unresolved
        .iter()
        .filter_map(|requirement| requirement.dimension_id.as_deref())
        .collect::<BTreeSet<_>>();
    let question_candidate = candidates
        .candidates
        .iter()
        .filter(|candidate| candidate.kind == CandidateKind::QuestionCandidate)
        .filter(|candidate| {
            candidate
                .content
                .as_ref()
                .and_then(|content| content.question.as_ref())
                .is_some_and(|question| {
                    dimension_ids.iter().any(|dimension_id| {
                        question
                            .affected_scope
                            .contains(&materiality_scope_token(dimension_id))
                    })
                })
        })
        .max_by_key(|candidate| (candidate.created_at, candidate.id));
    let Some(candidate) = question_candidate else {
        let action = review_candidate_id.map(|_| {
            workflow_action(
                "question_candidate",
                Some("submit_question_from_materiality"),
            )
        });
        return (
            WorkflowStage::QuestionCandidate,
            WorkflowDisposition::QuestionRequired,
            action,
        );
    };
    match candidate.disposition {
        CandidateDisposition::PendingOrRetained => {
            let research_state = candidate
                .content
                .as_ref()
                .and_then(|content| content.question.as_ref())
                .map(|question| question.research_state);
            if research_state == Some(volicord_context::QuestionResearchState::ResearchRequired) {
                (
                    WorkflowStage::QuestionCandidate,
                    WorkflowDisposition::CandidateResearchRequired,
                    Some(workflow_action(
                        "question_candidate",
                        Some("attach_repository_research"),
                    )),
                )
            } else {
                (
                    WorkflowStage::QuestionCandidate,
                    WorkflowDisposition::CandidatePromotionRequired,
                    Some(workflow_action(
                        "question_candidate",
                        Some("promote_question"),
                    )),
                )
            }
        }
        CandidateDisposition::Promoted {
            canonical_question_id,
            ..
        } => {
            if canonical
                .active_decisions
                .iter()
                .any(|decision| decision.decision.question_id == canonical_question_id)
            {
                (
                    WorkflowStage::MaterialityReview,
                    WorkflowDisposition::ReviewRevisionRequired,
                    Some(workflow_action("materiality_review", Some("revise"))),
                )
            } else {
                (
                    WorkflowStage::Inquiry,
                    WorkflowDisposition::UserResponseRequired,
                    Some(workflow_action("inquiry_frontier", None)),
                )
            }
        }
        CandidateDisposition::Dismissed { .. }
        | CandidateDisposition::ExpiredOrRetentionCleaned => (
            WorkflowStage::QuestionCandidate,
            WorkflowDisposition::QuestionRequired,
            Some(workflow_action(
                "question_candidate",
                Some("submit_question_from_materiality"),
            )),
        ),
    }
}

fn workflow_action(tool: &str, action: Option<&str>) -> WorkflowAction {
    WorkflowAction {
        tool: tool.into(),
        action: action.map(str::to_owned),
    }
}

fn workflow_basis(kind: &str, identity: String) -> WorkflowBasisIdentity {
    WorkflowBasisIdentity {
        kind: kind.into(),
        identity,
    }
}

fn workflow_requirement(
    dimension_id: Option<String>,
    reason: impl Into<String>,
    basis_identities: Vec<WorkflowBasisIdentity>,
) -> WorkflowRequirement {
    WorkflowRequirement {
        dimension_id,
        reason: reason.into(),
        basis_identities,
    }
}

fn projection_candidates(
    basis: Option<&CandidateReadBasis>,
    failure: Option<CandidateDependencyFailure>,
) -> CandidateProjectionInput<'_> {
    match (basis, failure) {
        (basis, Some(failure)) => CandidateProjectionInput::Degraded {
            usable_basis: basis,
            failure,
        },
        (Some(basis), None) => CandidateProjectionInput::Available(basis),
        (None, None) => CandidateProjectionInput::Degraded {
            usable_basis: None,
            failure: CandidateDependencyFailure {
                kind: CandidateDependencyFailureKind::Failed,
                affected_scope: "candidate_inspection".to_owned(),
                reason: "Candidate read completed without a readable basis".to_owned(),
            },
        },
    }
}

#[cfg(test)]
mod performance_tests {
    use super::*;

    #[test]
    fn unavailable_git_controls_allow_analysis_without_dirty_path_authority(
    ) -> Result<(), Box<dyn StdError>> {
        let home = tempfile::tempdir()?;
        let repository = home.path().join("repository");
        fs::create_dir(&repository)?;
        assert!(std::process::Command::new("git")
            .args(["init", "-q"])
            .arg(&repository)
            .status()?
            .success());
        fs::write(repository.join("main.py"), "def main():\n    return 0\n")?;
        let operations = LocalOperations::new(RuntimeLayout::new(home.path().join("runtime"))?);
        let project = operations
            .initialize_project("Git control files", Some(&repository))?
            .project
            .id;
        let git = repository.join(".git");
        let head = git.join("HEAD");
        let loose = git.join(
            fs::read_to_string(&head)?
                .trim()
                .strip_prefix("ref: ")
                .ok_or("HEAD reference")?,
        );
        let packed = git.join("packed-refs");
        for path in [head, loose, packed, git.join("config"), git.join("index")] {
            let saved = path.with_extension("saved");
            let present = path.exists();
            if present {
                fs::rename(&path, &saved)?;
            }
            assert!(std::process::Command::new("mkfifo")
                .arg(&path)
                .status()?
                .success());
            let outcome = operations
                .analyze(project, Vec::new())?
                .value
                .ok_or("Analysis")?;
            assert_eq!(
                outcome.analysis.repository_worktree,
                RepositoryWorktreeObservation::Unavailable
            );
            assert!(outcome
                .analysis
                .inventory
                .entries
                .iter()
                .any(|entry| entry.area.path == "main.py"));
            assert_eq!(read_analysis(&outcome.stored_at)?, outcome.analysis);
            fs::remove_file(&path)?;
            if present {
                fs::rename(saved, &path)?;
            }
        }
        fs::write(git.join("index"), b"unreadable Git index format")?;
        let outcome = operations
            .analyze(project, Vec::new())?
            .value
            .ok_or("Analysis")?;
        assert_eq!(
            outcome.analysis.repository_worktree,
            RepositoryWorktreeObservation::Unavailable
        );
        Ok(())
    }

    #[test]
    fn damaged_read_cache_does_not_block_a_new_analysis() -> Result<(), Box<dyn StdError>> {
        let home = tempfile::tempdir()?;
        let repository = home.path().join("repository");
        fs::create_dir(&repository)?;
        let input = repository.join("main.py");
        fs::write(&input, "def main():\n    return 0\n")?;
        let operations = LocalOperations::new(RuntimeLayout::new(home.path().join("runtime"))?);
        let project = operations
            .initialize_project("Cache availability", Some(&repository))?
            .project
            .id;
        let first = operations
            .analyze(project, Vec::new())?
            .value
            .ok_or("first Analysis")?;
        let cache = first
            .stored_at
            .parent()
            .ok_or("Analysis directory")?
            .join("cache");
        fs::remove_dir_all(&cache)?;
        fs::write(cache, b"non-directory cache entry")?;
        fs::write(input, "def main():\n    return 7\n")?;
        let second = operations
            .analyze(project, Vec::new())?
            .value
            .ok_or("second Analysis")?;
        assert_ne!(first.analysis.identity, second.analysis.identity);
        assert!(read_manifest(&second.stored_at)?.cache_sha256.is_none());
        assert_eq!(read_analysis(&second.stored_at)?, second.analysis);
        Ok(())
    }

    #[test]
    fn analysis_blob_publication_refuses_aliases_and_special_files() -> Result<(), Box<dyn StdError>>
    {
        let home = tempfile::tempdir()?;
        let target = home.path().join("stored.shape");
        let original = home.path().join("original.shape");
        fs::write(&original, b"unchanged")?;
        std::os::unix::fs::symlink(&original, &target)?;
        assert!(publish_content_blob(&target, b"unchanged", None).is_err());
        assert!(fs::symlink_metadata(&target)?.is_symlink());
        fs::remove_file(&target)?;
        assert!(std::process::Command::new("mkfifo")
            .arg(&target)
            .status()?
            .success());
        assert!(publish_content_blob(&target, b"unchanged", None).is_err());
        fs::remove_file(&target)?;
        publish_content_blob(&target, b"unchanged", None)?;
        publish_content_blob(&target, b"unchanged", None)?;
        assert_eq!(fs::read(target)?, b"unchanged");
        Ok(())
    }

    #[test]
    fn failed_file_installation_removes_its_snapshot_stage() -> Result<(), Box<dyn StdError>> {
        let publication = tempfile::tempdir()?;
        let destination = publication.path().join("a".repeat(256));
        assert!(publish_bytes_no_replace(&destination, b"staged snapshot").is_err());
        assert_eq!(fs::read_dir(publication.path())?.count(), 0);
        Ok(())
    }

    #[test]
    fn latest_analysis_selection_retains_headers_after_long_histories(
    ) -> Result<(), Box<dyn StdError>> {
        let fixture = tempfile::tempdir()?;
        let repository = fixture.path().join("repository");
        fs::create_dir(&repository)?;
        fs::write(repository.join("fixture.py"), "VALUE = 1\n")?;
        let layout = RuntimeLayout::new(fixture.path().join("runtime"))?;
        let writer = LocalOperations::new(layout.clone());
        let project = writer
            .initialize_project("Long analysis history", Some(&repository))?
            .project
            .id;
        let mut newest = None;
        for _ in 0..66 {
            newest = writer
                .analyze(project, vec![])?
                .value
                .map(|outcome| outcome.analysis.identity);
        }
        let reader = LocalOperations::new(layout);
        for _ in 0..2 {
            let selected = reader
                .select_analysis(project)?
                .map(|(header, _)| header.identity);
            assert_eq!(selected, newest);
            assert_eq!(reader.analysis_selection.borrow().len(), 66);
        }
        assert_eq!(
            reader
                .health_profiled(Some(project))
                .1
                .analysis_snapshot_decodes,
            66
        );
        assert_eq!(
            reader
                .health_profiled(Some(project))
                .1
                .analysis_snapshot_decodes,
            2
        );
        let second = fixture.path().join("second");
        fs::create_dir(&second)?;
        fs::write(second.join("fixture.py"), "VALUE = 2\n")?;
        let other = writer
            .initialize_project("Another analysis history", Some(&second))?
            .project
            .id;
        writer.analyze(other, vec![])?;
        assert_eq!(
            reader
                .health_profiled(Some(other))
                .1
                .analysis_snapshot_decodes,
            1
        );
        assert_eq!(
            reader
                .health_profiled(Some(other))
                .1
                .analysis_snapshot_decodes,
            0
        );
        Ok(())
    }

    #[test]
    fn memory_inspection_does_not_read_graphs_and_preserves_full_inspection_sections(
    ) -> Result<(), Box<dyn StdError>> {
        let home = tempfile::tempdir()?;
        let repository = home.path().join("repository");
        fs::create_dir_all(&repository)?;
        fs::write(repository.join("main.py"), "def main():\n    return 0\n")?;
        let layout = RuntimeLayout::new(home.path().join("runtime"))?;
        let producer = LocalOperations::new(layout.clone());
        let project = producer
            .initialize_project("Memory inspection", Some(&repository))?
            .project
            .id;
        producer.analyze(project, Vec::new())?;
        let operations = LocalOperations::new(layout);
        let canonical_before = operations.canonical_basis(project)?;
        let candidates_before = operations.candidate_basis(project)?;
        let memory = operations.memory_inspection(project)?;
        assert!(operations.analysis_validations.borrow().is_empty());
        assert_eq!(operations.analysis_selection.borrow().len(), 0);
        let full = operations.project_projection(project)?;
        assert_eq!(memory.canonical_inspection, full.canonical_inspection);
        assert_eq!(memory.candidate_inspection, full.candidate_inspection);
        assert_eq!(memory.candidate_dependency, full.candidate_dependency);
        assert!(!operations.analysis_validations.borrow().is_empty());
        for path in operations.analysis_paths(project)? {
            fs::write(path, b"{corrupt graph manifest")?;
        }
        assert_eq!(operations.memory_inspection(project)?, memory);
        assert_eq!(
            operations.health(Some(project)).state,
            HealthState::Degraded
        );
        assert_eq!(operations.canonical_basis(project)?, canonical_before);
        assert_eq!(operations.candidate_basis(project)?, candidates_before);
        Ok(())
    }

    #[test]
    fn projection_validation_is_reused_by_health_until_snapshot_bytes_change(
    ) -> Result<(), Box<dyn StdError>> {
        let home = tempfile::tempdir()?;
        let root = home.path().join("repository");
        fs::create_dir_all(&root)?;
        fs::write(root.join("main.py"), "def main():\n    return 0\n")?;
        let operations = LocalOperations::new(RuntimeLayout::new(home.path().join("runtime"))?);
        let project = operations
            .initialize_project("Viewer health reuse", Some(&root))?
            .project
            .id;
        operations.analyze(project, Vec::new())?;

        let (_, projection_profile) = operations.project_projection_profiled(project)?;
        assert_eq!(projection_profile.analysis_snapshot_decodes, 1);
        let (healthy, health_profile) = operations.health_profiled(Some(project));
        assert_eq!(healthy.state, HealthState::Healthy);
        assert_eq!(health_profile.analysis_snapshot_decodes, 0);

        let analysis_path = operations
            .analysis_paths(project)?
            .into_iter()
            .next()
            .ok_or("analysis path")?;
        let manifest = read_manifest(&analysis_path)?;
        let first_shape = manifest.shape_blobs.first().ok_or("shape blob")?;
        fs::write(
            blob_dir(&analysis_path)?.join(format!("{first_shape}.shape")),
            b"corrupt",
        )?;
        let (degraded, changed_profile) = operations.health_profiled(Some(project));
        assert_eq!(changed_profile.analysis_snapshot_decodes, 1);
        assert_eq!(degraded.state, HealthState::Degraded);
        assert!(degraded
            .issues
            .iter()
            .any(|issue| issue.scope.starts_with("derived_analysis:")));
        Ok(())
    }

    #[test]
    fn observation_reuse_keeps_new_source_and_invalidates_changed_files(
    ) -> Result<(), Box<dyn StdError>> {
        let home = tempfile::tempdir()?;
        let root = home.path().join("repository");
        fs::create_dir_all(&root)?;
        fs::write(root.join("a.rs"), "pub fn a() -> i32 { 1 }\n")?;
        fs::write(root.join("b.rs"), "pub fn b() -> i32 { 2 }\n")?;
        let operations = LocalOperations::new(RuntimeLayout::new(home.path().join("runtime"))?);
        let project = operations
            .initialize_project("Reuse", Some(&root))?
            .project
            .id;
        let baseline_outcome = operations
            .analyze(project, Vec::new())?
            .value
            .ok_or("baseline")?;
        let baseline = &baseline_outcome.analysis;
        let current_outcome = operations
            .analyze_with_previous(project, Vec::new(), Some(baseline))?
            .value
            .ok_or("current")?;
        let current = &current_outcome.analysis;
        assert!(baseline_outcome.repository_observation_basis.is_some());
        assert_eq!(
            baseline_outcome.repository_observation_basis,
            current_outcome.repository_observation_basis
        );
        assert_ne!(baseline.repository_snapshot, current.repository_snapshot);
        assert_ne!(baseline.identity, current.identity);
        assert_eq!(current.refresh.parsed_file_count, 0);
        assert_eq!(current.refresh.reused_file_count, 2);
        assert_ne!(baseline.repository_source, current.repository_source);
        assert!(current
            .structural_facts
            .iter()
            .all(|fact| fact.entity.source == current.repository_source));
        fs::write(root.join("b.rs"), "pub fn changed_b() -> i32 { 3 }\n")?;
        let changed_outcome = operations
            .analyze_with_previous(project, Vec::new(), Some(current))?
            .value
            .ok_or("changed")?;
        let changed = &changed_outcome.analysis;
        assert!(changed_outcome.repository_observation_basis.is_some());
        assert_ne!(
            current_outcome.repository_observation_basis,
            changed_outcome.repository_observation_basis
        );
        assert_eq!(changed.refresh.parsed_file_count, 1);
        assert_eq!(changed.refresh.reused_file_count, 1);
        assert!(changed
            .structural_facts
            .iter()
            .any(|fact| fact.entity.display_name.as_deref() == Some("changed_b")));
        assert!(!changed
            .structural_facts
            .iter()
            .any(|fact| fact.entity.display_name.as_deref() == Some("b")));
        Ok(())
    }

    /// The default is a disposable polyglot control. Resource qualification may
    /// supply an explicitly prepared Runtime copy bound to a frozen repository;
    /// this is a focused Work-analysis phase, never an official V11 replay.
    #[test]
    fn work_refresh_releases_graphs_and_preserves_complete_retained_history(
    ) -> Result<(), Box<dyn StdError>> {
        use serde::Serialize;
        use sha2::{Digest, Sha256};
        use std::io::Write;
        struct HashWriter(Sha256);
        impl Write for HashWriter {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.update(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        fn fingerprint(value: &impl Serialize) -> Result<String, serde_json::Error> {
            let mut writer = HashWriter(Sha256::new());
            serde_json::to_writer(&mut writer, value)?;
            Ok(format!("{:x}", writer.0.finalize()))
        }
        fn memory(stage: &str) {
            if let Ok(status) = fs::read_to_string("/proc/self/status") {
                let values = status
                    .lines()
                    .filter(|line| line.starts_with("VmRSS:") || line.starts_with("VmHWM:"))
                    .collect::<Vec<_>>()
                    .join(" ");
                eprintln!("work_resource stage={stage} {values}");
            }
        }
        let home = tempfile::tempdir()?;
        let (operations, project, baseline_id) = if let Some(path) =
            std::env::var_os("VOLICORD_WORK_RESOURCE_INPUT")
        {
            let input: serde_json::Value = serde_json::from_slice(&fs::read(path)?)?;
            assert_eq!(input["fixture_kind"], "disposable_work_refresh");
            let runtime = input["runtime"].as_str().ok_or("runtime")?;
            let original = input["source_runtime"].as_str().ok_or("source Runtime")?;
            assert_ne!(fs::canonicalize(runtime)?, fs::canonicalize(original)?);
            let project =
                ProjectId::from_bytes(parse_identity(input["project"].as_str().ok_or("project")?)?);
            let baseline =
                AnalysisSnapshotId::from_hex(input["baseline"].as_str().ok_or("baseline")?)?;
            (
                LocalOperations::new(RuntimeLayout::new(runtime)?),
                project,
                baseline,
            )
        } else {
            let repository = home.path().join("repository");
            fs::create_dir(&repository)?;
            for (path, body) in [
                ("lib.rs", "pub fn value() -> u8 { 7 }\n"),
                ("value.py", "def value():\n    return 7\n"),
                (
                    "value.ts",
                    "export function value(): number { return 7; }\n",
                ),
            ] {
                fs::write(repository.join(path), body)?;
            }
            let operations = LocalOperations::new(RuntimeLayout::new(home.path().join("runtime"))?);
            let project = operations
                .initialize_project("Synthetic Work refresh", Some(&repository))?
                .project
                .id;
            let baseline = operations
                .analyze(project, Vec::new())?
                .value
                .ok_or("baseline")?
                .analysis
                .identity;
            (operations, project, baseline)
        };
        let oracle_start = Instant::now();
        let mut originals = Vec::new();
        for path in operations.analysis_paths(project)? {
            let snapshot = read_analysis_durable(&path)?;
            originals.push((path.clone(), fs::read(path)?, fingerprint(&snapshot)?));
        }
        eprintln!(
            "work_resource before_oracle_ms={} retained_snapshots={}",
            oracle_start.elapsed().as_millis(),
            originals.len()
        );
        memory("complete_history_oracle_before");
        let baseline = operations.load_repository_change_basis(project, baseline_id)?;
        let excluded = baseline
            .inventory
            .entries
            .iter()
            .filter(|entry| {
                entry
                    .classifications
                    .contains(&InventoryClassification::Excluded)
            })
            .map(|entry| entry.area.path.clone())
            .collect::<Vec<_>>();
        for iteration in 0..3 {
            let start = Instant::now();
            let current = operations.analyze_repository_change_basis(
                project,
                excluded.clone(),
                "resource refresh produced no snapshot",
            )?;
            eprintln!(
                "work_resource iteration={iteration} analysis_publication_ms={}",
                start.elapsed().as_millis()
            );
            memory("work_analysis_and_publication");
            let oracle_start = Instant::now();
            let full = operations.load_analysis_snapshot(project, current.identity)?;
            assert_eq!(full.change_basis().as_ref(), &current);
            assert!(!full.structural_facts.is_empty());
            eprintln!(
                "work_resource iteration={iteration} current_oracle_ms={} entities={} relations={}",
                oracle_start.elapsed().as_millis(),
                full.structural_facts.len(),
                full.structural_facts
                    .iter()
                    .map(|fact| fact.relations.len())
                    .sum::<usize>()
                    + full.semantic_results.len()
            );
        }
        assert_eq!(
            operations.load_repository_change_basis(project, baseline_id)?,
            baseline
        );
        let oracle_start = Instant::now();
        for (path, bytes, expected) in originals {
            assert_eq!(fs::read(&path)?, bytes);
            assert_eq!(fingerprint(&read_analysis_durable(&path)?)?, expected);
        }
        eprintln!(
            "work_resource after_oracle_ms={}",
            oracle_start.elapsed().as_millis()
        );
        memory("complete_history_oracle_after");
        Ok(())
    }
}
