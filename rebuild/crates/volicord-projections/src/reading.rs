//! Deterministic reading representations. Original text and independent facts
//! remain inspectable; quotations never claim semantic comprehension.
use crate::{BriefDecision, UnderstandingWork, UnderstandingWorkState};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    ops::Deref,
    sync::Arc,
};
use volicord_context::{
    CanonicalReadBasis, CanonicalRecordKind, CanonicalRevisionBasis, CheckpointId, ContextItemId,
    ContextItemRole, DecisionId, DecisionWorkScope, SourceFreshness, SourceId, SourceReadBasis,
    TimestampMicros, UserAcceptanceFact, UserReviewFact, VerificationFact, WorkState,
};
use volicord_repository_intelligence::{AnalysisSnapshotId, RepositorySnapshotId};

pub const READING_TEXT_CHARACTER_LIMIT: usize = 384;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReadingRecord {
    ContextItem(ContextItemId),
    Checkpoint(CheckpointId),
    Decision(DecisionId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadingBasis {
    pub record: ReadingRecord,
    pub revision: u64,
    pub available_revisions: Vec<u64>,
    pub field: String,
    pub source_basis: Vec<SourceId>,
    pub source_status: Vec<ReadingSourceStatus>,
    pub analysis_snapshot_basis: Vec<AnalysisSnapshotId>,
    pub repository_snapshot_basis: Vec<RepositorySnapshotId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadingSourceStatus {
    pub source_id: SourceId,
    pub availability: Option<volicord_context::Availability>,
    pub freshness: SourceFreshness,
    pub snapshot_basis: Option<String>,
    pub actor: Option<volicord_context::Principal>,
    pub observer: Option<volicord_context::Principal>,
    pub recorded_at: Option<TimestampMicros>,
}

pub(crate) fn reading_sources(
    canonical: &CanonicalReadBasis,
    ids: &[SourceId],
) -> Vec<ReadingSourceStatus> {
    match ids {
        [] => Vec::new(),
        [id] => vec![source_status(
            *id,
            canonical.sources.iter().find(|s| s.source.id == *id),
        )],
        _ => indexed_source_status(&index_sources(canonical), ids),
    }
}

fn index_sources(canonical: &CanonicalReadBasis) -> BTreeMap<SourceId, &SourceReadBasis> {
    let mut sources = BTreeMap::new();
    for source in &canonical.sources {
        sources.entry(source.source.id).or_insert(source);
    }
    sources
}

fn indexed_source_status(
    sources: &BTreeMap<SourceId, &SourceReadBasis>,
    ids: &[SourceId],
) -> Vec<ReadingSourceStatus> {
    ids.iter()
        .map(|id| source_status(*id, sources.get(id).copied()))
        .collect()
}

fn source_status(source_id: SourceId, source: Option<&SourceReadBasis>) -> ReadingSourceStatus {
    ReadingSourceStatus {
        source_id,
        availability: source.map(|s| s.availability),
        freshness: source.map_or(SourceFreshness::Unknown, |s| s.freshness),
        snapshot_basis: source.and_then(|s| s.snapshot_basis.clone()),
        actor: source.map(|s| s.source.actor.clone()),
        observer: source.and_then(|s| s.source.observer.clone()),
        recorded_at: source.map(|s| s.source.recorded_at),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingRepresentation {
    OriginalQuotation,
    Excerpt,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingAvailability {
    NotRequested,
    Unknown,
    Available,
    Degraded,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadingText {
    pub original_text: Option<String>,
    pub display_english: String,
    pub display_korean: String,
    pub representation: ReadingRepresentation,
    pub availability: ReadingAvailability,
    pub basis: ReadingBasis,
    pub omitted_utf8_bytes: usize,
    pub omitted_characters: usize,
    pub original_language_preserved: bool,
    pub gaps: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkStateObservation {
    pub checkpoint_id: CheckpointId,
    pub checkpoint_revision: u64,
    pub observed_at: TimestampMicros,
    pub work_state: WorkState,
    pub work_source_basis: Vec<SourceId>,
    pub verification: Vec<VerificationFact>,
    pub user_review: UserReviewFact,
    pub user_acceptance: UserAcceptanceFact,
    /// Conservatively disclose chronology, without claiming test coverage.
    pub later_changed_checkpoint_ids: LaterChangedCheckpoints,
}

/// An ordered suffix of the Work's shared change chronology.
#[derive(Clone)]
pub struct LaterChangedCheckpoints {
    changes: Arc<[CheckpointId]>,
    start: usize,
}

impl LaterChangedCheckpoints {
    pub fn as_slice(&self) -> &[CheckpointId] {
        &self.changes[self.start..]
    }
}

impl Deref for LaterChangedCheckpoints {
    type Target = [CheckpointId];

    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl PartialEq for LaterChangedCheckpoints {
    fn eq(&self, other: &Self) -> bool {
        (self.start == other.start && Arc::ptr_eq(&self.changes, &other.changes))
            || self.as_slice() == other.as_slice()
    }
}

impl Eq for LaterChangedCheckpoints {}

impl fmt::Debug for LaterChangedCheckpoints {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_slice().fmt(formatter)
    }
}

impl serde::Serialize for LaterChangedCheckpoints {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter().map(ToString::to_string))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkCodeGap {
    NoSeeds,
    NoMatchingCode,
    AnalysisUnavailable,
    AnalysisNotCurrent,
}

impl WorkCodeGap {
    pub const fn english(self) -> &'static str {
        match self {
            Self::NoSeeds => "No path/component seeds are recorded; Source/code links have not been evaluated",
            Self::NoMatchingCode => "No Analysis Snapshot code match for recorded Work paths/components; article Source citations are separate",
            Self::AnalysisUnavailable => "Analysis unavailable; canonical Work remains readable",
            Self::AnalysisNotCurrent => "Analysis is stale or current repository observation is unavailable; historical topology remains inspectable",
        }
    }
    pub const fn korean(self) -> &'static str {
        match self {
            Self::NoSeeds => "경로·컴포넌트 근거가 기록되지 않았으며 Source·코드 연결은 아직 평가하지 않았습니다",
            Self::NoMatchingCode => "기록된 Work 경로·컴포넌트와 일치하는 Analysis Snapshot 코드가 없습니다. 글의 Source 인용은 별도입니다",
            Self::AnalysisUnavailable => "분석을 사용할 수 없습니다. Canonical 작업은 계속 읽을 수 있습니다",
            Self::AnalysisNotCurrent => "분석이 오래되었거나 현재 저장소 관찰을 사용할 수 없습니다. 과거 topology는 확인할 수 있습니다",
        }
    }
}

/// Independently selected answers. History order is evidence, not a renderer API.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkAnswers {
    pub result: Option<ReadingText>,
    pub result_observed_at: Option<TimestampMicros>,
    pub latest_state: Option<WorkStateObservation>,
    pub verification: Option<WorkStateObservation>,
    pub review: Option<WorkStateObservation>,
    pub acceptance: Option<WorkStateObservation>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkReading {
    pub verification_report: crate::WorkVerificationReport,
    pub evidence_source_status: Vec<ReadingSourceStatus>,
    pub explanations: Vec<crate::ExplanationReading>,
    pub name_explanations: Vec<crate::ExplanationReading>,
    pub summary_explanations: Vec<crate::ExplanationReading>,
    pub answers: WorkAnswers,
    pub goal: ReadingText,
    pub changes: Vec<ReadingText>,
    pub next_step: ReadingText,
    pub known_limits: Vec<String>,
    pub non_goals: Vec<String>,
    pub states: Vec<WorkStateObservation>,
    pub code_gap: Option<WorkCodeGap>,
    pub code_availability: ReadingAvailability,
    pub code_freshness: Vec<volicord_repository_intelligence::FreshnessBasis>,
    pub code_source_basis: Vec<SourceId>,
    pub analysis_snapshot_basis: Vec<AnalysisSnapshotId>,
    pub repository_snapshot_basis: Vec<RepositorySnapshotId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecisionReading {
    pub user_rationale: ReadingText,
    pub recommendation_rationale: ReadingText,
}

pub(crate) fn response_origin(
    canonical: &CanonicalReadBasis,
    id: SourceId,
) -> volicord_context::CurrentHostResponseOrigin {
    canonical
        .sources
        .iter()
        .find(|s| {
            s.source.id == id
                && s.source.project_id == canonical.project.id
                && s.availability == volicord_context::Availability::Available
        })
        .map(|s| s.source.current_host_response_origin())
        .unwrap_or_default()
}

pub fn delegated_test_response_label(locale: crate::FixedLocale) -> &'static str {
    match locale {
        crate::FixedLocale::English => {
            "Response attributed to a delegated test operator · campaign scope"
        }
        crate::FixedLocale::Korean => "위임받은 테스트 운영자의 응답으로 기록됨 · 캠페인 범위",
    }
}

pub(crate) fn reading_basis(
    canonical: &CanonicalReadBasis,
    record: ReadingRecord,
    revision: u64,
    field: &str,
    sources: Vec<SourceId>,
) -> ReadingBasis {
    let (kind, identity) = reading_record_key(&record);
    let revisions = canonical
        .revisions
        .iter()
        .find(|r| r.record_kind == kind && r.record_identity == identity)
        .map(|r| r.revisions.as_slice());
    let status = reading_sources(canonical, &sources);
    build_reading_basis(record, revision, field, sources, status, revisions)
}

fn reading_record_key(record: &ReadingRecord) -> (CanonicalRecordKind, String) {
    match record {
        ReadingRecord::ContextItem(id) => (CanonicalRecordKind::ContextItem, id.to_string()),
        ReadingRecord::Checkpoint(id) => (CanonicalRecordKind::Checkpoint, id.to_string()),
        ReadingRecord::Decision(id) => (CanonicalRecordKind::Decision, id.to_string()),
    }
}

fn build_reading_basis(
    record: ReadingRecord,
    revision: u64,
    field: &str,
    sources: Vec<SourceId>,
    source_status: Vec<ReadingSourceStatus>,
    revisions: Option<&[u64]>,
) -> ReadingBasis {
    ReadingBasis {
        record,
        revision,
        available_revisions: revisions.map_or_else(|| vec![revision], <[u64]>::to_vec),
        field: field.into(),
        source_status,
        source_basis: sources,
        analysis_snapshot_basis: Vec::new(),
        repository_snapshot_basis: Vec::new(),
    }
}

struct IndexedRevision<'a> {
    available: &'a [u64],
    creation: Option<&'a CanonicalRevisionBasis>,
}

pub(crate) struct ReadingRevisions<'a>(
    BTreeMap<(CanonicalRecordKind, &'a str), IndexedRevision<'a>>,
);

impl<'a> ReadingRevisions<'a> {
    pub(crate) fn new(records: &'a [CanonicalRevisionBasis]) -> Self {
        let mut revisions = BTreeMap::new();
        for record in records {
            let entry = revisions
                .entry((record.record_kind, record.record_identity.as_str()))
                .or_insert(IndexedRevision {
                    available: &record.revisions,
                    creation: None,
                });
            if record.record_kind == CanonicalRecordKind::ContextItem
                && record.revisions.contains(&1)
            {
                entry.creation.get_or_insert(record);
            }
        }
        Self(revisions)
    }

    pub(crate) fn work_created_at(&self, work: ContextItemId) -> Option<TimestampMicros> {
        self.0
            .get(&(CanonicalRecordKind::ContextItem, work.to_string().as_str()))?
            .creation?
            .first_recorded_at
    }
}

pub(crate) struct ReadingIndex<'a> {
    sources: BTreeMap<SourceId, &'a SourceReadBasis>,
    revisions: ReadingRevisions<'a>,
}

impl<'a> ReadingIndex<'a> {
    pub(crate) fn new(canonical: &'a CanonicalReadBasis) -> Self {
        Self {
            sources: index_sources(canonical),
            revisions: ReadingRevisions::new(&canonical.revisions),
        }
    }

    fn basis(
        &self,
        record: ReadingRecord,
        revision: u64,
        field: &str,
        sources: Vec<SourceId>,
    ) -> ReadingBasis {
        let (kind, id) = reading_record_key(&record);
        let revisions = self
            .revisions
            .0
            .get(&(kind, id.as_str()))
            .map(|entry| entry.available);
        let source_status = indexed_source_status(&self.sources, &sources);
        build_reading_basis(record, revision, field, sources, source_status, revisions)
    }
}

pub(crate) fn quoted_reading(
    original: Option<&str>,
    basis: ReadingBasis,
    _canonical: Option<&CanonicalReadBasis>,
) -> ReadingText {
    let text = original.filter(|text| !text.trim().is_empty());
    let mut gaps = Vec::new();
    let degraded = basis.source_status.iter().any(|source| {
        source.freshness != SourceFreshness::Current
            || source.availability != Some(volicord_context::Availability::Available)
    });
    if degraded {
        gaps.push("Some Source basis is stale, unavailable or unknown".into());
    }
    let Some(text) = text else {
        gaps.push("No explanatory text is recorded; semantic summary unavailable".into());
        return ReadingText {
            original_text: original.map(str::to_owned),
            display_english: "Summary unavailable: no explanatory text is recorded".into(),
            display_korean: "설명 문장이 기록되지 않아 요약을 제공할 수 없습니다".into(),
            representation: ReadingRepresentation::Unavailable,
            availability: ReadingAvailability::Unavailable,
            basis,
            omitted_utf8_bytes: 0,
            omitted_characters: 0,
            original_language_preserved: true,
            gaps,
        };
    };
    // Find the UTF-8 boundary and omission count in one traversal, borrowing
    // the prefix until a displayed excerpt actually needs allocation.
    let mut characters = text.char_indices();
    let boundary = characters.nth(READING_TEXT_CHARACTER_LIMIT);
    let omitted_characters = boundary.map_or(0, |_| 1 + characters.count());
    let prefix = &text[..boundary.map_or(text.len(), |(offset, _)| offset)];
    let excerpt = boundary.is_some();
    let (display_english, display_korean) = if excerpt {
        (
            format!("Excerpt (original language): {prefix}"),
            format!("발췌 (원문 언어): {prefix}"),
        )
    } else {
        (text.to_owned(), text.to_owned())
    };
    if excerpt {
        gaps.push("Excerpt only; interpret the original record for its full meaning".into());
    }
    ReadingText {
        original_text: Some(text.to_owned()),
        display_english,
        display_korean,
        representation: if excerpt {
            ReadingRepresentation::Excerpt
        } else {
            ReadingRepresentation::OriginalQuotation
        },
        availability: if excerpt || degraded {
            ReadingAvailability::Degraded
        } else {
            ReadingAvailability::Available
        },
        basis,
        omitted_utf8_bytes: text.len() - prefix.len(),
        omitted_characters,
        original_language_preserved: true,
        gaps,
    }
}

pub(crate) fn decision_reading(decision: &BriefDecision) -> DecisionReading {
    let basis =
        |field: &str, sources: Vec<SourceId>, status: Vec<ReadingSourceStatus>| ReadingBasis {
            record: ReadingRecord::Decision(decision.decision_id),
            revision: decision.revision,
            available_revisions: decision.available_revisions.clone(),
            field: field.into(),
            source_basis: sources,
            source_status: status,
            analysis_snapshot_basis: Vec::new(),
            repository_snapshot_basis: Vec::new(),
        };
    DecisionReading {
        user_rationale: quoted_reading(
            decision.user_rationale.as_deref(),
            basis(
                "user_rationale",
                decision.user_source_basis.clone(),
                decision.user_source_status.clone(),
            ),
            None,
        ),
        recommendation_rationale: quoted_reading(
            Some(&decision.recommendation_rationale),
            basis(
                "displayed_recommendation.rationale",
                decision.recommendation_source_basis.clone(),
                decision.recommendation_source_status.clone(),
            ),
            None,
        ),
    }
}

/// Request-local references: classify complete history without copying prose or
/// constructing per-observation coverage. Only selected subjects materialize it.
pub(crate) struct WorkHistory<'a> {
    pub goal: &'a volicord_context::ContextItem,
    pub checkpoints: Vec<&'a volicord_context::Checkpoint>,
}
pub(crate) struct WorkHistoryIndex<'a>(pub BTreeMap<ContextItemId, WorkHistory<'a>>);
pub(crate) type WorkOverviewSelection = [(Vec<ContextItemId>, usize); 4];
impl<'a> WorkHistoryIndex<'a> {
    pub fn new(canonical: &'a CanonicalReadBasis) -> Self {
        let mut groups = canonical
            .context_items
            .iter()
            .filter(|goal| {
                goal.project_id == canonical.project.id && goal.role == ContextItemRole::Goal
            })
            .map(|goal| {
                (
                    goal.id,
                    WorkHistory {
                        goal,
                        checkpoints: Vec::new(),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        for cp in canonical
            .checkpoint_history
            .iter()
            .chain(canonical.latest_checkpoint.iter())
        {
            if cp.project_id == canonical.project.id {
                if let Some(group) = cp.work_item_id.and_then(|id| groups.get_mut(&id)) {
                    group.checkpoints.push(cp);
                }
            }
        }
        for group in groups.values_mut() {
            group.checkpoints.sort_by_key(|cp| (cp.recorded_at, cp.id));
            group.checkpoints.dedup_by_key(|cp| cp.id);
        }
        Self(groups)
    }
    pub fn state_counts(&self) -> BTreeMap<UnderstandingWorkState, usize> {
        let mut counts = BTreeMap::new();
        for work in self.0.values() {
            *counts.entry(work.effective_state()).or_insert(0) += 1;
        }
        counts
    }

    pub fn overview_selection(&self, limit: usize) -> WorkOverviewSelection {
        let section = |category: usize| {
            let mut groups = self
                .0
                .values()
                .filter(|group| {
                    let latest = group.checkpoints.last();
                    let state = group.effective_state();
                    match category {
                        0 => state == UnderstandingWorkState::InProgress,
                        1 => state == UnderstandingWorkState::Completed,
                        2 => matches!(
                            state,
                            UnderstandingWorkState::Open | UnderstandingWorkState::Paused
                        ),
                        _ => latest.is_some_and(|cp| !cp.next_step.trim().is_empty()),
                    }
                })
                .collect::<Vec<_>>();
            groups.sort_by_cached_key(|group| {
                let latest = group.checkpoints.last();
                let observed = latest.map_or(group.goal.recorded_at, |cp| cp.recorded_at);
                let time = if category == 1 {
                    group
                        .checkpoints
                        .iter()
                        .rev()
                        .find(|cp| {
                            cp.state_change
                                .as_deref()
                                .is_some_and(|s| !s.trim().is_empty())
                        })
                        .map_or(observed, |cp| cp.recorded_at)
                } else {
                    observed
                };
                (std::cmp::Reverse(time), group.goal.id)
            });
            let total = groups.len();
            (
                groups.into_iter().take(limit).map(|g| g.goal.id).collect(),
                total,
            )
        };
        [section(0), section(1), section(2), section(3)]
    }
}
impl WorkHistory<'_> {
    pub(crate) fn effective_state(&self) -> UnderstandingWorkState {
        self.explicit_state()
            .map_or(UnderstandingWorkState::Open, |checkpoint| {
                checkpoint.work_state.into()
            })
    }

    fn explicit_state(&self) -> Option<&volicord_context::Checkpoint> {
        self.checkpoints
            .iter()
            .rev()
            .copied()
            .find(|cp| !cp.is_scoped_check_report())
    }

    pub fn materialize(&self, canonical: &CanonicalReadBasis) -> UnderstandingWork {
        self.materialize_indexed(canonical, &ReadingIndex::new(canonical))
    }

    pub(crate) fn materialize_indexed(
        &self,
        canonical: &CanonicalReadBasis,
        index: &ReadingIndex<'_>,
    ) -> UnderstandingWork {
        let goal = self.goal;
        let checkpoints = &self.checkpoints;
        let latest = checkpoints.last().copied();
        let mut decisions = checkpoints
            .iter()
            .flat_map(|cp| cp.applied_decisions.iter().copied())
            .collect::<BTreeSet<_>>();
        decisions.extend(
            canonical
                .active_decisions
                .iter()
                .chain(&canonical.superseded_decisions)
                .filter(|d| d.decision.work_scope == DecisionWorkScope::WorkItem(goal.id))
                .map(|d| d.decision.id),
        );
        let source_basis = goal
            .source_basis
            .iter()
            .copied()
            .chain(checkpoints.iter().flat_map(|cp| {
                cp.source_basis
                    .iter()
                    .chain(&cp.changed_source_basis)
                    .copied()
                    .chain(cp.verification.iter().filter_map(|v| v.source_id))
                    .chain(cp.user_review.source_id)
                    .chain(cp.user_acceptance.source_id)
            }))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let changed_paths = checkpoints
            .iter()
            .flat_map(|cp| cp.changed_paths.iter().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        // Keep exact change order once for both Work states and verification reports.
        let changed_positions = checkpoints
            .iter()
            .enumerate()
            .filter(|(_, cp)| has_reported_change(cp))
            .map(|(index, cp)| (index, cp.id))
            .collect::<Vec<_>>();
        let changes: Arc<[_]> = changed_positions.iter().map(|(_, id)| *id).collect();
        let mut next_changed = 0;
        let states: Vec<WorkStateObservation> = checkpoints
            .iter()
            .enumerate()
            .map(|(index, cp)| {
                while next_changed < changed_positions.len()
                    && changed_positions[next_changed].0 <= index
                {
                    next_changed += 1;
                }
                WorkStateObservation {
                    checkpoint_id: cp.id,
                    checkpoint_revision: cp.revision,
                    observed_at: cp.recorded_at,
                    work_state: cp.work_state,
                    work_source_basis: cp.source_basis.clone(),
                    verification: cp.verification.clone(),
                    user_review: cp.user_review.clone(),
                    user_acceptance: cp.user_acceptance.clone(),
                    later_changed_checkpoint_ids: LaterChangedCheckpoints {
                        changes: Arc::clone(&changes),
                        start: next_changed,
                    },
                }
            })
            .collect();
        let goal_basis = index.basis(
            ReadingRecord::ContextItem(goal.id),
            goal.revision,
            "statement",
            goal.source_basis.clone(),
        );
        let explicit_state = self.explicit_state();
        let state = self.effective_state();
        let changes: Vec<ReadingText> = checkpoints
            .iter()
            .map(|cp| {
                quoted_reading(
                    cp.state_change.as_deref(),
                    index.basis(
                        ReadingRecord::Checkpoint(cp.id),
                        cp.revision,
                        "state_change",
                        cp.source_basis.clone(),
                    ),
                    Some(canonical),
                )
            })
            .collect();
        let result_index = checkpoints.iter().rposition(|cp| {
            cp.state_change
                .as_deref()
                .is_some_and(|text| !text.trim().is_empty())
        });
        let explicit_observation =
            explicit_state.and_then(|cp| states.iter().find(|state| state.checkpoint_id == cp.id));
        let answers = WorkAnswers {
            result: result_index.map(|index| changes[index].clone()),
            result_observed_at: result_index.map(|index| checkpoints[index].recorded_at),
            latest_state: explicit_observation.cloned(),
            verification: states
                .iter()
                .rev()
                .find(|s| !s.verification.is_empty())
                .cloned(),
            review: explicit_observation.cloned(),
            acceptance: explicit_observation.cloned(),
        };
        let mut next_step = latest.map_or_else(
            || quoted_reading(None, goal_basis.clone(), Some(canonical)),
            |cp| {
                quoted_reading(
                    Some(&cp.next_step),
                    index.basis(
                        ReadingRecord::Checkpoint(cp.id),
                        cp.revision,
                        "next_step",
                        cp.source_basis.clone(),
                    ),
                    Some(canonical),
                )
            },
        );
        if latest.is_none() {
            next_step.basis.field = "role".into();
            next_step
                .gaps
                .push("No same-Work Checkpoint records a next step".into());
        }
        let has_scope =
            !goal.applicability.paths.is_empty() || !goal.applicability.components.is_empty();
        UnderstandingWork {
            creation_event: index.revisions.work_created_at(goal.id).map(|time| {
                crate::understanding::WorkRecordEvent {
                    kind: "goal_created",
                    recorded_at_unix_micros: time.as_unix_micros(),
                    record_kind: "context_item",
                    record_identity: goal.id.to_string(),
                    revision: 1,
                }
            }),
            latest_work_record_event: explicit_state.map(|cp| {
                crate::understanding::WorkRecordEvent {
                    kind: "checkpoint_recorded",
                    recorded_at_unix_micros: cp.recorded_at.as_unix_micros(),
                    record_kind: "checkpoint",
                    record_identity: cp.id.to_string(),
                    revision: cp.revision,
                }
            }),
            work_item_id: goal.id,
            title: goal.statement.clone(),
            state,
            observed_at: latest.map_or(goal.recorded_at, |cp| cp.recorded_at),
            checkpoint_ids: checkpoints.iter().map(|cp| cp.id).collect(),
            decision_ids: decisions.iter().copied().collect(),
            changed_paths: changed_paths.clone(),
            changed_components: canonical
                .active_decisions
                .iter()
                .chain(&canonical.superseded_decisions)
                .filter(|d| decisions.contains(&d.decision.id))
                .flat_map(|d| d.decision.applicability.components.iter().cloned())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect(),
            next_step: latest.map(|cp| cp.next_step.clone()),
            open_question_ids: latest
                .into_iter()
                .flat_map(|cp| cp.open_questions.iter().map(|q| q.question_id))
                .filter(|id| canonical.active_questions.iter().any(|q| q.id == *id))
                .collect(),
            source_basis: source_basis.clone(),
            reading: WorkReading {
                verification_report: crate::verification::verification_report(canonical, &states),
                evidence_source_status: indexed_source_status(&index.sources, &source_basis),
                explanations: Vec::new(),
                name_explanations: Vec::new(),
                summary_explanations: Vec::new(),
                answers,
                goal: quoted_reading(Some(&goal.statement), goal_basis, Some(canonical)),
                changes,
                next_step,
                known_limits: latest.map_or_else(Vec::new, |cp| cp.known_limits.clone()),
                non_goals: latest.map_or_else(Vec::new, |cp| cp.non_goals.clone()),
                states,
                code_availability: ReadingAvailability::Unknown,
                code_freshness: Vec::new(),
                code_source_basis: Vec::new(),
                analysis_snapshot_basis: Vec::new(),
                repository_snapshot_basis: Vec::new(),
                code_gap: (changed_paths.is_empty() && !has_scope).then_some(WorkCodeGap::NoSeeds),
            },
        }
    }
}

/// Any explicit reported change is a conservative coverage boundary. No kind or
/// fixture label supplies verification applicability.
pub(crate) fn has_reported_change(cp: &volicord_context::Checkpoint) -> bool {
    !cp.changed_paths.is_empty()
        || !cp.changed_source_basis.is_empty()
        || cp
            .state_change
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty())
}

/// Metadata copied for a derived scope; no complete history/prose cloning.
fn work_scope_metadata(canonical: &CanonicalReadBasis) -> CanonicalReadBasis {
    CanonicalReadBasis {
        project: canonical.project.clone(),
        active_questions: Vec::new(),
        terminal_question_history: Vec::new(),
        active_decisions: Vec::new(),
        superseded_decisions: Vec::new(),
        context_items: canonical
            .context_items
            .iter()
            .filter(|item| item.role != ContextItemRole::Goal)
            .cloned()
            .collect(),
        latest_checkpoint: None,
        checkpoint_history: Vec::new(),
        sources: canonical.sources.clone(),
        revisions: canonical.revisions.clone(),
        relations: canonical.relations.clone(),
        forgotten: canonical.forgotten.clone(),
        forgotten_checkpoint_sources: canonical.forgotten_checkpoint_sources.clone(),
        bundle_merges: canonical.bundle_merges.clone(),
        stable_ordering_identity: canonical.stable_ordering_identity.clone(),
    }
}

/// Latest unassociated Checkpoint remains a code seed without assigning a Work.
pub(crate) fn topology_seed_without_work(canonical: &CanonicalReadBasis) -> CanonicalReadBasis {
    let mut basis = work_scope_metadata(canonical);
    basis.latest_checkpoint = canonical.latest_checkpoint.clone();
    basis.active_decisions = canonical
        .active_decisions
        .iter()
        .filter(|d| {
            canonical
                .latest_checkpoint
                .as_ref()
                .is_none_or(|cp| cp.applied_decisions.contains(&d.decision.id))
        })
        .cloned()
        .collect();
    basis
}

/// Shared full-history selection used by topology and exact Work reading.
pub(crate) fn scope_to_work(
    canonical: &CanonicalReadBasis,
    work: ContextItemId,
) -> CanonicalReadBasis {
    let mut scoped = work_scope_metadata(canonical);
    scoped.context_items.extend(
        canonical
            .context_items
            .iter()
            .filter(|item| item.role == ContextItemRole::Goal && item.id == work)
            .cloned(),
    );
    scoped.checkpoint_history = canonical
        .checkpoint_history
        .iter()
        .filter(|cp| cp.project_id == canonical.project.id && cp.work_item_id == Some(work))
        .cloned()
        .collect();
    if let Some(cp) = &canonical.latest_checkpoint {
        if cp.work_item_id == Some(work)
            && !scoped
                .checkpoint_history
                .iter()
                .any(|item| item.id == cp.id)
        {
            scoped.checkpoint_history.push(cp.clone());
        }
    }
    scoped
        .checkpoint_history
        .sort_by_key(|cp| (cp.recorded_at, cp.id));
    scoped.latest_checkpoint = scoped.checkpoint_history.last().cloned();
    let applied = scoped
        .checkpoint_history
        .iter()
        .flat_map(|cp| cp.applied_decisions.iter().copied())
        .collect::<BTreeSet<_>>();
    let relevant = |d: &volicord_context::DecisionLifecycle| {
        d.decision.work_scope == DecisionWorkScope::WorkItem(work)
            || applied.contains(&d.decision.id)
    };
    scoped.active_decisions = canonical
        .active_decisions
        .iter()
        .filter(|d| relevant(d))
        .cloned()
        .collect();
    scoped.superseded_decisions = canonical
        .superseded_decisions
        .iter()
        .filter(|d| relevant(d))
        .cloned()
        .collect();
    let questions = scoped
        .checkpoint_history
        .iter()
        .flat_map(|cp| cp.open_questions.iter().map(|q| q.question_id))
        .chain(
            scoped
                .active_decisions
                .iter()
                .chain(&scoped.superseded_decisions)
                .map(|d| d.decision.question_id),
        )
        .collect::<BTreeSet<_>>();
    scoped.active_questions = canonical
        .active_questions
        .iter()
        .filter(|q| questions.contains(&q.id))
        .cloned()
        .collect();
    scoped.terminal_question_history = canonical
        .terminal_question_history
        .iter()
        .filter(|q| questions.contains(&q.id))
        .cloned()
        .collect();
    scoped
}

pub(crate) fn derive_unresolved_grouping(
    canonical: &CanonicalReadBasis,
) -> Vec<crate::UnresolvedWorkGrouping> {
    let goals = canonical
        .context_items
        .iter()
        .filter(|item| item.role == ContextItemRole::Goal)
        .map(|item| item.id)
        .collect::<BTreeSet<_>>();
    let mut unresolved = canonical
        .active_decisions
        .iter()
        .chain(&canonical.superseded_decisions)
        .filter(|lifecycle| lifecycle.decision.work_scope == DecisionWorkScope::Unresolved)
        .map(|lifecycle| crate::UnresolvedWorkGrouping {
            record_kind: "decision",
            identity: lifecycle.decision.id.to_string(),
            reason: "Decision has no explicit Project-wide or Work Item scope".into(),
        })
        .collect::<Vec<_>>();
    unresolved.extend(
        canonical
            .checkpoint_history
            .iter()
            .chain(canonical.latest_checkpoint.iter())
            .filter(|cp| cp.work_item_id.is_none_or(|id| !goals.contains(&id)))
            .map(|cp| crate::UnresolvedWorkGrouping {
                record_kind: "checkpoint",
                identity: cp.id.to_string(),
                reason: "Checkpoint has no available explicit Goal Work identity".into(),
            }),
    );
    unresolved.sort_by(|left, right| {
        (left.record_kind, &left.identity).cmp(&(right.record_kind, &right.identity))
    });
    unresolved.dedup();
    unresolved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotation_boundary_preserves_multibyte_original_and_exact_omission() {
        let basis = ReadingBasis {
            record: ReadingRecord::ContextItem(ContextItemId::from_bytes([1; 16])),
            revision: 1,
            available_revisions: vec![1],
            field: "statement".into(),
            source_basis: Vec::new(),
            source_status: Vec::new(),
            analysis_snapshot_basis: Vec::new(),
            repository_snapshot_basis: Vec::new(),
        };
        let exact = "한".repeat(READING_TEXT_CHARACTER_LIMIT);
        let complete = quoted_reading(Some(&exact), basis.clone(), None);
        assert_eq!(complete.display_english, exact);
        assert_eq!(complete.display_korean, exact);
        assert_eq!(
            complete.representation,
            ReadingRepresentation::OriginalQuotation
        );
        assert_eq!(
            (complete.omitted_characters, complete.omitted_utf8_bytes),
            (0, 0)
        );

        let longer = format!("{exact}🙂끝");
        let excerpt = quoted_reading(Some(&longer), basis, None);
        assert_eq!(excerpt.original_text.as_deref(), Some(longer.as_str()));
        assert_eq!(
            excerpt.display_english,
            format!("Excerpt (original language): {exact}")
        );
        assert_eq!(excerpt.display_korean, format!("발췌 (원문 언어): {exact}"));
        assert_eq!(excerpt.representation, ReadingRepresentation::Excerpt);
        assert_eq!(
            (excerpt.omitted_characters, excerpt.omitted_utf8_bytes),
            (2, 7)
        );
    }
}
