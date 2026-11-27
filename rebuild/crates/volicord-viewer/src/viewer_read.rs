//! The projection and surrounding read context used for one Viewer response.
use super::{ViewerError, ViewerPage, ViewerRequest};
use crate::projected_readings;
use crate::ViewerView;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use volicord_context::{Project, ProjectId};
use volicord_operations::{LocalOperations, ProjectProjectionProfile};
use volicord_projections::{
    build_project_understanding, ProjectProjection, ProjectUnderstanding,
    ProjectionReadRequirements, UnderstandingBound, UnderstandingWorkState, WorkCatalogueQuery,
};

pub(super) enum Observation {
    Snapshot,
    Bound(serde_json::Value),
    Unavailable,
}

pub(super) struct PreparedRead {
    pub(super) projection: ProjectProjection,
    pub(super) understanding: Option<ProjectUnderstanding>,
    pub(super) choices: Vec<Project>,
    pub(super) observation: Observation,
    pub(super) projection_profile: ProjectProjectionProfile,
    pub(super) understanding_duration: Duration,
    // Preserve the diagnostic boundary after understanding, including display
    // binding and Project choices in the time to prepare the HTML.
    pub(super) presentation_started: Instant,
}

pub(super) fn read_requirements(view: &ViewerView) -> ProjectionReadRequirements {
    ProjectionReadRequirements {
        code: false,
        inspection: view.exact_work().is_some(),
    }
}

enum ReadPlan {
    Overview(WorkCatalogueQuery),
    Catalogue(WorkCatalogueQuery),
    Subject,
    Snapshot,
}

impl ReadPlan {
    fn for_view(view: &ViewerView, snapshot: bool) -> Self {
        if snapshot {
            return Self::Snapshot;
        }
        match view.catalogue_query() {
            Some(query) if matches!(view, ViewerView::Overview) => Self::Overview(query),
            Some(query) => Self::Catalogue(query),
            None => Self::Subject,
        }
    }
}

pub(super) fn prepare(
    operations: &LocalOperations,
    request: &ViewerRequest,
    snapshot: bool,
) -> Result<PreparedRead, ViewerError> {
    let plan = ReadPlan::for_view(&request.view, snapshot);
    let projection_result = match &plan {
        ReadPlan::Overview(query) => operations.project_overview_projection_profiled(
            request.project_id,
            query,
            &request.requested_language,
        ),
        ReadPlan::Catalogue(query) => operations.project_catalogue_projection_profiled(
            request.project_id,
            query,
            &request.requested_language,
        ),
        ReadPlan::Subject | ReadPlan::Snapshot => {
            let mut requirements = read_requirements(&request.view);
            requirements.inspection |= snapshot;
            operations.project_projection_read_profiled(
                request.project_id,
                request.view.selection(),
                request.view.detail(),
                requirements,
            )
        }
    };
    let (projection, projection_profile) = projection_result.map_err(|error| {
        let mut result = ViewerError::new(format!("cannot build Project view: {error}"));
        result.not_found = error.work_selection_cause().is_some();
        result
    })?;
    let (understanding, understanding_duration) =
        if matches!(plan, ReadPlan::Overview(_) | ReadPlan::Snapshot) {
            let started = Instant::now();
            let understanding = build_project_understanding(
                &projection,
                UnderstandingBound {
                    max_items_per_section: 32,
                },
            );
            (Some(understanding), started.elapsed())
        } else {
            (None, Duration::ZERO)
        };
    let presentation_started = Instant::now();
    let observation = if snapshot {
        Observation::Snapshot
    } else {
        match crate::observation::context(operations.layout().root(), request, &projection) {
            Ok(observation) => Observation::Bound(observation),
            Err(_) => Observation::Unavailable,
        }
    };
    let choices = if snapshot {
        Vec::new()
    } else {
        project_choices(operations)?
    };
    Ok(PreparedRead {
        projection,
        understanding,
        choices,
        observation,
        projection_profile,
        understanding_duration,
        presentation_started,
    })
}

/// Navigation on a rejected read comes from canonical records without
/// preparing a catalogue, article or display observation.
pub(super) struct NavigationRead {
    project: Project,
    state_counts: BTreeMap<UnderstandingWorkState, usize>,
    pub(super) choices: Vec<Project>,
}

impl NavigationRead {
    pub(super) fn read(operations: &LocalOperations, id: ProjectId) -> Result<Self, ViewerError> {
        let canonical = operations
            .canonical_basis(id)
            .map_err(|error| ViewerError::new(error.to_string()))?;
        let state_counts = volicord_projections::project_work_state_counts(&canonical);
        Ok(Self {
            project: canonical.project,
            state_counts,
            choices: project_choices(operations)?,
        })
    }

    pub(super) fn chrome(&self) -> super::shell::ProjectNavigation<'_> {
        super::shell::ProjectNavigation {
            name: &self.project.display_name,
            revision: self.project.revision,
            work_count: self.state_counts.values().sum(),
            state_counts: &self.state_counts,
        }
    }
}

pub(super) fn project_choices(operations: &LocalOperations) -> Result<Vec<Project>, ViewerError> {
    operations
        .project_choices(0)
        .map_err(|error| ViewerError::new(error.to_string()))
}

pub(super) fn page_with_receipt(
    request: &ViewerRequest,
    projection: &ProjectProjection,
    html: String,
) -> ViewerPage {
    ViewerPage {
        verification_basis: volicord_projections::work_verification_publication_basis(projection),
        canonical_read_fingerprint: projection.canonical_read_fingerprint.clone(),
        explanations: projected_readings::works(projection, &projection.work_overview)
            .flat_map(projected_readings::work_explanations)
            .flat_map(|(_, readings)| readings)
            .chain(&projection.repository_explanations)
            .chain(
                projection
                    .decision_catalog
                    .iter()
                    .chain(projection.selected_work_decisions.iter())
                    .filter(|d| {
                        projection
                            .work_history
                            .iter()
                            .chain(projection.selected_work.iter())
                            .any(|w| w.decision_ids.contains(&d.decision.decision_id))
                    })
                    .flat_map(|d| &d.decision.explanations),
            )
            .filter(|e| {
                e.language == request.requested_language
                    && e.state == volicord_projections::ExplanationState::Current
            })
            .filter_map(volicord_projections::ExplanationReading::provenance)
            .chain(
                projected_readings::catalogue_entries(projection)
                    .flat_map(|e| e.publications.iter().cloned()),
            )
            .collect(),
        project_id: request.project_id,
        html,
    }
}
