//! Explicit interactive-host generation lifecycle, owned Derived storage, and
//! read-time freshness. No read can generate, dispatch, or transmit anything.
use crate::explanation_sources::RetainedSourceRead;
use crate::operations::{now_micros, parse_identity};
use crate::{AnalysisSnapshotId, Error, LocalOperations};
use std::collections::{BTreeMap, BTreeSet};
use volicord_context::{
    CanonicalReadBasis, CheckpointId, ContextItemId, DecisionId, ProjectId, QuestionId, SourceId,
};
use volicord_privacy::{
    ManagedCanonicalLink, ManagedDerivedDraft, ManagedDerivedId, ManagedDerivedKind,
    ManagedDerivedRecord, ManagedDerivedState, PrivacyStore, ProjectPrivacyInspection,
    SourceObservationDeadlines,
};
use volicord_projections::*;
use volicord_repository_intelligence::{
    AnalysisMetadata, CanonicalGrounding, ReaderInventoryObservation, RepositorySnapshot,
};

/// Exact realization/unit/citation selection; offset is relative to that cited
/// range, never an arbitrary file interval. Each read returns at most 4096 bytes.
#[derive(Clone, Debug)]
pub struct ExplanationCitationSelection {
    pub publication_id: String,
    pub realization_fingerprint: String,
    pub unit_index: usize,
    pub citation_index: usize,
    pub offset: usize,
}

/// A continuation is bound to one exact canonical field, never only an offset.
#[derive(Clone, Copy, Debug)]
pub struct ExplanationEvidencePage<'a> {
    pub offset: usize,
    pub expected_fingerprint: Option<&'a str>,
}

pub(crate) fn purpose(subject: ExplanationSubject, language: &str) -> String {
    format!("explanation:{}:{language}", subject.key())
}

/// One immutable Project read for publication selection and admission.
pub(crate) struct PublicationRead<'a> {
    canonical: CanonicalExplanationRead<'a>,
    records: &'a ProjectPrivacyInspection,
    latest: BTreeMap<&'a str, &'a ManagedDerivedRecord>,
    withheld: BTreeSet<ManagedDerivedId>,
    withdrawals: BTreeMap<&'a str, (usize, ManagedDerivedState)>,
    deadlines: SourceObservationDeadlines<'a>,
}

impl<'a> PublicationRead<'a> {
    pub(crate) fn new(
        canonical: CanonicalExplanationRead<'a>,
        records: &'a ProjectPrivacyInspection,
    ) -> Self {
        let withheld = records
            .withheld_for_canonical_forgetting
            .iter()
            .copied()
            .collect::<BTreeSet<_>>();
        let mut latest = BTreeMap::new();
        let mut withdrawals = BTreeMap::new();
        for (position, record) in records.managed_derived.iter().enumerate() {
            if record.kind == ManagedDerivedKind::CachedSummary
                && record.purpose.starts_with("explanation:")
            {
                // Local insertion order remains authoritative even after deletion,
                // on UTC ties or after clock rollback.
                latest.insert(record.purpose.as_str(), record);
            }
            if record.kind == ManagedDerivedKind::SourceObservation
                && ((record.state == ManagedDerivedState::Deleted && !record.expired_by_cleanup())
                    || record.state == ManagedDerivedState::Invalidated
                    || withheld.contains(&record.id))
            {
                if let Some(source) = record.purpose.rsplit(':').next() {
                    withdrawals
                        .entry(source)
                        .or_insert((position, record.state));
                }
            }
        }
        Self {
            canonical,
            records,
            latest,
            withheld,
            withdrawals,
            deadlines: SourceObservationDeadlines::new(&records.managed_derived),
        }
    }

    pub(crate) fn latest(&self, purpose: &str) -> Option<&'a ManagedDerivedRecord> {
        self.latest.get(purpose).copied()
    }

    pub(crate) fn check_lifecycle(&self, record: &ManagedDerivedRecord) -> Result<(), Error> {
        let failure = if self.withheld.contains(&record.id) {
            Some(ExplanationFailureReason::Withheld)
        } else if record.state == ManagedDerivedState::Deleted {
            Some(ExplanationFailureReason::Deleted)
        } else if record
            .retained_until
            .is_some_and(|t| now_micros().is_ok_and(|now| t <= now))
            && !self.deadlines.matches_explanation(record)
        {
            Some(ExplanationFailureReason::Expired)
        } else if !matches!(
            record.state,
            ManagedDerivedState::Current | ManagedDerivedState::Stale
        ) {
            Some(ExplanationFailureReason::Changed)
        } else {
            None
        };
        match failure {
            Some(reason) => {
                Err(Error::new("publication is not current or permitted")
                    .with_reading_failure(reason))
            }
            None => Ok(()),
        }
    }
}

/// Exact Analysis Snapshot comparisons for a single reader projection.
#[derive(Default)]
pub(crate) struct ExplanationRepositoryComparisons {
    by_snapshot: BTreeMap<AnalysisSnapshotId, RepositoryComparison>,
    by_exclusions: BTreeMap<Vec<String>, ReaderInventoryObservation>,
}

#[derive(Clone, Copy)]
struct RepositoryComparison {
    state: RepositoryComparisonState,
    checked_at: Option<i64>,
}

impl ExplanationRepositoryComparisons {
    pub(crate) fn observe(
        &mut self,
        metadata: &AnalysisMetadata,
        current: Option<ReaderInventoryObservation>,
    ) {
        let comparison = match current {
            Some(current) => {
                let comparison =
                    RepositoryComparison::observed(current.matches(metadata), &current.repository);
                let exclusions =
                    crate::operations::projection_exclusions(&metadata.inventory.entries);
                self.by_exclusions.insert(exclusions, current);
                comparison
            }
            None => RepositoryComparison::unavailable(),
        };
        self.by_snapshot.insert(metadata.identity, comparison);
    }

    fn compare(
        &mut self,
        operations: &LocalOperations,
        canonical: &CanonicalReadBasis,
        id: AnalysisSnapshotId,
    ) -> RepositoryComparison {
        if let Some(comparison) = self.by_snapshot.get(&id) {
            return *comparison;
        }
        let comparison = if let Ok(metadata) =
            operations.repository_source_metadata(canonical.project.id, id)
        {
            let exclusions = crate::operations::projection_exclusions(&metadata.inventory.entries);
            if let Some(observation) = self.by_exclusions.get(&exclusions) {
                CanonicalGrounding::from_read_basis(canonical)
                    .ok()
                    .and_then(|grounding| {
                        observation
                            .repository
                            .identity_for_source(&grounding, metadata.repository_source.identity())
                    })
                    .map_or_else(RepositoryComparison::unavailable, |identity| {
                        RepositoryComparison::observed(
                            identity == metadata.repository_snapshot
                                || observation.matches(&metadata),
                            &observation.repository,
                        )
                    })
            } else {
                let current = operations
                    .observe_reader_inventory(
                        canonical,
                        metadata.repository_source.identity(),
                        &metadata.inventory.entries,
                    )
                    .ok();
                self.observe(&metadata, current);
                return self.by_snapshot[&id];
            }
        } else {
            RepositoryComparison::unavailable()
        };
        self.by_snapshot.insert(id, comparison);
        comparison
    }

    pub(crate) fn inventory_observations(&self) -> usize {
        self.by_exclusions.len()
    }

    pub(crate) fn len(&self) -> usize {
        self.by_snapshot.len()
    }
}

impl RepositoryComparison {
    fn observed(equal: bool, observation: &RepositorySnapshot) -> Self {
        Self {
            state: if equal {
                RepositoryComparisonState::VerifiedAtRead
            } else {
                RepositoryComparisonState::Changed
            },
            checked_at: Some(observation.observed_at_unix_micros),
        }
    }

    fn unavailable() -> Self {
        Self {
            state: RepositoryComparisonState::Unavailable,
            checked_at: now_micros().ok().map(|t| t.as_unix_micros()),
        }
    }
}

impl LocalOperations {
    /// Request-local dependency view. All lifecycle metadata is retained, while
    /// unrelated article/Source/provider bodies stay behind the storage boundary.
    pub(crate) fn explanation_dependencies(
        &self,
        project: ProjectId,
    ) -> Result<volicord_privacy::ProjectPrivacyInspection, Error> {
        let invalidations = self.incomplete_committed_invalidations(project)?;
        PrivacyStore::open(self.layout().privacy_store())
            .and_then(|store| {
                store.inspect_read_dependencies_with_invalidations(project, &invalidations)
            })
            .map_err(|error| Error::with_source("explanation dependency inspection failed", error))
    }

    /// Bounded lossless reading of one exact admitted publication. Every page
    /// revalidates all dependencies, including dependencies outside that page.
    /// Offsets are UTF-8 bytes of compact JSON, not paragraph or file offsets.
    pub fn read_explanation_page(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
        language: &str,
        offset: usize,
        expected_fingerprint: Option<&str>,
    ) -> Result<serde_json::Value, Error> {
        const CHUNK: usize = 8_192;
        const CONTENT: usize = 1_048_576;
        let _inspection = self.layout().acquire_health_lock()?;
        let (canonical, retained, publication_id) =
            self.permitted_read_publication(project, subject, language)?;
        let sources =
            self.read_retained_sources(&canonical, subject, &retained.realization, None)?;
        let applicability =
            self.retained_applicability(&canonical, &retained, sources.availability);
        let document = compact_publication(&retained, &publication_id);
        let encoded = serde_json::to_string(&document)
            .map_err(|e| Error::with_source("publication encoding failed", e))?;
        if encoded.len() > CONTENT {
            return Err(Error::new(format!("unsupported publication reading size: {} bytes exceeds {CONTENT}; no content returned", encoded.len())));
        }
        let fingerprint = explanation_text_hash(&encoded);
        if (offset > 0 && expected_fingerprint.is_none())
            || expected_fingerprint.is_some_and(|expected| expected != fingerprint)
        {
            return Err(Error::new("publication continuation changed or belongs to another Project, subject, language or realization"));
        }
        if offset >= encoded.len() || !encoded.is_char_boundary(offset) {
            return Err(Error::new("invalid publication UTF-8 offset"));
        }
        let mut end = (offset + CHUNK).min(encoded.len());
        while !encoded.is_char_boundary(end) {
            end -= 1;
        }
        Ok(
            serde_json::json!({"project_id":project.to_string(),"subject":subject,"language":language,
            "publication_id":publication_id,"realization_fingerprint":document["provenance"]["realization_fingerprint"],
            "fingerprint":fingerprint,"encoding":"compact_json_utf8","offset":offset,
            "chunk":&encoded[offset..end],"next_offset":(end < encoded.len()).then_some(end),
            "state":if end == encoded.len() {"complete"} else {"partial"},
            "total_utf8_bytes":encoded.len(),"remaining_utf8_bytes":encoded.len()-end,
            "chunk_byte_limit":CHUNK,"supported_content_byte_limit":CONTENT,"response_byte_limit":65_536,
            "applicability":applicability,"read_only":true}),
        )
    }

    /// Shared publication authority for bounded document and exact citation reads.
    /// The caller holds the inspection lock; Source validation follows selection.
    fn permitted_read_publication(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
        language: &str,
    ) -> Result<(CanonicalReadBasis, RetainedExplanation, String), Error> {
        let canonical = self.canonical_basis(project)?;
        let records = self.explanation_dependencies(project)?;
        let (retained, publication) =
            self.permitted_publication_from(&canonical, &records, subject, language)?;
        Ok((canonical, retained, publication))
    }

    pub(crate) fn permitted_publication_from(
        &self,
        canonical: &CanonicalReadBasis,
        records: &volicord_privacy::ProjectPrivacyInspection,
        subject: ExplanationSubject,
        language: &str,
    ) -> Result<(RetainedExplanation, String), Error> {
        let read = PublicationRead::new(CanonicalExplanationRead::new(canonical), records);
        self.permitted_publication(&read, subject, language)
    }

    fn permitted_publication(
        &self,
        read: &PublicationRead<'_>,
        subject: ExplanationSubject,
        language: &str,
    ) -> Result<(RetainedExplanation, String), Error> {
        let target = purpose(subject, language);
        let record = read.latest(&target).ok_or_else(|| {
            Error::new("publication unavailable: missing")
                .with_reading_failure(ExplanationFailureReason::Missing)
        })?;
        self.permitted_publication_record(read, record, subject, language)
    }

    pub(crate) fn permitted_publication_record(
        &self,
        read: &PublicationRead<'_>,
        record: &ManagedDerivedRecord,
        subject: ExplanationSubject,
        language: &str,
    ) -> Result<(RetainedExplanation, String), Error> {
        let project = read.records.project_id;
        read.check_lifecycle(record)?;
        // Select by insertion order and check lifecycle before fetching the exact
        // body. Never fall back to an older publication, including after deletion.
        let stored_content;
        let content = if let Some(content) = record.content.as_deref() {
            Some(content)
        } else {
            let mut stored = PrivacyStore::open(self.layout().privacy_store())
                .and_then(|store| store.get_derived(project, record.id))
                .map_err(|error| Error::with_source("selected publication unavailable", error))?;
            stored_content = stored.content.take();
            if &stored != record {
                return Err(
                    Error::new("publication dependencies changed during selection")
                        .with_reading_failure(ExplanationFailureReason::Changed),
                );
            }
            stored_content.as_deref()
        };
        let mut retained = decode_explanation(content).map_err(|(state, reason)| {
            Error::new(reason).with_reading_failure(
                ExplanationApplicability::unavailable(state)
                    .limitation
                    .unwrap_or(ExplanationFailureReason::Unavailable),
            )
        })?;
        retained.publication_id = Some(record.id.to_string());
        if retained.project_id != project.to_string()
            || retained.subject != subject
            || retained.realization.language != language
        {
            return Err(Error::new("publication identity is corrupt")
                .with_reading_failure(ExplanationFailureReason::Corrupt));
        }
        let corrupt = || {
            Error::new("publication admission metadata is corrupt")
                .with_reading_failure(ExplanationFailureReason::Corrupt)
        };
        let mut required_sources: std::collections::BTreeSet<_> = retained
            .evidence
            .iter()
            .flat_map(|e| e.sources.iter().cloned())
            .collect();
        for citation in retained.realization.citations() {
            required_sources.insert(citation.source_id.clone());
            required_sources.insert(citation.repository_source_id.clone());
        }
        let included_source_ids = record
            .included_sources
            .iter()
            .map(|source| source.identity().to_string())
            .collect::<BTreeSet<_>>();
        if record.included_sources.iter().any(|source| {
            source.project() != project
                || !record
                    .canonical_links
                    .contains(&ManagedCanonicalLink::Source(source.identity()))
        }) || !required_sources.is_subset(&included_source_ids)
        {
            return Err(corrupt());
        }
        for evidence in &retained.evidence {
            if evidence.record_kind == "analysis_snapshot" {
                continue;
            }
            let id = parse_identity(&evidence.identity).map_err(|_| corrupt())?;
            let link = match evidence.record_kind.as_str() {
                "context_item" => ManagedCanonicalLink::ContextItem(ContextItemId::from_bytes(id)),
                "checkpoint" => ManagedCanonicalLink::Checkpoint(CheckpointId::from_bytes(id)),
                "decision" => ManagedCanonicalLink::Decision(DecisionId::from_bytes(id)),
                "question" => ManagedCanonicalLink::Question(QuestionId::from_bytes(id)),
                _ => return Err(corrupt()),
            };
            if !record.canonical_links.contains(&link) {
                return Err(corrupt());
            }
        }
        if matches!(subject, ExplanationSubject::Repository(id) if record.analysis_snapshot != Some(id))
        {
            return Err(corrupt());
        }
        // Explicit body deletion/access withdrawal propagates to the explanation;
        // ordinary expiry removes only evidence bytes. No older-record fallback.
        for source in &record.included_sources {
            let current = read.canonical.source(source.identity());
            let admitted_unavailable = current.is_some_and(|s| {
                retained.source_status.iter().any(|status| {
                    status["identity"] == source.identity().to_string()
                        && status["availability"] == format!("{:?}", s.availability)
                })
            });
            // A canonical report may have been admitted with an explicitly
            // unavailable historical witness. Preserve that recorded limitation;
            // loss of a previously available witness remains a blocking change.
            if current.is_none()
                || current.is_some_and(|s| {
                    s.availability != volicord_context::Availability::Available
                        && !admitted_unavailable
                })
            {
                return Err(Error::new("publication Source authority withdrawn")
                    .with_reading_failure(ExplanationFailureReason::Withheld));
            }
        }
        // Keep the first blocking observation in the original storage order.
        if let Some((_, state)) = included_source_ids
            .iter()
            .filter_map(|id| read.withdrawals.get(id.as_str()))
            .min_by_key(|(position, _)| position)
        {
            let reason = if *state == ManagedDerivedState::Deleted {
                ExplanationFailureReason::Deleted
            } else {
                ExplanationFailureReason::Withheld
            };
            return Err(
                Error::new("publication evidence explicitly removed or withheld")
                    .with_reading_failure(reason),
            );
        }
        let basis = self.retained_basis(&read.canonical, &retained)?;
        if validate_retained_explanation(&basis, &retained).is_err() {
            return Err(
                Error::new("publication basis changed; reopen the current explanation")
                    .with_reading_failure(ExplanationFailureReason::Changed),
            );
        }
        Ok((retained, record.id.to_string()))
    }

    pub(crate) fn validate_read_publication(
        &self,
        project: ProjectId,
        fingerprint: &str,
        explanations: &[ExplanationProvenance],
        verification: &[WorkVerificationBasis],
    ) -> Result<(), Error> {
        let canonical = self.canonical_basis(project)?;
        if canonical_read_fingerprint(&canonical) != fingerprint {
            return Err(Error::new(
                "read basis changed; render again before publication",
            ));
        }
        if explanations.is_empty() && verification.is_empty() {
            return Ok(());
        }
        let records = self.explanation_dependencies(project)?;
        let read = PublicationRead::new(CanonicalExplanationRead::new(&canonical), &records);
        let mut checked = BTreeMap::<_, Vec<&ExplanationProvenance>>::new();
        for provenance in explanations {
            let checked = checked
                .entry((provenance.subject.key(), provenance.language.as_str()))
                .or_default();
            // Full equality includes the ephemeral Source-read fingerprint,
            // which is excluded from serialized provenance.
            if checked.contains(&provenance) {
                continue;
            }
            let (retained, _) =
                self.permitted_publication(&read, provenance.subject, &provenance.language)?;
            let mut expected = ExplanationProvenance::from(&retained);
            if retained.realization.citations().next().is_some()
                && provenance.source_read_fingerprint.is_none()
            {
                return Err(Error::new(
                    "missing evidence read basis; render again before publication",
                ));
            }
            if provenance.source_read_fingerprint.is_some() {
                let sources = self.read_retained_sources_in_read(
                    &canonical,
                    provenance.subject,
                    &retained.realization,
                    None,
                    RetainedSourceRead {
                        inspection: Some(read.records),
                        ..Default::default()
                    },
                )?;
                expected.source_read_fingerprint =
                    Some(source_availability_fingerprint(&sources.availability));
            }
            if expected != *provenance {
                return Err(Error::new(
                    "explanation changed; render again before publication",
                ));
            }
            checked.push(provenance);
        }
        self.validate_work_verification_publication(&canonical, &records, verification)
    }

    pub fn prepare_explanation(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
        language: &str,
    ) -> Result<ExplanationPlan, Error> {
        let canonical = self.canonical_basis(project)?;
        self.prepare_subject_explanation(&canonical, subject, language)
    }

    /// Exact canonical evidence transport, independent of Source-body access.
    /// Recompute one basis once; no new Source, intent, prose or retention write.
    pub fn read_explanation_evidence_page(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
        language: &str,
        plan_fingerprint: &str,
        evidence_key: &str,
        page: ExplanationEvidencePage<'_>,
    ) -> Result<serde_json::Value, Error> {
        const CHUNK: usize = 2_048;
        let ExplanationEvidencePage {
            offset,
            expected_fingerprint,
        } = page;
        let canonical = self.canonical_basis(project)?;
        let plan = self.prepare_subject_explanation(&canonical, subject, language)?;
        if plan.fingerprint != plan_fingerprint {
            return Err(Error::new("explanation evidence basis changed or belongs to another Project, subject or language; prepare again"));
        }
        let basis = match subject {
            ExplanationSubject::Repository(_) => {
                return Err(Error::new("canonical Work or Decision evidence required"))
            }
            _ => explanation_basis(&canonical, subject, language).map_err(Error::new)?,
        };
        let evidence = basis
            .evidence
            .iter()
            .find(|item| item.key == evidence_key)
            .ok_or_else(|| Error::new("evidence key does not belong to this explanation"))?;
        let encoded = serde_json::to_string(&evidence.content)
            .map_err(|e| Error::with_source("canonical evidence encoding failed", e))?;
        let content_sha256 = explanation_text_hash(&encoded);
        let fingerprint = explanation_text_hash(
            &serde_json::json!({"plan":plan.fingerprint,
            "evidence_key":evidence_key,"content_sha256":content_sha256})
            .to_string(),
        );
        if (offset > 0 && expected_fingerprint.is_none())
            || expected_fingerprint.is_some_and(|expected| expected != fingerprint)
        {
            return Err(Error::new(
                "canonical evidence continuation requires the exact field fingerprint",
            ));
        }
        if offset >= encoded.len() || !encoded.is_char_boundary(offset) {
            return Err(Error::new("invalid canonical evidence UTF-8 byte offset"));
        }
        let mut end = offset.saturating_add(CHUNK).min(encoded.len());
        while !encoded.is_char_boundary(end) {
            end -= 1;
        }
        Ok(
            serde_json::json!({"project_id":project.to_string(),"subject":subject,
            "language":language,"plan_fingerprint":plan.fingerprint,"evidence_key":evidence_key,
            "fingerprint":fingerprint,"content_sha256":content_sha256,"encoding":"compact_json_utf8",
            "offset":offset,"chunk":&encoded[offset..end],"next_offset":(end<encoded.len()).then_some(end),
            "state":if end==encoded.len(){"complete"}else{"partial"},"total_utf8_bytes":encoded.len(),
            "remaining_utf8_bytes":encoded.len()-end,"chunk_byte_limit":CHUNK,"read_only":true}),
        )
    }
    pub(crate) fn prepare_subject_explanation(
        &self,
        canonical: &CanonicalReadBasis,
        subject: ExplanationSubject,
        language: &str,
    ) -> Result<ExplanationPlan, Error> {
        match subject {
            ExplanationSubject::Repository(id) => {
                self.repository_explanation_plan(canonical, id, language)
            }
            _ => prepare_explanation(canonical, subject, language).map_err(Error::new),
        }
    }
    pub fn record_explanation(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
        language: &str,
        realization: ExplanationRealization,
    ) -> Result<RetainedExplanation, Error> {
        self.record_explanation_for_production(project, subject, language, realization, None)
    }
    pub fn record_explanation_for_production(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
        language: &str,
        realization: ExplanationRealization,
        production_id: Option<&str>,
    ) -> Result<RetainedExplanation, Error> {
        let _mutation = self.layout().acquire_mutation_lock()?;
        if let Some(id) = production_id {
            self.validate_explanation_production(
                project,
                subject,
                language,
                id,
                &realization.plan_fingerprint,
            )?;
            self.validate_production_diagrams(project, subject, language, id, &realization)?;
            self.validate_production_reader_review(project, subject, language, id, &realization)?;
        }
        let canonical = self.canonical_basis(project)?;
        let plan = self.prepare_subject_explanation(&canonical, subject, language)?;
        validate_explanation(&plan, &realization).map_err(Error::new)?;
        let source_dependencies = match subject {
            ExplanationSubject::Work(_)
            | ExplanationSubject::WorkName(_)
            | ExplanationSubject::WorkSummary(_)
            | ExplanationSubject::Repository(_) => {
                let validated = self.validate_subject_sources(&canonical, subject, &realization)?;
                validated.dependencies
            }
            ExplanationSubject::Decision(_) => Vec::new(),
        };
        let grounding =
            volicord_repository_intelligence::CanonicalGrounding::from_read_basis(&canonical)
                .map_err(|e| Error::with_source("cannot ground explanation", e))?;
        let mut sources = plan
            .evidence
            .iter()
            .flat_map(|e| e.sources.iter())
            .collect::<std::collections::BTreeSet<_>>();
        let source_dependency_text: Vec<_> = source_dependencies
            .iter()
            .map(ToString::to_string)
            .collect();
        sources.extend(source_dependency_text.iter());
        let included_sources = sources
            .iter()
            .map(|id| {
                grounding
                    .source_reference(SourceId::from_bytes(parse_identity(id)?))
                    .map_err(|e| Error::with_source("cannot ground explanation Source", e))
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let mut canonical_links = Vec::new();
        for e in &plan.evidence {
            if e.record_kind == "analysis_snapshot" {
                continue;
            }
            let bytes = parse_identity(&e.identity)?;
            canonical_links.push(match e.record_kind.as_str() {
                "context_item" => {
                    ManagedCanonicalLink::ContextItem(ContextItemId::from_bytes(bytes))
                }
                "checkpoint" => ManagedCanonicalLink::Checkpoint(CheckpointId::from_bytes(bytes)),
                "decision" => ManagedCanonicalLink::Decision(DecisionId::from_bytes(bytes)),
                "question" => ManagedCanonicalLink::Question(QuestionId::from_bytes(bytes)),
                _ => return Err(Error::new("unsupported explanation evidence kind")),
            });
        }
        canonical_links.extend(
            sources
                .iter()
                .map(|id| {
                    parse_identity(id)
                        .map(|bytes| ManagedCanonicalLink::Source(SourceId::from_bytes(bytes)))
                })
                .collect::<Result<Vec<_>, _>>()?,
        );
        let mut retained = retain_explanation(&plan, realization, now_micros()?.as_unix_micros());
        // Revalidate actual serialized bytes before opening or writing the store.
        let content = encode_retained_explanation(&retained).map_err(Error::new)?;
        let mut privacy = PrivacyStore::open(self.layout().privacy_store())
            .map_err(|e| Error::with_source("cannot open explanation storage", e))?;
        let record = privacy.record_managed_derived(ManagedDerivedDraft { project_id:project, kind:ManagedDerivedKind::CachedSummary,
            provider:None, model:retained.realization.generator.model.clone(), purpose:purpose(subject, language), analysis_snapshot:match subject { ExplanationSubject::Repository(id) => Some(id), _ => None },
            included_sources, canonical_links, content,
            uncertainty:None, retained_until:None,
            retention_basis:"Explicit active-host explanation recording; local disposable Derived content; no provider invocation".into() })
            .map_err(|e| {
                if e.kind() == volicord_privacy::ErrorKind::InvalidInput {
                    Error::new(format!("cannot retain explanation: {e}"))
                } else {
                    Error::with_source("explanation storage unavailable; inspect local storage and retry recording; no success receipt was issued",e)
                }
            })?;
        retained.publication_id = Some(record.id.to_string());
        Ok(retained)
    }
    pub fn delete_explanations(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
    ) -> Result<usize, Error> {
        let _mutation = self.layout().acquire_mutation_lock()?;
        let mut privacy = PrivacyStore::open(self.layout().privacy_store())
            .map_err(|e| Error::with_source("cannot open explanation storage", e))?;
        let ids = privacy
            .inspect_project(project)
            .map_err(|e| Error::with_source("cannot inspect explanations", e))?
            .managed_derived
            .into_iter()
            .filter(|r| {
                r.kind == ManagedDerivedKind::CachedSummary
                    && r.purpose
                        .starts_with(&format!("explanation:{}:", subject.key()))
            })
            .map(|r| r.id)
            .collect::<Vec<_>>();
        privacy
            .delete_managed_ids(project, &ids, "Explicit explanation deletion")
            .map_err(|e| {
                Error::with_source(
                    "explanation cleanup incomplete; repeat explicit deletion",
                    e,
                )
            })?;
        Ok(ids.len())
    }
    pub fn read_repository_explanation(
        &self,
        project: ProjectId,
        language: &str,
        locale: FixedLocale,
    ) -> Result<volicord_projections::QuestionAnswers, Error> {
        let (projection, _) = self.project_projection_read_profiled(
            project,
            WorkSelector::Repository,
            ProjectionDetail::default(),
            ProjectionReadRequirements {
                code: false,
                inspection: false,
            },
        )?;
        Ok(explanation_answers(
            &projection.repository_explanations,
            language,
            locale,
        ))
    }
    /// Inspect one exact citation in the latest current permitted realization.
    /// This is not a Source-ID or path reader. All dependencies are revalidated
    /// under the existing inspection lock; no observation or retention write occurs.
    pub fn read_explanation_citation(
        &self,
        project: ProjectId,
        subject: ExplanationSubject,
        language: &str,
        selection: &ExplanationCitationSelection,
    ) -> Result<serde_json::Value, Error> {
        let _inspection = self.layout().acquire_health_lock()?;
        let (canonical, retained, publication_id) =
            self.permitted_read_publication(project, subject, language)?;
        if selection.publication_id != publication_id {
            return Err(Error::new(
                "selected publication was replaced; reopen the current explanation",
            )
            .with_reading_failure(ExplanationFailureReason::Changed));
        }
        let provenance = ExplanationProvenance::from(&retained);
        if provenance.realization_fingerprint != selection.realization_fingerprint {
            return Err(Error::new(
                "selected citation realization changed; reopen the current explanation",
            )
            .with_reading_failure(ExplanationFailureReason::Changed));
        }
        let unit = retained
            .realization
            .generated_units()
            .nth(selection.unit_index)
            .ok_or_else(|| Error::new("selected citation unit unavailable"))?;
        let citation = unit
            .citations
            .get(selection.citation_index)
            .ok_or_else(|| Error::new("selected citation unavailable"))?;
        let validated = self.read_retained_sources(
            &canonical,
            subject,
            &retained.realization,
            Some((citation, selection.offset)),
        )?;
        let applicability =
            self.retained_applicability(&canonical, &retained, validated.availability.clone());
        if let Some(failure) = validated
            .availability
            .iter()
            .find(|a| &a.citation == citation)
            .and_then(|a| a.limitation)
        {
            return Err(Error::new("selected evidence range is unavailable")
                .with_reading_failure(failure)
                .with_readable_publication());
        }
        let chunk = validated
            .selected
            .ok_or_else(|| Error::new("selected citation bytes unavailable"))?;
        let claim = unit
            .text
            .get(citation.claim_start_byte..citation.claim_end_byte)
            .ok_or_else(|| Error::new("selected citation claim unavailable"))?;
        let result = serde_json::json!({"publication_id":publication_id,"project_id":project.to_string(),"subject":subject,
            "language":language,"realization_fingerprint":selection.realization_fingerprint,
            "unit_index":selection.unit_index,"citation_index":selection.citation_index,
            "claim":claim,"chunk":chunk,"applicability":applicability,"read_only":true,"semantic_approval":"not_established",
            "text_byte_limit":EXPLANATION_SOURCE_RANGE_BYTE_LIMIT,"response_byte_limit":32_768});
        let bytes = serde_json::to_vec(&result)
            .map_err(|e| Error::with_source("citation encoding failed", e))?;
        if bytes.len() > 32_768 {
            return Err(Error::new("selected citation response exceeds 32768 bytes"));
        }
        Ok(result)
    }

    pub(crate) fn attach_explanations(
        &self,
        canonical: &CanonicalReadBasis,
        projection: &mut ProjectProjection,
        citation_pages: bool,
    ) -> usize {
        self.attach_reader_explanations(
            canonical,
            projection,
            None,
            &[],
            &mut ExplanationRepositoryComparisons::default(),
            citation_pages,
        )
    }

    pub(crate) fn attach_repository_introduction(
        &self,
        canonical: &CanonicalReadBasis,
        projection: &mut ProjectProjection,
        language: &str,
        metadata: &[AnalysisMetadata],
        comparisons: &mut ExplanationRepositoryComparisons,
    ) -> usize {
        self.attach_reader_explanations(
            canonical,
            projection,
            Some(language),
            metadata,
            comparisons,
            true,
        )
    }

    fn attach_reader_explanations(
        &self,
        canonical: &CanonicalReadBasis,
        projection: &mut ProjectProjection,
        introduction_language: Option<&str>,
        metadata: &[AnalysisMetadata],
        comparisons: &mut ExplanationRepositoryComparisons,
        citation_pages: bool,
    ) -> usize {
        let records = self.explanation_dependencies(canonical.project.id);
        let read = records
            .as_ref()
            .map(|records| PublicationRead::new(CanonicalExplanationRead::new(canonical), records));
        let mut attached = std::collections::BTreeMap::<String, Vec<ExplanationReading>>::new();
        let mut preparations = 0;
        let mut attach = |subject: ExplanationSubject| -> Vec<ExplanationReading> {
            let key = subject.key();
            if let Some(readings) = attached.get(&key) {
                return readings.clone();
            }
            let read = match &read {
                Ok(read) => read,
                Err(e) => {
                    return vec![ExplanationReading {
                        language: "*".into(),
                        state: ExplanationState::Unavailable,
                        content: None,
                        diagnostic: Some(format!("explanation storage unavailable: {e}")),
                        applicability: ExplanationApplicability::unavailable(
                            ExplanationState::Unavailable,
                        ),
                        source_excerpts: Vec::new(),
                        omitted_source_excerpt_count: 0,
                    }]
                }
            };
            let prefix = format!("explanation:{key}:");
            let readings = read
                .latest
                .range(prefix.as_str()..)
                .take_while(|(purpose, _)| purpose.starts_with(&prefix))
                .map(|(_, record)| *record)
                .filter(|record| {
                    introduction_language
                        .is_none_or(|language| record.purpose[prefix.len()..] == *language)
                })
                .map(|record| {
                    let language = record.purpose[prefix.len()..].to_owned();
                    preparations += 1;
                    let (
                        state,
                        content,
                        diagnostic,
                        applicability,
                        source_excerpts,
                        omitted_source_excerpt_count,
                    ) = match self.permitted_publication_record(read, record, subject, &language) {
                        Ok((retained, _)) => match self.read_retained_sources_in_read(
                            canonical,
                            subject,
                            &retained.realization,
                            None,
                            RetainedSourceRead {
                                inspection: Some(read.records),
                                metadata,
                                citation_pages,
                            },
                        ) {
                            Ok(sources) => {
                                let applicability = self.retained_applicability_in_read(
                                    canonical,
                                    &retained,
                                    sources.availability,
                                    comparisons,
                                );
                                (
                                    ExplanationState::Current,
                                    Some(retained),
                                    None,
                                    applicability,
                                    sources.excerpts,
                                    sources.omitted_excerpt_count,
                                )
                            }
                            Err(e) => (
                                ExplanationState::Unavailable,
                                None,
                                Some(e.to_string()),
                                ExplanationApplicability::unavailable(
                                    ExplanationState::Unavailable,
                                ),
                                Vec::new(),
                                0,
                            ),
                        },
                        Err(e) => {
                            let state = match e.reading_failure() {
                                Some(ExplanationFailureReason::Deleted) => {
                                    ExplanationState::Deleted
                                }
                                Some(ExplanationFailureReason::Withheld) => {
                                    ExplanationState::Withheld
                                }
                                Some(ExplanationFailureReason::Corrupt) => {
                                    ExplanationState::Corrupt
                                }
                                Some(ExplanationFailureReason::Unsupported) => {
                                    ExplanationState::Unsupported
                                }
                                Some(
                                    ExplanationFailureReason::Changed
                                    | ExplanationFailureReason::Expired,
                                ) => ExplanationState::Stale,
                                _ => ExplanationState::Unavailable,
                            };
                            let mut applicability = ExplanationApplicability::unavailable(state);
                            applicability.limitation = e.reading_failure();
                            (
                                state,
                                None,
                                Some(e.to_string()),
                                applicability,
                                Vec::new(),
                                0,
                            )
                        }
                    };
                    ExplanationReading {
                        language,
                        state,
                        content,
                        diagnostic,
                        applicability,
                        source_excerpts,
                        omitted_source_excerpt_count,
                    }
                })
                .collect::<Vec<_>>();
            attached.insert(key, readings.clone());
            readings
        };
        let mut repository_subjects = std::collections::BTreeMap::new();
        if let Ok(inspection) = &records {
            for record in &inspection.managed_derived {
                if record.kind != ManagedDerivedKind::CachedSummary {
                    continue;
                }
                if let Some(rest) = record.purpose.strip_prefix("explanation:repository:") {
                    if let Some((id, language)) = rest.split_once(':') {
                        if let Ok(id) =
                            volicord_repository_intelligence::AnalysisSnapshotId::from_hex(id)
                        {
                            repository_subjects
                                .insert(language, ExplanationSubject::Repository(id));
                        }
                    }
                }
            }
        }
        for (language, subject) in repository_subjects {
            if introduction_language.is_some_and(|requested| requested != language) {
                continue;
            }
            projection.repository_explanations.extend(
                attach(subject)
                    .into_iter()
                    .filter(|r| r.language == language),
            );
        }
        let mut repository_sources = BTreeSet::new();
        extend_explanation_citation_ids(
            &mut repository_sources,
            &projection.repository_explanations,
        );
        projection.repository_explanation_sources =
            explanation_citation_witnesses(canonical, &repository_sources);
        if let Err(error) = &records {
            projection.repository_explanations = vec![ExplanationReading {
                language: "*".into(),
                state: ExplanationState::Unavailable,
                content: None,
                diagnostic: Some(format!("explanation storage unavailable: {error}")),
                applicability: ExplanationApplicability::unavailable(ExplanationState::Unavailable),
                source_excerpts: Vec::new(),
                omitted_source_excerpt_count: 0,
            }];
        }
        if introduction_language.is_some() {
            return preparations;
        }
        let mut work_sources = BTreeSet::new();
        for work in projection
            .selected_work
            .iter_mut()
            .chain(&mut projection.work_history)
            .chain(&mut projection.work_overview.current.items)
            .chain(&mut projection.work_overview.completed.items)
            .chain(&mut projection.work_overview.remaining.items)
            .chain(&mut projection.work_overview.next_steps.items)
            .chain(projection.resume.selected_work.iter_mut())
        {
            work.reading.explanations = attach(ExplanationSubject::Work(work.work_item_id));
            work.reading.name_explanations =
                attach(ExplanationSubject::WorkName(work.work_item_id));
            work.reading.summary_explanations =
                attach(ExplanationSubject::WorkSummary(work.work_item_id));
            for readings in [
                &work.reading.explanations,
                &work.reading.name_explanations,
                &work.reading.summary_explanations,
            ] {
                extend_explanation_citation_ids(&mut work_sources, readings);
            }
        }
        projection.work_explanation_sources =
            explanation_citation_witnesses(canonical, &work_sources);
        for decision in projection
            .decision_catalog
            .iter_mut()
            .chain(&mut projection.selected_work_decisions)
            .chain(projection.selected_decision.iter_mut())
        {
            decision.decision.explanations =
                attach(ExplanationSubject::Decision(decision.decision.decision_id));
        }
        for decision in &mut projection.resume.decisions {
            decision.explanations = attach(ExplanationSubject::Decision(decision.decision_id));
        }
        preparations
    }
}

fn extend_explanation_citation_ids(ids: &mut BTreeSet<String>, readings: &[ExplanationReading]) {
    ids.extend(
        readings
            .iter()
            .filter(|reading| reading.state == ExplanationState::Current)
            .filter_map(|reading| reading.content.as_ref())
            .flat_map(|content| content.realization.citations())
            .flat_map(|citation| {
                [
                    citation.source_id.clone(),
                    citation.repository_source_id.clone(),
                ]
            }),
    );
}

fn explanation_citation_witnesses(
    canonical: &CanonicalReadBasis,
    ids: &BTreeSet<String>,
) -> Vec<ReadingSourceStatus> {
    if ids.is_empty() {
        return Vec::new();
    }
    canonical
        .sources
        .iter()
        .filter(|source| ids.contains(&source.source.id.to_string()))
        .map(|source| ReadingSourceStatus {
            source_id: source.source.id,
            availability: Some(source.availability),
            freshness: source.freshness,
            snapshot_basis: source.snapshot_basis.clone(),
            actor: Some(source.source.actor.clone()),
            observer: source.source.observer.clone(),
            recorded_at: Some(source.source.recorded_at),
        })
        .collect()
}
impl LocalOperations {
    /// Reconstruct the admitted metadata using the stored repository basis,
    /// never a current file or a replacement Source body. Canonical correction
    /// remains a separate authority boundary.
    fn retained_basis(
        &self,
        read: &CanonicalExplanationRead<'_>,
        retained: &RetainedExplanation,
    ) -> Result<ExplanationBasis, Error> {
        if let ExplanationSubject::Repository(id) = retained.subject {
            let evidence = retained
                .evidence
                .iter()
                .find(|e| e.key == "repository_basis")
                .ok_or_else(|| {
                    Error::new("publication repository basis missing")
                        .with_reading_failure(ExplanationFailureReason::Corrupt)
                })?;
            let source = evidence
                .sources
                .first()
                .ok_or_else(|| Error::new("publication repository Source missing"))?;
            read.repository_basis(
                id,
                SourceId::from_bytes(parse_identity(source)?),
                evidence.content.clone(),
                &retained.realization.language,
            )
            .map_err(Error::new)
        } else {
            read.at_publication(retained).map_err(Error::new)
        }
    }

    pub(crate) fn retained_applicability(
        &self,
        canonical: &CanonicalReadBasis,
        retained: &RetainedExplanation,
        source_ranges: Vec<SourceRangeAvailability>,
    ) -> ExplanationApplicability {
        self.retained_applicability_in_read(
            canonical,
            retained,
            source_ranges,
            &mut ExplanationRepositoryComparisons::default(),
        )
    }

    pub(crate) fn retained_applicability_in_read(
        &self,
        canonical: &CanonicalReadBasis,
        retained: &RetainedExplanation,
        source_ranges: Vec<SourceRangeAvailability>,
        comparisons: &mut ExplanationRepositoryComparisons,
    ) -> ExplanationApplicability {
        let mut basis = ExplanationApplicability::from_retained(retained);
        basis.publication = PublicationReadability::Readable;
        basis.canonical_basis_current = Some(true);
        basis.source_ranges = source_ranges;
        let ids: BTreeSet<_> = retained
            .realization
            .citations()
            .filter(|c| c.use_kind == ExplanationSourceUse::CurrentCode)
            .map(|c| c.analysis_snapshot_id.as_str())
            .collect();
        for id in ids {
            basis.comparison_scope = Some(RepositoryComparisonScope::IncludedInventory);
            let comparison = AnalysisSnapshotId::from_hex(id).map_or_else(
                |_| RepositoryComparison::unavailable(),
                |id| comparisons.compare(self, canonical, id),
            );
            basis.checked_at_unix_micros = basis.checked_at_unix_micros.max(comparison.checked_at);
            match comparison.state {
                RepositoryComparisonState::Changed => {
                    basis.repository_comparison = RepositoryComparisonState::Changed;
                    basis.limitation = Some(ExplanationFailureReason::Changed);
                }
                RepositoryComparisonState::Unavailable
                    if basis.repository_comparison != RepositoryComparisonState::Changed =>
                {
                    basis.repository_comparison = RepositoryComparisonState::Unavailable;
                    basis.limitation = Some(ExplanationFailureReason::ComparisonUnavailable);
                }
                RepositoryComparisonState::VerifiedAtRead
                    if basis.repository_comparison == RepositoryComparisonState::NotChecked =>
                {
                    basis.repository_comparison = RepositoryComparisonState::VerifiedAtRead;
                }
                _ => {}
            }
        }
        basis
    }
}

fn decode_explanation(
    content: Option<&str>,
) -> Result<RetainedExplanation, (ExplanationState, String)> {
    let content = content.ok_or((
        ExplanationState::Unavailable,
        "explanation content withheld or unavailable".into(),
    ))?;
    if content.len() > EXPLANATION_RETAINED_BYTE_LIMIT {
        return Err((
            ExplanationState::Corrupt,
            format!("stored explanation envelope is {} bytes; limit {EXPLANATION_RETAINED_BYTE_LIMIT}; preserve the original; explicitly prepare, compose and record a replacement from permitted evidence",content.len()),
        ));
    }
    let envelope: serde_json::Value = serde_json::from_str(content).map_err(|_| {
        (
            ExplanationState::Corrupt,
            "stored explanation JSON is invalid; preserve the original; explicitly prepare, compose and record a replacement from permitted evidence".into(),
        )
    })?;
    if envelope["realization"]["format_kind"] != EXPLANATION_KIND
        || envelope["realization"]["format_version"] != EXPLANATION_VERSION
    {
        return Err((
            ExplanationState::Unsupported,
            "unsupported explanation format; preserve the original; explicitly prepare, compose and record a replacement from permitted evidence".into(),
        ));
    }
    let retained: RetainedExplanation = serde_json::from_value(envelope).map_err(|_| {
        (
            ExplanationState::Corrupt,
            "stored explanation schema is invalid; preserve the original; explicitly prepare, compose and record a replacement from permitted evidence".into(),
        )
    })?;
    validate_diagrams(retained.subject, &retained.realization).map_err(|_| {
        (
            ExplanationState::Corrupt,
            "stored diagram meaning or binding is invalid; preserve the original; explicitly prepare, compose and record a replacement from permitted evidence".into(),
        )
    })?;
    Ok(retained)
}

#[cfg(test)]
mod size_tests {
    use super::*;
    #[test]
    fn retained_decoder_uses_the_content_bound_including_formatting() -> Result<(), String> {
        let retained = RetainedExplanation {
            publication_id: None,
            realization: ExplanationRealization {
                diagrams: Vec::new(),
                format_kind: EXPLANATION_KIND.into(),
                format_version: EXPLANATION_VERSION,
                plan_fingerprint: "sha256:".to_owned() + &"a".repeat(64),
                language: "ko".into(),
                generator: ExplanationGenerator {
                    host: "authored-control".into(),
                    session: "test".into(),
                    agent: None,
                    model: None,
                },
                paragraphs: Vec::new(),
            },
            project_id: "01".repeat(16),
            subject: ExplanationSubject::Work(ContextItemId::from_bytes([1; 16])),
            question: "work_outcome".into(),
            evidence: Vec::new(),
            source_status: Vec::new(),
            conflicts: Vec::new(),
            generated_at_unix_micros: i64::MAX,
            generator_identity_status: "self_reported_not_independently_verified".into(),
            semantic_approval_status: "not_established".into(),
        };
        for target in [164863, 164864, 164865] {
            let mut content = encode_retained_explanation(&retained)?;
            content.push_str(&" ".repeat(target - content.len()));
            let result = decode_explanation(Some(&content));
            if target <= 164864 {
                assert_eq!(result.map_err(|(_, e)| e)?, retained);
            } else {
                let (state, error) = result.err().ok_or("oversize accepted")?;
                assert_eq!(state, ExplanationState::Corrupt);
                assert!(error.contains("164865") && error.contains("164864"));
            }
        }
        let mut malformed = serde_json::to_value(&retained).map_err(|e| e.to_string())?;
        malformed["subject"]["kind"] = serde_json::json!("private-source-sentinel");
        let error = decode_explanation(Some(&malformed.to_string()))
            .err()
            .ok_or("invalid schema accepted")?;
        assert_eq!(error.0, ExplanationState::Corrupt);
        assert!(!error.1.contains("private-source-sentinel"));
        for version in [EXPLANATION_VERSION - 1, EXPLANATION_VERSION + 1] {
            let mut other = retained.clone();
            other.realization.format_version = version;
            assert_eq!(
                decode_explanation(Some(
                    &serde_json::to_string(&other).map_err(|e| e.to_string())?
                ))
                .err()
                .ok_or("non-current accepted")?
                .0,
                ExplanationState::Unsupported
            );
        }
        let mut corrupt = retained.clone();
        corrupt.realization.diagrams.push(GroundedDiagram {
            id: "invalid".into(),
            title: DiagramLabel {
                text: "x".into(),
                unit: 0,
                start_byte: 0,
                end_byte: 1,
            },
            caption_unit: 0,
            semantic_fingerprint: String::new(),
            meaning: DiagramMeaning::Concept {
                nodes: vec![],
                relations: vec![],
            },
        });
        assert_eq!(
            decode_explanation(Some(
                &serde_json::to_string(&corrupt).map_err(|e| e.to_string())?
            ))
            .err()
            .ok_or("invalid diagram accepted")?
            .0,
            ExplanationState::Corrupt
        );
        // The writer measures complete compact JSON, including UTF-8 and escaping.
        for target in [164863, 164864, 164865] {
            let mut e = retained.clone();
            e.realization.generator.session = "한\"\\\n".repeat(20);
            let base = serde_json::to_vec(&e).map_err(|e| e.to_string())?.len();
            e.realization
                .generator
                .session
                .push_str(&"x".repeat(target - base));
            let result = encode_retained_explanation(&e);
            if target <= 164864 {
                assert_eq!(result?.len(), target);
            } else {
                assert!(result.is_err());
            }
        }
        Ok(())
    }
}
