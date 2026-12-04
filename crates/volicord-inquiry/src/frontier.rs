use crate::{InquiryScope, QuestionPresentation};
use std::collections::{BTreeMap, BTreeSet};
use volicord_context::{
    CanonicalReadBasis, CanonicalRecordKind, Question, QuestionId, QuestionMateriality,
    QuestionResearchState, QuestionState,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FrontierDiagnosticKind {
    DependencyCycle,
    MissingPrerequisite,
    UnsatisfiedOutcome,
    BlockedByPrerequisite,
    InvalidDependencyRevision,
    InvalidDependencyBasis,
    SupersededByPrerequisite,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrontierDiagnostic {
    pub kind: FrontierDiagnosticKind,
    pub question_id: QuestionId,
    pub prerequisite_question_id: Option<QuestionId>,
    pub detail: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FrontierRead {
    pub project_id: volicord_context::ProjectId,
    pub questions: Vec<QuestionPresentation>,
    pub diagnostics: Vec<FrontierDiagnostic>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResumeFrontier {
    pub recomputed: FrontierRead,
    pub historical_checkpoint_questions: Vec<volicord_context::QuestionReference>,
    pub differs_from_checkpoint_observation: bool,
}

/// Recomputes resume state from canonical Questions and Decisions. A latest
/// Checkpoint is retained only as a historical observation for comparison.
pub fn recompute_frontier_for_resume(
    canonical: &CanonicalReadBasis,
    scope: &InquiryScope,
) -> ResumeFrontier {
    let recomputed = compute_frontier(canonical, scope);
    let historical_checkpoint_questions = canonical
        .latest_checkpoint
        .as_ref()
        .map(|checkpoint| checkpoint.open_questions.clone())
        .unwrap_or_default();
    let current = recomputed
        .questions
        .iter()
        .map(|question| volicord_context::QuestionReference {
            question_id: question.question_id,
            revision: question.displayed_revision,
        })
        .collect::<Vec<_>>();
    let differs_from_checkpoint_observation = current != historical_checkpoint_questions;
    ResumeFrontier {
        recomputed,
        historical_checkpoint_questions,
        differs_from_checkpoint_observation,
    }
}

/// Computes the current Inquiry frontier without mutating canonical or
/// Candidate state. Diagnostics are preserved even when no Question is ready.
pub fn compute_frontier(canonical: &CanonicalReadBasis, scope: &InquiryScope) -> FrontierRead {
    let mut diagnostics = Vec::new();
    if canonical.project.id != scope.project_id {
        return FrontierRead {
            project_id: scope.project_id,
            questions: Vec::new(),
            diagnostics: vec![FrontierDiagnostic {
                kind: FrontierDiagnosticKind::InvalidDependencyBasis,
                question_id: QuestionId::from_bytes([0; 16]),
                prerequisite_question_id: None,
                detail: "canonical read basis belongs to a different Project".to_owned(),
            }],
        };
    }

    let all = canonical
        .active_questions
        .iter()
        .chain(canonical.terminal_question_history.iter())
        .map(|question| (question.id, question))
        .collect::<BTreeMap<_, _>>();
    let source_ids = canonical
        .sources
        .iter()
        .map(|source| source.source.id)
        .collect::<BTreeSet<_>>();
    let mut question_revisions = BTreeMap::<_, BTreeSet<_>>::new();
    for basis in &canonical.revisions {
        if basis.record_kind == CanonicalRecordKind::Question {
            question_revisions
                .entry(basis.record_identity.as_str())
                .or_default()
                .extend(basis.revisions.iter().copied());
        }
    }
    let cycle_members = dependency_cycle_members(&all);
    for question_id in &cycle_members {
        diagnostics.push(FrontierDiagnostic {
            kind: FrontierDiagnosticKind::DependencyCycle,
            question_id: *question_id,
            prerequisite_question_id: None,
            detail: "Question dependency graph contains a cycle".to_owned(),
        });
    }

    let mut ready = Vec::new();
    for question in &canonical.active_questions {
        if question.project_id != scope.project_id
            || question.materiality != QuestionMateriality::Material
            || question.state != QuestionState::Open
            || question.research_state == QuestionResearchState::ResearchRequired
            || cycle_members.contains(&question.id)
            || !in_scope(question, scope)
        {
            continue;
        }
        let mut blocked = false;
        for dependency in &question.dependencies {
            let Some(prerequisite) = all.get(&dependency.question_id).copied() else {
                diagnostics.push(FrontierDiagnostic {
                    kind: FrontierDiagnosticKind::MissingPrerequisite,
                    question_id: question.id,
                    prerequisite_question_id: Some(dependency.question_id),
                    detail: "dependency names no current canonical Question".to_owned(),
                });
                blocked = true;
                continue;
            };
            let revision_is_valid = question_revisions
                .get(dependency.question_id.to_string().as_str())
                .is_some_and(|revisions| revisions.contains(&dependency.required_revision));
            if !revision_is_valid || prerequisite.revision < dependency.required_revision {
                diagnostics.push(FrontierDiagnostic {
                    kind: FrontierDiagnosticKind::InvalidDependencyRevision,
                    question_id: question.id,
                    prerequisite_question_id: Some(dependency.question_id),
                    detail: format!(
                        "required prerequisite revision {} is not a valid canonical basis",
                        dependency.required_revision
                    ),
                });
                blocked = true;
                continue;
            }
            if dependency
                .assessment_source_basis
                .iter()
                .chain(dependency.required_source_basis.iter())
                .any(|source| !source_ids.contains(source))
            {
                diagnostics.push(FrontierDiagnostic {
                    kind: FrontierDiagnosticKind::InvalidDependencyBasis,
                    question_id: question.id,
                    prerequisite_question_id: Some(dependency.question_id),
                    detail:
                        "dependency assessment or resulting basis references an unavailable Source"
                            .to_owned(),
                });
                blocked = true;
                continue;
            }
            let Some(disposition) = prerequisite.terminal_disposition.as_ref() else {
                diagnostics.push(FrontierDiagnostic {
                    kind: FrontierDiagnosticKind::UnsatisfiedOutcome,
                    question_id: question.id,
                    prerequisite_question_id: Some(dependency.question_id),
                    detail: format!(
                        "prerequisite is open; required outcome is {:?}",
                        dependency.required_outcome
                    ),
                });
                blocked = true;
                continue;
            };
            let outcome_matches = disposition.outcome == dependency.required_outcome;
            let source_matches = dependency
                .required_source_basis
                .iter()
                .all(|source| disposition.source_basis.contains(source));
            if !outcome_matches || !source_matches {
                let outcome_blocked = dependency.blocked_outcomes.contains(&disposition.outcome);
                let superseding = dependency
                    .superseding_outcomes
                    .contains(&disposition.outcome);
                diagnostics.push(FrontierDiagnostic {
                    kind: if outcome_blocked {
                        FrontierDiagnosticKind::BlockedByPrerequisite
                    } else if superseding {
                        FrontierDiagnosticKind::SupersededByPrerequisite
                    } else {
                        FrontierDiagnosticKind::UnsatisfiedOutcome
                    },
                    question_id: question.id,
                    prerequisite_question_id: Some(dependency.question_id),
                    detail: format!(
                        "prerequisite outcome {:?} and Source basis do not satisfy required outcome {:?}",
                        disposition.outcome, dependency.required_outcome
                    ),
                });
                blocked = true;
            }
        }
        if !blocked {
            ready.push(question);
        }
    }

    ready.sort_by_key(|question| (question.presentation_order, question.id));
    diagnostics.sort_by_key(|diagnostic| {
        (
            diagnostic.question_id,
            diagnostic.prerequisite_question_id,
            diagnostic.kind as u8,
        )
    });
    FrontierRead {
        project_id: scope.project_id,
        questions: ready.into_iter().map(presentation).collect(),
        diagnostics,
    }
}

fn in_scope(question: &Question, scope: &InquiryScope) -> bool {
    scope.material_scope.is_empty()
        || question
            .material_scope
            .iter()
            .any(|value| scope.material_scope.contains(value))
}

fn presentation(question: &Question) -> QuestionPresentation {
    QuestionPresentation {
        question_id: question.id,
        displayed_revision: question.revision,
        prompt_basis: question.prompt_basis.clone(),
        why_it_matters_now: question.why_it_matters_now.clone(),
        material_scope: question.material_scope.clone(),
        established_facts: question.established_facts.clone(),
        alternatives: question.alternatives.clone(),
        trade_offs: question.trade_offs.clone(),
        uncertainty: question.uncertainty.clone(),
        known_limits: question.known_limits.clone(),
        prerequisites: question.dependencies.clone(),
        what_the_answer_unlocks: question.what_the_answer_unlocks.clone(),
        allowed_non_choice_dispositions: question.allowed_non_choice_dispositions.clone(),
    }
}

fn dependency_cycle_members(all: &BTreeMap<QuestionId, &Question>) -> BTreeSet<QuestionId> {
    let mut incoming = BTreeMap::<_, Vec<_>>::new();
    let mut order = Vec::with_capacity(all.len());
    let mut reached = BTreeSet::new();
    // First collect DFS postorder. Keep the traversal on the heap so a long
    // chain of valid prerequisite Questions does not consume the thread stack.
    let mut stack = Vec::new();
    for id in all.keys().copied() {
        stack.push((id, false));
        while let Some((current, exiting)) = stack.pop() {
            if exiting {
                order.push(current);
            } else if reached.insert(current) {
                stack.push((current, true));
                for dependency in &all[&current].dependencies {
                    let target = dependency.question_id;
                    if all.contains_key(&target) {
                        incoming.entry(target).or_default().push(current);
                        stack.push((target, false));
                    }
                }
            }
        }
    }
    // Walk reversed edges in decreasing postorder. Each walk is exactly one
    // strongly connected component, including members behind a cross edge.
    let mut cycles = BTreeSet::new();
    let mut component = Vec::new();
    let mut pending = Vec::new();
    for id in order.into_iter().rev() {
        if !reached.remove(&id) {
            continue;
        }
        component.clear();
        pending.push(id);
        while let Some(current) = pending.pop() {
            component.push(current);
            if let Some(predecessors) = incoming.get(&current) {
                pending.extend(predecessors.iter().copied().filter(|id| reached.remove(id)));
            }
        }
        if component.len() > 1 || incoming.get(&id).is_some_and(|edges| edges.contains(&id)) {
            cycles.extend(component.iter().copied());
        }
    }
    cycles
}
