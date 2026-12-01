use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use volicord_context::{
    Availability, CanonicalReadBasis, Checkpoint, CheckpointDraft, CheckpointKind, ContextItemId,
    DecisionId, OperationId, PrincipalKind, ProjectId, QuestionReference, SourceFreshness,
    SourceId, SourcePayload, SourceReadBasis, Store, UserAcceptanceFact, UserAcceptanceState,
    UserReviewFact, UserReviewState, VerificationFact, VerificationState, WorkState,
};
use volicord_repository_intelligence::{
    CanonicalSourceBasis, EntryKind, FreshnessState, InventoryClassification,
    RepositoryChangeBasis, RepositoryChangeView,
};

#[derive(Clone, Debug)]
pub struct RepositoryWorkBasis<'a> {
    pub baseline: &'a dyn RepositoryChangeView,
    pub current: &'a dyn RepositoryChangeView,
}

struct ScopedWorkBasis<'a> {
    baseline: std::borrow::Cow<'a, RepositoryChangeBasis>,
    current: std::borrow::Cow<'a, RepositoryChangeBasis>,
}
impl RepositoryWorkBasis<'_> {
    fn scoped(&self) -> ScopedWorkBasis<'_> {
        ScopedWorkBasis {
            baseline: self.baseline.change_basis(),
            current: self.current.change_basis(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum CheckpointVerificationBasis {
    OrdinaryChange,
    BehaviorPreserving {
        surfaces: Vec<CompatibilitySurfaceReview>,
        preservation_rationale: String,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompatibilitySurfaceReview {
    pub surface_id: String,
    pub inspected_paths: Vec<String>,
    pub preserved_contract: String,
    pub verification_indices: Vec<usize>,
    pub coverage_rationale: String,
}

/// Checks typed coverage, not the semantic truth of the host's surface review.
/// Returned notes are retained in the existing source-linked verification outcome.
pub fn compatibility_verification_notes(
    basis: &CheckpointVerificationBasis,
    states: &[VerificationState],
    repository: &RepositoryWorkBasis<'_>,
    compatibility_required: bool,
    terminal: bool,
) -> Result<Vec<Vec<String>>, crate::Error> {
    let repository = repository.scoped();
    let mut notes = vec![Vec::new(); states.len()];
    let CheckpointVerificationBasis::BehaviorPreserving {
        surfaces,
        preservation_rationale,
    } = basis
    else {
        return if compatibility_required && terminal {
            Err(crate::Error::new(crate::ErrorKind::InvalidInput,
                "compatibility impact requires a behavior-preserving surface review before completion")
                .at_authoring_field("verification_basis.state", None))
        } else {
            Ok(notes)
        };
    };
    let bounded = |text: &str| !text.trim().is_empty() && text.len() <= 2048;
    let invalid = |field: String, message: &str| {
        crate::Error::new(crate::ErrorKind::InvalidInput, message).at_authoring_field(field, None)
    };
    if surfaces.is_empty() || surfaces.len() > 32 {
        return Err(invalid(
            "verification_basis.surfaces".into(),
            "behavior-preserving verification requires bounded relevant surfaces",
        ));
    }
    if !bounded(preservation_rationale) {
        return Err(invalid(
            "verification_basis.preservation_rationale".into(),
            "behavior-preserving verification requires a bounded preservation rationale",
        ));
    }
    let paths = repository
        .baseline
        .inventory
        .entries
        .iter()
        .chain(&repository.current.inventory.entries)
        .filter(|entry| {
            entry.entry_kind == EntryKind::File
                && entry
                    .classifications
                    .contains(&InventoryClassification::Included)
        })
        .map(|entry| entry.area.path.as_str())
        .collect::<BTreeSet<_>>();
    let mut identities = BTreeSet::new();
    for (surface_index, surface) in surfaces.iter().enumerate() {
        let field = |name: &str| format!("verification_basis.surfaces[{surface_index}].{name}");
        if !bounded(&surface.surface_id) || !identities.insert(&surface.surface_id) {
            return Err(invalid(
                field("surface_id"),
                "compatibility surfaces require unique bounded identities",
            ));
        }
        for (name, text) in [
            ("preserved_contract", &surface.preserved_contract),
            ("coverage_rationale", &surface.coverage_rationale),
        ] {
            if !bounded(text) {
                return Err(invalid(
                    field(name),
                    "compatibility surfaces require exact bounded contracts and coverage rationale",
                ));
            }
        }
        if surface.inspected_paths.is_empty() || surface.inspected_paths.len() > 32 {
            return Err(invalid(
                field("inspected_paths"),
                "compatibility surfaces require bounded inspected repository paths",
            ));
        }
        let mut inspected = BTreeSet::new();
        for (index, path) in surface.inspected_paths.iter().enumerate() {
            if !inspected.insert(path) || !paths.contains(path.as_str()) {
                return Err(invalid(format!("{}[{index}]", field("inspected_paths")), "compatibility inspected paths must be unique Included files in the retained baseline or current snapshot"));
            }
        }
        if surface.verification_indices.is_empty() {
            return Err(invalid(field("verification_indices"), "compatibility surface lacks adequate focused verification; every completion surface must link passed command evidence"));
        }
        let mut indices = BTreeSet::new();
        for (index, verification_index) in surface.verification_indices.iter().enumerate() {
            if !indices.insert(verification_index)
                || states.get(*verification_index).is_none_or(|state| {
                    *state == VerificationState::NotRun
                        || (terminal && *state != VerificationState::Passed)
                })
            {
                return Err(invalid(format!("{}[{index}]", field("verification_indices")), &format!("compatibility surface {} lacks adequate focused verification at index {}; every completion surface must link passed command evidence", surface.surface_id, verification_index)));
            }
        }
        let note = format!("Compatibility surface {}: {}; inspected paths: {}; coverage: {}; preservation basis: {}",
            surface.surface_id, surface.preserved_contract, surface.inspected_paths.join(", "), surface.coverage_rationale, preservation_rationale);
        for index in &surface.verification_indices {
            notes[*index].push(note.clone());
        }
    }
    Ok(notes)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChangeAttribution {
    Attributed {
        pre_existing_paths: Vec<String>,
        changed_paths: Vec<String>,
    },
    Unavailable {
        pre_existing_paths: Vec<String>,
        reason: String,
    },
}

/// Reports the observed `Included` file fingerprint delta from the exact
/// retained baseline while keeping baseline dirty paths as separate evidence.
/// This bounded delta does not establish exclusive actor or process ownership.
pub fn attribute_repository_changes(
    project_id: ProjectId,
    basis: &RepositoryWorkBasis<'_>,
) -> ChangeAttribution {
    attribute_scoped_changes(project_id, &basis.scoped())
}

fn attribute_scoped_changes(
    project_id: ProjectId,
    basis: &ScopedWorkBasis<'_>,
) -> ChangeAttribution {
    let pre_existing = basis.baseline.repository_worktree.dirty_paths().to_vec();
    if basis.baseline.project.identity() != project_id
        || basis.current.project.identity() != project_id
        || basis.baseline.repository_source.project() != project_id
        || basis.current.repository_source.project() != project_id
        || !basis
            .baseline
            .repository_source
            .has_compatible_repository_observation_scope(&basis.current.repository_source)
    {
        return ChangeAttribution::Unavailable {
            pre_existing_paths: pre_existing,
            reason: "baseline and current Repository Intelligence basis do not identify the same Project Source"
                .to_owned(),
        };
    }
    if basis.baseline.freshness.state != FreshnessState::Current
        || basis.current.freshness.state != FreshnessState::Current
    {
        return ChangeAttribution::Unavailable {
            pre_existing_paths: pre_existing,
            reason: "change attribution requires current baseline and current observations"
                .to_owned(),
        };
    }
    if !basis.baseline.repository_worktree.is_available()
        || !basis.current.repository_worktree.is_available()
    {
        return ChangeAttribution::Unavailable {
            pre_existing_paths: pre_existing,
            reason: "change attribution requires an available worktree observation".to_owned(),
        };
    }
    let (baseline, current) = match inventory_fingerprints(&basis.baseline).and_then(|baseline| {
        inventory_fingerprints(&basis.current).map(|current| (baseline, current))
    }) {
        Ok(observations) => observations,
        Err(path) => {
            return ChangeAttribution::Unavailable {
                pre_existing_paths: pre_existing,
                reason: format!(
                    "change attribution requires observed file contents and modes: {path}"
                ),
            };
        }
    };
    let changed = baseline
        .keys()
        .chain(current.keys())
        .filter(|path| baseline.get(*path) != current.get(*path))
        .map(|path| (*path).to_owned())
        .collect::<BTreeSet<_>>();
    ChangeAttribution::Attributed {
        pre_existing_paths: pre_existing,
        changed_paths: changed.into_iter().collect(),
    }
}

fn inventory_fingerprints(
    snapshot: &RepositoryChangeBasis,
) -> Result<BTreeMap<&str, (&str, bool)>, &str> {
    let mut files = BTreeMap::new();
    for entry in &snapshot.inventory.entries {
        let path = entry.area.path.as_str();
        if entry.entry_kind == EntryKind::Symlink
            || entry.classifications.iter().any(|class| {
                matches!(
                    class,
                    InventoryClassification::Excluded
                        | InventoryClassification::Ignored
                        | InventoryClassification::Vendor
                        | InventoryClassification::Generated
                )
            })
        {
            continue;
        }
        if entry
            .classifications
            .contains(&InventoryClassification::Unavailable)
        {
            return Err(path);
        }
        if entry.entry_kind == EntryKind::File
            && entry
                .classifications
                .contains(&InventoryClassification::Included)
        {
            let digest = entry.content_sha256.as_deref().ok_or(path)?;
            let executable = entry.owner_executable.ok_or(path)?;
            files.insert(path, (digest, executable));
        }
    }
    Ok(files)
}

#[derive(Clone, Debug)]
pub struct CheckpointCandidate<'a> {
    pub project_id: ProjectId,
    pub work_item_id: Option<ContextItemId>,
    pub kind: CheckpointKind,
    pub goal: String,
    pub work_state: WorkState,
    pub state_change: Option<String>,
    pub repository_work: Option<RepositoryWorkBasis<'a>>,
    pub supporting_sources: Vec<SourceId>,
    pub applied_decisions: Vec<DecisionId>,
    pub verification: Vec<VerificationFact>,
    pub user_review: UserReviewFact,
    pub user_acceptance: UserAcceptanceFact,
    pub known_limits: Vec<String>,
    pub non_goals: Vec<String>,
    pub next_step: String,
    pub handoff_to: Option<String>,
    pub status_only: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CheckpointRejection {
    WrongProject,
    StatusOnly,
    NoMeaningfulChange,
    MissingSourceBasis,
    SourceUnavailable,
    SourceStale,
    SourceFreshnessUnknown,
    InvalidSourceKind,
    InvalidBoundary,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CheckpointEvaluation {
    Ready {
        draft: Box<CheckpointDraft>,
        attribution: ChangeAttribution,
    },
    Rejected {
        reason: CheckpointRejection,
        detail: String,
        attribution: Option<ChangeAttribution>,
    },
}

/// Converts a source-grounded Candidate into a Kernel draft, or reports why
/// its repository/source basis is not grounded. It does not persist the
/// Checkpoint or infer exclusive actor ownership from the repository delta.
pub fn evaluate_checkpoint_candidate(
    canonical: &CanonicalReadBasis,
    candidate: CheckpointCandidate<'_>,
) -> CheckpointEvaluation {
    let repository_work = candidate
        .repository_work
        .as_ref()
        .map(RepositoryWorkBasis::scoped);
    if canonical.project.id != candidate.project_id {
        return reject(
            CheckpointRejection::WrongProject,
            "canonical Project differs",
            None,
        );
    }
    if candidate.status_only {
        return reject(
            CheckpointRejection::StatusOnly,
            "status-only reads do not create canonical Checkpoints",
            None,
        );
    }
    let attribution = repository_work
        .as_ref()
        .map(|basis| attribute_scoped_changes(candidate.project_id, basis));
    if let Some(basis) = &repository_work {
        let repository_rejection = if basis.baseline.project.identity() != candidate.project_id
            || basis.current.project.identity() != candidate.project_id
            || basis.baseline.repository_source.project() != candidate.project_id
            || basis.current.repository_source.project() != candidate.project_id
        {
            Some((
                CheckpointRejection::WrongProject,
                "Repository Intelligence basis belongs to a different Project",
            ))
        } else if !basis
            .baseline
            .repository_source
            .has_compatible_repository_observation_scope(&basis.current.repository_source)
        {
            Some((
                CheckpointRejection::SourceUnavailable,
                "baseline and current Repository Intelligence basis do not identify the same Project Source",
            ))
        } else if basis.baseline.freshness.state == FreshnessState::Stale
            || basis.current.freshness.state == FreshnessState::Stale
        {
            Some((
                CheckpointRejection::SourceStale,
                "change attribution cannot use a stale Repository Intelligence basis",
            ))
        } else if basis.baseline.freshness.state == FreshnessState::Unknown
            || basis.current.freshness.state == FreshnessState::Unknown
        {
            Some((
                CheckpointRejection::SourceFreshnessUnknown,
                "change attribution cannot use Repository Intelligence basis with unknown freshness",
            ))
        } else {
            None
        };
        if let Some((reason, detail)) = repository_rejection {
            return reject(reason, detail, attribution);
        }
    }
    if let Some(ChangeAttribution::Unavailable { reason, .. }) = &attribution {
        return reject(
            CheckpointRejection::SourceUnavailable,
            reason.clone(),
            attribution,
        );
    }
    let changed_paths = match &attribution {
        Some(ChangeAttribution::Attributed { changed_paths, .. }) => changed_paths.clone(),
        _ => Vec::new(),
    };
    let baseline_repository_source = repository_work
        .as_ref()
        .map(|basis| basis.baseline.repository_source.identity());
    let current_repository_source = repository_work
        .as_ref()
        .map(|basis| basis.current.repository_source.identity());
    for source_id in &candidate.supporting_sources {
        if let Err(error) = require_current_source(
            canonical,
            candidate.project_id,
            *source_id,
            CheckpointSourceUse::Supporting,
        ) {
            return reject(error.reason, error.detail, attribution);
        }
    }
    if let Some(repository_work) = &repository_work {
        for (reference, semantic_use) in [
            (
                &repository_work.baseline.repository_source,
                CheckpointSourceUse::BaselineRepositoryWork,
            ),
            (
                &repository_work.current.repository_source,
                CheckpointSourceUse::CurrentRepositoryWork,
            ),
        ] {
            if let Err(error) =
                validate_repository_source(canonical, candidate.project_id, reference, semantic_use)
            {
                return reject(error.reason, error.detail, attribution);
            }
        }
    }
    if let Err(error) = validate_observed_facts(canonical, &candidate) {
        return reject(error.reason, error.detail, attribution);
    }
    let mut source_basis = candidate.supporting_sources;
    if let Some(source) = baseline_repository_source {
        source_basis.push(source);
    }
    if let Some(source) = current_repository_source {
        source_basis.push(source);
    }
    source_basis.sort_unstable();
    source_basis.dedup();
    if source_basis.is_empty() {
        return reject(
            CheckpointRejection::MissingSourceBasis,
            "Checkpoint requires an explicit supporting Source basis",
            attribution,
        );
    }
    let changed_source_basis = if changed_paths.is_empty() {
        Vec::new()
    } else {
        current_repository_source.into_iter().collect()
    };
    let meaningful_completion = candidate.state_change.is_some()
        || !changed_paths.is_empty()
        || !candidate.applied_decisions.is_empty()
        || candidate
            .verification
            .iter()
            .any(|fact| fact.state != volicord_context::VerificationState::NotRun)
        || !candidate.known_limits.is_empty();
    if candidate.kind == CheckpointKind::Completion && !meaningful_completion {
        return reject(
            CheckpointRejection::NoMeaningfulChange,
            "completion has no attributable change, applied Decision, verification, or new limit",
            attribution,
        );
    }
    let boundary_valid = match candidate.kind {
        CheckpointKind::Completion => {
            candidate.work_state == WorkState::Completed && candidate.handoff_to.is_none()
        }
        CheckpointKind::Pause => {
            candidate.work_state == WorkState::Paused && candidate.handoff_to.is_none()
        }
        CheckpointKind::Handoff => candidate.handoff_to.is_some(),
    };
    if !boundary_valid {
        return reject(
            CheckpointRejection::InvalidBoundary,
            "Checkpoint kind, work state, and handoff target are inconsistent",
            attribution,
        );
    }
    let open_questions = canonical
        .active_questions
        .iter()
        .map(|question| QuestionReference {
            question_id: question.id,
            revision: question.revision,
        })
        .collect();
    CheckpointEvaluation::Ready {
        draft: Box::new(CheckpointDraft {
            expected_project_revision: canonical.project.revision,
            work_item_id: candidate.work_item_id,
            kind: candidate.kind,
            goal: candidate.goal,
            work_state: candidate.work_state,
            state_change: candidate.state_change,
            source_basis,
            changed_source_basis,
            changed_paths,
            applied_decisions: candidate.applied_decisions,
            verification: candidate.verification,
            user_review: candidate.user_review,
            user_acceptance: candidate.user_acceptance,
            known_limits: candidate.known_limits,
            non_goals: candidate.non_goals,
            open_questions,
            next_step: candidate.next_step,
            handoff_to: candidate.handoff_to,
        }),
        attribution: attribution.unwrap_or(ChangeAttribution::Attributed {
            pre_existing_paths: Vec::new(),
            changed_paths: Vec::new(),
        }),
    }
}

#[derive(Clone, Copy)]
enum CheckpointSourceUse {
    Supporting,
    BaselineRepositoryWork,
    CurrentRepositoryWork,
    Verification,
    UserReview,
    UserAcceptance,
}

impl CheckpointSourceUse {
    const fn label(self) -> &'static str {
        match self {
            Self::Supporting => "Checkpoint support",
            Self::BaselineRepositoryWork => "baseline repository work",
            Self::CurrentRepositoryWork => "current repository work and changed paths",
            Self::Verification => "executed verification",
            Self::UserReview => "observed user review",
            Self::UserAcceptance => "observed user acceptance",
        }
    }
}

fn validate_repository_source(
    canonical: &CanonicalReadBasis,
    project_id: ProjectId,
    reference: &volicord_repository_intelligence::CanonicalSourceRef,
    semantic_use: CheckpointSourceUse,
) -> Result<(), SourceGroundingError> {
    let source_id = reference.identity();
    let canonical_source = require_current_source(canonical, project_id, source_id, semantic_use)?;
    let expected_basis = canonical_source.snapshot_basis.clone().map_or(
        CanonicalSourceBasis::NotApplicable,
        CanonicalSourceBasis::Snapshot,
    );
    if reference.basis() != &expected_basis {
        return Err(SourceGroundingError {
            reason: CheckpointRejection::SourceUnavailable,
            detail: format!(
                "Repository Intelligence Source {} snapshot basis disagrees with its canonical Source basis",
                source_id
            ),
        });
    }
    Ok(())
}

struct SourceGroundingError {
    reason: CheckpointRejection,
    detail: String,
}

fn require_current_source(
    canonical: &CanonicalReadBasis,
    project_id: ProjectId,
    source_id: SourceId,
    semantic_use: CheckpointSourceUse,
) -> Result<&SourceReadBasis, SourceGroundingError> {
    let Some(basis) = canonical
        .sources
        .iter()
        .find(|basis| basis.source.id == source_id)
    else {
        return Err(SourceGroundingError {
            reason: CheckpointRejection::MissingSourceBasis,
            detail: format!(
                "{} Source {} is missing from the canonical read basis",
                semantic_use.label(),
                source_id
            ),
        });
    };
    if basis.source.project_id != project_id {
        return Err(SourceGroundingError {
            reason: CheckpointRejection::WrongProject,
            detail: format!(
                "{} Source {} belongs to a different Project",
                semantic_use.label(),
                source_id
            ),
        });
    }
    let reason = match (basis.availability, basis.freshness) {
        (Availability::Available, SourceFreshness::Current) => return Ok(basis),
        (Availability::Unavailable, _) | (_, SourceFreshness::Unavailable) => {
            CheckpointRejection::SourceUnavailable
        }
        (Availability::Stale, _) | (_, SourceFreshness::Stale) => CheckpointRejection::SourceStale,
        (Availability::Unknown, _) | (_, SourceFreshness::Unknown) => {
            CheckpointRejection::SourceFreshnessUnknown
        }
    };
    Err(SourceGroundingError {
        reason,
        detail: format!(
            "{} Source {} is not current: availability={:?}, freshness={:?}",
            semantic_use.label(),
            source_id,
            basis.availability,
            basis.freshness
        ),
    })
}

fn validate_observed_facts(
    canonical: &CanonicalReadBasis,
    candidate: &CheckpointCandidate<'_>,
) -> Result<(), SourceGroundingError> {
    for verification in &candidate.verification {
        match verification.state {
            VerificationState::NotRun => {
                if verification.source_id.is_some() {
                    return invalid_boundary(
                        "not-run verification cannot claim a supporting Source",
                    );
                }
            }
            VerificationState::Partial | VerificationState::Passed | VerificationState::Failed => {
                let source_id = verification.source_id.ok_or_else(|| SourceGroundingError {
                    reason: CheckpointRejection::MissingSourceBasis,
                    detail: "executed verification requires an explicit Source".to_owned(),
                })?;
                let basis = require_current_source(
                    canonical,
                    candidate.project_id,
                    source_id,
                    CheckpointSourceUse::Verification,
                )?;
                if !matches!(basis.source.payload, SourcePayload::CommandExecution { .. }) {
                    return Err(SourceGroundingError {
                        reason: CheckpointRejection::InvalidSourceKind,
                        detail: format!(
                            "executed verification Source {} is not a command-execution Source",
                            source_id
                        ),
                    });
                }
            }
        }
    }
    match candidate.user_review.state {
        UserReviewState::NotRequested | UserReviewState::Pending => {
            if candidate.user_review.source_id.is_some() {
                return invalid_boundary("unobserved user review state cannot claim a Source");
            }
        }
        UserReviewState::Reviewed => validate_user_source(
            canonical,
            candidate.project_id,
            candidate.user_review.source_id,
            CheckpointSourceUse::UserReview,
        )?,
    }
    match candidate.user_acceptance.state {
        UserAcceptanceState::NotRequested | UserAcceptanceState::Pending => {
            if candidate.user_acceptance.source_id.is_some() {
                return invalid_boundary("unobserved user acceptance state cannot claim a Source");
            }
        }
        UserAcceptanceState::Accepted | UserAcceptanceState::Rejected => validate_user_source(
            canonical,
            candidate.project_id,
            candidate.user_acceptance.source_id,
            CheckpointSourceUse::UserAcceptance,
        )?,
    }
    Ok(())
}

fn validate_user_source(
    canonical: &CanonicalReadBasis,
    project_id: ProjectId,
    source_id: Option<SourceId>,
    semantic_use: CheckpointSourceUse,
) -> Result<(), SourceGroundingError> {
    let source_id = source_id.ok_or_else(|| SourceGroundingError {
        reason: CheckpointRejection::MissingSourceBasis,
        detail: format!("{} requires an explicit Source", semantic_use.label()),
    })?;
    let basis = require_current_source(canonical, project_id, source_id, semantic_use)?;
    if basis.source.actor.kind != PrincipalKind::User
        || !matches!(
            basis.source.payload,
            SourcePayload::CurrentHostUserTurn { .. }
        )
    {
        return Err(SourceGroundingError {
            reason: CheckpointRejection::InvalidSourceKind,
            detail: format!(
                "{} Source {} is not a current-host user-turn Source authored by the user",
                semantic_use.label(),
                source_id
            ),
        });
    }
    Ok(())
}

fn invalid_boundary<T>(detail: &str) -> Result<T, SourceGroundingError> {
    Err(SourceGroundingError {
        reason: CheckpointRejection::InvalidBoundary,
        detail: detail.to_owned(),
    })
}

fn reject(
    reason: CheckpointRejection,
    detail: impl Into<String>,
    attribution: Option<ChangeAttribution>,
) -> CheckpointEvaluation {
    CheckpointEvaluation::Rejected {
        reason,
        detail: detail.into(),
        attribution,
    }
}

/// Persists only a successfully evaluated draft through the canonical Kernel.
pub fn record_checkpoint(
    context: &mut Store,
    operation_id: OperationId,
    project_id: ProjectId,
    evaluation: CheckpointEvaluation,
) -> Result<volicord_context::OperationResult<Checkpoint>, crate::Error> {
    let CheckpointEvaluation::Ready { draft, .. } = evaluation else {
        return Err(crate::Error::new(
            crate::ErrorKind::DomainConflict,
            "rejected Checkpoint evaluation cannot be persisted",
        ));
    };
    context
        .record_checkpoint(operation_id, project_id, *draft)
        .map_err(|error| {
            crate::Error::with_source(
                crate::ErrorKind::CanonicalFailure,
                "canonical Checkpoint operation failed",
                error,
            )
        })
}
