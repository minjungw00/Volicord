//! The projection and surrounding read context used for one Viewer response.
use super::{ViewerError, ViewerPage, ViewerRequest};
use crate::ViewerView;
use std::time::{Duration, Instant};
use volicord_context::Project;
use volicord_operations::{LocalOperations, ProjectProjectionProfile};
use volicord_projections::{
    build_project_understanding, ProjectProjection, ProjectUnderstanding,
    ProjectionReadRequirements, UnderstandingBound,
};

pub(super) enum Observation {
    Snapshot,
    Bound(serde_json::Value),
    Unavailable,
}

pub(super) struct PreparedRead {
    pub(super) projection: ProjectProjection,
    pub(super) understanding: ProjectUnderstanding,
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

pub(super) fn prepare(
    operations: &LocalOperations,
    request: &ViewerRequest,
    snapshot: bool,
) -> Result<PreparedRead, ViewerError> {
    let catalogue_query = if snapshot {
        None
    } else {
        request.view.catalogue_query()
    };
    let projection_result = match catalogue_query {
        Some(query) if matches!(request.view, ViewerView::Overview) => operations
            .project_overview_projection_profiled(
                request.project_id,
                &query,
                &request.requested_language,
            ),
        Some(query) => operations.project_catalogue_projection_profiled(
            request.project_id,
            &query,
            &request.requested_language,
        ),
        None => {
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
    let understanding_started = Instant::now();
    let understanding = build_project_understanding(
        &projection,
        UnderstandingBound {
            max_items_per_section: 32,
        },
    );
    let understanding_duration = understanding_started.elapsed();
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
        explanations: projection
            .work_history
            .iter()
            .chain(projection.selected_work.iter())
            .chain(&projection.work_overview.current.items)
            .chain(&projection.work_overview.completed.items)
            .chain(&projection.work_overview.remaining.items)
            .chain(&projection.work_overview.next_steps.items)
            .flat_map(|w| {
                w.reading
                    .explanations
                    .iter()
                    .chain(&w.reading.name_explanations)
                    .chain(&w.reading.summary_explanations)
            })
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
                projection
                    .work_catalogue
                    .iter()
                    .flat_map(|c| c.entries.iter().chain(c.current.iter()))
                    .flat_map(|e| e.publications.iter().cloned()),
            )
            .collect(),
        project_id: request.project_id,
        html,
    }
}
