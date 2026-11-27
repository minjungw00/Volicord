//! Work readings and cards that can contribute to a Viewer's read evidence.
use volicord_projections::{
    ExplanationReading, ProjectProjection, UnderstandingWork, WorkCatalogueEntry, WorkOverview,
};

pub(crate) fn works<'a>(
    projection: &'a ProjectProjection,
    overview: &'a WorkOverview,
) -> impl Iterator<Item = &'a UnderstandingWork> {
    projection
        .work_history
        .iter()
        .chain(projection.selected_work.iter())
        .chain(&overview.current.items)
        .chain(&overview.completed.items)
        .chain(&overview.remaining.items)
        .chain(&overview.next_steps.items)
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
