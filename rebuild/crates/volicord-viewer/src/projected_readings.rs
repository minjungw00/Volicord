//! Projected readings and catalogue cards shared by Viewer evidence consumers.
use crate::ViewerView;
use volicord_context::ContextItemId;
use volicord_projections::{
    ExplanationProvenance, ExplanationReading, ExplanationSubject, ProjectProjection,
    UnderstandingWork, WorkOverview,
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

pub(crate) struct SubjectReadings<'a> {
    /// A receipt can use retained repository provenance even when the read
    /// supplies no repository identity for a separate live observation.
    pub(crate) subject: Option<ExplanationSubject>,
    readings: &'a [ExplanationReading],
}

impl<'a> SubjectReadings<'a> {
    fn identified(subject: ExplanationSubject, readings: &'a [ExplanationReading]) -> Self {
        Self {
            subject: Some(subject),
            readings,
        }
    }

    pub(crate) fn in_language(
        self,
        language: &'a str,
    ) -> impl Iterator<Item = &'a ExplanationReading> {
        self.readings.iter().filter(move |r| r.language == language)
    }
}

fn work_explanations(work: &UnderstandingWork) -> [SubjectReadings<'_>; 3] {
    use ExplanationSubject::{Work, WorkName, WorkSummary};
    let id = work.work_item_id;
    [
        SubjectReadings::identified(Work(id), &work.reading.explanations),
        SubjectReadings::identified(WorkName(id), &work.reading.name_explanations),
        SubjectReadings::identified(WorkSummary(id), &work.reading.summary_explanations),
    ]
}

#[derive(Clone, Copy)]
pub(crate) enum ReadingScope<'a> {
    LiveObservation(&'a ViewerView),
    Receipt,
}

pub(crate) fn subject_readings<'a>(
    projection: &'a ProjectProjection,
    scope: ReadingScope<'_>,
) -> impl Iterator<Item = SubjectReadings<'a>> {
    let receipt = matches!(scope, ReadingScope::Receipt);
    let repository = receipt
        || matches!(
            scope,
            ReadingScope::LiveObservation(ViewerView::RepositoryExplanation)
        );
    let exact_work =
        matches!(scope, ReadingScope::LiveObservation(view) if view.exact_work().is_some());
    let repository = repository.then(|| SubjectReadings {
        subject: projection
            .repository_analysis
            .analysis_snapshot
            .map(ExplanationSubject::Repository),
        readings: &projection.repository_explanations,
    });
    let decisions = receipt
        .then_some(&projection.decision_catalog)
        .into_iter()
        .flatten()
        .chain(
            (receipt || exact_work)
                .then_some(&projection.selected_work_decisions)
                .into_iter()
                .flatten(),
        )
        .filter(move |d| {
            !receipt
                || projection
                    .work_history
                    .iter()
                    .chain(projection.selected_work.iter())
                    .any(|w| w.decision_ids.contains(&d.decision.decision_id))
        })
        .map(|d| {
            SubjectReadings::identified(
                ExplanationSubject::Decision(d.decision.decision_id),
                &d.decision.explanations,
            )
        });
    works(projection, &projection.work_overview)
        .flat_map(work_explanations)
        .chain(repository)
        .chain(decisions)
}

pub(crate) fn catalogue_publications(
    projection: &ProjectProjection,
) -> impl Iterator<Item = (ContextItemId, &ExplanationProvenance)> {
    projection
        .work_catalogue
        .iter()
        .flat_map(|catalogue| catalogue.entries.iter().chain(catalogue.current.iter()))
        .flat_map(|entry| entry.publications.iter().map(move |p| (entry.id, p)))
}
