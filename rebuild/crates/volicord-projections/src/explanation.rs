//! Question-scoped active-host Work interpretation. Plans contain canonical
//! evidence, never a prewritten answer. Recording validates grounding structure,
//! not prose truth, authorship, language comprehension or implementation success.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use volicord_context::{
    decode_hex_identity, Availability, CanonicalReadBasis, ContextItemId, ContextItemRole,
    CurrentHostResponseOrigin, DecisionId, ReadRelationBasis, SourceId, SourceReadBasis,
};

pub const EXPLANATION_KIND: &str = "volicord_explanation";
pub const EXPLANATION_VERSION: u32 = 10;
/// Complete claim bindings and prose share this limit; retention stays independent.
pub const EXPLANATION_BYTE_LIMIT: usize = 56_320;
/// The synopsis is read on a compact choice surface. Admission never clips prose.
pub const WORK_SUMMARY_CHARACTER_LIMIT: usize = 320;
pub const WORK_SUMMARY_BYTE_LIMIT: usize = 520;
/// Preserve the response space guaranteed before citation metadata grew.
pub const EXPLANATION_MIN_RESPONSE_BYTE_CAPACITY: usize = 16_384;
pub const EXPLANATION_PARAGRAPH_CHARACTER_LIMIT: usize = 16_384;
pub const EXPLANATION_PLAN_BYTE_LIMIT: usize = 131_072;
/// Larger historical fields remain available through exact, request-bound pages.
pub const EXPLANATION_EVIDENCE_INLINE_BYTE_LIMIT: usize = 1_024;
/// Independent bound for the complete compact retained envelope.
pub const EXPLANATION_RETAINED_BYTE_LIMIT: usize = 164_864;
/// File transport allows formatting; compact realization admission is independent.
pub const EXPLANATION_INPUT_BYTE_LIMIT: usize = 65_536;
const GENERATOR_IDENTITY_STATUS: &str = "self_reported_not_independently_verified";

/// Effect review is an author responsibility, separate from mechanical admission.
/// It applies to shared claims in every language, never to translation by reference.
const EFFECT_REVIEW: &str = "Freeze Source-first conditions/state/effects/non-effects and static/reported/observed scope; inspect implementing callees/callbacks. Review every language/revision independently. Reassess changed Sources. effect_review.py preserves originals, receipts and first verdicts, rejecting missing implementing ranges. Presentation-first inputs stay answer-free; absent isolation is dependent. Bindings prove no entailment.";

const CONCISE_EFFECT_REVIEW: &str = "Freeze Source-first conditions/state/effects/non-effects and static/reported/observed scope, including callees/callbacks. Review each language/revision and changed Source. effect_review.py preserves originals/receipts/first verdicts. Presentation-first is answer-free; absent isolation is dependent. Bindings prove no entailment.";

/// One authoring contract for CLI/MCP preparation, independent of transport.
/// These are investigation obligations, never prewritten subject answers.
const DECISION_RESPONSE_AUTHORING: &str = "Explain the supplied response and its substantive reasons on their merits, separately from the working agent's recommendation. Relay, transmission-permission and authoring-context instructions are not reasons for the selected technical outcome. Keep their exact provenance in supporting records rather than turning them into the primary Decision narrative, unless the Decision itself concerns that context. Preserve original records; infer neither human authorship nor personal comprehension from a relay or an authorship assumption.";
const ARTICLE_AUTHORING: &str = "Explain unfamiliar terms by their effect on the reader. Cite the guard, fallback and outcome. Show a small labeled output example for a changed format. Separate named commands into fenced steps; use backticks inline and blank lines around tables/fences. Review actor, action and object per language. Distinguish state, prior completion, verification and acceptance. Put next action before trailing checks/limits. Keep caveats, comparison conditions and attributed reasons. Check exact realization and recorded scope/time.";
/// Repository investigation is independent of a Work and precedes authoring.
/// Inventory commitments are discovery inputs, not an architectural answer key.
const REPOSITORY_AUTHORING: &str = "Investigate permitted originals before drafting: README/configuration, exact analysis, entry points, implementations/callees, storage/transport and failure paths across material responsibilities. Start with what the repository enables and one representative user journey before internal vocabulary. Follow inputs, state, cooperating owners, output and failure boundary; add a distinct end-to-end operation when complexity warrants it, not a Work-centered catalog or fixed template. Give useful exact code entry points and responsibilities after the journey. Bind each table row to its implementing Source subclaim. To navigate a known related Work, explicitly author [its displayed title](work:32-lowercase-hex-id); verify its exact same-Project identity and title, never infer a link from prose or paths. Distinguish public/baseline behavior, actually inspected local changes and unestablished comparisons; explain which relevant Work introduced a local feature only with an explicit evidence basis, never infer from paths/time. Inventory, analyzed topology, investigated Sources and explained topics differ. State historical code basis and analysis limits honestly; do not imply a public release from a local snapshot match. Use section_heading at topic changes; separate independent claims and narrow citations to complete relevant branches. Show a grounded invocation with its required flags, context and observable output. Label illustrations separately from runs. Follow fallbacks before the final error; state the exact condition and effect when a fallback changes what the reader sees. Keep causal/temporal/ownership boundaries and element-specific figure explanations; do not repeat the whole caption for each element. Explain supported reasons and consequences, not a role/filename list. Keep caveats near claims; put detailed limits in their own role. Preview complete tables, examples and inline code. Check each language against cited actors, actions and affected objects, and explain technical terms in plain language. Use production-review on the exact draft/language; reread edits and label checks by recorded time/scope. No invented canonical Project Purpose, execution, rationale, Work relationship or semantic completeness. Prepare/compose/record fresh from permitted evidence; read/export never authors or captures. If necessary meaning cannot fit, report its exact obligation and measured preparation/response/retained pressure; do not silently omit it or raise limits.";

// Within the current editorial policy, compact diagram/effect guidance only
// when the complete ordinary plan would be refused. Neither path prunes facts.
const DIAGRAM_AUTHORING: &str = " Assess whether handoffs, stop/retry paths or lifetime would be harder to follow in prose. If so, author a grounded figure or record insufficient evidence. Choose visual question before kind: lifetime/order=sequence, transitions=state; structure/flow is not time. Pair each return with the earlier call it answers in reverse direction on that path. Trace callback and enclosing operation returns separately through adapters to the actual receiver. Before/after needs evidence for both states. meaning.kind: concept/component/flowchart/state/sequence. Unique node/edge IDs. Every role has independent text and a Source-cited claim(unit/start_byte/end_byte). Node primary label; identifier nullable, distinct for equal names. Choose each relation kind and direction from its meaning: data_flow/produces for material or results, depends_on from caller/consumer to provider. Do not relabel every arrow as dependence. Relation/message: action/material guard. Caption: question/scope/phase meaning; prose: consequences, no label-list repeat. Use grounded units, no renderer-invented phases/aliases or U+2028/U+2029. Separate execution location, owned state and illustrative order. Inspect entailment. Compose seals words/roles/claims/topology; geometry Derived.";
const CONCISE_DIAGRAM_AUTHORING: &str = " If prose obscures handoffs, branches or lifetime, author a grounded figure or name the missing evidence. Sequence:lifetime/order; state:transitions; flow!=time. Each return reverses an earlier call on that path. Trace callback vs enclosing returns through adapters to actual receivers. Before/after cites both states. meaning.kind: concept/component/flowchart/state/sequence. Unique IDs. Role:text+Source-cited claim(unit/start_byte/end_byte). Node:name+identifier/null; distinguish equals. Each edge: data_flow/produces for material/results; depends_on caller-to-provider. Never classify all arrows as dependence. Edge:action/guard. Caption:scope/phases; prose:consequences. No invented phases/aliases/U+2028/U+2029. Separate location/state/order. Check entailment; compose seals meaning; geometry Derived.";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExplanationRetentionBudget {
    pub response_byte_limit: usize,
    pub retained_byte_limit: usize,
    /// Exact compact envelope overhead with the longest possible i64 timestamp.
    pub metadata_byte_reserve: usize,
    pub response_byte_capacity: usize,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", content = "identity", rename_all = "snake_case")]
pub enum ExplanationSubject {
    Work(ContextItemId),
    /// Independent publications of the same canonical Work, never new entities.
    WorkName(ContextItemId),
    WorkSummary(ContextItemId),
    Decision(DecisionId),
    Repository(volicord_repository_intelligence::AnalysisSnapshotId),
}
impl ExplanationSubject {
    pub fn key(self) -> String {
        match self {
            Self::Work(id) => format!("work:{id}"),
            Self::WorkName(id) => format!("work_name:{id}"),
            Self::WorkSummary(id) => format!("work_summary:{id}"),
            Self::Decision(id) => format!("decision:{id}"),
            Self::Repository(id) => format!("repository:{id}"),
        }
    }
    pub fn work(self) -> Option<ContextItemId> {
        match self {
            Self::Work(id) | Self::WorkName(id) | Self::WorkSummary(id) => Some(id),
            _ => None,
        }
    }
    pub fn work_publication(work: ContextItemId, scope: &str) -> Result<Self, String> {
        match scope {
            "article" => Ok(Self::Work(work)),
            "name" => Ok(Self::WorkName(work)),
            "summary" => Ok(Self::WorkSummary(work)),
            _ => Err("Work publication scope must be article, name or summary".into()),
        }
    }
}

/// Active-host investigation questions, not templates or semantic acceptance.
/// The exact language and realization are reviewed independently.
pub fn reader_review_obligations(subject: ExplanationSubject) -> &'static [&'static str] {
    match subject {
        ExplanationSubject::Work(_) => &[
            "problem_change_result",
            "use_and_effect",
            "state_and_next_action",
            "related_decisions",
            "grounding_and_limits",
            "readable_structure",
            "language_review",
        ],
        ExplanationSubject::Repository(_) => &[
            "purpose_and_journey",
            "responsibilities_and_entry_points",
            "local_and_baseline_scope",
            "known_related_work_navigation",
            "grounding_and_limits",
            "readable_structure",
            "language_review",
        ],
        ExplanationSubject::Decision(_) => &[
            "question_and_alternatives",
            "choice_and_recommendation",
            "reason_effect_scope",
            "grounding_and_limits",
            "readable_structure",
            "language_review",
        ],
        ExplanationSubject::WorkSummary(_) => &["state_and_next_action", "language_review"],
        ExplanationSubject::WorkName(_) => &[],
    }
}

/// Editorial checks for the exact realization, carried outside the preparation
/// fingerprint so guidance changes do not invalidate earlier publications.
pub fn reader_review_guidance() -> serde_json::Value {
    serde_json::json!({
        "use_and_effect": "Before the first publication and every revision, check that each actionable command works with the example immediately supplied for it. For a command that consumes a structured result, feed that exact example to its extraction step in a disposable context and confirm every required field, output stream and exit status. Use an inert fixture for operations that would change state. Label shortened excerpts as excerpts and supply the complete input for a runnable workflow. Preserve measurements that change the conclusion across input sizes or modes, even when a highlighted case shows a large improvement; state the observed conditions and limits.",
        "state_and_next_action": "Assess both the article and card at the time this edition will be read. Checkpoint intentions are historical. Publishing the explanation being reviewed, its companion editions, or routine publication readback is not the reader's remaining task. State who still needs to act and why, using current evidence, or state that no implementation step remains if supported. Keep material limits. Publish the article before reviewing the final summary; check their next-action statements together.",
        "question_and_alternatives": "Open the same-language Synopsis with the actual question or disputed issue in direct prose, before the chosen result or recommendation. Then compare the recorded alternatives, their consequences and scope. Inspect the exact Question context; never invent a missing question.",
        "purpose_and_journey": "During the first review, trace the representative journey through its cited public contracts and actual callers. For reuse of a prior object, incremental state, cached result or retry identifier, check what the caller has to update or supply first. Include necessary ordering and preconditions in the main narrative next to the supported benefit. Distinguish returning an already recorded result from running the operation again.",
        "language_review": "Before first publication and every revision, review every unit against its evidence. Preserve actor, receiver, operation, object, condition and time. On first mention give the exact Source field/type name and plain role for easily confused identities, including request/operation IDs versus Viewer Work ID, then name that same object consistently. Distinguish rerunning an operation from returning its prior result. Use plain local wording for controlled tests and requested handoffs. Verify internal references and exact meaning across both languages. Preserve the scope of only, all, completed and missing, recorded choices and reasons, and historical completion versus present state.",
        "grounding_and_limits": "Keep verification results, untested scope, and earlier failures distinct. A repository article describes the specific local analysis/code basis at authoring. Name the time or revision and compared scope when describing a check. Leave live comparison to the reader status, and never infer ongoing equality, semantic impact, or public release. Preserve original diagnostics. Check each call and return receiver, including callback versus enclosing operation.",
        "readable_structure": "Separate examples from observed executions. Group measured results, named checks and limits. Keep identifiers and comparison values readable at narrow widths. A diagram caption explains its scope; each selected element needs a cited passage specific to its role, action or condition. Check the actual selected passage, not just the label or caption. Avoid repeating results, cautions or status badges."
    })
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExplanationQuestion {
    /// Flat editorial units: each visible fragment has its own admitted basis.
    SectionHeading,
    Narrative,
    ComparisonCondition,
    ComparisonResult,
    FlowStep,
    /// Authored derived wording, never a canonical Work name or extracted Goal.
    Heading,
    Synopsis,
    Purpose,
    ReportedChange,
    ExpectedEffect,
    Verification,
    NextStep,
    Limits,
    UserRationale,
    Recommendation,
    Consequences,
    Applicability,
    Observation,
    Comparison,
    ReadingPoint,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExplanationEvidence {
    pub key: String,
    pub record_kind: String,
    pub identity: String,
    pub revision: u64,
    pub field: String,
    pub sources: Vec<String>,
    pub content: Value,
}
/// Admission requirements, not a claim that any listed key entails arbitrary
/// prose. Source citations independently support technical claims.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExplanationQuestionGrounding {
    pub question: ExplanationQuestion,
    /// At least one is required in each unit for this role. An empty role rule
    /// still requires relevant exact prepared evidence (e.g. heading or limits).
    pub required_any_evidence_keys: Vec<String>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExplanationPlan {
    pub project_id: String,
    pub subject: ExplanationSubject,
    pub question: String,
    pub requested_language: String,
    pub evidence: Vec<ExplanationEvidence>,
    pub question_grounding: Vec<ExplanationQuestionGrounding>,
    pub source_status: Vec<Value>,
    pub conflicts: Vec<Value>,
    pub instructions: String,
    pub retention_budget: ExplanationRetentionBudget,
    pub fingerprint: String,
}
/// Request-owned evidence selection shared by preparation and retained reading.
/// This is not a stored format or an authoring grant. Producer instructions,
/// preparation fingerprints and generation budgets do not determine readability.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExplanationBasis {
    pub project_id: String,
    pub subject: ExplanationSubject,
    pub question: String,
    pub requested_language: String,
    pub evidence: Vec<ExplanationEvidence>,
    pub source_status: Vec<Value>,
    pub conflicts: Vec<Value>,
}
impl From<&ExplanationPlan> for ExplanationBasis {
    fn from(plan: &ExplanationPlan) -> Self {
        Self {
            project_id: plan.project_id.clone(),
            subject: plan.subject,
            question: plan.question.clone(),
            requested_language: plan.requested_language.clone(),
            evidence: plan.evidence.clone(),
            source_status: plan.source_status.clone(),
            conflicts: plan.conflicts.clone(),
        }
    }
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExplanationGenerator {
    pub host: String,
    pub session: String,
    pub agent: Option<String>,
    pub model: Option<String>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExplanationParagraph {
    pub question: ExplanationQuestion,
    pub text: String,
    pub evidence_keys: Vec<String>,
    pub citations: Vec<ExplanationCitation>,
}

/// File evidence uses absolute repository-file byte/line coordinates, including
/// bounded observations. Command fields and paragraph claims use field-relative bytes.
/// Byte ranges are half-open UTF-8 ranges.
/// Hash equality binds wording to bytes; it does not establish entailment.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExplanationCitation {
    pub source_id: String,
    pub source_revision: u64,
    pub observation_fingerprint: String,
    pub analysis_snapshot_id: String,
    pub repository_snapshot_id: String,
    pub repository_source_id: String,
    pub locator: String,
    pub start_line: usize,
    pub end_line: usize,
    pub field: String,
    pub start_byte: usize,
    pub end_byte: usize,
    pub range_sha256: String,
    pub claim_start_byte: usize,
    pub claim_end_byte: usize,
    pub claim_sha256: String,
    pub use_kind: ExplanationSourceUse,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExplanationSourceUse {
    CurrentCode,
    BeforeCode,
    ObservedExecution,
}

pub fn explanation_text_hash(text: &str) -> String {
    format!("sha256:{:x}", Sha256::digest(text.as_bytes()))
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ExplanationRealization {
    pub diagrams: Vec<crate::GroundedDiagram>,
    pub format_kind: String,
    pub format_version: u32,
    pub plan_fingerprint: String,
    pub language: String,
    pub generator: ExplanationGenerator,
    pub paragraphs: Vec<ExplanationParagraph>,
}
impl ExplanationRealization {
    /// Exhaustive generated-content traversal. All reader units use the same
    /// text/grounding/citation envelope; there are no unvalidated display strings.
    pub fn generated_units(&self) -> impl Iterator<Item = &ExplanationParagraph> {
        self.paragraphs.iter()
    }
    /// Every authored string: narrative and independently worded display roles.
    /// Display roles inherit their exact claim's citations, dependencies and TTL;
    /// validate_diagrams checks each binding and seals every role's own wording.
    pub fn generated_texts(&self) -> impl Iterator<Item = &str> {
        self.paragraphs.iter().map(|p| p.text.as_str()).chain(
            self.diagrams
                .iter()
                .flat_map(|d| d.labels())
                .map(|l| l.text.as_str()),
        )
    }
    pub fn citations(&self) -> impl Iterator<Item = &ExplanationCitation> {
        self.generated_units().flat_map(|unit| &unit.citations)
    }
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RetainedExplanation {
    /// Store-owned read/receipt identity; never part of the retained envelope.
    #[serde(skip)]
    pub publication_id: Option<String>,
    pub realization: ExplanationRealization,
    pub project_id: String,
    pub subject: ExplanationSubject,
    pub question: String,
    /// Evidence identity/revision/field, without duplicating original content.
    pub evidence: Vec<ExplanationEvidence>,
    pub source_status: Vec<Value>,
    pub conflicts: Vec<Value>,
    pub generated_at_unix_micros: i64,
    /// Always assigned by the recorder. Caller model strings are not attestations.
    pub generator_identity_status: String,
    pub semantic_approval_status: String,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExplanationState {
    Current,
    Stale,
    Missing,
    Deleted,
    Withheld,
    Unavailable,
    Unsupported,
    Corrupt,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ExplanationReading {
    pub language: String,
    pub state: ExplanationState,
    pub content: Option<RetainedExplanation>,
    pub diagnostic: Option<String>,
    pub applicability: crate::ExplanationApplicability,
    /// Read-time permitted, citation-only bytes. Never stored in the realization.
    pub source_excerpts: Vec<ExplanationSourceExcerpt>,
    pub omitted_source_excerpt_count: usize,
}

/// Exact inspected range, bounded independently of prose and its full grounding.
/// A comparison describes observed file bytes, never an inferred patch.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VerifiedCodeOrigin {
    pub path: String,
    pub revision: String,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_line: usize,
    pub end_line: usize,
    pub file_sha256: String,
    pub verified_at_unix_micros: i64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ExplanationSourceExcerpt {
    pub code_origin: Option<VerifiedCodeOrigin>,
    pub citation: ExplanationCitation,
    pub work_revision: Option<u64>,
    pub observed_at_unix_micros: i64,
    pub text: String,
    pub displayed_end_byte: usize,
    pub displayed_end_line: usize,
    pub omitted_utf8_bytes: usize,
    pub comparison: Option<String>,
    pub before_source_id: Option<String>,
    pub source_representation: Option<String>,
    pub observation_region: Option<Value>,
    pub execution: Option<Value>,
}
/// Read-time aggregate only: complete cited windows for ordinary multi-operation
/// explanations. The approved aggregate accommodates complete independent windows
/// without changing Source retention, per-window or citation-page authority.
/// Exceeding it still reports exact whole-window omissions, never clipped success.
pub const EXPLANATION_SOURCE_EXCERPT_BYTE_LIMIT: usize = 65_536;
pub const EXPLANATION_SOURCE_WINDOW_BYTE_LIMIT: usize = 16_384;
pub const EXPLANATION_SOURCE_RANGE_BYTE_LIMIT: usize = 4_096;

pub fn prepare_explanation(
    canonical: &CanonicalReadBasis,
    subject: ExplanationSubject,
    language: &str,
) -> Result<ExplanationPlan, String> {
    finish_plan(explanation_basis(canonical, subject, language)?)
}

/// Select current canonical dependencies without applying producer resource policy.
pub fn explanation_basis(
    canonical: &CanonicalReadBasis,
    subject: ExplanationSubject,
    language: &str,
) -> Result<ExplanationBasis, String> {
    explanation_basis_with_publication(
        &CanonicalExplanationRead::new(canonical),
        subject,
        language,
        None,
    )
}

/// Reconstruct the Work evidence the publication could have used. Later
/// evidence-only reports are read through the independent verification view.
pub fn explanation_basis_at_publication(
    canonical: &CanonicalReadBasis,
    publication: &RetainedExplanation,
) -> Result<ExplanationBasis, String> {
    CanonicalExplanationRead::new(canonical).at_publication(publication)
}

/// Request-local indexes for rebuilding admitted bases from one canonical read.
pub struct CanonicalExplanationRead<'a> {
    canonical: &'a CanonicalReadBasis,
    works: OnceCell<crate::reading::WorkHistoryIndex<'a>>,
    reading: crate::reading::ReadingIndex<'a>,
    available_origins: OnceCell<BTreeMap<SourceId, CurrentHostResponseOrigin>>,
    conflicts: OnceCell<BTreeMap<&'a str, Vec<usize>>>,
}

impl<'a> CanonicalExplanationRead<'a> {
    pub fn new(canonical: &'a CanonicalReadBasis) -> Self {
        Self {
            canonical,
            works: OnceCell::new(),
            reading: crate::reading::ReadingIndex::new(canonical),
            available_origins: OnceCell::new(),
            conflicts: OnceCell::new(),
        }
    }

    pub fn at_publication(
        &self,
        publication: &RetainedExplanation,
    ) -> Result<ExplanationBasis, String> {
        explanation_basis_with_publication(
            self,
            publication.subject,
            &publication.realization.language,
            Some(publication.generated_at_unix_micros),
        )
    }

    pub fn source(&self, id: SourceId) -> Option<&'a SourceReadBasis> {
        self.reading.source(id)
    }

    pub(crate) fn reading_index(&self) -> &crate::reading::ReadingIndex<'a> {
        &self.reading
    }

    pub(crate) fn works(&self) -> &crate::reading::WorkHistoryIndex<'a> {
        self.works
            .get_or_init(|| crate::reading::WorkHistoryIndex::new(self.canonical))
    }

    fn response_origin(&self, id: SourceId) -> CurrentHostResponseOrigin {
        let origins = self.available_origins.get_or_init(|| {
            let mut origins = BTreeMap::new();
            for source in &self.canonical.sources {
                if source.source.project_id == self.canonical.project.id
                    && source.availability == Availability::Available
                {
                    origins
                        .entry(source.source.id)
                        .or_insert_with(|| source.source.current_host_response_origin());
                }
            }
            origins
        });
        origins.get(&id).copied().unwrap_or_default()
    }

    fn conflicts(
        &self,
        identities: BTreeSet<&str>,
    ) -> impl Iterator<Item = &'a ReadRelationBasis> + '_ {
        let index = self.conflicts.get_or_init(|| {
            let mut index = BTreeMap::<&str, Vec<usize>>::new();
            for (position, relation) in self.canonical.relations.iter().enumerate() {
                if matches!(
                    relation.relation_kind.as_str(),
                    "contradicts" | "supersedes"
                ) {
                    for identity in [&relation.from_identity, &relation.to_identity] {
                        index.entry(identity).or_default().push(position);
                    }
                }
            }
            index
        });
        // A conflict with two selected endpoints is still one record. Preserve
        // the original canonical order for retained bases and their hashes.
        let positions = identities
            .into_iter()
            .filter_map(|id| index.get(id))
            .flatten()
            .copied()
            .collect::<BTreeSet<_>>();
        positions
            .into_iter()
            .map(|position| &self.canonical.relations[position])
    }
}

fn explanation_basis_with_publication(
    read: &CanonicalExplanationRead<'_>,
    subject: ExplanationSubject,
    language: &str,
    published_at: Option<i64>,
) -> Result<ExplanationBasis, String> {
    if language.trim().is_empty() || language.len() > 128 || language.chars().any(char::is_control)
    {
        return Err("a bounded nonempty requested language is required".into());
    }
    let work = match subject {
        ExplanationSubject::Work(work)
        | ExplanationSubject::WorkName(work)
        | ExplanationSubject::WorkSummary(work) => work,
        ExplanationSubject::Decision(decision) => return decision_basis(read, decision, language),
        ExplanationSubject::Repository(_) => {
            return Err(
                "Repository explanation requires exact repository evidence from Operations".into(),
            )
        }
    };
    let canonical = read.canonical;
    let history = read
        .works()
        .0
        .get(&work)
        .ok_or("Work not found in this Project")?;
    let name_only = matches!(subject, ExplanationSubject::WorkName(_));
    let at_publication;
    let history = if let Some(published_at) = published_at.filter(|_| !name_only) {
        at_publication = crate::reading::WorkHistory {
            goal: history.goal,
            checkpoints: history
                .checkpoints
                .iter()
                .copied()
                .filter(|cp| {
                    cp.recorded_at.as_unix_micros() <= published_at || !cp.is_scoped_check_report()
                })
                .collect(),
        };
        &at_publication
    } else {
        history
    };
    if matches!(
        subject,
        ExplanationSubject::WorkName(_) | ExplanationSubject::WorkSummary(_)
    ) {
        let evidence = short_work_evidence(
            history,
            matches!(subject, ExplanationSubject::WorkSummary(_)),
        );
        let question = if matches!(subject, ExplanationSubject::WorkName(_)) {
            "work_name"
        } else {
            "work_summary"
        };
        return Ok(finish_basis(read, subject, question, language, evidence));
    }
    let index = read.reading_index();
    let selected = history.materialize_indexed(canonical, index);
    let mut evidence = Vec::new();
    let mut add = |key: &str, basis: &crate::ReadingBasis, content: Value| {
        let (kind, identity) = match basis.record {
            crate::ReadingRecord::ContextItem(id) => ("context_item", id.to_string()),
            crate::ReadingRecord::Checkpoint(id) => ("checkpoint", id.to_string()),
            crate::ReadingRecord::Decision(id) => ("decision", id.to_string()),
        };
        evidence.push(ExplanationEvidence {
            key: key.into(),
            record_kind: kind.into(),
            identity,
            revision: basis.revision,
            field: basis.field.clone(),
            sources: basis.source_basis.iter().map(ToString::to_string).collect(),
            content,
        });
    };
    add("goal", &selected.reading.goal.basis, json!(selected.title));
    if let Some(result) = &selected.reading.answers.result {
        add("result", &result.basis, json!(result.original_text));
    }
    add(
        "next_step",
        &selected.reading.next_step.basis,
        json!(selected.next_step),
    );
    let mut state = |key: &str, observation: &Option<crate::WorkStateObservation>| {
        if let Some(s) = observation {
            let sources = match key {
                "latest_state" => s.work_source_basis.clone(),
                "verification" => s.verification.iter().filter_map(|v| v.source_id).collect(),
                "review" => s.user_review.source_id.into_iter().collect(),
                "acceptance" => s.user_acceptance.source_id.into_iter().collect(),
                _ => s
                    .work_source_basis
                    .iter()
                    .copied()
                    .chain(s.verification.iter().filter_map(|v| v.source_id))
                    .chain(s.user_review.source_id)
                    .chain(s.user_acceptance.source_id)
                    .collect(),
            };
            let basis = index.basis(
                crate::ReadingRecord::Checkpoint(s.checkpoint_id),
                s.checkpoint_revision,
                match key {
                    "latest_state" => "work_state",
                    "verification" => "verification",
                    "review" => "user_review",
                    "acceptance" => "user_acceptance",
                    _ => "work_state,verification,user_review,user_acceptance",
                },
                sources,
            );
            add(
                key,
                &basis,
                json!({"observed_at":s.observed_at.as_unix_micros(),
                "work_state":format!("{:?}",s.work_state),
                "verification":s.verification.iter().map(|v|json!({"state":format!("{:?}",v.state),"source":v.source_id.map(|id|id.to_string()),"outcome":v.outcome,"scoped_run":v.scoped_run})).collect::<Vec<_>>(),
                "review":format!("{:?}",s.user_review.state),"acceptance":format!("{:?}",s.user_acceptance.state),
                "later_changes":s.later_changed_checkpoint_ids.iter().map(ToString::to_string).collect::<Vec<_>>()}),
            );
        }
    };
    state("latest_state", &selected.reading.answers.latest_state);
    state("verification", &selected.reading.answers.verification);
    state("review", &selected.reading.answers.review);
    state("acceptance", &selected.reading.answers.acceptance);
    for observation in &selected.reading.states {
        state(
            &format!("history:{}", observation.checkpoint_id),
            &Some(observation.clone()),
        );
    }
    for cp in &history.checkpoints {
        let basis = index.basis(
            crate::ReadingRecord::Checkpoint(cp.id),
            cp.revision,
            "goal,kind,next_step,open_questions",
            cp.source_basis.clone(),
        );
        add(
            &format!("course:{}", cp.id),
            &basis,
            json!({
                "observed_at": cp.recorded_at.as_unix_micros(),
                "kind": format!("{:?}", cp.kind), "goal": cp.goal,
                "next_step": cp.next_step,
                "open_questions": cp.open_questions.iter().map(|q| json!({
                    "identity":q.question_id.to_string(), "revision":q.revision
                })).collect::<Vec<_>>(),
                "forgotten_source_count": canonical.forgotten_checkpoint_sources.iter()
                    .filter(|w| w.checkpoint_identity == cp.id.to_string()).count(),
            }),
        );
        if cp
            .state_change
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty())
        {
            let basis = index.basis(
                crate::ReadingRecord::Checkpoint(cp.id),
                cp.revision,
                "state_change",
                cp.source_basis.clone(),
            );
            add(
                &format!("change:{}", cp.id),
                &basis,
                json!({"reported_change":cp.state_change,"observed_at":cp.recorded_at.as_unix_micros()}),
            );
        }
        if !cp.changed_paths.is_empty() || !cp.changed_source_basis.is_empty() {
            let basis = index.basis(
                crate::ReadingRecord::Checkpoint(cp.id),
                cp.revision,
                "changed_paths,changed_source_basis",
                cp.changed_source_basis.clone(),
            );
            add(
                &format!("change_scope:{}", cp.id),
                &basis,
                json!({"paths":cp.changed_paths,
                "source_ids":cp.changed_source_basis.iter().map(ToString::to_string).collect::<Vec<_>>() }),
            );
        }
        let basis = index.basis(
            crate::ReadingRecord::Checkpoint(cp.id),
            cp.revision,
            "known_limits,non_goals",
            cp.source_basis.clone(),
        );
        add(
            &format!("limits:{}", cp.id),
            &basis,
            json!({"known_limits":cp.known_limits,"non_goals":cp.non_goals}),
        );
    }
    for purpose in canonical.context_items.iter().filter(|c| {
        c.project_id == canonical.project.id && c.role == ContextItemRole::ProjectPurpose
    }) {
        let basis = index.basis(
            crate::ReadingRecord::ContextItem(purpose.id),
            purpose.revision,
            "statement",
            purpose.source_basis.clone(),
        );
        add(
            &format!("project_purpose:{}", purpose.id),
            &basis,
            json!(purpose.statement),
        );
    }
    for decision_id in &selected.decision_ids {
        let decision = decision_basis(read, *decision_id, language)?;
        evidence.extend(decision.evidence.into_iter().map(|mut e| {
            e.key = format!("decision:{decision_id}:{}", e.key);
            e
        }));
    }
    Ok(finish_basis(
        read,
        subject,
        "work_outcome",
        language,
        evidence,
    ))
}

/// Select fields, not the article history. Every qualification has its own exact
/// revision/field/Source basis; command bodies are never needed to report facts.
fn short_work_evidence(
    history: &crate::reading::WorkHistory<'_>,
    summary: bool,
) -> Vec<ExplanationEvidence> {
    let goal = history.goal;
    let mut evidence = vec![ExplanationEvidence {
        key: "goal".into(),
        record_kind: "context_item".into(),
        identity: goal.id.to_string(),
        revision: goal.revision,
        field: "statement".into(),
        sources: goal.source_basis.iter().map(ToString::to_string).collect(),
        content: json!(goal.statement),
    }];
    if !summary {
        return evidence;
    }
    let mut add = |key: &str,
                   cp: &volicord_context::Checkpoint,
                   field: &str,
                   sources: Vec<volicord_context::SourceId>,
                   content: Value| {
        evidence.push(ExplanationEvidence {
            key: key.into(),
            record_kind: "checkpoint".into(),
            identity: cp.id.to_string(),
            revision: cp.revision,
            field: field.into(),
            sources: sources.iter().map(ToString::to_string).collect(),
            content,
        });
    };
    if let Some(report) = history.checkpoints.iter().rev().find(|cp| {
        cp.state_change
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    }) {
        add(
            "result",
            report,
            "state_change",
            report.source_basis.clone(),
            json!(report.state_change),
        );
        if history
            .checkpoints
            .last()
            .is_some_and(|latest| latest.id != report.id)
            && (!report.known_limits.is_empty() || !report.non_goals.is_empty())
        {
            add(
                "result_limits",
                report,
                "known_limits,non_goals",
                report.source_basis.clone(),
                json!({"known_limits":report.known_limits,"non_goals":report.non_goals}),
            );
        }
    }
    if let Some(latest) = history.checkpoints.last() {
        add(
            "latest_state",
            latest,
            "work_state",
            latest.source_basis.clone(),
            json!({"observed_at":latest.recorded_at.as_unix_micros(),"work_state":format!("{:?}", latest.work_state)}),
        );
        add(
            "review",
            latest,
            "user_review",
            latest.user_review.source_id.into_iter().collect(),
            json!({"state":format!("{:?}", latest.user_review.state),"source_id":latest.user_review.source_id.map(|id|id.to_string())}),
        );
        add(
            "acceptance",
            latest,
            "user_acceptance",
            latest.user_acceptance.source_id.into_iter().collect(),
            json!({"state":format!("{:?}", latest.user_acceptance.state),"source_id":latest.user_acceptance.source_id.map(|id|id.to_string())}),
        );
        add(
            "limits",
            latest,
            "known_limits,non_goals",
            latest.source_basis.clone(),
            json!({"known_limits":latest.known_limits,"non_goals":latest.non_goals}),
        );
        add(
            "next_step",
            latest,
            "next_step",
            latest.source_basis.clone(),
            json!(latest.next_step),
        );
    }
    if let Some((position, verification)) = history
        .checkpoints
        .iter()
        .enumerate()
        .rev()
        .find(|(_, cp)| !cp.verification.is_empty())
    {
        let later_change = history.checkpoints[position + 1..]
            .iter()
            .rev()
            .find(|cp| crate::reading::has_reported_change(cp));
        add(
            "verification",
            verification,
            "verification",
            verification
                .verification
                .iter()
                .filter_map(|v| v.source_id)
                .collect(),
            json!({"observed_at":verification.recorded_at.as_unix_micros(),"facts":verification.verification.iter().map(|v|json!({"state":format!("{:?}",v.state),"source_id":v.source_id.map(|id|id.to_string()),"outcome":v.outcome,"scoped_run":v.scoped_run})).collect::<Vec<_>>(),
                "coverage":if later_change.is_some() {"historical_after_reported_change"} else {"no_later_reported_change_not_coverage_proof"}}),
        );
        if let Some(change) = later_change {
            add(
                "verification_coverage",
                change,
                "state_change,changed_paths,changed_source_basis",
                change
                    .source_basis
                    .iter()
                    .chain(&change.changed_source_basis)
                    .copied()
                    .collect(),
                json!({"reported_change":change.state_change,"paths":change.changed_paths,"source_ids":change.changed_source_basis}),
            );
        }
    }
    evidence
}

fn decision_basis(
    read: &CanonicalExplanationRead<'_>,
    id: DecisionId,
    language: &str,
) -> Result<ExplanationBasis, String> {
    let canonical = read.canonical;
    let lifecycle = canonical
        .active_decisions
        .iter()
        .chain(&canonical.superseded_decisions)
        .find(|d| d.decision.id == id && d.decision.project_id == canonical.project.id)
        .ok_or("Decision not found in this Project")?;
    let decision = crate::recall::brief_decision(
        canonical,
        lifecycle,
        &volicord_inquiry::ApplicabilityQuery {
            current_assumptions: Vec::new(),
            met_revisit_triggers: Vec::new(),
            project_id: canonical.project.id,
            paths: Vec::new(),
            components: Vec::new(),
            work_contexts: Vec::new(),
        },
    );
    let mut evidence: Vec<ExplanationEvidence> = [
        ("choice", "choice", decision.user_source_basis.clone(), json!({"choice":format!("{:?}",decision.choice),"chosen_alternative_key":decision.chosen_alternative_key,"state":format!("{:?}",decision.state)})),
        ("user_rationale", "user_rationale", decision.user_source_basis.clone(), json!(decision.user_rationale)),
        ("recommendation", "displayed_recommendation", decision.recommendation_source_basis.clone(), json!({"alternative_key":decision.recommended_alternative_key,"rationale":decision.recommendation_rationale})),
        ("consequences", "displayed_alternatives", decision.recommendation_source_basis.clone(), json!(decision.displayed_alternatives.iter().map(|a|json!({"key":a.key,"label":a.label,"consequence":a.consequence})).collect::<Vec<_>>())),
        ("applicability", "applicability", decision.source_basis.clone(), json!({"scope":format!("{:?}",decision.work_scope),"paths":lifecycle.decision.applicability.paths,"components":lifecycle.decision.applicability.components,"work_contexts":lifecycle.decision.applicability.work_contexts,"assumptions":decision.assumptions,"revisit_triggers":decision.revisit_triggers,"known_limits":decision.known_limits,"review_basis":decision.review_basis(crate::FixedLocale::English)})),
    ].into_iter().map(|(key,field,sources,content)| ExplanationEvidence {
        key:key.into(),field:field.into(),sources:sources.into_iter().map(|id|id.to_string()).collect(),content,
        record_kind:"decision".into(),identity:id.to_string(),revision:decision.revision,
    }).collect();
    let question = canonical
        .active_questions
        .iter()
        .chain(&canonical.terminal_question_history)
        .find(|q| {
            q.project_id == canonical.project.id
                && q.id == lifecycle.decision.question_id
                && q.revision == lifecycle.decision.question_revision
        });
    evidence.push(match question {
        Some(q) => ExplanationEvidence { key:"question_context".into(), record_kind:"question".into(),
            identity:q.id.to_string(), revision:q.revision,
            field:"prompt_basis,why_it_matters_now,established_facts,trade_offs,uncertainty,known_limits,what_the_answer_unlocks".into(),
            sources:q.source_basis.iter().chain(q.established_facts.iter().flat_map(|f| &f.source_basis))
                .map(ToString::to_string).collect(),
            content:json!({"availability":"Available","problem":q.prompt_basis,
                "why_it_matters_now":q.why_it_matters_now,"established_facts":q.established_facts,
                "trade_offs":q.trade_offs,"uncertainty":q.uncertainty,"known_limits":q.known_limits,
                "what_the_answer_unlocks":q.what_the_answer_unlocks}) },
        None => ExplanationEvidence { key:"question_context".into(), record_kind:"decision".into(),
            identity:id.to_string(), revision:decision.revision, field:"question_id,question_revision".into(),
            sources:Vec::new(), content:json!({"availability":"Unavailable",
                "question_id":lifecycle.decision.question_id.to_string(),
                "question_revision":lifecycle.decision.question_revision,
                "reason":"Exact originating Question revision is unavailable; do not reconstruct its problem or history"}) },
    });
    Ok(finish_basis(
        read,
        ExplanationSubject::Decision(id),
        "decision_rationale",
        language,
        evidence,
    ))
}

/// Operations supplies the verified exact snapshot/binding scope. It is Derived
/// evidence, never a user-recorded Project Purpose or a fabricated Work.
pub fn prepare_repository_explanation(
    canonical: &CanonicalReadBasis,
    analysis: volicord_repository_intelligence::AnalysisSnapshotId,
    repository_source: volicord_context::SourceId,
    basis: Value,
    language: &str,
) -> Result<ExplanationPlan, String> {
    finish_plan(repository_explanation_basis(
        canonical,
        analysis,
        repository_source,
        basis,
        language,
    )?)
}

/// Operations supplies the retained, exact snapshot basis when reading history;
/// no repository body or generation preparation is reconstructed here.
pub fn repository_explanation_basis(
    canonical: &CanonicalReadBasis,
    analysis: volicord_repository_intelligence::AnalysisSnapshotId,
    repository_source: volicord_context::SourceId,
    basis: Value,
    language: &str,
) -> Result<ExplanationBasis, String> {
    CanonicalExplanationRead::new(canonical).repository_basis(
        analysis,
        repository_source,
        basis,
        language,
    )
}

impl CanonicalExplanationRead<'_> {
    pub fn repository_basis(
        &self,
        analysis: volicord_repository_intelligence::AnalysisSnapshotId,
        repository_source: SourceId,
        basis: Value,
        language: &str,
    ) -> Result<ExplanationBasis, String> {
        if language.trim().is_empty()
            || language.len() > 128
            || language.chars().any(char::is_control)
        {
            return Err("a bounded nonempty requested language is required".into());
        }
        let mut evidence = vec![ExplanationEvidence {
            key: "repository_basis".into(),
            record_kind: "analysis_snapshot".into(),
            identity: analysis.to_string(),
            revision: 1,
            field: "repository_scope".into(),
            sources: vec![repository_source.to_string()],
            content: basis,
        }];
        for item in self
            .canonical
            .context_items
            .iter()
            .filter(|i| i.role == ContextItemRole::ProjectPurpose)
        {
            evidence.push(ExplanationEvidence {
                key: format!("project_purpose:{}", item.id),
                record_kind: "context_item".into(),
                identity: item.id.to_string(),
                revision: item.revision,
                field: "statement".into(),
                sources: item.source_basis.iter().map(ToString::to_string).collect(),
                content: json!(item.statement),
            });
        }
        Ok(finish_basis(
            self,
            ExplanationSubject::Repository(analysis),
            "repository_understanding",
            language,
            evidence,
        ))
    }
}

fn finish_basis(
    read: &CanonicalExplanationRead<'_>,
    subject: ExplanationSubject,
    question: &str,
    language: &str,
    evidence: Vec<ExplanationEvidence>,
) -> ExplanationBasis {
    let sources = evidence
        .iter()
        .flat_map(|e| e.sources.iter())
        .collect::<std::collections::BTreeSet<_>>();
    let source_status = sources.into_iter().map(|id| {
        let source = decode_hex_identity(id).ok().map(SourceId::from_bytes)
            .filter(|_| !id.bytes().any(|b| b.is_ascii_uppercase()))
            .and_then(|id| read.source(id));
        match source {
            None => json!({"identity":id,"availability":"Unavailable","freshness":"Unknown",
                "body":"historical_body_not_retained"}),
            Some(s) => json!({"identity":s.source.id.to_string(),"immutable":true,
                "recorded_at":s.source.recorded_at.as_unix_micros(),
                "snapshot":s.snapshot_basis,"availability":format!("{:?}",s.availability),
                "freshness":format!("{:?}",s.freshness),"actor":format!("{:?}",s.source.actor),
                "observer":format!("{:?}",s.source.observer),
                "observation":match &s.source.payload {
                    volicord_context::SourcePayload::CurrentHostUserTurn { host, session, .. } => {
                        let mut observation = json!({"kind":"current_host_user_turn","host":host,"session":session,"body":"policy_withheld"});
                        let origin = read.response_origin(s.source.id);
                        if origin == volicord_context::CurrentHostResponseOrigin::DelegatedTestOperator {
                            observation["response_origin"] = json!(origin.as_str());
                        }
                        observation
                    }
                    other => json!(format!("{other:?}")),
                },
                "body": if matches!(s.source.payload, volicord_context::SourcePayload::CurrentHostUserTurn { .. }) {
                    "policy_withheld"
                } else { "historical_body_not_retained" }}),
        }
    }).collect();
    let identities = evidence
        .iter()
        .map(|e| e.identity.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    let conflicts = read
        .conflicts(identities)
        .map(|r| json!({"from":r.from_identity,"relation":r.relation_kind,"to":r.to_identity}))
        .collect();
    ExplanationBasis {
        project_id: read.canonical.project.id.to_string(),
        subject,
        question: question.into(),
        requested_language: language.into(),
        evidence,
        source_status,
        conflicts,
    }
}

fn finish_plan(basis: ExplanationBasis) -> Result<ExplanationPlan, String> {
    let ExplanationBasis {
        project_id,
        subject,
        question,
        requested_language,
        mut evidence,
        source_status,
        conflicts,
    } = basis;
    // This changes only request transport. The complete canonical basis and the
    // retained identity/revision/field/Source metadata are never pruned.
    let mut paged = false;
    for item in &mut evidence {
        if ["history:", "course:", "change:", "change_scope:", "limits:"]
            .iter()
            .any(|prefix| item.key.starts_with(prefix))
        {
            let encoded = serde_json::to_vec(&item.content).map_err(|e| e.to_string())?;
            if encoded.len() > EXPLANATION_EVIDENCE_INLINE_BYTE_LIMIT {
                item.content = json!({"content_kind":"paged_canonical_evidence",
                    "byte_length":encoded.len(),"sha256":format!("sha256:{:x}",Sha256::digest(&encoded))});
                paged = true;
            }
        }
    }
    let questions = match subject {
        ExplanationSubject::WorkName(_) => "Author exactly one heading naming this Work from its original Goal. Describe the requested problem/action, never claim an implementation or successful outcome. No technical Source is needed for a request-grounded name.",
        ExplanationSubject::WorkSummary(_) => "Write the card synopsis a reader uses to choose among Works. Start with the problem or user-visible change. For a caller-facing command, name what the caller now gets or can do before describing implementation, environment or test results. Aim for two short sentences: what changed or was learned, then what still matters or needs action. Keep commits, test counts, methods, environment and secondary limits in Work detail. Keep the material qualification even when space is tight. Review the synopsis in isolation before compose; do not repeat status badges or turn it into a check ledger. Bind every required field key even when a qualification is expressed briefly. With no result, describe supported progress without inventing one. Preserve partial, failed, paused, abandoned and no-change outcomes, review and acceptance resets, result_limits and current next direction. Blank next_step has no older fallback. Verification is a reported fact; verification_coverage marks later change even with a blank report. Claims beyond canonical reports need permitted Source citations. Do not extract article prose; the synopsis has independent admission and lifetime.",
        ExplanationSubject::Work(_) => "Explain the problem, mechanism and timing with a usable command, rule or test proof. Verify shown commands on exact displayed input before first publication in each language; preserve prefixes, lines and fields. Mark incomplete examples. Verify each field meaning in both languages against its producer or contract. Distinguish operation state, artifact ID and later failures. Link related Decisions as [title](decision:32-lowercase-hex-id). Group selectors and authority; label tests and handoffs. Attribute delegated_test_operator to the operator and campaign; otherwise say recorded response. Keep Learning choices as Candidate context. Read work_explanation action=verification or work verification --work ID. Separate Verification from Limits; preserve passes, hashes and not_comparable reasons.",
        ExplanationSubject::Repository(_) => "Explain what the repository enables and connect its purpose to actual use, cooperating responsibilities, representative operations and supported reasons, independently of Work. Let reader questions set the order and detail. Include a concise same-language Synopsis for Overview. An explicit Purpose unit can serve as the introduction when it states what the repository enables. Keep canonical Project Purpose separate. repository_basis supports scope, identity and limitations; technical meaning needs actual retrieved Source evidence. Inventory/structural coverage is not complete semantic understanding.",
        ExplanationSubject::Decision(_) => "Open the synopsis with the recorded question when available. Explain context and stakes before comparing actual alternatives and their expected consequences. Use section_heading and paired comparison_condition/comparison_result units where helpful. Explain the recorded recommendation and rationale, choice/delegation, user_rationale, scope, assumptions and revisit limits. Attribute a delegated_test_operator response to its campaign, separately from its reason. Otherwise say recorded choice. Separate later interpretation. Missing technical Source limits verification and leaves recorded reasons readable. Do not reconstruct questions, alternatives or reasons, or infer implementation and performance from selection.",
    };
    let question_grounding = question_grounding(subject, &evidence);
    let mut plan = ExplanationPlan { project_id, subject,
        question, requested_language, evidence, source_status, conflicts,
        instructions:format!("{questions} Units need exact evidence_keys per question_grounding; citations supplement keys. Both comparison fragments need grounding. Separate code fences and header/separator pipe tables with blank lines; literal content stays escaped, grounded and non-executable. Label illustrative values versus observed output in a nearby grounded unit. Keep one claim family per unit and inspect its complete cited branch. Observation/comparison/flow_step/reading_point need citations. All units share validation/lifecycle. Reports, state, execution, review and acceptance differ; prior checks cannot cover later changes. Use requested language, format {EXPLANATION_VERSION}, exact fingerprint and self-reported generator (unknown model null). Compose derives Source/claim UTF-8 coordinates/hashes. Host authority is external: missing data means neither denial nor consent. Preserve uncertainty; admission is not semantic approval. Return paragraphs question/text/evidence_keys/citations."), question_grounding, retention_budget:ExplanationRetentionBudget { response_byte_limit:EXPLANATION_BYTE_LIMIT,
            retained_byte_limit:EXPLANATION_RETAINED_BYTE_LIMIT, metadata_byte_reserve:0, response_byte_capacity:0 }, fingerprint:String::new() };
    if matches!(subject, ExplanationSubject::Repository(_)) {
        plan.instructions = format!("{questions} Every unit needs exact prepared evidence_keys. Use heading/synopsis/section_heading/purpose/observation/narrative/reading_point/limits in reader order. In purpose_and_journey review, cite the exact Synopsis or Purpose unit the Overview will use. Every non-limits unit, including editorial headings, needs retrieved current_code citations; scope-only limits may cite repository_basis. Quiet heading actions in the reader do not waive admission or lifecycle. Preserve uncertainty and distinguish recorded Project Purpose from inference. Use the requested language and self-reported host/session/agent/model; unknown model stays null. Return the current ExplanationRealization format version {EXPLANATION_VERSION}, exact plan fingerprint/language and paragraphs. Product compose derives Source/claim UTF-8 coordinates and hashes from selected ranges; valid bindings are not entailment or semantic approval. No background dispatch or consent is created. Use blank lines around fenced examples and pipe tables; keep them grounded and distinguish illustrations from observed results. {REPOSITORY_AUTHORING}");
    }
    if matches!(
        subject,
        ExplanationSubject::WorkName(_) | ExplanationSubject::WorkSummary(_)
    ) {
        plan.instructions = format!("{questions} Use the requested language, exact current fingerprint and format {EXPLANATION_VERSION}, and self-reported host/session/agent/model (unknown model null). Every unit needs the exact prepared evidence keys required above. Source/claim coordinates and hashes are bound by explicit compose from permitted selections. Never extract, relabel or rebind an earlier article or other publication. Record only this scope; sibling publications have separate provenance and validity. Structural admission establishes no semantic approval, verification or acceptance. Host authority is external; preparation grants no transmission or background permission. Ordinary reads never generate.");
    }
    if matches!(subject, ExplanationSubject::WorkSummary(_)) {
        plan.instructions.push_str(&format!(" First and revised synopses must fit {WORK_SUMMARY_CHARACTER_LIMIT} Unicode characters and {WORK_SUMMARY_BYTE_LIMIT} UTF-8 bytes. Preserve qualifications. Verification counts reports; attribute test counts to original evidence, never total or deduplicate them from prose."));
    }
    if matches!(subject, ExplanationSubject::Repository(_)) {
        plan.instructions.push_str(" State repository comparison observations as of their actual recorded time/revision and scope. The reader supplies the latest local comparison separately. Describe the inspected basis and limitations without claiming present equality or verified semantic impact.");
    }
    if matches!(
        subject,
        ExplanationSubject::Work(_) | ExplanationSubject::Decision(_)
    ) {
        plan.instructions.push(' ');
        plan.instructions.push_str(ARTICLE_AUTHORING);
    }
    if matches!(subject, ExplanationSubject::Decision(_)) {
        plan.instructions.push(' ');
        plan.instructions.push_str(DECISION_RESPONSE_AUTHORING);
    }
    if matches!(
        subject,
        ExplanationSubject::Work(_) | ExplanationSubject::Repository(_)
    ) {
        plan.instructions.push(' ');
        plan.instructions.push_str(EFFECT_REVIEW);
    }
    if paged {
        plan.instructions.push_str(" Historical content_kind=paged_canonical_evidence is a reference, not missing evidence or a summary. Explicitly read each needed complete field with read_evidence/read-evidence using its exact evidence_key and this plan fingerprint. Join compact-JSON UTF-8 chunks by next_offset, verify byte_length and sha256, and parse the complete JSON before interpreting it. Preserve material earlier failures, limits and changes; no hidden truncation, lifetime renewal or generation occurs on these reads.");
    }
    if matches!(
        subject,
        ExplanationSubject::Work(_) | ExplanationSubject::Repository(_)
    ) {
        plan.instructions.push_str(DIAGRAM_AUTHORING);
    }
    plan.retention_budget = explanation_retention_budget(&plan)?;
    // Admission includes the final fingerprint, even though the hash preimage
    // itself has an empty fingerprint. A plan exactly at the limit stays valid.
    let mut bytes = serde_json::to_vec(&plan).map_err(|e| e.to_string())?;
    let fingerprint_bytes = "sha256:".len() + 64;
    if bytes.len() + fingerprint_bytes > EXPLANATION_PLAN_BYTE_LIMIT
        && plan.instructions.ends_with(DIAGRAM_AUTHORING)
    {
        // Full evidence, grounding and budgets stay identical. This basis had
        // no admissible publication with ordinary guidance, so no supported
        // historical preparation is rebound or decoded through a second path.
        plan.instructions
            .truncate(plan.instructions.len() - DIAGRAM_AUTHORING.len());
        plan.instructions.push_str(CONCISE_DIAGRAM_AUTHORING);
        plan.instructions = plan
            .instructions
            .replace(EFFECT_REVIEW, CONCISE_EFFECT_REVIEW);
        bytes = serde_json::to_vec(&plan).map_err(|e| e.to_string())?;
    }
    let size = bytes.len() + fingerprint_bytes;
    if size > EXPLANATION_PLAN_BYTE_LIMIT {
        return Err(format!("explanation preparation JSON is {size} bytes; limit {EXPLANATION_PLAN_BYTE_LIMIT}; evidence cannot be represented without truncation; seek Product support for this evidence shape before generation"));
    }
    plan.fingerprint = format!("sha256:{:x}", Sha256::digest(bytes));
    Ok(plan)
}

fn question_grounding(
    subject: ExplanationSubject,
    evidence: &[ExplanationEvidence],
) -> Vec<ExplanationQuestionGrounding> {
    use ExplanationQuestion::*;
    match subject {
        ExplanationSubject::WorkName(_) => {
            return vec![ExplanationQuestionGrounding {
                question: Heading,
                required_any_evidence_keys: vec!["goal".into()],
            }]
        }
        ExplanationSubject::WorkSummary(_) => {
            return vec![ExplanationQuestionGrounding {
                question: Synopsis,
                required_any_evidence_keys: vec![if evidence.iter().any(|e| e.key == "result") {
                    "result"
                } else {
                    "goal"
                }
                .into()],
            }]
        }
        _ => (),
    }
    let present_or_goal = |key: &str| {
        if evidence.iter().any(|e| e.key == key) {
            key.to_owned()
        } else {
            "goal".into()
        }
    };
    let change_keys = || {
        std::iter::once(present_or_goal("result"))
            .chain(
                evidence
                    .iter()
                    .filter(|e| e.key.starts_with("change:"))
                    .map(|e| e.key.clone()),
            )
            .collect()
    };
    let rules = match subject {
        ExplanationSubject::Work(_) => vec![
            (Purpose, vec!["goal".into()]),
            (ReportedChange, change_keys()),
            (ExpectedEffect, change_keys()),
            (Verification, vec![present_or_goal("verification")]),
            (NextStep, vec!["next_step".into()]),
        ],
        ExplanationSubject::Repository(_) => vec![
            (Purpose, vec!["repository_basis".into()]),
            (Observation, vec!["repository_basis".into()]),
            (ReadingPoint, vec!["repository_basis".into()]),
            (FlowStep, vec!["repository_basis".into()]),
        ],
        ExplanationSubject::Decision(_) => vec![
            (UserRationale, vec!["user_rationale".into()]),
            (Recommendation, vec!["recommendation".into()]),
            (Consequences, vec!["consequences".into()]),
            (Applicability, vec!["applicability".into()]),
        ],
        ExplanationSubject::WorkName(_) | ExplanationSubject::WorkSummary(_) => Vec::new(),
    };
    rules
        .into_iter()
        .chain([
            (Limits, Vec::new()),
            (Heading, Vec::new()),
            (Synopsis, Vec::new()),
            (SectionHeading, Vec::new()),
            (Narrative, Vec::new()),
            (ComparisonCondition, Vec::new()),
            (ComparisonResult, Vec::new()),
        ])
        .chain(
            matches!(subject, ExplanationSubject::Work(_))
                .then_some([
                    (Observation, Vec::new()),
                    (Comparison, Vec::new()),
                    (ReadingPoint, Vec::new()),
                    (FlowStep, Vec::new()),
                ])
                .into_iter()
                .flatten(),
        )
        .map(
            |(question, required_any_evidence_keys)| ExplanationQuestionGrounding {
                question,
                required_any_evidence_keys,
            },
        )
        .collect()
}

pub fn validate_explanation(
    plan: &ExplanationPlan,
    response: &ExplanationRealization,
) -> Result<(), String> {
    if response.format_kind != EXPLANATION_KIND || response.format_version != EXPLANATION_VERSION {
        return Err("unsupported explanation format; regenerate from current preparation".into());
    }
    if response.plan_fingerprint != plan.fingerprint || response.language != plan.requested_language
    {
        return Err("stale preparation or language mismatch; prepare again".into());
    }
    if matches!(plan.subject, ExplanationSubject::WorkSummary(_)) {
        for unit in &response.paragraphs {
            let characters = unit.text.chars().count();
            let bytes = unit.text.len();
            if characters > WORK_SUMMARY_CHARACTER_LIMIT || bytes > WORK_SUMMARY_BYTE_LIMIT {
                return Err(format!("Work synopsis has {characters} characters and {bytes} UTF-8 bytes; limit {WORK_SUMMARY_CHARACTER_LIMIT} characters and {WORK_SUMMARY_BYTE_LIMIT} bytes. Keep the supported change and material next action; move detailed verification to the article."));
            }
        }
    }
    let response_bytes = serde_json::to_vec(response)
        .map_err(|e| e.to_string())?
        .len();
    if response_bytes > EXPLANATION_BYTE_LIMIT {
        return Err(format!("explanation compact realization JSON is {response_bytes} bytes; limit {EXPLANATION_BYTE_LIMIT}; preserve the complete explanation and grounding; seek Product support for this measured capacity limitation"));
    }
    let budget = explanation_retention_budget(plan)?;
    if plan.retention_budget != budget {
        return Err(
            "explanation retention budget does not match its evidence basis; prepare again".into(),
        );
    }
    if response_bytes > budget.response_byte_capacity {
        return Err(format!("explanation compact realization JSON is {response_bytes} bytes; prepared response capacity {}; retained limit {}; preserve grounding and seek Product support for this evidence shape", budget.response_byte_capacity, budget.retained_byte_limit));
    }
    // Use the same requirements for producer visibility and consumer admission.
    let grounding = question_grounding(plan.subject, &plan.evidence);
    if plan.question_grounding != grounding {
        return Err("question grounding does not match prepared evidence; prepare again".into());
    }
    validate_explanation_content(
        plan.subject,
        &plan.requested_language,
        &plan.evidence,
        &grounding,
        response,
    )?;
    crate::diagram::validate_sequence_returns(response)
}

/// Revalidate an already admitted publication against its exact current canonical
/// dependencies. The stored preparation hash is original provenance, not a claim
/// that today's instructions/budget generated it. This cannot admit new writes.
pub fn validate_retained_explanation(
    basis: &ExplanationBasis,
    retained: &RetainedExplanation,
) -> Result<(), String> {
    let mut expected = retain_basis(
        basis.clone(),
        retained.realization.clone(),
        retained.generated_at_unix_micros,
    );
    expected.publication_id = retained.publication_id.clone();
    if *retained != expected {
        return Err("publication canonical grounding or admission metadata changed".into());
    }
    let grounding = question_grounding(basis.subject, &basis.evidence);
    validate_explanation_content(
        basis.subject,
        &basis.requested_language,
        &basis.evidence,
        &grounding,
        &retained.realization,
    )
}

fn validate_explanation_content(
    subject: ExplanationSubject,
    requested_language: &str,
    evidence: &[ExplanationEvidence],
    grounding: &[ExplanationQuestionGrounding],
    response: &ExplanationRealization,
) -> Result<(), String> {
    if response.format_kind != EXPLANATION_KIND || response.format_version != EXPLANATION_VERSION {
        return Err("unsupported explanation format".into());
    }
    if response.language != requested_language {
        return Err("explanation language mismatch".into());
    }
    if !response
        .plan_fingerprint
        .strip_prefix("sha256:")
        .is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Err("invalid original preparation fingerprint".into());
    }
    if response.generator.host.trim().is_empty() || response.generator.session.trim().is_empty() {
        return Err("active host and session provenance are required".into());
    }
    if response.paragraphs.is_empty() || response.paragraphs.len() > 32 {
        return Err("a reader document requires 1..32 grounded units".into());
    }
    crate::article_sections(response.generated_units().map(|p| p.question))?;
    crate::validate_diagrams(subject, response)?;
    if response.generated_texts().any(|s| s.contains('\0')) {
        return Err("generated content contains NUL".into());
    }
    if matches!(
        subject,
        ExplanationSubject::WorkName(_) | ExplanationSubject::WorkSummary(_)
    ) && response.paragraphs.len() != 1
    {
        return Err("Work name/summary requires exactly one authored unit".into());
    }
    if matches!(subject, ExplanationSubject::WorkName(_)) && response.citations().next().is_some() {
        return Err(
            "Work name describes the Goal; technical claims belong in summary/article".into(),
        );
    }
    if matches!(subject, ExplanationSubject::WorkName(_))
        && !response.paragraphs[0]
            .evidence_keys
            .iter()
            .any(|key| key == "goal")
    {
        return Err("Work name is missing the required prepared evidence key: goal".into());
    }
    if matches!(subject, ExplanationSubject::WorkSummary(_)) {
        let keys = &response.paragraphs[0].evidence_keys;
        let missing: BTreeSet<_> = evidence
            .iter()
            .map(|e| e.key.as_str())
            .chain(std::iter::once("goal"))
            .filter(|required| !keys.iter().any(|selected| selected == required))
            .collect();
        if !missing.is_empty() {
            return Err(format!(
                "Work summary is missing required prepared evidence keys: {}",
                missing.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
    }
    if response
        .paragraphs
        .iter()
        .any(|p| !grounding.iter().any(|r| r.question == p.question))
    {
        return Err("answer question does not belong to prepared subject".into());
    }
    for role in [ExplanationQuestion::Heading, ExplanationQuestion::Synopsis] {
        if response
            .generated_units()
            .filter(|p| p.question == role)
            .count()
            > 1
        {
            return Err("heading and synopsis must each be a single authored unit".into());
        }
    }
    for (index, p) in response.generated_units().enumerate() {
        // A comparison is a pair of individually grounded fragments, not a
        // nested untracked string or a table reconstructed by the renderer.
        if (p.question == ExplanationQuestion::ComparisonCondition
            && response.paragraphs.get(index + 1).map(|p| p.question)
                != Some(ExplanationQuestion::ComparisonResult))
            || (p.question == ExplanationQuestion::ComparisonResult
                && index
                    .checked_sub(1)
                    .and_then(|i| response.paragraphs.get(i))
                    .map(|p| p.question)
                    != Some(ExplanationQuestion::ComparisonCondition))
        {
            return Err(
                "comparison requires adjacent condition/result units with independent grounding"
                    .into(),
            );
        }
        if p.citations.len() > 32 {
            return Err("a reader unit supports at most 32 citations".into());
        }
        let limit = match p.question {
            ExplanationQuestion::Heading | ExplanationQuestion::SectionHeading => 240,
            ExplanationQuestion::Synopsis => 2_000,
            _ => EXPLANATION_PARAGRAPH_CHARACTER_LIMIT,
        };
        if (limit != EXPLANATION_PARAGRAPH_CHARACTER_LIMIT && p.text.chars().count() > limit)
            || p.text.contains('\0')
        {
            return Err(format!("reader unit {:?} exceeds {limit} characters or contains NUL; author a bounded unit without clipping grounding", p.question));
        }
        if matches!(
            p.question,
            ExplanationQuestion::Observation
                | ExplanationQuestion::Comparison
                | ExplanationQuestion::ReadingPoint
                | ExplanationQuestion::FlowStep
        ) && p.citations.is_empty()
        {
            return Err(
                "observations, comparisons and reading points require exact Source citations"
                    .into(),
            );
        }
        if matches!(subject, ExplanationSubject::Repository(_))
            && p.question != ExplanationQuestion::Limits
            && p.citations.is_empty()
        {
            return Err("repository reader units require exact Source citations".into());
        }
        for citation in &p.citations {
            let claim = p
                .text
                .get(citation.claim_start_byte..citation.claim_end_byte)
                .filter(|s| !s.trim().is_empty())
                .ok_or("invalid citation claim range")?;
            if explanation_text_hash(claim) != citation.claim_sha256
                || citation.start_byte >= citation.end_byte
                || citation.source_revision == 0
                || citation.start_line == 0
                || citation.end_line < citation.start_line
            {
                return Err("invalid citation claim binding or Source range".into());
            }
            if matches!(subject, ExplanationSubject::Decision(_)) {
                return Err("Work Source citations require a Work subject".into());
            }
        }
        if p.text.chars().count() > EXPLANATION_PARAGRAPH_CHARACTER_LIMIT {
            return Err(format!("explanation paragraph exceeds {EXPLANATION_PARAGRAPH_CHARACTER_LIMIT} characters; split the prose while preserving question and grounding"));
        }
        if p.text.trim().is_empty()
            || p.evidence_keys.is_empty()
            || p.evidence_keys
                .iter()
                .any(|key| !evidence.iter().any(|e| &e.key == key))
        {
            return Err(
                "each answer requires nonempty text and exact prepared evidence keys".into(),
            );
        }
        let rule = grounding
            .iter()
            .find(|r| r.question == p.question)
            .ok_or("answer question does not belong to prepared subject")?;
        if !rule.required_any_evidence_keys.is_empty()
            && !p
                .evidence_keys
                .iter()
                .any(|key| rule.required_any_evidence_keys.contains(key))
        {
            return Err(format!(
                "answer {:?} must reference one of {}",
                p.question,
                rule.required_any_evidence_keys.join(", ")
            ));
        }
    }
    Ok(())
}

/// One retained representation for preparation budgeting, recording and freshness.
/// Original evidence bodies and Source observations stay canonical; all retained
/// grounding fields remain intact.
pub fn retain_explanation(
    plan: &ExplanationPlan,
    realization: ExplanationRealization,
    generated_at_unix_micros: i64,
) -> RetainedExplanation {
    retain_basis(
        ExplanationBasis::from(plan),
        realization,
        generated_at_unix_micros,
    )
}

fn retain_basis(
    basis: ExplanationBasis,
    realization: ExplanationRealization,
    generated_at_unix_micros: i64,
) -> RetainedExplanation {
    let mut evidence = basis.evidence;
    for e in &mut evidence {
        if e.record_kind != "analysis_snapshot" {
            e.content = Value::Null;
        }
    }
    let mut source_status = basis.source_status;
    for status in &mut source_status {
        if let Some(object) = status.as_object_mut() {
            object.remove("observation");
        }
    }
    RetainedExplanation {
        publication_id: None,
        realization,
        project_id: basis.project_id,
        subject: basis.subject,
        question: basis.question,
        evidence,
        source_status,
        conflicts: basis.conflicts,
        generated_at_unix_micros,
        generator_identity_status: GENERATOR_IDENTITY_STATUS.into(),
        semantic_approval_status: "not_established".into(),
    }
}

fn explanation_retention_budget(
    plan: &ExplanationPlan,
) -> Result<ExplanationRetentionBudget, String> {
    let placeholder = ExplanationRealization {
        diagrams: Vec::new(),
        format_kind: String::new(),
        format_version: EXPLANATION_VERSION,
        plan_fingerprint: String::new(),
        language: String::new(),
        generator: ExplanationGenerator {
            host: String::new(),
            session: String::new(),
            agent: None,
            model: None,
        },
        paragraphs: Vec::new(),
    };
    let response_bytes = serde_json::to_vec(&placeholder)
        .map_err(|e| e.to_string())?
        .len();
    let retained = retain_explanation(plan, placeholder, i64::MIN);
    let metadata_byte_reserve = serde_json::to_vec(&retained)
        .map_err(|e| e.to_string())?
        .len()
        - response_bytes;
    let required = metadata_byte_reserve + EXPLANATION_MIN_RESPONSE_BYTE_CAPACITY;
    if required > EXPLANATION_RETAINED_BYTE_LIMIT {
        return Err(format!("explanation retained envelope needs {required} bytes ({metadata_byte_reserve} metadata plus {EXPLANATION_MIN_RESPONSE_BYTE_CAPACITY} guaranteed response); limit {EXPLANATION_RETAINED_BYTE_LIMIT}; this evidence shape cannot support generation; seek Product support, do not drop grounding or repeatedly shorten the answer"));
    }
    Ok(ExplanationRetentionBudget {
        response_byte_limit: EXPLANATION_BYTE_LIMIT,
        retained_byte_limit: EXPLANATION_RETAINED_BYTE_LIMIT,
        metadata_byte_reserve,
        response_byte_capacity: EXPLANATION_BYTE_LIMIT
            .min(EXPLANATION_RETAINED_BYTE_LIMIT - metadata_byte_reserve),
    })
}

pub fn encode_retained_explanation(retained: &RetainedExplanation) -> Result<String, String> {
    let content = serde_json::to_string(retained).map_err(|e| e.to_string())?;
    if content.len() > EXPLANATION_RETAINED_BYTE_LIMIT {
        return Err(format!("explanation retained envelope is {} bytes; limit {EXPLANATION_RETAINED_BYTE_LIMIT}; no recording was published; prepare again or seek Product support for this evidence shape",content.len()));
    }
    Ok(content)
}

#[cfg(test)]
mod retained_read_tests {
    use super::*;

    fn basis(subject: ExplanationSubject) -> ExplanationBasis {
        ExplanationBasis {
            project_id: "01".repeat(16),
            subject,
            question: "authored_resource_control".into(),
            requested_language: "ko".into(),
            evidence: vec![ExplanationEvidence {
                key: "goal".into(),
                record_kind: "context_item".into(),
                identity: "02".repeat(16),
                revision: 1,
                field: "statement".into(),
                sources: vec![],
                content: json!("원래 요청을 보존합니다."),
            }],
            source_status: vec![],
            conflicts: vec![],
        }
    }

    fn response(plan: &ExplanationPlan) -> ExplanationRealization {
        ExplanationRealization {
            diagrams: vec![],
            format_kind: EXPLANATION_KIND.into(),
            format_version: EXPLANATION_VERSION,
            plan_fingerprint: plan.fingerprint.clone(),
            language: "ko".into(),
            generator: ExplanationGenerator {
                host: "authored-control".into(),
                session: "resource-policy-control".into(),
                agent: None,
                model: None,
            },
            paragraphs: vec![ExplanationParagraph {
                question: if matches!(plan.subject, ExplanationSubject::WorkSummary(_)) {
                    ExplanationQuestion::Synopsis
                } else {
                    ExplanationQuestion::Heading
                },
                text: "원래 요청을 보존합니다.".into(),
                evidence_keys: vec!["goal".into()],
                citations: vec![],
            }],
        }
    }

    #[test]
    fn historical_preparation_is_provenance_but_new_admission_requires_current_plan(
    ) -> Result<(), String> {
        let id = ContextItemId::from_bytes([2; 16]);
        for subject in [
            ExplanationSubject::Work(id),
            ExplanationSubject::WorkName(id),
            ExplanationSubject::WorkSummary(id),
        ] {
            let basis = basis(subject);
            let current = finish_plan(basis.clone())?;
            let mut earlier = current.clone();
            earlier.instructions = "Earlier host editorial instructions".into();
            // Authored earlier policy, not an old-policy production decoder.
            earlier.retention_budget.response_byte_limit = 53_248;
            earlier.retention_budget.retained_byte_limit = 163_840;
            earlier.retention_budget.response_byte_capacity = 53_248;
            earlier.fingerprint.clear();
            earlier.fingerprint =
                explanation_text_hash(&serde_json::to_string(&earlier).map_err(|e| e.to_string())?);
            let output = response(&earlier);
            let retained = retain_explanation(&earlier, output.clone(), 42);
            validate_retained_explanation(&basis, &retained)?;
            assert_eq!(retained.realization.plan_fingerprint, earlier.fingerprint);
            assert!(validate_explanation(&current, &output).is_err());
            validate_explanation(&current, &response(&current))?;
        }
        Ok(())
    }

    #[test]
    fn synopsis_limits_apply_to_both_first_and_revised_admission() -> Result<(), String> {
        let id = ContextItemId::from_bytes([2; 16]);
        let basis = basis(ExplanationSubject::WorkSummary(id));
        let plan = finish_plan(basis.clone())?;
        let mut synopsis = response(&plan);
        synopsis.paragraphs[0].text = "a".repeat(WORK_SUMMARY_CHARACTER_LIMIT);
        validate_explanation(&plan, &synopsis)?;
        synopsis.paragraphs[0].text.push('a');
        assert!(validate_explanation(&plan, &synopsis)
            .is_err_and(|error| error.contains("Work synopsis")));
        synopsis.paragraphs[0].text = "한".repeat(WORK_SUMMARY_BYTE_LIMIT / 3 + 1);
        assert!(validate_explanation(&plan, &synopsis)
            .is_err_and(|error| error.contains("Work synopsis")));
        let retained = retain_explanation(&plan, synopsis, 42);
        validate_retained_explanation(&basis, &retained)?;
        assert!(retained.realization.paragraphs[0].text.len() > WORK_SUMMARY_BYTE_LIMIT);
        Ok(())
    }

    #[test]
    fn historical_reading_still_rejects_changed_grounding_identity_and_malformed_content(
    ) -> Result<(), String> {
        let basis = basis(ExplanationSubject::WorkName(ContextItemId::from_bytes(
            [2; 16],
        )));
        let plan = finish_plan(basis.clone())?;
        let retained = retain_explanation(&plan, response(&plan), 42);
        for change in [
            "project", "subject", "question", "language", "revision", "field", "source", "status",
            "conflict",
        ] {
            let mut changed = basis.clone();
            match change {
                "project" => changed.project_id = "03".repeat(16),
                "subject" => {
                    changed.subject = ExplanationSubject::Work(ContextItemId::from_bytes([2; 16]))
                }
                "question" => changed.question = "another_question".into(),
                "language" => changed.requested_language = "en".into(),
                "revision" => changed.evidence[0].revision += 1,
                "field" => changed.evidence[0].field = "another_field".into(),
                "source" => changed.evidence[0].sources.push("03".repeat(16)),
                "status" => changed
                    .source_status
                    .push(json!({"availability":"Unavailable"})),
                "conflict" => changed.conflicts.push(json!({"relation":"contradicts"})),
                _ => return Err("unknown control".into()),
            }
            assert!(
                validate_retained_explanation(&changed, &retained).is_err(),
                "{change}"
            );
        }
        for change in [
            "hash", "format", "host", "text", "key", "role", "language", "approval",
        ] {
            let mut corrupt = retained.clone();
            match change {
                "hash" => corrupt.realization.plan_fingerprint = "invalid".into(),
                "format" => corrupt.realization.format_version -= 1,
                "host" => corrupt.realization.generator.host.clear(),
                "text" => corrupt.realization.paragraphs[0].text.push('\0'),
                "key" => corrupt.realization.paragraphs[0].evidence_keys = vec!["foreign".into()],
                "role" => {
                    corrupt.realization.paragraphs[0].question = ExplanationQuestion::Observation
                }
                "language" => corrupt.realization.language = "en".into(),
                "approval" => corrupt.semantic_approval_status = "invented".into(),
                _ => return Err("unknown control".into()),
            }
            assert!(
                validate_retained_explanation(&basis, &corrupt).is_err(),
                "{change}"
            );
        }
        Ok(())
    }

    #[test]
    fn retained_basis_does_not_apply_producer_preparation_or_metadata_reservations(
    ) -> Result<(), String> {
        let mut basis = basis(ExplanationSubject::WorkName(ContextItemId::from_bytes(
            [2; 16],
        )));
        let plan = finish_plan(basis.clone())?;
        // Authored resource control: a complete bounded retained envelope still
        // reads even when today's instructions cannot fit its generation plan.
        basis.source_status = vec![json!({"actor":"a".repeat(133_000)})];
        let retained = retain_basis(basis.clone(), response(&plan), 42);
        assert!(encode_retained_explanation(&retained)?.len() < 164_864);
        let error = finish_plan(basis.clone())
            .err()
            .ok_or("oversize preparation admitted")?;
        assert!(error.contains("preparation JSON"), "{error}");
        validate_retained_explanation(&basis, &retained)
    }
}
