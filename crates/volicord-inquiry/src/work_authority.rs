use crate::{
    evaluate_decision_applicability, ApplicabilityQuery, CandidateKind, CandidateRecord,
    DecisionApplicabilityState, ExploratoryDisposition, LearningDeliberationState,
    LearningParticipation, LearningValueAssessment, MaterialityDimension, MaterialityDisposition,
    WorkAuthorityBasisKind,
};
use std::collections::BTreeSet;
use volicord_context::{
    ApplicabilityScope, CanonicalReadBasis, ContextItem, ContextItemId, ContextItemRole,
    DecisionChoice, DecisionId, DecisionLifecycle, PrincipalKind, ProjectId, SourceFreshness,
    SourcePayload, StatementProvenanceRole,
};
use volicord_repository_intelligence::AnalysisSnapshotId;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkAuthorityStage {
    MaterialityReview,
    ResearchOrPrototype,
    QuestionRequired,
    LearningDeliberation,
    ReadyForWork,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkAuthorityDisposition {
    ReviewMissing,
    ReviewInvalid,
    ExecutableScopeRequired,
    ResearchRequired,
    QuestionRequired,
    LearningDeliberationPending,
    ReadyForWork,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkAuthorityAction {
    RecordMaterialityReview,
    ReassessEngineeringChoiceDiscovery,
    ReviseMaterialityReview,
    BindExecutableWorkScope,
    ContinueResearchOrPrototype,
    EnterExistingQuestionLifecycle,
    BeginOrContinueLearningDeliberation,
    BeginOrdinaryWork,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkAuthorityRequirement {
    pub dimension_id: Option<String>,
    pub reason: String,
    pub decision_basis: Vec<DecisionId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkScopeMismatch {
    pub uncovered_paths: Vec<String>,
    pub uncovered_components: Vec<String>,
    pub uncovered_work_contexts: Vec<String>,
    pub executable_scope: ApplicabilityScope,
    pub materiality_dimension_ids: Vec<String>,
    pub bound_analysis_snapshot_id: AnalysisSnapshotId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkAuthorityResult {
    pub project_id: ProjectId,
    pub goal_context_id: ContextItemId,
    pub baseline_analysis_snapshot_id: AnalysisSnapshotId,
    pub review_candidate_id: Option<crate::CandidateId>,
    pub engineering_choice_discovery_candidate_id: Option<crate::CandidateId>,
    pub learning_deliberation_candidate_ids: Vec<crate::CandidateId>,
    pub review_revision: Option<u64>,
    pub stage: WorkAuthorityStage,
    pub disposition: WorkAuthorityDisposition,
    pub next_action: Option<WorkAuthorityAction>,
    pub blocking: bool,
    pub reason: String,
    pub satisfied_requirements: Vec<WorkAuthorityRequirement>,
    pub unresolved_requirements: Vec<WorkAuthorityRequirement>,
    pub scope_mismatch: Option<WorkScopeMismatch>,
}

#[derive(Clone, Copy, Debug)]
pub struct WorkAuthorityCandidateBasis<'a> {
    pub review: Option<&'a CandidateRecord>,
    pub discovery: Option<&'a CandidateRecord>,
    /// Retained Project candidates, including the reviews/discoveries needed to
    /// prove a prior learning Candidate still satisfies the current requirement.
    pub learning_deliberations: &'a [CandidateRecord],
}

pub fn materiality_scope_token(dimension_id: &str) -> String {
    format!("work-authority:{dimension_id}")
}

/// Reuses a reviewed user-owned dimension as bounded input to the existing
/// Question Candidate lifecycle. It does not promote a Question or create a
/// Decision.
pub fn bind_question_candidate_to_materiality(
    review_candidate: &CandidateRecord,
    dimension_id: &str,
    mut draft: crate::CandidateDraft,
) -> Result<crate::CandidateDraft, crate::Error> {
    if review_candidate.project_id != draft.project_id
        || review_candidate.kind != CandidateKind::MaterialityReview
        || draft.kind != CandidateKind::QuestionCandidate
    {
        return Err(crate::Error::new(
            crate::ErrorKind::WrongProject,
            "Materiality Review and Question Candidate Project/kind must match",
        ));
    }
    let review = review_candidate
        .content
        .as_ref()
        .and_then(|content| content.materiality_review.as_ref())
        .ok_or_else(|| {
            crate::Error::new(
                crate::ErrorKind::CorruptState,
                "Materiality Review content is unavailable",
            )
        })?;
    crate::learning_authority::validate(review)?;
    let dimension = review
        .dimensions
        .iter()
        .find(|dimension| dimension.dimension_id == dimension_id)
        .ok_or_else(|| {
            crate::Error::new(
                crate::ErrorKind::NotFound,
                "materiality dimension was not found",
            )
        })?;
    if !crate::learning_authority::permits_decision(dimension)
        || !matches!(
            dimension.disposition,
            MaterialityDisposition::UnresolvedUserOwnedOutcome {
                resolution_decision_id: None
            }
        )
    {
        return Err(crate::Error::new(
            crate::ErrorKind::DomainConflict,
            "only an unresolved user-owned dimension enters the Question lifecycle",
        ));
    }
    let question = draft.content.question.as_mut().ok_or_else(|| {
        crate::Error::new(
            crate::ErrorKind::InvalidInput,
            "Question content is missing",
        )
    })?;
    if question
        .affected_scope
        .iter()
        .any(|scope| scope.starts_with("work-authority:"))
    {
        return Err(crate::Error::new(
            crate::ErrorKind::DomainConflict,
            "independent materiality dimensions require distinct Question authority; necessarily coupled outcomes belong to one reviewed dimension",
        ));
    }
    question
        .affected_scope
        .push(materiality_scope_token(dimension_id));
    question
        .affected_scope
        .extend(dimension.affected_scope.iter().cloned());
    question
        .source_basis
        .extend(dimension.basis.source_basis.iter().copied());
    question
        .materiality
        .source_basis
        .extend(dimension.basis.source_basis.iter().copied());
    question
        .recommendation
        .source_basis
        .extend(dimension.basis.source_basis.iter().copied());
    for fact in &mut question.known_facts {
        if fact.source_basis.is_empty() {
            fact.source_basis
                .extend(dimension.basis.source_basis.iter().copied());
        }
    }
    draft
        .observation_basis
        .source_basis
        .extend(dimension.basis.source_basis.iter().copied());
    question.affected_scope.sort();
    question.affected_scope.dedup();
    question.source_basis.sort_unstable();
    question.source_basis.dedup();
    question.materiality.source_basis.sort_unstable();
    question.materiality.source_basis.dedup();
    question.recommendation.source_basis.sort_unstable();
    question.recommendation.source_basis.dedup();
    draft.observation_basis.source_basis.sort_unstable();
    draft.observation_basis.source_basis.dedup();
    Ok(draft)
}

pub fn evaluate_work_authority(
    canonical: &CanonicalReadBasis,
    candidate_basis: WorkAuthorityCandidateBasis<'_>,
    project_id: ProjectId,
    goal_context_id: ContextItemId,
    baseline_analysis_snapshot_id: AnalysisSnapshotId,
    applicability: &ApplicabilityQuery,
) -> WorkAuthorityResult {
    let mut result = WorkAuthorityResult {
        project_id,
        goal_context_id,
        baseline_analysis_snapshot_id,
        review_candidate_id: candidate_basis.review.map(|candidate| candidate.id),
        engineering_choice_discovery_candidate_id: candidate_basis
            .discovery
            .map(|candidate| candidate.id),
        learning_deliberation_candidate_ids: Vec::new(),
        review_revision: candidate_basis.review.map(|candidate| candidate.revision),
        stage: WorkAuthorityStage::MaterialityReview,
        disposition: WorkAuthorityDisposition::ReviewMissing,
        next_action: Some(WorkAuthorityAction::RecordMaterialityReview),
        blocking: true,
        reason: "a Materiality Review is required for this Goal and baseline".to_owned(),
        satisfied_requirements: Vec::new(),
        unresolved_requirements: Vec::new(),
        scope_mismatch: None,
    };
    if canonical.project.id != project_id || applicability.project_id != project_id {
        return invalid(result, None, "workflow Project basis does not match");
    }
    let Some(goal) = canonical
        .context_items
        .iter()
        .find(|item| item.id == goal_context_id)
    else {
        return invalid(result, None, "current Goal Context was not found");
    };
    let current_goal = canonical
        .context_items
        .iter()
        .filter(|item| item.role == ContextItemRole::Goal)
        .max_by_key(|item| (item.recorded_at, item.id));
    if current_goal.map(|item| item.id) != Some(goal_context_id)
        || goal.provenance_role != StatementProvenanceRole::UserStatement
        || goal.author.kind != PrincipalKind::User
    {
        return invalid(
            result,
            None,
            "workflow is not bound to the current user-stated Goal",
        );
    }
    let Some(candidate) = candidate_basis.review else {
        result.unresolved_requirements.push(requirement(
            None,
            "complete Engineering Choice Discovery and Materiality Review for this Goal and pre-work baseline to establish work authority",
            Vec::new(),
        ));
        return result;
    };
    if candidate.project_id != project_id || candidate.kind != CandidateKind::MaterialityReview {
        return invalid(
            result,
            None,
            "review Candidate Project or kind does not match",
        );
    }
    let Some(review) = candidate
        .content
        .as_ref()
        .and_then(|content| content.materiality_review.as_ref())
    else {
        return invalid(result, None, "Materiality Review content is unavailable");
    };
    if let Err(reason) = crate::learning_authority::validate(review) {
        return invalid(result, None, reason.to_string());
    }
    if review.goal_context_id != goal_context_id
        || review.baseline_analysis_snapshot_id != baseline_analysis_snapshot_id
    {
        return invalid(result, None, "Materiality Review Goal or baseline is stale");
    }
    if review
        .executable_work_scope
        .as_ref()
        .is_some_and(|binding| {
            binding.authority_basis.review_candidate_id != candidate.id
                || binding
                    .authority_basis
                    .engineering_choice_discovery_candidate_id
                    != review.engineering_choice_discovery_candidate_id
                || binding
                    .authority_basis
                    .source_basis
                    .iter()
                    .any(|source| !source_is_current(canonical, *source))
        })
    {
        return invalid(
            result,
            None,
            "pre-write closure no longer has current identity-linked Source authority",
        );
    }
    if review.pending_pre_write_reassessment.is_some() {
        let mut blocked = invalid(result, None, "planned artifacts introduced a new material outcome; reassess Engineering Choice Discovery and Materiality before affected ordinary work");
        blocked.next_action = Some(WorkAuthorityAction::ReassessEngineeringChoiceDiscovery);
        return blocked;
    }
    if !review.first_review_preceded_meaningful_mutation {
        return invalid(
            result,
            None,
            "the first authoritative review was late and cannot retroactively authorize work",
        );
    }
    let discovery = match validate_discovery_boundary(canonical, review, candidate_basis.discovery)
    {
        Ok(discovery) => discovery,
        Err(reason) => return invalid(result, None, reason),
    };
    if discovery.choices.is_empty()
        && retained_goal_has_choices(
            project_id,
            review.goal_context_id,
            candidate_basis.learning_deliberations,
        )
    {
        return invalid(
            result,
            None,
            "retained choices for this Goal must be reviewed; a no-fork review cannot discard them",
        );
    }
    if let Some(binding) = &review.executable_work_scope {
        if let crate::PreWriteMaterialityClosure::NoNewMaterialOutcome { commitments, .. } =
            &binding.coupled_artifact_review.materiality_closure
        {
            if crate::commitments::validate_shape(commitments, &binding.scope).is_err()
                || !crate::commitments::unmapped_commitments(commitments, review, discovery)
                    .is_empty()
            {
                return invalid(
                    result,
                    None,
                    "planned commitments no longer map to current reviewed material outcomes",
                );
            }
        }
    }

    let mut research_required = false;
    let mut question_required = false;
    for dimension in &review.dimensions {
        if let Some(reason) = unresolved_discovery_evidence(discovery, dimension) {
            research_required = true;
            result.unresolved_requirements.push(requirement(
                Some(dimension.dimension_id.clone()),
                reason,
                Vec::new(),
            ));
            continue;
        }
        match evaluate_dimension(canonical, goal, dimension, applicability) {
            Ok(decisions) => result.satisfied_requirements.push(requirement(
                Some(dimension.dimension_id.clone()),
                "material outcome has inspectable authority or an explicit non-Question disposition",
                decisions,
            )),
            Err(DimensionIssue::Research(reason)) => {
                research_required = true;
                result.unresolved_requirements.push(requirement(
                    Some(dimension.dimension_id.clone()),
                    reason,
                    Vec::new(),
                ));
            }
            Err(DimensionIssue::Question(reason)) => {
                question_required = true;
                result.unresolved_requirements.push(requirement(
                    Some(dimension.dimension_id.clone()),
                    reason,
                    Vec::new(),
                ));
            }
            Err(DimensionIssue::Invalid(reason)) => {
                return invalid(result, Some(dimension.dimension_id.clone()), reason);
            }
        }
    }
    if !question_required && !research_required && !review.late_work_authority_revisions.is_empty()
    {
        let affected = review
            .late_work_authority_revisions
            .iter()
            .map(|correction| correction.dimension_id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return invalid(
            result,
            None,
            format!(
                "affected work preceded a work-authority or readiness revision for dimensions {affected}; the revision is prospective and cannot certify the earlier work"
            ),
        );
    }
    if question_required {
        result.stage = WorkAuthorityStage::QuestionRequired;
        result.disposition = WorkAuthorityDisposition::QuestionRequired;
        result.next_action = Some(WorkAuthorityAction::EnterExistingQuestionLifecycle);
        result.reason = if review.late_work_authority_revisions.is_empty() {
            "one or more material user-owned outcomes still require explicit authority".to_owned()
        } else {
            "one or more material user-owned outcomes still require explicit authority; that authority is prospective and cannot certify already-observed affected work"
                .to_owned()
        };
    } else if research_required {
        result.stage = WorkAuthorityStage::ResearchOrPrototype;
        result.disposition = WorkAuthorityDisposition::ResearchRequired;
        result.next_action = Some(WorkAuthorityAction::ContinueResearchOrPrototype);
        result.reason =
            "research or prototype evidence must feed a revised Materiality Review".to_owned();
    } else if let Err(reason) = evaluate_learning_readiness(
        canonical,
        candidate,
        review,
        candidate_basis.discovery,
        candidate_basis.learning_deliberations,
        &mut result,
    ) {
        match reason {
            LearningIssue::Pending(reason) => {
                result.stage = WorkAuthorityStage::LearningDeliberation;
                result.disposition = WorkAuthorityDisposition::LearningDeliberationPending;
                result.next_action = Some(WorkAuthorityAction::BeginOrContinueLearningDeliberation);
                result.reason = reason;
            }
            LearningIssue::Research(reason) => {
                result.stage = WorkAuthorityStage::ResearchOrPrototype;
                result.disposition = WorkAuthorityDisposition::ResearchRequired;
                result.next_action = Some(WorkAuthorityAction::ContinueResearchOrPrototype);
                result.reason = reason;
            }
            LearningIssue::Invalid(reason) => return invalid(result, None, reason),
        }
    } else {
        let Some(binding) = review.executable_work_scope.as_ref() else {
            result.disposition = WorkAuthorityDisposition::ExecutableScopeRequired;
            result.next_action = Some(WorkAuthorityAction::BindExecutableWorkScope);
            result.reason =
                "bind a bounded executable work scope to the current Materiality Review before ordinary writes"
                    .to_owned();
            result.unresolved_requirements.push(requirement(
                None,
                "the current review has no retained executable path, component, or work-context scope",
                Vec::new(),
            ));
            return result;
        };
        if let Some(mismatch) = validate_requested_work_scope(binding, applicability) {
            return scope_invalid(result, mismatch);
        }
        result.stage = WorkAuthorityStage::ReadyForWork;
        result.disposition = WorkAuthorityDisposition::ReadyForWork;
        result.next_action = Some(WorkAuthorityAction::BeginOrdinaryWork);
        result.blocking = false;
        result.reason =
            "every material outcome dimension has an inspectable disposition".to_owned();
    }
    result
}

pub(crate) fn retained_goal_has_choices(
    project: ProjectId,
    goal: ContextItemId,
    candidates: &[CandidateRecord],
) -> bool {
    candidates.iter().any(|candidate| {
        candidate.project_id == project
            && candidate
                .work_review_binding
                .as_ref()
                .is_some_and(|binding| binding.goal_context_id == goal && binding.has_choices)
    })
}

fn validate_discovery_boundary<'a>(
    canonical: &CanonicalReadBasis,
    review: &crate::MaterialityReview,
    discovery_candidate: Option<&'a CandidateRecord>,
) -> Result<&'a crate::EngineeringChoiceDiscovery, String> {
    let candidate = discovery_candidate.ok_or_else(|| {
        "the referenced Engineering Choice Discovery Candidate is missing".to_owned()
    })?;
    if candidate.project_id != canonical.project.id
        || candidate.id != review.engineering_choice_discovery_candidate_id
        || candidate.kind != CandidateKind::EngineeringChoiceDiscovery
    {
        return Err("Materiality Review references the wrong Engineering Choice Discovery".into());
    }
    let discovery = candidate
        .content
        .as_ref()
        .and_then(|content| content.engineering_choice_discovery.as_ref())
        .ok_or_else(|| "Engineering Choice Discovery content is unavailable".to_owned())?;
    if candidate.work_review_binding
        != candidate
            .content
            .as_ref()
            .and_then(crate::CandidateWorkReviewBinding::from_content)
    {
        return Err(
            "Engineering Choice Discovery work-review binding is missing or inconsistent".into(),
        );
    }
    if discovery.goal_context_id != review.goal_context_id
        || discovery.baseline_analysis_snapshot_id != review.baseline_analysis_snapshot_id
    {
        return Err("Engineering Choice Discovery Goal or baseline is stale".into());
    }
    // A zero-choice discovery is meaningful only with the same complete,
    // Source-grounded boundary and interaction review as a discovered fork.
    crate::store::validate_engineering_choice_discovery(discovery)
        .map_err(|error| error.to_string())?;
    crate::store::validate_discovery_source_basis(canonical, discovery)
        .map_err(|error| error.to_string())?;
    let discovered = discovery
        .choices
        .iter()
        .map(|choice| choice.choice_id.as_str())
        .collect::<BTreeSet<_>>();
    let reviewed = review
        .dimensions
        .iter()
        .flat_map(|dimension| dimension.discovered_choice_ids.iter().map(String::as_str))
        .collect::<Vec<_>>();
    if reviewed.iter().copied().collect::<BTreeSet<_>>() != discovered
        || reviewed.len() != discovered.len()
    {
        return Err(
            "Materiality Review must classify each discovered engineering choice exactly once"
                .into(),
        );
    }
    crate::store::validate_review_against_discovery(review, candidate)
        .map_err(|error| error.to_string())?;
    Ok(discovery)
}

pub(crate) fn pending_exploration(dimension: &MaterialityDimension) -> bool {
    matches!(
        dimension.disposition,
        MaterialityDisposition::ExploratoryUncertainty {
            disposition: ExploratoryDisposition::ResearchRequired
                | ExploratoryDisposition::PrototypeRequired
        }
    )
}

pub(crate) fn unresolved_discovery_evidence(
    discovery: &crate::EngineeringChoiceDiscovery,
    dimension: &MaterialityDimension,
) -> Option<String> {
    let mut research_required = false;
    let mut prototype_required = false;
    for choice_id in &dimension.discovered_choice_ids {
        let choice = discovery
            .choices
            .iter()
            .find(|choice| &choice.choice_id == choice_id)?;
        match choice.evidence_state {
            crate::EngineeringChoiceEvidenceState::Sufficient => {}
            crate::EngineeringChoiceEvidenceState::ResearchRequired => {
                research_required = true;
            }
            crate::EngineeringChoiceEvidenceState::PrototypeRequired => {
                prototype_required = true;
            }
        }
    }
    if !research_required && !prototype_required {
        return None;
    }

    let has_bounded_evidence = !dimension.basis.research_basis.is_empty();
    let research_complete = !research_required
        || (has_bounded_evidence
            && dimension
                .basis
                .kinds
                .contains(&WorkAuthorityBasisKind::ResearchEvidence)
            && !matches!(
                dimension.disposition,
                MaterialityDisposition::ExploratoryUncertainty {
                    disposition: ExploratoryDisposition::ResearchRequired
                }
            ));
    let prototype_complete = !prototype_required
        || (has_bounded_evidence
            && dimension
                .basis
                .kinds
                .contains(&WorkAuthorityBasisKind::PrototypeEvidence)
            && !matches!(
                dimension.disposition,
                MaterialityDisposition::ExploratoryUncertainty {
                    disposition: ExploratoryDisposition::PrototypeRequired
                }
            ));
    if research_complete && prototype_complete {
        return None;
    }

    Some(match (research_required, prototype_required) {
        (true, true) => {
            "the discovered choices still require bounded research and prototype evidence before implementation authority can apply"
        }
        (true, false) => {
            "the discovered choice still requires bounded research evidence before implementation authority can apply"
        }
        (false, true) => {
            "the discovered choice still requires bounded prototype evidence before implementation authority can apply"
        }
        (false, false) => return None,
    }
    .to_owned())
}

enum LearningIssue {
    Pending(String),
    Research(String),
    Invalid(String),
}

fn evaluate_learning_readiness(
    canonical: &CanonicalReadBasis,
    review_candidate: &CandidateRecord,
    review: &crate::MaterialityReview,
    discovery_candidate: Option<&CandidateRecord>,
    learning_candidates: &[CandidateRecord],
    result: &mut WorkAuthorityResult,
) -> Result<(), LearningIssue> {
    let participation_active = match &review.learning_participation {
        LearningParticipation::Inactive => false,
        LearningParticipation::Active {
            user_turn_source_id,
            verbatim_statement,
        } => {
            let source = canonical
                .sources
                .iter()
                .find(|basis| basis.source.id == *user_turn_source_id)
                .ok_or_else(|| {
                    LearningIssue::Invalid(
                        "explicit learning participation Source is missing".to_owned(),
                    )
                })?;
            let SourcePayload::CurrentHostUserTurn { turn, .. } = &source.source.payload else {
                return Err(LearningIssue::Invalid(
                    "learning participation is not grounded in a current-host user turn".to_owned(),
                ));
            };
            if source.freshness != SourceFreshness::Current
                || source.source.actor.kind != PrincipalKind::User
                || verbatim_statement.trim().is_empty()
                || !turn.contains(verbatim_statement)
            {
                return Err(LearningIssue::Invalid(
                    "learning participation must be explicit, current, user-authored, and verbatim-grounded"
                        .to_owned(),
                ));
            }
            true
        }
    };
    if !participation_active {
        return Ok(());
    }

    let mut pending = false;
    let mut research = false;
    for dimension in &review.dimensions {
        if !matches!(
            dimension.disposition,
            MaterialityDisposition::AgentOwnedImplementationChoice
                | MaterialityDisposition::DelegatedImplementationChoice
        ) || !matches!(
            dimension.learning_value,
            LearningValueAssessment::DeliberationWorthy { .. }
        ) {
            continue;
        }
        let candidate = learning_candidates
            .iter()
            .filter(|candidate| {
                candidate.project_id == review_candidate.project_id
                    && candidate.kind == CandidateKind::LearningDeliberation
                    && matches!(
                        candidate.disposition,
                        crate::CandidateDisposition::PendingOrRetained
                    )
                    && candidate.content.as_ref().is_some_and(|content| {
                        content
                            .learning_deliberation
                            .as_ref()
                            .is_some_and(|deliberation| {
                                deliberation.dimension_id == dimension.dimension_id
                                    && (deliberation.materiality_review_candidate_id
                                        == review_candidate.id
                                        || compatible_prior_learning(
                                            review_candidate,
                                            review,
                                            dimension,
                                            discovery_candidate,
                                            learning_candidates,
                                            deliberation,
                                        ))
                            })
                    })
            })
            // A current or historical reopened branch wins over any older completion.
            .max_by_key(|candidate| {
                let pending = candidate
                    .content
                    .as_ref()
                    .and_then(|content| content.learning_deliberation.as_ref())
                    .is_some_and(|learning| {
                        !matches!(
                            learning.state,
                            LearningDeliberationState::Completed { .. }
                                | LearningDeliberationState::Delegated { .. }
                                | LearningDeliberationState::Skipped { .. }
                        )
                    });
                (pending, candidate.created_at, candidate.id)
            });
        let Some(candidate) = candidate else {
            pending = true;
            result.unresolved_requirements.push(requirement(
                Some(dimension.dimension_id.clone()),
                "explicit learning participation requires a pre-work Learning Deliberation for this agent-owned choice",
                Vec::new(),
            ));
            continue;
        };
        let deliberation = candidate
            .content
            .as_ref()
            .and_then(|content| content.learning_deliberation.as_ref())
            .ok_or_else(|| {
                LearningIssue::Invalid(
                    "Learning Deliberation Candidate content is unavailable".to_owned(),
                )
            })?;
        if deliberation.materiality_review_candidate_id == review_candidate.id
            && (deliberation.goal_context_id != review.goal_context_id
                || deliberation.baseline_analysis_snapshot_id
                    != review.baseline_analysis_snapshot_id
                || deliberation.engineering_choice_discovery_candidate_id
                    != review.engineering_choice_discovery_candidate_id
                || deliberation.discovered_choice_ids != dimension.discovered_choice_ids
                || deliberation.affected_scope != dimension.affected_scope
                || !discovery_candidate
                    .and_then(|candidate| candidate.content.as_ref())
                    .and_then(|content| content.engineering_choice_discovery.as_ref())
                    .is_some_and(|discovery| {
                        crate::learning_authority::equivalent_dimension(
                            review,
                            dimension,
                            &deliberation.choices,
                            review,
                            dimension,
                            &discovery.choices,
                        )
                    }))
        {
            return Err(LearningIssue::Invalid(
                "Learning Deliberation does not match the exact current choice, Goal, baseline, review, or affected scope"
                    .to_owned(),
            ));
        }
        result
            .learning_deliberation_candidate_ids
            .push(candidate.id);
        match deliberation.state {
            LearningDeliberationState::Completed { .. }
            | LearningDeliberationState::Delegated { .. }
            | LearningDeliberationState::Skipped { .. } => {
                result.satisfied_requirements.push(requirement(
                    Some(dimension.dimension_id.clone()),
                    "the learning opportunity reached a terminal non-Decision state",
                    Vec::new(),
                ));
            }
            LearningDeliberationState::ResearchOrPrototypeRequired { .. } => {
                research = true;
                result.unresolved_requirements.push(requirement(
                    Some(dimension.dimension_id.clone()),
                    "the learning response requested bounded research or prototype evidence",
                    Vec::new(),
                ));
            }
            LearningDeliberationState::AwaitingInitialResponse
            | LearningDeliberationState::AwaitingAgentFeedback { .. }
            | LearningDeliberationState::FeedbackProvided { .. }
            | LearningDeliberationState::ReconsiderationRequested { .. } => {
                pending = true;
                result.unresolved_requirements.push(requirement(
                    Some(dimension.dimension_id.clone()),
                    "the current Learning Deliberation has not reached a valid terminal state",
                    Vec::new(),
                ));
            }
        }
    }
    if research {
        Err(LearningIssue::Research(
            "bounded research or prototype evidence is required by a learning response".to_owned(),
        ))
    } else if pending {
        Err(LearningIssue::Pending(
            "one or more agent-owned learning opportunities require pre-work deliberation"
                .to_owned(),
        ))
    } else {
        Ok(())
    }
}

enum DimensionIssue {
    Research(String),
    Question(String),
    Invalid(String),
}

fn evaluate_dimension(
    canonical: &CanonicalReadBasis,
    goal: &ContextItem,
    dimension: &MaterialityDimension,
    applicability: &ApplicabilityQuery,
) -> Result<Vec<DecisionId>, DimensionIssue> {
    if dimension.dimension_id.trim().is_empty()
        || dimension.summary.trim().is_empty()
        || dimension.affected_scope.is_empty()
        || dimension.material_consequences.is_empty()
        || dimension.basis.summary.trim().is_empty()
        || dimension.basis.source_basis.is_empty()
    {
        return Err(DimensionIssue::Invalid(
            "dimension and bounded Source/consequence basis must be complete".to_owned(),
        ));
    }
    validate_ownership_assessment(canonical, dimension)?;
    if dimension
        .basis
        .source_basis
        .iter()
        .any(|source_id| !source_is_current(canonical, *source_id))
    {
        return Err(DimensionIssue::Invalid(
            "dimension Source basis is missing, stale, unavailable, or freshness-unknown"
                .to_owned(),
        ));
    }
    if dimension.basis.explicit_delegation.is_some()
        && !matches!(
            dimension.disposition,
            MaterialityDisposition::DelegatedImplementationChoice
        )
    {
        return Err(DimensionIssue::Invalid(
            "explicit delegation evidence cannot authorize a non-delegated disposition".to_owned(),
        ));
    }
    match (&dimension.disposition, &dimension.basis.exact_authority) {
        (
            MaterialityDisposition::RepositoryOrEnvironmentFact
            | MaterialityDisposition::SettledAuthority,
            Some(authority),
        ) if authority.covered_outcome.trim().is_empty()
            || authority.unique_outcome_rationale.trim().is_empty() =>
        {
            return Err(DimensionIssue::Invalid(
                "exact authority requires bounded coverage and a unique-outcome rationale"
                    .to_owned(),
            ));
        }
        (
            MaterialityDisposition::RepositoryOrEnvironmentFact
            | MaterialityDisposition::SettledAuthority,
            None,
        ) => {
            return Err(DimensionIssue::Invalid(
                "repository fact and settled-authority dispositions require an exact-authority sufficiency basis"
                    .to_owned(),
            ));
        }
        (
            MaterialityDisposition::RepositoryOrEnvironmentFact
            | MaterialityDisposition::SettledAuthority,
            Some(_),
        ) => {}
        (_, Some(_)) => {
            return Err(DimensionIssue::Invalid(
                "exact-authority sufficiency cannot be attached to a non-settling disposition"
                    .to_owned(),
            ));
        }
        _ => {}
    }
    validate_alternative_resolution_compatibility(dimension)?;
    validate_authority_source_roles(dimension).map_err(DimensionIssue::Invalid)?;
    if matches!(
        dimension.disposition,
        MaterialityDisposition::DelegatedImplementationChoice
    ) && dimension.basis.kinds.iter().any(|kind| {
        matches!(
            kind,
            WorkAuthorityBasisKind::AcceptedContract
                | WorkAuthorityBasisKind::AgentRecommendation
                | WorkAuthorityBasisKind::LibraryOrConvention
                | WorkAuthorityBasisKind::ImplementationPreference
        )
    }) {
        return Err(DimensionIssue::Invalid(
            "delegation authority cannot be supplied by an accepted contract, recommendation, convention, or implementation preference"
                .to_owned(),
        ));
    }
    match &dimension.disposition {
        MaterialityDisposition::RepositoryOrEnvironmentFact => {
            require_kind(
                dimension,
                WorkAuthorityBasisKind::RepositoryOrEnvironmentFact,
            )?;
            if !dimension.basis.contract_basis.is_empty()
                || !dimension.basis.decision_basis.is_empty()
                || dimension.basis.kinds.iter().any(|kind| {
                    matches!(
                        kind,
                        WorkAuthorityBasisKind::AcceptedContract
                            | WorkAuthorityBasisKind::ApplicableDecision
                            | WorkAuthorityBasisKind::ExplicitDelegation
                            | WorkAuthorityBasisKind::AgentRecommendation
                            | WorkAuthorityBasisKind::LibraryOrConvention
                            | WorkAuthorityBasisKind::ImplementationPreference
                            | WorkAuthorityBasisKind::NoSettlingAuthority
                    )
                })
            {
                return Err(DimensionIssue::Invalid(
                    "repository-or-environment fact authority must be grounded as a mechanical fact, not inferred from a contract, Decision, delegation, recommendation, convention, or preference"
                        .to_owned(),
                ));
            }
            Ok(Vec::new())
        }
        MaterialityDisposition::SettledAuthority => {
            let contract = dimension
                .basis
                .kinds
                .contains(&WorkAuthorityBasisKind::AcceptedContract)
                && !dimension.basis.contract_basis.is_empty();
            let decisions = applicable_decisions(canonical, dimension, applicability, false)?;
            let current_goal_specification = dimension
                .basis
                .kinds
                .contains(&WorkAuthorityBasisKind::CurrentGoalUserSpecification);
            if current_goal_specification {
                validate_current_goal_user_specification(canonical, goal, dimension)?;
            }
            if !contract && decisions.is_empty() && !current_goal_specification {
                return Err(DimensionIssue::Invalid(
                    "settled authority requires a source-grounded accepted contract, applicable Decision, or exact current-Goal user specification"
                        .to_owned(),
                ));
            }
            if dimension
                .basis
                .kinds
                .contains(&WorkAuthorityBasisKind::NoSettlingAuthority)
            {
                return Err(DimensionIssue::Invalid(
                    "settled authority cannot also claim that no settling authority exists"
                        .to_owned(),
                ));
            }
            Ok(decisions)
        }
        MaterialityDisposition::AgentOwnedImplementationChoice => {
            if dimension.ownership.contains_user_owned_outcome {
                return Err(DimensionIssue::Question(
                    "an unresolved user-owned material outcome cannot be classified as agent-owned implementation discretion"
                        .to_owned(),
                ));
            }
            require_kind(dimension, WorkAuthorityBasisKind::ImplementationPreference)?;
            if dimension.basis.explicit_delegation.is_some()
                || !dimension.basis.contract_basis.is_empty()
                || !dimension.basis.decision_basis.is_empty()
                || dimension.basis.kinds.iter().any(|kind| {
                    matches!(
                        kind,
                        WorkAuthorityBasisKind::AcceptedContract
                            | WorkAuthorityBasisKind::ApplicableDecision
                            | WorkAuthorityBasisKind::ExplicitDelegation
                            | WorkAuthorityBasisKind::AgentRecommendation
                    )
                })
            {
                return Err(DimensionIssue::Invalid(
                    "agent-owned implementation discretion must remain distinct from contract, Decision, delegation, and recommendation authority"
                        .to_owned(),
                ));
            }
            Ok(Vec::new())
        }
        MaterialityDisposition::DelegatedImplementationChoice => {
            require_kind(dimension, WorkAuthorityBasisKind::ExplicitDelegation)?;
            if dimension.basis.decision_basis.is_empty() {
                validate_current_goal_delegation(canonical, goal, dimension)?;
                return Ok(Vec::new());
            }
            if dimension.basis.explicit_delegation.is_some() {
                return Err(DimensionIssue::Invalid(
                    "current-task delegation evidence and Inquiry-time delegation Decision authority cannot be combined"
                        .to_owned(),
                ));
            }
            applicable_delegation_decisions(canonical, dimension, applicability)
        }
        MaterialityDisposition::ExploratoryUncertainty { disposition } => {
            if dimension.basis.research_basis.is_empty() {
                return Err(DimensionIssue::Invalid(
                    "exploratory uncertainty requires bounded research/prototype/defer basis"
                        .to_owned(),
                ));
            }
            match disposition {
                ExploratoryDisposition::ResearchRequired => Err(DimensionIssue::Research(
                    "repository or environment research is still required".to_owned(),
                )),
                ExploratoryDisposition::PrototypeRequired => Err(DimensionIssue::Research(
                    "a bounded prototype is still required".to_owned(),
                )),
                ExploratoryDisposition::DeferredWithRevisit => {
                    require_kind(dimension, WorkAuthorityBasisKind::DeferOrRevisitBasis)?;
                    Ok(Vec::new())
                }
                ExploratoryDisposition::ResolvedByResearch => {
                    require_kind(dimension, WorkAuthorityBasisKind::ResearchEvidence)?;
                    Ok(Vec::new())
                }
            }
        }
        MaterialityDisposition::UnresolvedUserOwnedOutcome {
            resolution_decision_id,
        } => {
            if !dimension.ownership.contains_user_owned_outcome {
                return Err(DimensionIssue::Invalid(
                    "the user-owned disposition requires an ownership assessment identifying the user-owned outcome"
                        .to_owned(),
                ));
            }
            let Some(decision_id) = resolution_decision_id else {
                return Err(DimensionIssue::Question(
                    "material user-owned outcome must enter the existing Question and Decision lifecycle"
                        .to_owned(),
                ));
            };
            if !dimension.basis.decision_basis.contains(decision_id) {
                return Err(DimensionIssue::Invalid(
                    "resolved user-owned outcome must name its Decision in the authority basis"
                        .to_owned(),
                ));
            }
            applicable_decisions(canonical, dimension, applicability, false)?;
            let lifecycle = current_authority_decision(canonical, *decision_id)?;
            let question = canonical
                .active_questions
                .iter()
                .chain(canonical.terminal_question_history.iter())
                .find(|question| question.id == lifecycle.decision.question_id)
                .ok_or_else(|| {
                    DimensionIssue::Invalid("Decision Question basis is missing".to_owned())
                })?;
            if !question
                .material_scope
                .contains(&materiality_scope_token(&dimension.dimension_id))
                || !source_is_current(canonical, lifecycle.decision.user_turn_source_id)
                || !canonical.sources.iter().any(|basis| {
                    basis.source.id == lifecycle.decision.user_turn_source_id
                        && matches!(
                            basis.source.payload,
                            SourcePayload::CurrentHostUserTurn { .. }
                        )
                })
            {
                return Err(DimensionIssue::Invalid(
                    "Decision lacks the exact materiality dimension or current-host response provenance"
                        .to_owned(),
                ));
            }
            Ok(vec![lifecycle.decision.id])
        }
    }
}

pub(crate) fn validate_authority_source_roles(
    dimension: &MaterialityDimension,
) -> Result<(), String> {
    use crate::{AuthoritySourceRole as Role, DiscoveredAlternativeResolution as Resolution};
    let Some(authority) = &dimension.basis.exact_authority else {
        return Ok(());
    };
    let mut identities = BTreeSet::new();
    for evidence in &authority.source_evidence {
        if evidence.rationale.trim().is_empty()
            || !dimension.basis.source_basis.contains(&evidence.source_id)
            || !identities.insert((evidence.source_id, &evidence.role))
        {
            return Err("exact authority source roles require unique current basis Source linkage and a source-grounded rationale".into());
        }
        let valid = match &evidence.role {
            Role::AcceptedContract { contract_reference } => {
                dimension.basis.contract_basis.contains(contract_reference)
            }
            Role::ApplicableDecision { decision_id } => {
                dimension.basis.decision_basis.contains(decision_id)
            }
            Role::CurrentGoalUserSpecification { verbatim_statement } => {
                !verbatim_statement.trim().is_empty()
            }
            _ => true,
        };
        if !valid {
            return Err("normative source evidence must link the exact accepted contract or applicable Decision in the authority basis".into());
        }
    }
    let normative = |role: &Role| match dimension.disposition {
        MaterialityDisposition::RepositoryOrEnvironmentFact => {
            matches!(role, Role::UniqueMechanicalFact)
        }
        MaterialityDisposition::SettledAuthority => matches!(
            role,
            Role::AcceptedContract { .. }
                | Role::ApplicableDecision { .. }
                | Role::CurrentGoalUserSpecification { .. }
        ),
        _ => false,
    };
    if !authority.source_evidence.iter().any(|e| normative(&e.role)) {
        return Err("precedent, compatibility constraint, or recommendation alone cannot settle an outcome: exact normative contract, applicable Decision, or unique mechanical fact evidence is required".into());
    }
    for account in &dimension.alternative_accounting {
        let linked = authority.source_evidence.iter().any(|evidence| {
            account.source_basis.contains(&evidence.source_id)
                && match (&account.resolution, &evidence.role) {
                    (Resolution::Selected, role) => normative(role),
                    (
                        Resolution::EliminatedByRepositoryOrEnvironmentFact,
                        Role::UniqueMechanicalFact,
                    ) => true,
                    (
                        Resolution::EliminatedByAcceptedContract {
                            contract_reference: expected,
                        },
                        Role::AcceptedContract { contract_reference },
                    ) => expected == contract_reference,
                    (
                        Resolution::EliminatedByApplicableDecision {
                            decision_id: expected,
                        },
                        Role::ApplicableDecision { decision_id },
                    ) => expected == decision_id,
                    (
                        Resolution::EliminatedByCurrentGoalUserSpecification,
                        Role::CurrentGoalUserSpecification { .. },
                    ) => true,
                    _ => false,
                }
        });
        if !linked {
            return Err("every selected or eliminated alternative must link its exact normative authority Source role; descriptive precedent cannot eliminate a viable alternative".into());
        }
    }
    Ok(())
}

fn validate_current_goal_user_specification(
    canonical: &CanonicalReadBasis,
    goal: &ContextItem,
    dimension: &MaterialityDimension,
) -> Result<(), DimensionIssue> {
    if !dimension.basis.contract_basis.is_empty()
        || !dimension.basis.decision_basis.is_empty()
        || dimension.basis.explicit_delegation.is_some()
    {
        return Err(DimensionIssue::Invalid(
            "an exact current-Goal user specification must remain distinct from contract, Decision, and delegation authority"
                .to_owned(),
        ));
    }
    let evidence = dimension
        .basis
        .exact_authority
        .as_ref()
        .into_iter()
        .flat_map(|authority| &authority.source_evidence)
        .filter_map(|evidence| match &evidence.role {
            crate::AuthoritySourceRole::CurrentGoalUserSpecification { verbatim_statement } => {
                Some((evidence.source_id, verbatim_statement))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    if evidence.len() != 1 {
        return Err(DimensionIssue::Invalid(
            "an exact current-Goal outcome requires exactly one current-Goal user specification Source"
                .to_owned(),
        ));
    }
    let (source_id, statement) = evidence[0];
    if statement.trim().is_empty()
        || !goal.statement.contains(statement)
        || !goal.source_basis.contains(&source_id)
        || !dimension.basis.source_basis.contains(&source_id)
    {
        return Err(DimensionIssue::Invalid(
            "current-Goal authority must be a verbatim bounded outcome from the exact Goal Source"
                .to_owned(),
        ));
    }
    let source = canonical
        .sources
        .iter()
        .find(|basis| basis.source.id == source_id)
        .ok_or_else(|| {
            DimensionIssue::Invalid("current-Goal user specification Source is missing".to_owned())
        })?;
    let SourcePayload::CurrentHostUserTurn { turn, .. } = &source.source.payload else {
        return Err(DimensionIssue::Invalid(
            "current-Goal user specification is not grounded in a current-host user turn"
                .to_owned(),
        ));
    };
    if source.source.project_id != canonical.project.id
        || source.freshness != SourceFreshness::Current
        || source.source.actor.kind != PrincipalKind::User
        || !turn.contains(&goal.statement)
        || !turn.contains(statement)
    {
        return Err(DimensionIssue::Invalid(
            "current-Goal user specification has unrelated, stale, agent-authored, or non-verbatim provenance"
                .to_owned(),
        ));
    }
    Ok(())
}

pub(crate) fn validate_discretion_counterfactuals(
    dimension: &MaterialityDimension,
) -> Result<(), String> {
    let ownership = &dimension.ownership;
    if ownership.contains_user_owned_outcome {
        if !ownership.discretion_counterfactuals.is_empty() {
            return Err(
                "user-owned outcomes cannot claim implementation discretion counterfactuals".into(),
            );
        }
        return Ok(());
    }
    let expected = dimension
        .alternative_accounting
        .iter()
        .map(|a| (&a.choice_id, &a.alternative_id))
        .collect::<BTreeSet<_>>();
    let mut observed = BTreeSet::new();
    for proof in &ownership.discretion_counterfactuals {
        if !observed.insert((&proof.choice_id, &proof.alternative_id))
            || proof.observation_rationale.trim().is_empty()
            || proof.source_supported_boundary.trim().is_empty()
            || !ownership.source_basis.contains(&proof.source_id)
        {
            return Err("implementation discretion counterfactual requires unique alternative identity, observation rationale, and a boundary grounded in ownership Source evidence".into());
        }
    }
    if (expected.is_empty() && !pending_exploration(dimension)) || observed != expected {
        return Err("implementation discretion counterfactual must cover every discovered alternative with source-grounded observation and bounded-discretion evidence".into());
    }
    Ok(())
}

fn validate_ownership_assessment(
    canonical: &CanonicalReadBasis,
    dimension: &MaterialityDimension,
) -> Result<(), DimensionIssue> {
    validate_discretion_counterfactuals(dimension).map_err(DimensionIssue::Invalid)?;
    let ownership = &dimension.ownership;
    if ownership.materially_varying_outcomes.is_empty()
        || ownership.rationale.trim().is_empty()
        || ownership.source_basis.is_empty()
        || ownership
            .source_basis
            .iter()
            .any(|source_id| !source_is_current(canonical, *source_id))
    {
        return Err(DimensionIssue::Invalid(
            "material-outcome ownership requires varying outcomes, rationale, and current Source evidence"
                .to_owned(),
        ));
    }
    if ownership.contains_user_owned_outcome {
        if ownership.user_owned_outcomes.is_empty()
            || ownership
                .bounded_implementation_discretion_rationale
                .is_some()
        {
            return Err(DimensionIssue::Invalid(
                "a user-owned ownership assessment must identify the user-owned outcomes and cannot claim bounded agent discretion"
                    .to_owned(),
            ));
        }
    } else if !ownership.user_owned_outcomes.is_empty()
        || ownership
            .bounded_implementation_discretion_rationale
            .as_ref()
            .is_none_or(|rationale| rationale.trim().is_empty())
    {
        return Err(DimensionIssue::Invalid(
            "an agent-owned ownership assessment must explain why every materially differing alternative remains bounded implementation discretion"
                .to_owned(),
        ));
    }
    Ok(())
}

fn validate_alternative_resolution_compatibility(
    dimension: &MaterialityDimension,
) -> Result<(), DimensionIssue> {
    use crate::DiscoveredAlternativeResolution as Resolution;

    if dimension.alternative_accounting.is_empty() && !pending_exploration(dimension) {
        return Err(DimensionIssue::Invalid(
            "every discovered alternative requires identity-linked authority accounting".into(),
        ));
    }
    let unresolved = dimension
        .alternative_accounting
        .iter()
        .filter(|account| matches!(account.resolution, Resolution::Unresolved))
        .count();
    let eliminated = dimension.alternative_accounting.iter().any(|account| {
        !matches!(
            account.resolution,
            Resolution::Selected | Resolution::Unresolved
        )
    });
    match dimension.disposition {
        MaterialityDisposition::RepositoryOrEnvironmentFact
        | MaterialityDisposition::SettledAuthority => {
            if unresolved != 0 {
                return Err(DimensionIssue::Invalid(
                    "settling authority cannot leave a discovered credible alternative unresolved"
                        .into(),
                ));
            }
        }
        MaterialityDisposition::AgentOwnedImplementationChoice
        | MaterialityDisposition::DelegatedImplementationChoice
        | MaterialityDisposition::ExploratoryUncertainty { .. } => {
            if eliminated {
                return Err(DimensionIssue::Invalid(
                    "an alternative may be eliminated only by exact fact, contract, or Decision authority"
                        .into(),
                ));
            }
        }
        MaterialityDisposition::UnresolvedUserOwnedOutcome {
            resolution_decision_id: None,
        } if unresolved == 0 => {
            return Err(DimensionIssue::Invalid(
                "an unresolved user-owned outcome must retain at least one unresolved discovered alternative"
                    .into(),
            ));
        }
        MaterialityDisposition::UnresolvedUserOwnedOutcome {
            resolution_decision_id: Some(_),
        } if unresolved != 0 => {
            return Err(DimensionIssue::Invalid(
                "a Decision-resolved user-owned outcome cannot retain unresolved alternatives"
                    .into(),
            ));
        }
        MaterialityDisposition::UnresolvedUserOwnedOutcome { .. } => {}
    }
    Ok(())
}

fn validate_current_goal_delegation(
    canonical: &CanonicalReadBasis,
    goal: &ContextItem,
    dimension: &MaterialityDimension,
) -> Result<(), DimensionIssue> {
    let evidence = dimension
        .basis
        .explicit_delegation
        .as_ref()
        .ok_or_else(|| {
            DimensionIssue::Invalid(
                "current-task delegation requires explicit verbatim delegation evidence; a Goal Source alone is insufficient"
                    .to_owned(),
            )
        })?;
    if dimension.basis.kinds.iter().any(|kind| {
        matches!(
            kind,
            WorkAuthorityBasisKind::AcceptedContract
                | WorkAuthorityBasisKind::ApplicableDecision
                | WorkAuthorityBasisKind::AgentRecommendation
                | WorkAuthorityBasisKind::LibraryOrConvention
                | WorkAuthorityBasisKind::ImplementationPreference
        )
    }) || !dimension.basis.contract_basis.is_empty()
    {
        return Err(DimensionIssue::Invalid(
            "explicit delegation must remain distinct from accepted contract, Decision, recommendation, convention, and implementation-preference authority"
                .to_owned(),
        ));
    }
    if evidence.goal_context_id != goal.id
        || evidence.verbatim_statement.trim().is_empty()
        || evidence.dimension_id != dimension.dimension_id
        || evidence.discovered_choice_ids != dimension.discovered_choice_ids
        || evidence.affected_scope.is_empty()
        || evidence.material_consequences != dimension.material_consequences
        || evidence.effect_categories.is_empty()
        || !dimension
            .basis
            .source_basis
            .contains(&evidence.user_turn_source_id)
        || !goal.source_basis.contains(&evidence.user_turn_source_id)
        || !goal.statement.contains(&evidence.verbatim_statement)
        || !scope_values_contain(&evidence.affected_scope, &dimension.affected_scope)
        || !scope_values_are_relevant(&evidence.affected_scope, &dimension.affected_scope)
        || (scope_declared(&goal.applicability)
            && !scope_contains_affected(&goal.applicability, &evidence.affected_scope))
    {
        return Err(DimensionIssue::Invalid(
            "explicit delegation evidence must bind the exact current Goal, verbatim statement, user-turn Source, and bounded dimension/work scope"
                .to_owned(),
        ));
    }
    let source = canonical
        .sources
        .iter()
        .find(|basis| basis.source.id == evidence.user_turn_source_id)
        .ok_or_else(|| {
            DimensionIssue::Invalid("explicit delegation user-turn Source is missing".to_owned())
        })?;
    let SourcePayload::CurrentHostUserTurn { turn, .. } = &source.source.payload else {
        return Err(DimensionIssue::Invalid(
            "explicit delegation evidence is not grounded in a current-host user turn".to_owned(),
        ));
    };
    if source.source.project_id != canonical.project.id
        || source.freshness != SourceFreshness::Current
        || source.source.actor.kind != PrincipalKind::User
        || !turn.contains(&goal.statement)
        || !turn.contains(&evidence.verbatim_statement)
    {
        return Err(DimensionIssue::Invalid(
            "explicit delegation evidence has unrelated, stale, agent-authored, or non-verbatim user provenance"
                .to_owned(),
        ));
    }
    Ok(())
}

fn scope_declared(scope: &ApplicabilityScope) -> bool {
    !scope.paths.is_empty() || !scope.components.is_empty() || !scope.work_contexts.is_empty()
}

fn work_scope_requested(work_scope: &ApplicabilityQuery) -> bool {
    !work_scope.paths.is_empty()
        || !work_scope.components.is_empty()
        || !work_scope.work_contexts.is_empty()
}

fn validate_requested_work_scope(
    binding: &crate::ExecutableWorkScopeBinding,
    work_scope: &ApplicabilityQuery,
) -> Option<WorkScopeMismatch> {
    if !work_scope_requested(work_scope) {
        return None;
    }
    let mut uncovered_paths = work_scope
        .paths
        .iter()
        .filter(|path| {
            !binding
                .scope
                .paths
                .iter()
                .any(|scope| path_is_covered(scope, path))
        })
        .cloned()
        .collect::<Vec<_>>();
    let mut uncovered_components = work_scope
        .components
        .iter()
        .filter(|component| !binding.scope.components.contains(component))
        .cloned()
        .collect::<Vec<_>>();
    let mut uncovered_work_contexts = work_scope
        .work_contexts
        .iter()
        .filter(|work_context| !binding.scope.work_contexts.contains(work_context))
        .cloned()
        .collect::<Vec<_>>();
    uncovered_paths.sort();
    uncovered_paths.dedup();
    uncovered_components.sort();
    uncovered_components.dedup();
    uncovered_work_contexts.sort();
    uncovered_work_contexts.dedup();
    if uncovered_paths.is_empty()
        && uncovered_components.is_empty()
        && uncovered_work_contexts.is_empty()
    {
        None
    } else {
        Some(WorkScopeMismatch {
            uncovered_paths,
            uncovered_components,
            uncovered_work_contexts,
            executable_scope: binding.scope.clone(),
            materiality_dimension_ids: binding.materiality_dimension_ids.clone(),
            bound_analysis_snapshot_id: binding.bound_analysis_snapshot_id,
        })
    }
}

fn scope_contains_affected(goal_scope: &ApplicabilityScope, affected_scope: &[String]) -> bool {
    affected_scope.iter().all(|affected| {
        scope_item_matches(&goal_scope.paths, affected, true)
            || scope_item_matches(&goal_scope.components, affected, false)
            || scope_item_matches(&goal_scope.work_contexts, affected, false)
    })
}

fn path_is_covered(declared: &str, requested: &str) -> bool {
    declared == requested
        || requested
            .strip_prefix(declared)
            .is_some_and(|suffix| suffix.starts_with('/'))
}

fn scope_item_matches(scope: &[String], affected: &str, path_like: bool) -> bool {
    scope.iter().any(|declared| {
        declared == affected
            || (path_like
                && affected
                    .strip_prefix(declared)
                    .is_some_and(|suffix| suffix.starts_with('/')))
    })
}

fn scope_values_contain(scope: &[String], affected_scope: &[String]) -> bool {
    affected_scope.iter().all(|affected| {
        scope.iter().any(|declared| {
            declared == affected
                || affected
                    .strip_prefix(declared)
                    .is_some_and(|suffix| suffix.starts_with('/'))
        })
    })
}

fn scope_values_are_relevant(scope: &[String], affected_scope: &[String]) -> bool {
    scope.iter().all(|declared| {
        affected_scope
            .iter()
            .any(|affected| path_is_covered(declared, affected))
    })
}

fn applicable_delegation_decisions(
    canonical: &CanonicalReadBasis,
    dimension: &MaterialityDimension,
    applicability: &ApplicabilityQuery,
) -> Result<Vec<DecisionId>, DimensionIssue> {
    let decisions = applicable_decisions(canonical, dimension, applicability, true)?;
    if decisions.is_empty() {
        return Err(DimensionIssue::Invalid(
            "delegation requires an applicable explicit delegation Decision".to_owned(),
        ));
    }
    let scope_token = materiality_scope_token(&dimension.dimension_id);
    for decision_id in &decisions {
        let lifecycle = canonical
            .active_decisions
            .iter()
            .find(|item| item.decision.id == *decision_id)
            .ok_or_else(|| DimensionIssue::Invalid("delegation Decision is missing".to_owned()))?;
        let question = canonical
            .active_questions
            .iter()
            .chain(canonical.terminal_question_history.iter())
            .find(|question| question.id == lifecycle.decision.question_id)
            .ok_or_else(|| {
                DimensionIssue::Invalid("delegation Decision Question basis is missing".to_owned())
            })?;
        if !question.material_scope.contains(&scope_token)
            || !source_is_current(canonical, lifecycle.decision.user_turn_source_id)
            || !canonical.sources.iter().any(|basis| {
                basis.source.id == lifecycle.decision.user_turn_source_id
                    && basis.source.actor.kind == PrincipalKind::User
                    && matches!(
                        basis.source.payload,
                        SourcePayload::CurrentHostUserTurn { .. }
                    )
            })
        {
            return Err(DimensionIssue::Invalid(
                "delegation Decision lacks the exact materiality dimension or current-host response provenance"
                    .to_owned(),
            ));
        }
    }
    Ok(decisions)
}

fn applicable_decisions(
    canonical: &CanonicalReadBasis,
    dimension: &MaterialityDimension,
    applicability: &ApplicabilityQuery,
    delegation_only: bool,
) -> Result<Vec<DecisionId>, DimensionIssue> {
    let mut decisions = Vec::new();
    for decision_id in &dimension.basis.decision_basis {
        let lifecycle = current_authority_decision(canonical, *decision_id)?;
        if delegation_only
            && !matches!(lifecycle.decision.choice, DecisionChoice::Delegation { .. })
        {
            return Err(DimensionIssue::Invalid(
                "a non-delegation Decision cannot establish explicit delegation".to_owned(),
            ));
        }
        if evaluate_decision_applicability(canonical, lifecycle, applicability).state
            != DecisionApplicabilityState::ReusableCurrent
        {
            return Err(DimensionIssue::Invalid(
                "authority Decision is not reusable in the current work scope".to_owned(),
            ));
        }
        decisions.push(lifecycle.decision.id);
    }
    decisions.sort_unstable();
    decisions.dedup();
    Ok(decisions)
}

fn current_authority_decision(
    canonical: &CanonicalReadBasis,
    identity: DecisionId,
) -> Result<&DecisionLifecycle, DimensionIssue> {
    let find = |id| {
        canonical
            .active_decisions
            .iter()
            .chain(&canonical.superseded_decisions)
            .find(|lifecycle| lifecycle.decision.id == id)
    };
    let invalid = || {
        DimensionIssue::Invalid(
            "authority Decision is not active or its retained successor changes work authority"
                .into(),
        )
    };
    let mut current = find(identity).ok_or_else(invalid)?;
    let mut seen = BTreeSet::from([identity]);
    while let Some(successor) = current.superseded_by {
        let next = find(successor).ok_or_else(invalid)?;
        let (before, after) = (&current.decision, &next.decision);
        // Require each direct edge to preserve authority. A later return to an
        // earlier choice cannot authorize work under an intervening change.
        if !seen.insert(successor)
            || current.review_due.is_some()
            || !current.contradictions.is_empty()
            || !source_is_current(canonical, before.user_turn_source_id)
            || before.project_id != after.project_id
            || before.question_id != after.question_id
            || before.question_revision != after.question_revision
            || before.choice != after.choice
            || before.displayed_alternatives != after.displayed_alternatives
            || before.displayed_recommendation != after.displayed_recommendation
            || before.work_scope != after.work_scope
            || before.applicability != after.applicability
            || before.assumptions != after.assumptions
            || before.revisit_triggers != after.revisit_triggers
        {
            return Err(invalid());
        }
        current = next;
    }
    canonical
        .active_decisions
        .iter()
        .find(|lifecycle| lifecycle.decision.id == current.decision.id)
        .ok_or_else(invalid)
}

fn require_kind(
    dimension: &MaterialityDimension,
    required: WorkAuthorityBasisKind,
) -> Result<(), DimensionIssue> {
    if !dimension.basis.kinds.contains(&required) {
        return Err(DimensionIssue::Invalid(format!(
            "disposition requires {required:?} evidence"
        )));
    }
    Ok(())
}

fn source_is_current(
    canonical: &CanonicalReadBasis,
    source_id: volicord_context::SourceId,
) -> bool {
    canonical.sources.iter().any(|basis| {
        basis.source.id == source_id
            && basis.source.project_id == canonical.project.id
            && basis.freshness == SourceFreshness::Current
    })
}

fn invalid(
    mut result: WorkAuthorityResult,
    dimension_id: Option<String>,
    reason: impl Into<String>,
) -> WorkAuthorityResult {
    let reason = reason.into();
    result.disposition = WorkAuthorityDisposition::ReviewInvalid;
    result.next_action = Some(WorkAuthorityAction::ReviseMaterialityReview);
    result.reason = reason.clone();
    result
        .unresolved_requirements
        .push(requirement(dimension_id, reason, Vec::new()));
    result
}

fn scope_invalid(
    mut result: WorkAuthorityResult,
    mismatch: WorkScopeMismatch,
) -> WorkAuthorityResult {
    let reason = format!(
        "executable work scope does not cover paths {:?}, components {:?}, or work contexts {:?}",
        mismatch.uncovered_paths, mismatch.uncovered_components, mismatch.uncovered_work_contexts,
    );
    result.disposition = WorkAuthorityDisposition::ReviewInvalid;
    result.next_action = Some(WorkAuthorityAction::BindExecutableWorkScope);
    result.reason = reason.clone();
    result
        .unresolved_requirements
        .push(requirement(None, reason, Vec::new()));
    result.scope_mismatch = Some(mismatch);
    result
}

fn requirement(
    dimension_id: Option<String>,
    reason: impl Into<String>,
    decision_basis: Vec<DecisionId>,
) -> WorkAuthorityRequirement {
    WorkAuthorityRequirement {
        dimension_id,
        reason: reason.into(),
        decision_basis,
    }
}

fn compatible_prior_learning(
    current_candidate: &CandidateRecord,
    current: &crate::MaterialityReview,
    dimension: &MaterialityDimension,
    current_discovery: Option<&CandidateRecord>,
    candidates: &[CandidateRecord],
    learning: &crate::LearningDeliberation,
) -> bool {
    if learning.goal_context_id != current.goal_context_id
        || learning.baseline_analysis_snapshot_id != current.baseline_analysis_snapshot_id
        || learning
            .discovered_choice_ids
            .iter()
            .collect::<BTreeSet<_>>()
            != dimension.discovered_choice_ids.iter().collect()
    {
        return false;
    }
    let Some(previous) = candidates
        .iter()
        .find(|candidate| {
            candidate.id == learning.materiality_review_candidate_id
                && candidate.project_id == current_candidate.project_id
                && matches!(
                    candidate.disposition,
                    crate::CandidateDisposition::PendingOrRetained
                )
        })
        .and_then(|candidate| candidate.content.as_ref())
        .and_then(|content| content.materiality_review.as_ref())
    else {
        return false;
    };
    let Some(previous_dimension) = previous
        .dimensions
        .iter()
        .find(|old| old.dimension_id == dimension.dimension_id)
    else {
        return false;
    };
    let Some(discovery) = current_discovery
        .filter(|candidate| candidate.project_id == current_candidate.project_id)
        .and_then(|candidate| candidate.content.as_ref())
        .and_then(|content| content.engineering_choice_discovery.as_ref())
    else {
        return false;
    };
    let Some(previous_discovery) = crate::learning_authority::retained_discovery(
        candidates,
        current_candidate.project_id,
        previous,
    ) else {
        return false;
    };
    matches!(
        previous.learning_participation,
        LearningParticipation::Active { .. }
    ) && crate::learning_authority::same_learning_requirement(
        &previous_dimension.learning_value,
        &dimension.learning_value,
    ) && learning.engineering_choice_discovery_candidate_id
        == previous.engineering_choice_discovery_candidate_id
        && crate::learning_authority::equivalent_dimension(
            previous,
            previous_dimension,
            &previous_discovery.choices,
            current,
            dimension,
            &discovery.choices,
        )
        && crate::learning_authority::equivalent_dimension(
            previous,
            previous_dimension,
            &learning.choices,
            current,
            dimension,
            &discovery.choices,
        )
}
