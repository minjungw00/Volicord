//! Authorized catalogue selection, before search, counts, sorting and paging.
use crate::explanation::{purpose, ExplanationRepositoryComparisons, PublicationRead};
use crate::{Error, LocalOperations};
use std::{cmp::Reverse, collections::BTreeMap};
use volicord_context::{CanonicalReadBasis, ContextItemId, ProjectId};
use volicord_privacy::PrivacyStore;
use volicord_projections::*;

fn recent_key(entry: &WorkCatalogueEntry) -> (bool, Reverse<Option<i64>>, ContextItemId) {
    (
        entry.updated_at.is_none(),
        Reverse(entry.updated_at),
        entry.id,
    )
}

fn current_work(entries: &[WorkCatalogueEntry]) -> Option<WorkCatalogueEntry> {
    entries
        .iter()
        .find(|e| e.state == UnderstandingWorkState::InProgress)
        .cloned()
}

fn card_text(retained: &RetainedExplanation, question: ExplanationQuestion) -> Option<String> {
    retained
        .realization
        .generated_units()
        .find(|unit| unit.question == question)
        .map(|unit| unit.text.clone())
}

impl LocalOperations {
    pub fn query_work_catalogue(
        &self,
        project: ProjectId,
        query: &WorkCatalogueQuery,
        language: &str,
    ) -> Result<WorkCataloguePage, Error> {
        query.validate().map_err(Error::new)?;
        if language.is_empty() || language.len() > 128 || language.chars().any(char::is_control) {
            return Err(Error::new("invalid content language"));
        }
        let _inspection = self.layout().acquire_health_lock()?;
        self.work_catalogue_from(
            &self.canonical_basis(project)?,
            query,
            language,
            &mut ExplanationRepositoryComparisons::default(),
            None,
        )
    }

    pub(crate) fn work_catalogue_from(
        &self,
        canonical: &CanonicalReadBasis,
        query: &WorkCatalogueQuery,
        language: &str,
        comparisons: &mut ExplanationRepositoryComparisons,
        snapshot_works: Option<&BTreeMap<ContextItemId, &UnderstandingWork>>,
    ) -> Result<WorkCataloguePage, Error> {
        let project = canonical.project.id;
        let canonical_read = CanonicalExplanationRead::new(canonical);
        let mut entries = canonical_read.work_catalogue_metadata();
        if let Some(exported) = snapshot_works {
            entries.retain(|entry| exported.contains_key(&entry.id));
        }
        let card_purposes = entries
            .iter()
            .filter(|_| snapshot_works.is_none())
            .flat_map(|entry| {
                [
                    ExplanationSubject::WorkName(entry.id),
                    ExplanationSubject::WorkSummary(entry.id),
                ]
            })
            .map(|subject| purpose(subject, language))
            .collect::<Vec<_>>();
        let records = self
            .incomplete_committed_invalidations(project)
            .and_then(|invalidations| {
                PrivacyStore::open(self.layout().privacy_store())
                    .and_then(|s| {
                        s.inspect_work_catalogue_with_invalidations(
                            project,
                            &card_purposes,
                            &invalidations,
                        )
                    })
                    .map_err(|e| Error::with_source("catalogue authority unavailable", e))
            });
        let records = match records {
            Ok(records) => records,
            Err(error) if snapshot_works.is_none() => return Err(error),
            // The same offline rows can display canonical identities and states
            // even when their authored publications cannot be inspected.
            Err(_) => {
                entries.sort_by_key(recent_key);
                for entry in &mut entries {
                    entry.article = CatalogueArticle::Unavailable;
                }
                return Ok(WorkCataloguePage {
                    query: query.clone(),
                    basis: String::new(),
                    refreshed: false,
                    matched_count: entries.len(),
                    current: current_work(&entries),
                    cost: WorkCatalogueCost {
                        classified_works: entries.len(),
                        ..Default::default()
                    },
                    entries,
                });
            }
        };
        let read = PublicationRead::new(canonical_read, &records);
        let read_publication = |subject| {
            read.latest(&purpose(subject, language))
                .map(|record| self.permitted_publication_record(&read, record, subject, language))
        };
        let mut cost = WorkCatalogueCost {
            classified_works: entries.len(),
            ..Default::default()
        };
        cost.storage_metadata_and_card_bytes = serde_json::to_vec(&records.managed_derived)
            .map_err(|e| Error::with_source("catalogue metadata encoding failed", e))?
            .len();
        for entry in &mut entries {
            for (subject, question) in [
                (
                    ExplanationSubject::WorkName(entry.id),
                    ExplanationQuestion::Heading,
                ),
                (
                    ExplanationSubject::WorkSummary(entry.id),
                    ExplanationQuestion::Synopsis,
                ),
            ] {
                cost.card_publications_validated += 1;
                let card = if let Some(exported) = snapshot_works {
                    // Snapshot cards reuse the detail's exact Source-read
                    // authority, including unavailable editions.
                    exported.get(&entry.id).and_then(|work| {
                        let readings = if question == ExplanationQuestion::Heading {
                            &work.reading.name_explanations
                        } else {
                            &work.reading.summary_explanations
                        };
                        let reading = readings
                            .iter()
                            .find(|reading| reading.language == language)?;
                        let provenance = reading.provenance()?;
                        Some((card_text(reading.content.as_ref()?, question), provenance))
                    })
                } else {
                    read_publication(subject)
                        .and_then(Result::ok)
                        .map(|(retained, _)| {
                            (
                                card_text(&retained, question),
                                ExplanationProvenance::from(&retained),
                            )
                        })
                };
                if let Some((value, provenance)) = card {
                    if question == ExplanationQuestion::Heading {
                        entry.name = value;
                    } else {
                        entry.summary = value;
                    }
                    entry.publications.push(provenance);
                }
            }
            let article = purpose(ExplanationSubject::Work(entry.id), language);
            if let Some(record) = read.latest(&article) {
                entry.article = if read.check_lifecycle(record).is_ok() {
                    CatalogueArticle::Recorded
                } else {
                    CatalogueArticle::Unavailable
                };
            }
        }
        // Hash only authorized visible fields, exact publication identities and
        // query scope. Forbidden prose and article bytes never affect this token.
        let visible = entries.iter().map(|e| serde_json::json!({"id":e.id.to_string(),"name":e.name,"summary":e.summary,"publications":e.publications.iter().map(|p| (&p.publication_id,&p.realization_fingerprint)).collect::<Vec<_>>(),"state":format!("{:?}",e.state),"created":e.created_at,"updated":e.updated_at,"checkpoints":e.checkpoint_count,"unresolved_failed_reports":e.unresolved_failed_reports,"article":format!("{:?}",e.article)})).collect::<Vec<_>>();
        let basis = explanation_text_hash(&serde_json::json!({"project":project.to_string(),"language":language,"term":query.term.trim().to_lowercase(),"state":format!("{:?}",query.state),"order":format!("{:?}",query.order),"entries":visible}).to_string());
        entries.sort_by_key(recent_key);
        let mut current = current_work(&entries);
        let term = query.term.trim().to_lowercase();
        entries.retain(|e| {
            query.state.is_none_or(|s| s == e.state)
                && (term.is_empty()
                    || e.name
                        .iter()
                        .chain(&e.summary)
                        .any(|s| s.to_lowercase().contains(&term)))
        });
        match query.order {
            WorkCatalogueOrder::Recent => {}
            WorkCatalogueOrder::Oldest => {
                entries.sort_by_key(|e| (e.updated_at.is_none(), e.updated_at, e.id))
            }
            WorkCatalogueOrder::Name => entries.sort_by_cached_key(|e| {
                (
                    e.name.is_none(),
                    e.name.as_deref().unwrap_or_default().to_lowercase(),
                    e.id,
                )
            }),
        }
        let matched_count = entries.len();
        let mut effective = query.clone();
        let refreshed = query.expected_basis.as_ref().is_some_and(|b| b != &basis)
            || query.page.saturating_mul(WORK_CATALOGUE_PAGE_SIZE) >= matched_count
                && query.page > 0;
        if refreshed {
            effective.page = 0;
        }
        effective.expected_basis = Some(basis.clone());
        if snapshot_works.is_none() {
            entries = entries
                .into_iter()
                .skip(effective.page.saturating_mul(WORK_CATALOGUE_PAGE_SIZE))
                .take(WORK_CATALOGUE_PAGE_SIZE)
                .collect();
        }
        // Compare only visible publications, after filtering and paging. Reuse
        // the same admitted publication and inventory comparison as detail;
        // neither article production nor Source-body reading is requested.
        let mut states = BTreeMap::new();
        let comparison_count = comparisons.len();
        for entry in entries.iter_mut().chain(current.iter_mut()) {
            if let Some(&(article, comparison)) = states.get(&entry.id) {
                entry.article = article;
                entry.repository_comparison = comparison;
                continue;
            }
            if entry.article != CatalogueArticle::Recorded {
                continue;
            }
            cost.article_status_reads += 1;
            match read_publication(ExplanationSubject::Work(entry.id)) {
                Some(Ok((retained, _))) => {
                    cost.article_status_publication_bytes += serde_json::to_vec(&retained)
                        .map_err(|e| Error::with_source("article status encoding failed", e))?
                        .len();
                    entry.repository_comparison = self
                        .retained_applicability_in_read(
                            canonical,
                            &retained,
                            Vec::new(),
                            comparisons,
                        )
                        .repository_comparison;
                }
                _ => entry.article = CatalogueArticle::Unavailable,
            }
            states.insert(entry.id, (entry.article, entry.repository_comparison));
        }
        cost.repository_comparisons = comparisons.len() - comparison_count;
        Ok(WorkCataloguePage {
            query: effective,
            basis,
            refreshed,
            matched_count,
            entries,
            current,
            cost,
        })
    }
}
