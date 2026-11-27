//! Work readings and cards that can contribute to a Viewer's read evidence.
use volicord_projections::{
    ExplanationReading, ProjectProjection, UnderstandingWork, WorkCatalogueEntry,
};

pub(crate) fn works(projection: &ProjectProjection) -> impl Iterator<Item = &UnderstandingWork> {
    projection
        .work_history
        .iter()
        .chain(projection.selected_work.iter())
        .chain(&projection.work_overview.current.items)
        .chain(&projection.work_overview.completed.items)
        .chain(&projection.work_overview.remaining.items)
        .chain(&projection.work_overview.next_steps.items)
}

pub(crate) fn work_explanations(
    work: &UnderstandingWork,
) -> [(&'static str, &[ExplanationReading]); 3] {
    [
        ("work", &work.reading.explanations),
        ("work_name", &work.reading.name_explanations),
        ("work_summary", &work.reading.summary_explanations),
    ]
}

pub(crate) fn catalogue_entries(
    projection: &ProjectProjection,
) -> impl Iterator<Item = &WorkCatalogueEntry> {
    projection
        .work_catalogue
        .iter()
        .flat_map(|catalogue| catalogue.entries.iter().chain(catalogue.current.iter()))
}
