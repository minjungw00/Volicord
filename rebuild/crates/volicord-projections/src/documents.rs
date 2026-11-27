use crate::{
    build_project_understanding, BriefDecision, BriefDecisionState, CapabilityGap,
    CheckpointTimelineEntry, ProjectProjection, ProjectionIssue, UnderstandingBound,
    UnderstandingWork, UnderstandingWorkState,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error as StdError;
use std::fmt;
use volicord_context::{
    ContextItemRole, DecisionChoice, DecisionId, ProjectId, SourceFreshness, SourceId,
    TimestampMicros, UserAcceptanceState, UserReviewState, VerificationState, WorkState,
};
use volicord_repository_intelligence::{
    AnalysisSnapshotId, Capability, CapabilityReport, CapabilityState, Language,
    RepositorySnapshotId,
};

const RENDERED_BODY_CLAIM_LIMIT: usize = 12;
const CHECKPOINT_SEMANTIC_CLAIM_COUNT: usize = 6;
const RENDERED_METADATA_ITEM_LIMIT: usize = 8;
const NARRATIVE_SOURCE_LIST_ITEM_LIMIT: usize = 8;
const NARRATIVE_SOURCE_LIST_ITEM_BYTE_LIMIT: usize = 256;
pub const RENDERED_DOCUMENT_FIELD_BYTE_LIMIT: usize = 4_096;
/// Leaves deterministic headroom for a host to realize a source claim while
/// remaining inside the public 4,096-byte realized-field contract.
pub const NARRATIVE_PLAN_SOURCE_TEXT_BYTE_LIMIT: usize = 3_072;
pub const NARRATIVE_PLAN_PROTECTED_TERM_LIMIT: usize = 8;
pub const NARRATIVE_PLAN_PROTECTED_TERM_BYTE_LIMIT: usize = 256;
pub const RENDERED_MARKDOWN_BYTE_LIMIT: usize = 3 * 1_024 * 1_024;
pub const RENDERED_HTML_BYTE_LIMIT: usize = 8 * 1_024 * 1_024;

pub const GENERATED_DOCUMENT_FORMAT_KIND: &str = "volicord.generated_document";
pub const GENERATED_DOCUMENT_METADATA_VERSION: u32 = 11;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum DocumentKind {
    ProjectArchitectureGuide,
    DecisionReport,
    ImplementationPlan,
    HandoffResume,
}

impl DocumentKind {
    pub const ALL: [Self; 4] = [
        Self::ProjectArchitectureGuide,
        Self::DecisionReport,
        Self::ImplementationPlan,
        Self::HandoffResume,
    ];

    pub const fn slug(self) -> &'static str {
        match self {
            Self::ProjectArchitectureGuide => "project-architecture-guide",
            Self::DecisionReport => "decision-report",
            Self::ImplementationPlan => "implementation-plan",
            Self::HandoffResume => "handoff-resume",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FixedLocale {
    English,
    Korean,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratorIdentity {
    pub generator: String,
    pub agent: Option<String>,
    pub model: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum OutputFormat {
    Markdown,
    Html,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestedDestination {
    pub document_kind: DocumentKind,
    pub output_format: OutputFormat,
    pub path: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentRequest {
    /// Arbitrary user-provided generated-content language instruction. It is
    /// recorded exactly and never checked against a natural-language allowlist.
    pub requested_language: String,
    pub fixed_locale: FixedLocale,
    pub generated_at: TimestampMicros,
    pub generator: GeneratorIdentity,
    pub requested_destinations: Vec<RequestedDestination>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ClaimClass {
    CanonicalContext,
    RepositoryObservation,
    StructuralFact,
    SemanticResult,
    DeterministicDerived,
    AgentInterpretation,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratedDocumentClaim {
    pub identity: String,
    pub class: ClaimClass,
    pub text: String,
    pub source_basis: Vec<SourceId>,
    pub decision_basis: Vec<DecisionId>,
    pub analysis_basis: Vec<AnalysisSnapshotId>,
    pub explicit_inference: bool,
    /// Historical ambiguity that was part of the displayed Question basis but
    /// is no longer a current uncertainty after a current Decision terminally
    /// resolved the choice.
    pub historical_uncertainty: Vec<String>,
    pub uncertainty: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentSectionRole {
    Reading,
    Evidence,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentSection {
    pub role: DocumentSectionRole,
    pub key: String,
    pub title: String,
    pub claims: Vec<GeneratedDocumentClaim>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentBody {
    pub title: String,
    pub sections: Vec<DocumentSection>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentSourceBasis {
    pub source_id: SourceId,
    pub freshness: SourceFreshness,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentDecisionBasis {
    pub decision_id: DecisionId,
    pub revision: u64,
    pub state: BriefDecisionState,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentMetadata {
    pub format_kind: String,
    pub format_version: u32,
    pub document_kind: DocumentKind,
    pub project_id: ProjectId,
    pub canonical_revision: u64,
    pub canonical_read_fingerprint: String,
    pub generated_at: TimestampMicros,
    pub generator: GeneratorIdentity,
    pub requested_language: String,
    /// Conservative normalized syntax metadata for the HTML `lang`
    /// attribute. This never replaces the generated-content language request.
    pub html_language_tag: String,
    pub fixed_locale: FixedLocale,
    pub narrative_realization: NarrativeRealizationState,
    pub explanations: Vec<crate::ExplanationProvenance>,
    pub repository_snapshots: Vec<RepositorySnapshotId>,
    pub analysis_snapshots: Vec<AnalysisSnapshotId>,
    pub included_decisions: Vec<DocumentDecisionBasis>,
    pub used_sources: Vec<DocumentSourceBasis>,
    pub capability_coverage: Vec<CapabilityReport>,
    pub capability_gaps: Vec<CapabilityGap>,
    pub omissions: Vec<ProjectionIssue>,
    pub requested_destination_basis: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NarrativeRealizationState {
    FixedLocale,
    Unavailable {
        reason: String,
    },
    HostRealized {
        plan_fingerprint: String,
        body_fingerprint: String,
        requested_language: String,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NarrativeSourceTextOmission {
    pub exact_source_utf8_bytes: usize,
    pub exact_source_character_count: usize,
    pub source_sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NarrativePlanClaim {
    pub identity: String,
    pub source_text: String,
    pub source_text_omission: Option<NarrativeSourceTextOmission>,
    pub protected_terms: Vec<String>,
    pub omitted_protected_term_count: usize,
    pub class: ClaimClass,
    pub source_basis: Vec<SourceId>,
    pub decision_basis: Vec<DecisionId>,
    pub analysis_basis: Vec<AnalysisSnapshotId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NarrativePlanSection {
    pub key: String,
    pub source_title: String,
    pub claims: Vec<NarrativePlanClaim>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NarrativePlan {
    pub document_kind: DocumentKind,
    pub requested_language: String,
    pub plan_fingerprint: String,
    pub source_title: String,
    pub sections: Vec<NarrativePlanSection>,
    pub generator: GeneratorIdentity,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RealizedNarrativeClaim {
    pub identity: String,
    pub text: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RealizedNarrativeSection {
    pub key: String,
    pub title: String,
    pub claims: Vec<RealizedNarrativeClaim>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NarrativeRealization {
    pub plan_fingerprint: String,
    /// Exact generated-content language instruction attested by the active
    /// host for this realized body, not merely syntax metadata.
    pub requested_language: String,
    /// Active-host attestation that title, every section title, and every
    /// claim body were reviewed as realized in `requested_language`.
    pub all_generated_prose_realized: bool,
    pub title: String,
    pub sections: Vec<RealizedNarrativeSection>,
    pub generator: GeneratorIdentity,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PublicationArtifact {
    pub format: OutputFormat,
    pub media_type: String,
    pub suggested_file_name: String,
    pub requested_destination: Option<String>,
    pub content: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratedDocument {
    pub metadata: DocumentMetadata,
    pub body: DocumentBody,
    pub markdown: PublicationArtifact,
    pub html: PublicationArtifact,
}

impl GeneratedDocument {
    /// Portable audit of the same bounded, admitted document. Publication
    /// authority remains with the caller of the existing export barrier.
    pub fn markdown_audit_json(&self) -> Result<Vec<u8>, DocumentError> {
        use serde_json::json;
        let metadata = &self.metadata;
        let narrative = match &metadata.narrative_realization {
            NarrativeRealizationState::FixedLocale => json!({"state": "fixed_locale"}),
            NarrativeRealizationState::Unavailable { reason } => {
                json!({"state": "unavailable", "reason": reason})
            }
            NarrativeRealizationState::HostRealized {
                plan_fingerprint,
                body_fingerprint,
                requested_language,
            } => json!({"state": "host_realized", "plan_fingerprint": plan_fingerprint,
                "body_fingerprint": body_fingerprint, "requested_language": requested_language}),
        };
        let sources: Vec<_> = metadata.used_sources.iter().map(|source| json!({
            "source_id": source.source_id.to_string(), "freshness": format!("{:?}", source.freshness),
        })).collect();
        let decisions: Vec<_> = metadata
            .included_decisions
            .iter()
            .map(|decision| {
                json!({
                    "decision_id": decision.decision_id.to_string(), "revision": decision.revision,
                    "state": format!("{:?}", decision.state),
                })
            })
            .collect();
        let omissions: Vec<_> = metadata
            .omissions
            .iter()
            .map(|issue| {
                json!({
                    "kind": format!("{:?}", issue.kind), "identity": issue.identity,
                    "affected_scope": issue.affected_scope, "reason": issue.reason,
                    "omitted_count": issue.omitted_count,
                })
            })
            .collect();
        let gaps: Vec<_> = metadata.capability_gaps.iter().map(|gap| json!({
            "analysis_snapshot": gap.analysis_snapshot, "repository_snapshot": gap.repository_snapshot,
            "capability": gap.capability, "language": gap.language, "state": gap.state,
            "freshness": gap.freshness, "area": gap.area, "reason": gap.reason,
            "affected_area_count": gap.affected_areas.len(), "usable_remainder": gap.usable_remainder,
            "user_visible_consequence": gap.user_visible_consequence,
        })).collect();
        let sections: Vec<_> = self.body.sections.iter().map(|section| {
            let claims: Vec<_> = section.claims.iter().map(|claim| json!({
                "identity": claim.identity, "class": format!("{:?}", claim.class), "text": claim.text,
                "source_basis": audit_identities(&claim.source_basis),
                "decision_basis": audit_identities(&claim.decision_basis),
                "analysis_basis": audit_identities(&claim.analysis_basis),
                "explicit_inference": claim.explicit_inference,
                "historical_uncertainty": claim.historical_uncertainty, "uncertainty": claim.uncertainty,
            })).collect();
            json!({"key": section.key, "title": section.title,
                "role": match section.role {
                    DocumentSectionRole::Reading => "reading",
                    DocumentSectionRole::Evidence => "evidence",
                },
                "claims": claims})
        }).collect();

        let audit = json!({
            "format_kind": "volicord.generated_document_audit",
            "format_version": 1,
            "document": {
                "file": format!("{}.md", metadata.document_kind.slug()),
                "utf8_bytes": self.markdown.content.len(),
                "sha256": crate::explanation_text_hash(&self.markdown.content),
            },
            "metadata": {
                "format_kind": metadata.format_kind,
                "format_version": metadata.format_version,
                "document_kind": metadata.document_kind.slug(),
                "project_id": metadata.project_id.to_string(),
                "canonical_revision": metadata.canonical_revision,
                "generated_at_unix_micros": metadata.generated_at.as_unix_micros(),
                "generator": {"generator": metadata.generator.generator,
                    "agent": metadata.generator.agent, "model": metadata.generator.model},
                "requested_language": metadata.requested_language,
                "html_language_tag": metadata.html_language_tag,
                "fixed_locale": match metadata.fixed_locale {
                    FixedLocale::English => "en",
                    FixedLocale::Korean => "ko",
                },
                "narrative_realization": narrative,
                "repository_snapshots": audit_identities(&metadata.repository_snapshots),
                "analysis_snapshots": audit_identities(&metadata.analysis_snapshots),
                "included_decisions": decisions,
                "used_sources": sources,
                "capability_coverage": metadata.capability_coverage.iter().map(audit_coverage).collect::<Vec<_>>(),
                "capability_gaps": gaps,
                "omissions": omissions,
                "explanations": metadata.explanations,
            },
            "body": {"title": self.body.title, "sections": sections},
        });
        serde_json::to_vec(&audit)
            .map_err(|error| DocumentError::new(format!("cannot encode document audit: {error}")))
    }
}

fn audit_identities(identities: &[impl fmt::Display]) -> Vec<String> {
    identities.iter().map(ToString::to_string).collect()
}

fn audit_coverage(report: &CapabilityReport) -> serde_json::Value {
    let coverage = &report.coverage;
    serde_json::json!({
        "repository_snapshot": report.repository_snapshot,
        "language": report.language,
        "area": report.area,
        "capability": report.capability,
        "state": report.state,
        "reason": report.reason,
        "usable_remainder": report.usable_remainder,
        "user_visible_consequence": report.user_visible_consequence,
        "adapter": report.adapter,
        "analyzer": report.analyzer,
        "provenance_class": report.provenance_class,
        "observed_at_unix_micros": report.observed_at_unix_micros,
        "freshness": report.freshness,
        "uncertainty": report.uncertainty,
        "diagnostic_count": report.diagnostics.len(),
        "coverage": {
            "included_area_count": coverage.included.len(),
            "excluded_area_count": coverage.excluded.len(),
            "unsupported_area_count": coverage.unsupported.len(),
            "unavailable_area_count": coverage.unavailable.len(),
            "failed_area_count": coverage.failed.len(),
            "stale_area_count": coverage.stale.len(),
            "covered_file_count": coverage.covered_file_count,
            "covered_entity_count": coverage.covered_entity_count,
            "covered_relation_count": coverage.covered_relation_count,
        },
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentSet {
    pub project_architecture_guide: GeneratedDocument,
    pub decision_report: GeneratedDocument,
    pub implementation_plan: GeneratedDocument,
    pub handoff_resume: GeneratedDocument,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DocumentError {
    message: String,
}

impl DocumentError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for DocumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl StdError for DocumentError {}

/// Generates all required document variants from one immutable semantic body
/// per document. It returns bounded publication artifacts and performs no I/O.
pub fn generate_documents(
    projection: &ProjectProjection,
    request: &DocumentRequest,
) -> Result<DocumentSet, DocumentError> {
    validate_document_input(projection, request)?;
    let generate = |kind| {
        let body = build_grounded_body(kind, projection, request)?;
        let metadata = build_metadata(kind, projection, request, &body);
        generated_document(kind, request, metadata, body)
    };
    Ok(DocumentSet {
        project_architecture_guide: generate(DocumentKind::ProjectArchitectureGuide)?,
        decision_report: generate(DocumentKind::DecisionReport)?,
        implementation_plan: generate(DocumentKind::ImplementationPlan)?,
        handoff_resume: generate(DocumentKind::HandoffResume)?,
    })
}

/// Prepares one bounded, source-grounded body for realization by the active
/// host/model. The returned fingerprint binds the requested language, exact
/// section/claim topology, grounding, and protected code/path terms.
pub fn prepare_narrative_plan(
    projection: &ProjectProjection,
    request: &DocumentRequest,
    kind: DocumentKind,
) -> Result<NarrativePlan, DocumentError> {
    prepare_grounded_narrative(projection, request, kind).map(|(plan, _)| plan)
}

fn prepare_grounded_narrative(
    projection: &ProjectProjection,
    request: &DocumentRequest,
    kind: DocumentKind,
) -> Result<(NarrativePlan, DocumentBody), DocumentError> {
    validate_document_input(projection, request)?;
    let body = build_grounded_body(kind, projection, request)?;
    let protected_candidates = protected_candidates(projection);
    let sections = body
        .sections
        .iter()
        .map(|section| NarrativePlanSection {
            key: section.key.clone(),
            source_title: section.title.clone(),
            claims: section
                .claims
                .iter()
                .map(|claim| narrative_plan_claim(claim, &protected_candidates))
                .collect(),
        })
        .collect::<Vec<_>>();
    let fingerprint = narrative_plan_fingerprint(kind, request, &body, &sections);
    let plan = NarrativePlan {
        document_kind: kind,
        requested_language: request.requested_language.clone(),
        plan_fingerprint: fingerprint,
        source_title: body.title.clone(),
        sections,
        generator: request.generator.clone(),
    };
    Ok((plan, body))
}

/// Validates and renders a host-supplied natural-language realization while
/// retaining all claim grounding from the bounded source plan.
pub fn realize_narrative(
    projection: &ProjectProjection,
    request: &DocumentRequest,
    kind: DocumentKind,
    realization: &NarrativeRealization,
) -> Result<GeneratedDocument, DocumentError> {
    let (plan, source_body) = prepare_grounded_narrative(projection, request, kind)?;
    if realization.plan_fingerprint != plan.plan_fingerprint {
        return Err(DocumentError::new(
            "narrative realization does not match the current grounded plan",
        ));
    }
    if realization.requested_language != request.requested_language {
        return Err(DocumentError::new(
            "narrative realization language attestation does not match the requested language",
        ));
    }
    if !realization.all_generated_prose_realized {
        return Err(DocumentError::new(
            "narrative realization did not attest every generated body field in the requested language",
        ));
    }
    validate_realized_text("document title", &realization.title)?;
    if realization.generator.generator.trim().is_empty()
        || realization
            .generator
            .agent
            .as_deref()
            .is_none_or(str::is_empty)
        || realization
            .generator
            .model
            .as_deref()
            .is_none_or(str::is_empty)
    {
        return Err(DocumentError::new(
            "host realization requires generator, agent, and model identity",
        ));
    }
    if realization.sections.len() != plan.sections.len() {
        return Err(DocumentError::new(
            "narrative realization changed the grounded section topology",
        ));
    }

    let mut body = DocumentBody {
        title: realization.title.clone(),
        sections: Vec::with_capacity(plan.sections.len()),
    };
    for ((plan_section, realized_section), source_section) in plan
        .sections
        .iter()
        .zip(&realization.sections)
        .zip(source_body.sections)
    {
        if realized_section.key != plan_section.key
            || realized_section.claims.len() != plan_section.claims.len()
        {
            return Err(DocumentError::new(
                "narrative realization changed the grounded section or claim topology",
            ));
        }
        validate_realized_text("section title", &realized_section.title)?;
        let mut claims = Vec::with_capacity(plan_section.claims.len());
        for ((plan_claim, realized_claim), source_claim) in plan_section
            .claims
            .iter()
            .zip(&realized_section.claims)
            .zip(source_section.claims)
        {
            if realized_claim.identity != plan_claim.identity {
                return Err(DocumentError::new(
                    "narrative realization changed a grounded claim identity",
                ));
            }
            validate_realized_text("claim text", &realized_claim.text)?;
            if let Some(missing) = plan_claim
                .protected_terms
                .iter()
                .find(|term| !realized_claim.text.contains(term.as_str()))
            {
                return Err(DocumentError::new(format!(
                    "narrative realization translated or omitted protected code/path term {missing}"
                )));
            }
            claims.push(GeneratedDocumentClaim {
                text: realized_claim.text.clone(),
                ..source_claim
            });
        }
        body.sections.push(DocumentSection {
            role: source_section.role,
            key: plan_section.key.clone(),
            title: realized_section.title.clone(),
            claims,
        });
    }
    let mut realized_request = request.clone();
    realized_request.generator = realization.generator.clone();
    let mut metadata = build_metadata(kind, projection, &realized_request, &body);
    metadata.narrative_realization = NarrativeRealizationState::HostRealized {
        plan_fingerprint: plan.plan_fingerprint,
        body_fingerprint: narrative_body_fingerprint(&body),
        requested_language: realization.requested_language.clone(),
    };
    generated_document(kind, request, metadata, body)
}

fn narrative_body_fingerprint(body: &DocumentBody) -> String {
    let mut digest = Sha256::new();
    hash_plan_field(&mut digest, &body.title);
    for section in &body.sections {
        hash_plan_field(&mut digest, &section.key);
        hash_plan_field(&mut digest, &section.title);
        for claim in &section.claims {
            hash_plan_field(&mut digest, &claim.identity);
            hash_plan_field(&mut digest, &claim.text);
        }
    }
    format!("sha256:{:x}", digest.finalize())
}

fn validate_document_input(
    projection: &ProjectProjection,
    request: &DocumentRequest,
) -> Result<(), DocumentError> {
    if projection.sections.code == crate::ReadSectionState::NotRequested
        || projection.sections.inspection == crate::ReadSectionState::NotRequested
    {
        return Err(DocumentError::new("full document generation requires all projection sections; requested-section input is incomplete"));
    }
    if request.requested_language.trim().is_empty() {
        return Err(DocumentError::new(
            "requested document language must not be empty",
        ));
    }
    if request.generator.generator.trim().is_empty() {
        return Err(DocumentError::new("generator identity must not be empty"));
    }
    let mut destinations = BTreeSet::new();
    for destination in &request.requested_destinations {
        if destination.path.trim().is_empty() {
            return Err(DocumentError::new(
                "an explicitly requested destination must not be empty",
            ));
        }
        if !destinations.insert((destination.document_kind, destination.output_format)) {
            return Err(DocumentError::new(
                "each document format may have at most one requested destination",
            ));
        }
    }
    Ok(())
}

fn validate_rendered_size(format: OutputFormat, content: &str) -> Result<(), DocumentError> {
    let limit = match format {
        OutputFormat::Markdown => RENDERED_MARKDOWN_BYTE_LIMIT,
        OutputFormat::Html => RENDERED_HTML_BYTE_LIMIT,
    };
    if content.len() > limit {
        return Err(DocumentError::new(format!(
            "bounded {} rendering exceeded its deterministic byte contract",
            output_format_key(format)
        )));
    }
    Ok(())
}

fn build_grounded_body(
    kind: DocumentKind,
    projection: &ProjectProjection,
    request: &DocumentRequest,
) -> Result<DocumentBody, DocumentError> {
    let locale = request.fixed_locale;
    let language = &request.requested_language;
    let mut body = match kind {
        DocumentKind::ProjectArchitectureGuide => architecture_body(projection, locale, language),
        DocumentKind::DecisionReport => decision_body(projection, locale, language),
        DocumentKind::ImplementationPlan => implementation_body(projection, locale, language),
        DocumentKind::HandoffResume => handoff_body(projection, locale, language),
    };
    if kind != DocumentKind::ProjectArchitectureGuide && !projection.resume.goals_and_why.is_empty()
    {
        body.sections
            .push(original_goal_section(projection, locale));
    }
    bound_rendered_body(&mut body, locale);
    validate_claim_grounding(projection, &body)?;
    Ok(body)
}

fn architecture_body(
    projection: &ProjectProjection,
    locale: FixedLocale,
    language: &str,
) -> DocumentBody {
    let mut overview_claims = projection
        .resume
        .project_purpose
        .iter()
        .map(|purpose| GeneratedDocumentClaim {
            identity: format!("project-purpose:{}", purpose.identity),
            class: ClaimClass::CanonicalContext,
            text: purpose.statement.clone(),
            source_basis: purpose.source_basis.clone(),
            decision_basis: Vec::new(),
            analysis_basis: Vec::new(),
            explicit_inference: false,
            historical_uncertainty: Vec::new(),
            uncertainty: Vec::new(),
        })
        .collect::<Vec<_>>();
    if overview_claims.is_empty() {
        overview_claims.push(inference_claim(
            "project-purpose-gap",
            fixed(
                locale,
                "Project purpose is not recorded.",
                "프로젝트 목적이 기록되지 않았습니다.",
            ),
            Vec::new(),
        ));
    }

    let understanding = build_project_understanding(projection, UnderstandingBound::default());
    let mut architecture_claims = understanding
        .deterministic_explanations
        .iter()
        .map(|explanation| GeneratedDocumentClaim {
            identity: format!("architecture-explanation:{}", explanation.identity),
            class: ClaimClass::DeterministicDerived,
            text: match locale {
                FixedLocale::English => explanation.english.clone(),
                FixedLocale::Korean => explanation.korean.clone(),
            },
            source_basis: explanation.source_basis.clone(),
            decision_basis: explanation.decision_basis.clone(),
            analysis_basis: explanation.analysis_snapshot_basis.clone(),
            explicit_inference: explanation.source_basis.is_empty()
                && explanation.decision_basis.is_empty()
                && explanation.analysis_snapshot_basis.is_empty(),
            historical_uncertainty: Vec::new(),
            uncertainty: explanation.known_gaps.clone(),
        })
        .collect::<Vec<_>>();
    architecture_claims.extend(understanding.generated_interpretations.iter().map(
        |interpretation| {
            GeneratedDocumentClaim {
                identity: format!("interpretation:{}", interpretation.identity),
                class: ClaimClass::AgentInterpretation,
                text: interpretation.text.clone(),
                source_basis: interpretation.source_basis.clone(),
                decision_basis: Vec::new(),
                analysis_basis: vec![interpretation.analysis_snapshot],
                explicit_inference: true,
                historical_uncertainty: Vec::new(),
                uncertainty: interpretation
                    .uncertainty
                    .reasons
                    .iter()
                    .chain(&interpretation.known_gaps)
                    .cloned()
                    .collect(),
            }
        },
    ));
    if architecture_claims.is_empty() {
        architecture_claims.push(inference_claim(
            "architecture-gap",
            fixed(
                locale,
                "No structural or semantic architecture evidence is available; architecture interpretation is omitted.",
                "구조 또는 semantic architecture 근거를 사용할 수 없어 architecture 해석을 생략했습니다.",
            ),
            projection
                .source_catalog
                .iter()
                .map(|source| source.source.id)
                .take(1)
                .collect(),
        ));
    }
    let decision_claims = projection
        .resume
        .decisions
        .iter()
        .map(|decision| decision_document_claim(decision, locale, language, "decision"))
        .collect();
    DocumentBody {
        title: fixed(
            locale,
            "Project & Architecture Guide",
            "프로젝트 및 아키텍처 가이드",
        )
        .to_owned(),
        sections: vec![
            section(
                "overview",
                fixed(locale, "Project overview", "프로젝트 개요"),
                overview_claims,
            ),
            repository_explanation_section(projection, locale, language),
            work_summary_section(
                projection,
                locale,
                language,
                DocumentKind::ProjectArchitectureGuide,
            ),
            decision_evidence_section(projection, locale),
            section(
                "decisions",
                fixed(locale, "Architecture decisions", "아키텍처 결정"),
                decision_claims,
            ),
            timeline_section(projection, locale),
            DocumentSection {
                role: DocumentSectionRole::Evidence,
                ..section(
                    "architecture",
                    fixed(
                        locale,
                        "Repository architecture evidence",
                        "저장소 아키텍처 근거",
                    ),
                    architecture_claims,
                )
            },
            gap_section(projection, locale),
        ],
    }
}

fn repository_explanation_section(
    projection: &ProjectProjection,
    locale: FixedLocale,
    language: &str,
) -> DocumentSection {
    let answers = crate::explanation_answers(&projection.repository_explanations, language, locale);
    let source_basis = answers
        .prose
        .iter()
        .flat_map(|unit| &unit.citations)
        .flat_map(|citation| [&citation.source_id, &citation.repository_source_id])
        .filter_map(|id| document_source_id(id))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let analysis_basis = answers
        .provenance
        .as_ref()
        .and_then(|provenance| match provenance.subject {
            crate::ExplanationSubject::Repository(id) => Some(id),
            _ => None,
        })
        .into_iter()
        .collect();
    section(
        "repository-explanation",
        fixed(
            locale,
            "Repository responsibilities and flow",
            "저장소 책임과 흐름",
        ),
        vec![GeneratedDocumentClaim {
            identity: "repository-explanation".into(),
            class: if answers.provenance.is_some() {
                ClaimClass::AgentInterpretation
            } else {
                ClaimClass::DeterministicDerived
            },
            text: answers.document_text(),
            source_basis,
            decision_basis: Vec::new(),
            analysis_basis,
            explicit_inference: true,
            historical_uncertainty: Vec::new(),
            uncertainty: Vec::new(),
        }],
    )
}

fn decision_body(
    projection: &ProjectProjection,
    locale: FixedLocale,
    language: &str,
) -> DocumentBody {
    let claims = projection
        .resume
        .decisions
        .iter()
        .map(|decision| {
            let link = projection
                .decision_context_code
                .iter()
                .find(|link| link.decision_id == decision.decision_id);
            let mut claim = decision_document_claim(decision, locale, language, "decision");
            if let Some(link) = link {
                claim
                    .uncertainty
                    .extend(link.missing_or_uncertain_links.iter().cloned());
            }
            claim
        })
        .collect();
    DocumentBody {
        title: fixed(locale, "Decision Report", "결정 보고서").to_owned(),
        sections: vec![
            section(
                "decisions",
                fixed(
                    locale,
                    "Current Decision and consequence",
                    "현재 결정과 결과",
                ),
                claims,
            ),
            open_questions_section(projection, locale),
            work_summary_section(projection, locale, language, DocumentKind::DecisionReport),
            decision_evidence_section(projection, locale),
            gap_section(projection, locale),
        ],
    }
}

fn implementation_body(
    projection: &ProjectProjection,
    locale: FixedLocale,
    language: &str,
) -> DocumentBody {
    let mut plan = Vec::new();
    for question in &projection.resume.open_questions {
        plan.push(GeneratedDocumentClaim {
            identity: format!("question:{}", question.question_id),
            class: ClaimClass::CanonicalContext,
            text: format!(
                "{} '{}' ({}={}, {}={}, {}={})",
                fixed(locale, "Resolve", "해결"),
                question.prompt,
                fixed(locale, "current frontier", "현재 프런티어"),
                yes_no(question.on_current_frontier, locale),
                fixed(locale, "unlocks", "해제되는 작업"),
                display_strings(&question.what_the_answer_unlocks, locale),
                fixed(locale, "blocked by", "차단 근거"),
                display_strings(&question.blocked_basis, locale)
            ),
            source_basis: question.source_basis.clone(),
            decision_basis: Vec::new(),
            analysis_basis: Vec::new(),
            explicit_inference: true,
            historical_uncertainty: Vec::new(),
            uncertainty: question.blocked_basis.clone(),
        });
    }
    if let Some(work) = projection
        .selected_work
        .as_ref()
        .filter(|work| unfinished(work))
    {
        plan.push(work_direction_claim(work, locale));
    }
    if plan.is_empty() {
        plan.push(inference_claim(
            "implementation-plan-gap",
            fixed(
                locale,
                "No source-grounded next step or open Question is recorded.",
                "source-grounded 다음 단계나 열린 질문이 기록되지 않았습니다.",
            ),
            Vec::new(),
        ));
    }
    DocumentBody {
        title: fixed(locale, "Implementation Plan", "구현 계획").to_owned(),
        sections: vec![
            section("plan", fixed(locale, "Ordered work", "작업 순서"), plan),
            decision_summary_section(projection, locale, language),
            work_summary_section(
                projection,
                locale,
                language,
                DocumentKind::ImplementationPlan,
            ),
            decision_evidence_section(projection, locale),
            timeline_section(projection, locale),
            gap_section(projection, locale),
        ],
    }
}

fn handoff_body(
    projection: &ProjectProjection,
    locale: FixedLocale,
    language: &str,
) -> DocumentBody {
    let context = projection
        .resume
        .project_purpose
        .iter()
        .chain(&projection.resume.risks_assumptions_and_limits)
        .map(|item| GeneratedDocumentClaim {
            identity: format!("context:{}", item.identity),
            class: ClaimClass::CanonicalContext,
            text: format!(
                "{}: {}",
                context_role_label(item.role, locale),
                item.statement
            ),
            source_basis: item.source_basis.clone(),
            decision_basis: Vec::new(),
            analysis_basis: Vec::new(),
            explicit_inference: false,
            historical_uncertainty: Vec::new(),
            uncertainty: Vec::new(),
        })
        .collect::<Vec<_>>();
    let questions = projection
        .resume
        .open_questions
        .iter()
        .map(|question| GeneratedDocumentClaim {
            identity: format!("question:{}", question.question_id),
            class: ClaimClass::CanonicalContext,
            text: format!(
                "{} ({}={}, {}={}, {}={})",
                question.prompt,
                fixed(locale, "current frontier", "현재 프런티어"),
                yes_no(question.on_current_frontier, locale),
                fixed(locale, "blocked by", "차단 근거"),
                display_strings(&question.blocked_basis, locale),
                fixed(locale, "unlocks", "해제되는 작업"),
                display_strings(&question.what_the_answer_unlocks, locale)
            ),
            source_basis: question.source_basis.clone(),
            decision_basis: Vec::new(),
            analysis_basis: Vec::new(),
            explicit_inference: false,
            historical_uncertainty: Vec::new(),
            uncertainty: question.blocked_basis.clone(),
        })
        .collect();
    let mut sections = vec![
        handoff_checkpoint_directions(projection, locale),
        section(
            "questions",
            fixed(locale, "Open Questions", "열린 질문"),
            questions,
        ),
        work_summary_section(projection, locale, language, DocumentKind::HandoffResume),
    ];
    if let Some(originals) = handoff_limit_originals(projection, locale) {
        sections.push(originals);
    }
    if let Some(recall) = handoff_learning_recall(projection, locale, language) {
        sections.push(recall);
    }
    if !context.is_empty() {
        sections.push(section(
            "context",
            fixed(locale, "Resumption context", "재개 맥락"),
            context,
        ));
    }
    sections.extend([
        decision_summary_section(projection, locale, language),
        decision_evidence_section(projection, locale),
        timeline_section(projection, locale),
        gap_section(projection, locale),
    ]);
    DocumentBody {
        title: fixed(locale, "Handoff / Resume Document", "인계 / 재개 문서").to_owned(),
        sections,
    }
}

fn unfinished(work: &UnderstandingWork) -> bool {
    matches!(
        work.state,
        UnderstandingWorkState::Open
            | UnderstandingWorkState::InProgress
            | UnderstandingWorkState::Paused
    )
}

fn handoff_checkpoint_directions(
    projection: &ProjectProjection,
    locale: FixedLocale,
) -> DocumentSection {
    let overview = &projection.work_overview;
    let total = overview.current.total + overview.remaining.total;
    let limit = RENDERED_BODY_CLAIM_LIMIT - usize::from(total > RENDERED_BODY_CLAIM_LIMIT);
    let mut seen = BTreeSet::new();
    let works = projection
        .selected_work
        .iter()
        .chain(&overview.current.items)
        .chain(&overview.remaining.items)
        .filter(|work| unfinished(work) && seen.insert(work.work_item_id))
        .take(limit);
    let mut claims = works
        .map(|work| work_direction_claim(work, locale))
        .collect::<Vec<_>>();
    let omitted = total.saturating_sub(seen.len());
    if omitted > 0 {
        let message = match locale {
            FixedLocale::English => format!("This view omits {omitted} unfinished Work Items."),
            FixedLocale::Korean => format!("이 보기에서 미완료 작업 {omitted}개를 생략했습니다."),
        };
        claims.push(inference_claim(
            "work-nextstep-omissions",
            message,
            Vec::new(),
        ));
    } else if claims.is_empty() {
        claims.push(inference_claim(
            "work-nextstep-gap",
            fixed(
                locale,
                "No unfinished Work is recorded.",
                "기록된 미완료 작업이 없습니다.",
            ),
            Vec::new(),
        ));
    }
    section(
        "next-step",
        fixed(
            locale,
            "Recorded directions for unfinished Work",
            "미완료 작업의 기록된 방향",
        ),
        claims,
    )
}

fn work_direction_claim(work: &UnderstandingWork, locale: FixedLocale) -> GeneratedDocumentClaim {
    let direction = &work.reading.next_step.basis;
    let answer = crate::answers::work_next_action(work, locale);
    let identity = match &direction.record {
        crate::ReadingRecord::Checkpoint(checkpoint) => {
            format!(
                "work-nextstep:{}:checkpoint:{checkpoint}@{}",
                work.work_item_id, direction.revision
            )
        }
        _ => format!("work-nextstep:{}", work.work_item_id),
    };
    GeneratedDocumentClaim {
        identity,
        class: if answer.recorded_action.is_some() {
            ClaimClass::CanonicalContext
        } else {
            ClaimClass::DeterministicDerived
        },
        text: format!(
            "{} · {}\n\n{}",
            work.title,
            work_state_label_from_understanding(work.state, locale),
            answer.text
        ),
        source_basis: direction.source_basis.clone(),
        decision_basis: Vec::new(),
        analysis_basis: Vec::new(),
        explicit_inference: direction.source_basis.is_empty(),
        historical_uncertainty: Vec::new(),
        uncertainty: Vec::new(),
    }
}

fn document_work_items(projection: &ProjectProjection) -> Vec<&UnderstandingWork> {
    let overview = &projection.work_overview;
    let limit = UnderstandingBound::default().max_items_per_section;
    let mut work = [&overview.current, &overview.remaining, &overview.completed]
        .into_iter()
        .flat_map(|section| section.items.iter().take(limit))
        .collect::<Vec<_>>();
    work.sort_by_key(|item| (work_state_priority(item.state), item.work_item_id));
    work
}

fn work_summary_section(
    projection: &ProjectProjection,
    locale: FixedLocale,
    language: &str,
    kind: DocumentKind,
) -> DocumentSection {
    let handoff_sources =
        (kind == DocumentKind::HandoffResume).then(|| document_source_freshness(projection));
    let mut claims = document_work_items(projection)
        .into_iter()
        .map(|work| work_summary_claim(work, locale, language, kind, handoff_sources.as_ref()))
        .collect::<Vec<_>>();
    if claims.is_empty() {
        claims.push(inference_claim(
            "work-summary-gap",
            fixed(
                locale,
                "No stable Work Item is recorded, so current, completed, and remaining work cannot yet be separated.",
                "안정적인 Work Item이 기록되지 않아 현재, 완료 및 남은 작업을 아직 구분할 수 없습니다.",
            ),
            Vec::new(),
        ));
    }
    let (en, ko) = match kind {
        DocumentKind::ProjectArchitectureGuide => ("Work and affected code", "작업과 영향 코드"),
        DocumentKind::DecisionReport => ("Work and decision scope", "작업과 결정 범위"),
        DocumentKind::ImplementationPlan => ("Implementation status", "구현 상태"),
        DocumentKind::HandoffResume => ("Work and verification", "작업과 검증"),
    };
    section("work-summary", fixed(locale, en, ko), claims)
}

const fn work_state_priority(state: UnderstandingWorkState) -> usize {
    match state {
        UnderstandingWorkState::InProgress => 0,
        UnderstandingWorkState::Open | UnderstandingWorkState::Paused => 1,
        UnderstandingWorkState::Completed => 2,
        UnderstandingWorkState::Abandoned | UnderstandingWorkState::Superseded => 3,
    }
}

fn work_summary_claim(
    work: &UnderstandingWork,
    locale: FixedLocale,
    language: &str,
    kind: DocumentKind,
    handoff_sources: Option<&BTreeMap<SourceId, SourceFreshness>>,
) -> GeneratedDocumentClaim {
    let name = crate::explanation_answers(&work.reading.name_explanations, language, locale);
    let summary = crate::explanation_answers(&work.reading.summary_explanations, language, locale);
    let article = summary
        .synopsis()
        .is_none()
        .then(|| crate::explanation_answers(&work.reading.explanations, language, locale));
    let synopsis = summary.synopsis().or_else(|| {
        article.as_ref()?.prose.iter().find(|answer| {
            answer.question == "ReportedChange"
                && answer.role == crate::AnswerRole::GeneratedInterpretation
        })
    });
    let limits = handoff_sources.map(|sources| {
        // The wildcard reading is not an exact-language interpretation.
        let exact = work
            .reading
            .explanations
            .iter()
            .find(|reading| reading.language == language);
        let limits =
            crate::explanation_answers(exact.map_or(&[], std::slice::from_ref), language, locale)
                .prose
                .into_iter()
                .filter(|answer| {
                    answer.question == "Limits"
                        && answer.role == crate::AnswerRole::GeneratedInterpretation
                })
                .collect::<Vec<_>>();
        if limits
            .iter()
            .flat_map(answer_source_ids)
            .all(|source| sources.contains_key(&source))
        {
            limits
        } else {
            Vec::new()
        }
    });
    let mut parts = vec![format!(
        "{} · {}",
        short_work_field(name.reading_title().unwrap_or(&work.title), 160),
        work_state_label_from_understanding(work.state, locale)
    )];
    let published = if summary.synopsis().is_some() {
        summary.provenance.as_ref()
    } else {
        article
            .as_ref()
            .and_then(|reading| reading.provenance.as_ref())
    };
    let followup = published.and_then(|publication| {
        work.reading
            .verification_report
            .latest_scoped_check_after(publication.generated_at_unix_micros)
    });
    if let Some(synopsis) = synopsis {
        if followup.is_some() {
            parts.push(fixed(locale, "Published summary", "게시 당시 요약").into());
        }
        parts.push(short_work_field(&synopsis.text, 480));
    } else if let Some(result) = work
        .reading
        .answers
        .result
        .as_ref()
        .and_then(|result| result.original_text.as_deref())
    {
        parts.push(short_work_field(result, 480));
    }
    if !work.changed_paths.is_empty() {
        let paths = work
            .changed_paths
            .iter()
            .filter(|path| path.chars().count() <= 140)
            .take(3)
            .map(String::as_str)
            .collect::<Vec<_>>();
        let count = work.changed_paths.len();
        let mut scope = match locale {
            FixedLocale::English => format!("Affected paths ({count})"),
            FixedLocale::Korean => format!("영향 경로 {count}개"),
        };
        if !paths.is_empty() {
            scope.push_str(" · ");
            scope.push_str(&paths.join(", "));
        }
        parts.push(scope);
    }
    if kind == DocumentKind::DecisionReport && !work.decision_ids.is_empty() {
        parts.push(match locale {
            FixedLocale::English => format!("Related decisions {}", work.decision_ids.len()),
            FixedLocale::Korean => format!("관련 결정 {}개", work.decision_ids.len()),
        });
    }
    parts.push(work.reading.verification_report.report_summary(locale));
    if let Some((_, check, run)) = followup {
        parts.push(format!(
            "{} · {} · {}",
            fixed(locale, "Check after publication", "게시 이후 검증"),
            check.reported_state.label(locale),
            short_work_field(&run.declaration.purpose, 180)
        ));
        if let Some(scope) = &run.declaration.coverage {
            parts.push(format!(
                "{} · {}",
                fixed(locale, "Declared coverage", "기록된 검증 범위"),
                short_work_field(scope, 240)
            ));
        }
        if let Some(environment) = &run.declaration.environment {
            parts.push(format!(
                "{} · {}",
                fixed(locale, "Declared environment", "기록된 검증 환경"),
                short_work_field(environment, 240)
            ));
        }
    }
    parts.extend(crate::answers::work_verification_coverage_notice(
        work, locale,
    ));
    let answers = &work.reading.answers;
    if let Some(review) = answers
        .review
        .as_ref()
        .map(|observation| &observation.user_review)
        .filter(|fact| fact.state != UserReviewState::NotRequested)
    {
        parts.push(format!(
            "{} · {}",
            fixed(locale, "User review", "사용자 검토"),
            user_review_label(review.state, locale)
        ));
    }
    if let Some(acceptance) = answers
        .acceptance
        .as_ref()
        .map(|observation| &observation.user_acceptance)
        .filter(|fact| fact.state != UserAcceptanceState::NotRequested)
    {
        parts.push(format!(
            "{} · {}",
            fixed(locale, "User acceptance", "사용자 수락"),
            user_acceptance_label(acceptance.state, locale)
        ));
    }
    if let Some(limits) = &limits {
        if !limits.is_empty() {
            parts.push(fixed(locale, "Verification limits", "검증 한계").to_owned());
            parts.extend(limits.iter().map(|answer| answer.text.clone()));
        } else if !work.reading.known_limits.is_empty() {
            parts.push(fixed(locale,
                "A verification-limit explanation is unavailable in the requested language. Open Original verification limits for the Checkpoint record.",
                "요청한 언어로 작성된 검증 한계 설명이 없습니다. ‘검증 한계 원문’에서 Checkpoint 기록을 확인할 수 있습니다.").to_owned());
        }
    }
    let mut sources = work
        .source_basis
        .iter()
        .chain(&work.reading.code_source_basis)
        .copied()
        .collect::<BTreeSet<_>>();
    for answer in name
        .prose
        .iter()
        .chain(synopsis)
        .chain(limits.iter().flatten())
    {
        sources.extend(answer_source_ids(answer));
    }
    if let Some((_, check, _)) = followup {
        sources.extend(check.source_id.as_deref().and_then(document_source_id));
    }
    GeneratedDocumentClaim {
        identity: format!("work-summary:{}", work.work_item_id),
        class: if name.reading_title().is_some()
            || synopsis.is_some()
            || limits.as_ref().is_some_and(|limits| !limits.is_empty())
        {
            ClaimClass::AgentInterpretation
        } else {
            ClaimClass::DeterministicDerived
        },
        text: parts.join("\n\n"),
        source_basis: sources.into_iter().collect(),
        decision_basis: work.decision_ids.clone(),
        analysis_basis: work.reading.analysis_snapshot_basis.clone(),
        explicit_inference: true,
        historical_uncertainty: Vec::new(),
        uncertainty: work
            .reading
            .known_limits
            .iter()
            .filter(|_| kind != DocumentKind::HandoffResume)
            .take(2)
            .map(|value| short_work_field(value, 240))
            .chain(
                work.open_question_ids
                    .iter()
                    .map(|q| format!("{} {q}", fixed(locale, "open Question", "열린 질문"))),
            )
            .collect(),
    }
}

fn answer_source_ids(answer: &crate::QuestionAnswer) -> impl Iterator<Item = SourceId> + '_ {
    answer
        .citations
        .iter()
        .flat_map(|citation| [&citation.source_id, &citation.repository_source_id])
        .filter_map(|id| document_source_id(id))
}

fn handoff_limit_originals(
    projection: &ProjectProjection,
    locale: FixedLocale,
) -> Option<DocumentSection> {
    let claims = document_work_items(projection)
        .into_iter()
        .filter_map(|work| {
            if work.reading.known_limits.is_empty() {
                return None;
            }
            let basis = &work.reading.next_step.basis;
            let crate::ReadingRecord::Checkpoint(checkpoint) = basis.record else {
                return None;
            };
            Some(GeneratedDocumentClaim {
                identity: format!(
                    "work-limits:{}:checkpoint:{checkpoint}@{}",
                    work.work_item_id, basis.revision
                ),
                class: ClaimClass::CanonicalContext,
                text: format!(
                    "{} · Checkpoint {checkpoint}@{}\n\n{}",
                    short_work_field(&work.title, 160),
                    basis.revision,
                    work.reading.known_limits.join("\n\n")
                ),
                source_basis: basis.source_basis.clone(),
                decision_basis: Vec::new(),
                analysis_basis: Vec::new(),
                explicit_inference: false,
                historical_uncertainty: Vec::new(),
                uncertainty: Vec::new(),
            })
        })
        .collect::<Vec<_>>();
    (!claims.is_empty()).then(|| DocumentSection {
        role: DocumentSectionRole::Evidence,
        key: "work-limit-originals".into(),
        title: fixed(locale, "Original verification limits", "검증 한계 원문").into(),
        claims,
    })
}

fn handoff_learning_recall(
    projection: &ProjectProjection,
    locale: FixedLocale,
    language: &str,
) -> Option<DocumentSection> {
    let claims = document_work_items(projection).into_iter().map(|work| {
        let name = crate::explanation_answers(&work.reading.name_explanations, language, locale);
        let arguments = serde_json::json!({"project_id":projection.resume.project_id.to_string(),"learning_goal_context_id":work.work_item_id.to_string()});
        GeneratedDocumentClaim {
            identity: format!("work-learning-recall:{}", work.work_item_id),
            class: ClaimClass::DeterministicDerived,
            text: format!("{}\n\nrecall {arguments}\n\n{}", short_work_field(name.reading_title().unwrap_or(&work.title), 160), fixed(locale,
                "Read learning_context. If an entry is available, use its candidate_inspect reference for the recorded alternatives, selection, rationale and current implication.",
                "learning_context를 확인하세요. 항목이 있으면 candidate_inspect 참조에서 기록된 대안과 선택, 이유, 현재 작업에 미치는 영향을 확인할 수 있습니다.")),
            source_basis: work.reading.goal.basis.source_basis.clone(),
            decision_basis: Vec::new(),
            analysis_basis: Vec::new(),
            explicit_inference: false,
            historical_uncertainty: Vec::new(),
            uncertainty: Vec::new(),
        }
    }).collect::<Vec<_>>();
    (!claims.is_empty()).then(|| DocumentSection {
        role: DocumentSectionRole::Evidence,
        key: "work-learning-recall".into(),
        title: fixed(
            locale,
            "Recall learning for a Work",
            "작업별 학습 맥락 다시 확인",
        )
        .into(),
        claims,
    })
}

fn document_source_id(id: &str) -> Option<SourceId> {
    if id.len() != 32 {
        return None;
    }
    u128::from_str_radix(id, 16)
        .ok()
        .map(|value| SourceId::from_bytes(value.to_be_bytes()))
}

fn short_work_field(value: &str, limit: usize) -> String {
    let mut text = String::new();
    let mut length = 0;
    for word in value.split_whitespace() {
        let count = word.chars().count();
        let space = usize::from(!text.is_empty());
        if length + space + count > limit {
            if text.is_empty() {
                text.extend(word.chars().take(limit));
            }
            text.push('…');
            break;
        }
        if space != 0 {
            text.push(' ');
        }
        text.push_str(word);
        length += space + count;
    }
    text
}

pub const fn work_state_label_from_understanding(
    state: UnderstandingWorkState,
    locale: FixedLocale,
) -> &'static str {
    match (state, locale) {
        (UnderstandingWorkState::Open, FixedLocale::English) => "open",
        (UnderstandingWorkState::Open, FixedLocale::Korean) => "열림",
        (UnderstandingWorkState::InProgress, FixedLocale::English) => "in progress",
        (UnderstandingWorkState::InProgress, FixedLocale::Korean) => "진행 중",
        (UnderstandingWorkState::Paused, FixedLocale::English) => "paused",
        (UnderstandingWorkState::Paused, FixedLocale::Korean) => "일시 중지",
        (UnderstandingWorkState::Completed, FixedLocale::English) => "completed",
        (UnderstandingWorkState::Completed, FixedLocale::Korean) => "완료",
        (UnderstandingWorkState::Abandoned, FixedLocale::English) => "abandoned",
        (UnderstandingWorkState::Abandoned, FixedLocale::Korean) => "중단",
        (UnderstandingWorkState::Superseded, FixedLocale::English) => "superseded",
        (UnderstandingWorkState::Superseded, FixedLocale::Korean) => "대체됨",
    }
}

fn original_goal_section(projection: &ProjectProjection, locale: FixedLocale) -> DocumentSection {
    let claims = projection
        .resume
        .goals_and_why
        .iter()
        .map(|goal| GeneratedDocumentClaim {
            identity: format!("goal:{}", goal.identity),
            class: ClaimClass::CanonicalContext,
            text: goal.statement.clone(),
            source_basis: goal.source_basis.clone(),
            decision_basis: Vec::new(),
            analysis_basis: Vec::new(),
            explicit_inference: false,
            historical_uncertainty: Vec::new(),
            uncertainty: Vec::new(),
        })
        .collect::<Vec<_>>();
    DocumentSection {
        role: DocumentSectionRole::Evidence,
        key: "goal".to_owned(),
        title: fixed(locale, "Original Goal statements", "원래 목표 기록").to_owned(),
        claims,
    }
}

fn decision_evidence_section(
    projection: &ProjectProjection,
    locale: FixedLocale,
) -> DocumentSection {
    let claims = projection
        .resume
        .decisions
        .iter()
        .map(|d| GeneratedDocumentClaim {
            identity: format!("decision-original:{}", d.decision_id),
            class: ClaimClass::CanonicalContext,
            text: format!(
                "{}: {}. {}: {}",
                fixed(
                    locale,
                    "Response rationale original quotation",
                    "응답 근거 원문 인용"
                ),
                d.user_rationale.as_deref().unwrap_or_else(|| fixed(
                    locale,
                    "not recorded",
                    "기록되지 않음"
                )),
                fixed(
                    locale,
                    "Agent recommendation original quotation",
                    "에이전트 권고 원문 인용"
                ),
                d.recommendation_rationale
            ),
            source_basis: d
                .user_source_basis
                .iter()
                .chain(&d.recommendation_source_basis)
                .copied()
                .collect(),
            decision_basis: vec![d.decision_id],
            analysis_basis: Vec::new(),
            explicit_inference: false,
            historical_uncertainty: d.question_uncertainty.clone(),
            uncertainty: Vec::new(),
        })
        .collect();
    let mut section = section(
        "decision-originals",
        fixed(locale, "Decision original evidence", "결정 원문 근거"),
        claims,
    );
    section.role = DocumentSectionRole::Evidence;
    section
}

fn decision_document_claim(
    decision: &BriefDecision,
    locale: FixedLocale,
    language: &str,
    identity_prefix: &str,
) -> GeneratedDocumentClaim {
    let mut answers = crate::decision_answers(decision, language, locale);
    answers
        .facts
        .retain(|answer| answer.question != "KnownLimit");
    let mut text = answers.document_text();
    if !decision.known_limits.is_empty() {
        text.push_str("\n\n");
        text.push_str(fixed(
            locale,
            "Limits recorded when the decision was made",
            "결정 당시 기록된 한계",
        ));
        for limit in &decision.known_limits {
            text.push('\n');
            text.push_str(limit);
        }
    }
    let text = if decision.response_origin
        == volicord_context::CurrentHostResponseOrigin::DelegatedTestOperator
    {
        format!("{}\n\n{text}", crate::delegated_test_response_label(locale))
    } else {
        text
    };
    GeneratedDocumentClaim {
        identity: format!("{identity_prefix}:{}", decision.decision_id),
        class: if answers.provenance.is_some() {
            ClaimClass::AgentInterpretation
        } else {
            ClaimClass::DeterministicDerived
        },
        text,
        source_basis: decision.source_basis.clone(),
        decision_basis: vec![decision.decision_id],
        analysis_basis: Vec::new(),
        explicit_inference: false,
        historical_uncertainty: decision.question_uncertainty.clone(),
        uncertainty: decision.review_basis(locale),
    }
}

fn decision_summary_section(
    projection: &ProjectProjection,
    locale: FixedLocale,
    language: &str,
) -> DocumentSection {
    let claims = projection
        .resume
        .decisions
        .iter()
        .filter(|decision| decision.state != BriefDecisionState::Superseded)
        .map(|decision| decision_document_claim(decision, locale, language, "decision-summary"))
        .collect();
    section(
        "decision-summary",
        fixed(locale, "Current Decision direction", "현재 결정 방향"),
        claims,
    )
}

fn open_questions_section(projection: &ProjectProjection, locale: FixedLocale) -> DocumentSection {
    let claims = projection
        .resume
        .open_questions
        .iter()
        .map(|question| GeneratedDocumentClaim {
            identity: format!("question:{}", question.question_id),
            class: ClaimClass::CanonicalContext,
            text: format!(
                "{}; {}={}; {}={}",
                question.prompt,
                fixed(locale, "unlocks", "해제되는 작업"),
                display_strings(&question.what_the_answer_unlocks, locale),
                fixed(locale, "blocked by", "차단 근거"),
                display_strings(&question.blocked_basis, locale),
            ),
            source_basis: question.source_basis.clone(),
            decision_basis: Vec::new(),
            analysis_basis: Vec::new(),
            explicit_inference: false,
            historical_uncertainty: Vec::new(),
            uncertainty: question.blocked_basis.clone(),
        })
        .collect();
    section(
        "open-questions",
        fixed(locale, "Open material Questions", "열린 주요 질문"),
        claims,
    )
}

fn timeline_section(projection: &ProjectProjection, locale: FixedLocale) -> DocumentSection {
    let claims = projection
        .checkpoint_timeline
        .iter()
        .flat_map(|entry| checkpoint_semantic_claims(entry, locale))
        .collect();
    let mut evidence = section(
        "timeline",
        fixed(locale, "Checkpoint timeline", "체크포인트 타임라인"),
        claims,
    );
    evidence.role = DocumentSectionRole::Evidence;
    evidence
}

fn checkpoint_semantic_claims(
    entry: &CheckpointTimelineEntry,
    locale: FixedLocale,
) -> Vec<GeneratedDocumentClaim> {
    let checkpoint = &entry.checkpoint;
    let identity = checkpoint.id;
    let claim = |suffix: &str, text: String, uncertainty: Vec<String>| GeneratedDocumentClaim {
        identity: format!("checkpoint:{identity}:{suffix}"),
        class: ClaimClass::CanonicalContext,
        text,
        source_basis: checkpoint.source_basis.clone(),
        decision_basis: checkpoint.applied_decisions.clone(),
        analysis_basis: Vec::new(),
        explicit_inference: false,
        historical_uncertainty: Vec::new(),
        uncertainty,
    };
    let verification = entry
        .verification
        .iter()
        .map(|fact| verification_fact_label(fact, locale))
        .collect::<Vec<_>>();
    let open_questions = checkpoint
        .open_questions
        .iter()
        .map(|question| format!("{}@{}", question.question_id, question.revision))
        .collect::<Vec<_>>();
    vec![
        claim(
            "goal",
            format!("{}: {}", fixed(locale, "Goal", "목표"), checkpoint.goal),
            Vec::new(),
        ),
        claim(
            "work",
            if checkpoint.is_scoped_check_report() {
                fixed(
                    locale,
                    "Verification-only report. The effective Work state is unchanged.",
                    "검사 전용 보고입니다. 작업 상태는 그대로 유지됩니다.",
                )
                .into()
            } else {
                format!(
                    "{}={}; {}={}; {}={}",
                    fixed(locale, "work state", "작업 상태"),
                    work_state_label(entry.work_state, locale),
                    fixed(locale, "state change", "상태 변경"),
                    checkpoint.state_change.as_deref().unwrap_or_else(|| fixed(
                        locale,
                        "not recorded",
                        "기록되지 않음"
                    )),
                    fixed(locale, "changed paths", "변경 경로"),
                    display_strings(&checkpoint.changed_paths, locale),
                )
            },
            Vec::new(),
        ),
        claim(
            "verification",
            format!(
                "{}: {}",
                fixed(locale, "Verification", "검증"),
                display_strings(&verification, locale)
            ),
            Vec::new(),
        ),
        claim(
            "review",
            format!(
                "{}={}; {}={}",
                fixed(locale, "user review", "사용자 검토"),
                user_review_label(entry.user_review.state, locale),
                fixed(locale, "user acceptance", "사용자 수락"),
                user_acceptance_label(entry.user_acceptance.state, locale),
            ),
            Vec::new(),
        ),
        claim(
            "remaining-work",
            format!(
                "{}={}; {}={}; {}={}; {}={}",
                fixed(locale, "known limits", "알려진 한계"),
                display_strings(&checkpoint.known_limits, locale),
                fixed(locale, "open Questions", "열린 질문"),
                display_strings(&open_questions, locale),
                fixed(locale, "non-goals", "비목표"),
                display_strings(&checkpoint.non_goals, locale),
                fixed(locale, "handoff", "인계"),
                checkpoint.handoff_to.as_deref().unwrap_or_else(|| fixed(
                    locale,
                    "not recorded",
                    "기록되지 않음"
                )),
            ),
            checkpoint.known_limits.clone(),
        ),
        claim(
            "next-step",
            format!(
                "{}: {}",
                fixed(locale, "Next step", "다음 단계"),
                checkpoint.next_step
            ),
            Vec::new(),
        ),
    ]
}

fn gap_section(projection: &ProjectProjection, locale: FixedLocale) -> DocumentSection {
    const PRIMARY_GAP_LIMIT: usize = 3;
    const PRIMARY_ISSUE_LIMIT: usize = 3;
    let mut gaps = projection.repository_map.gaps.iter().collect::<Vec<_>>();
    gaps.sort_by_key(|gap| (capability_gap_priority(gap.state), &gap.area, &gap.reason));
    let mut issues = projection.issues.iter().collect::<Vec<_>>();
    issues.sort_by_key(|issue| {
        (
            usize::from(!issue.affected_scope.contains("candidate")),
            &issue.affected_scope,
            &issue.identity,
        )
    });
    let source_basis = projection
        .source_catalog
        .iter()
        .filter(|source| source.snapshot_basis.is_some())
        .map(|source| source.source.id)
        .take(1)
        .collect::<Vec<_>>();
    let mut analysis_basis = gaps
        .iter()
        .map(|gap| gap.analysis_snapshot)
        .collect::<Vec<_>>();
    analysis_basis.sort();
    analysis_basis.dedup();
    let mut claims = vec![GeneratedDocumentClaim {
        identity: "coverage-summary".to_owned(),
        class: ClaimClass::DeterministicDerived,
        text: match locale {
            FixedLocale::English => format!(
                "Repository analysis reports {} capability gaps and {} projection issues. The most consequential items are summarized below; complete coverage and provenance remain in the audit metadata.",
                gaps.len(),
                issues.len(),
            ),
            FixedLocale::Korean => format!(
                "저장소 분석에서 기능 공백 {}개와 projection 문제 {}개를 보고했습니다. 영향이 큰 항목을 아래에 요약하며 전체 coverage와 provenance는 감사 metadata에 유지됩니다.",
                gaps.len(),
                issues.len(),
            ),
        },
        source_basis: source_basis.clone(),
        decision_basis: Vec::new(),
        analysis_basis: analysis_basis.clone(),
        explicit_inference: source_basis.is_empty() && analysis_basis.is_empty(),
        historical_uncertainty: Vec::new(),
        uncertainty: Vec::new(),
    }];
    claims.extend(
        gaps.iter()
            .take(PRIMARY_GAP_LIMIT)
            .map(|gap| GeneratedDocumentClaim {
            identity: format!(
                "gap:{}:{}:{}:{}",
                gap.analysis_snapshot,
                capability_key(gap.capability),
                gap.language
                    .as_ref()
                    .map_or("all_languages".to_owned(), language_key),
                gap.area
            ),
            class: ClaimClass::RepositoryObservation,
            text: match locale {
                FixedLocale::English => format!(
                    "{} analysis for {} in {} is {} because {}. Affected scope: {}. Usable remainder: {}.",
                    capability_label(gap.capability, locale),
                    optional_language_label(gap.language.as_ref(), locale),
                    gap.area,
                    capability_state_label(gap.state, locale),
                    gap.reason,
                    display_strings(&gap.affected_areas, locale),
                    gap.usable_remainder.as_deref().unwrap_or("not reported"),
                ),
                FixedLocale::Korean => format!(
                    "{}의 {} {} 분석은 {} 상태입니다. 이유: {}. 영향 범위: {}. 사용 가능한 나머지: {}.",
                    gap.area,
                    optional_language_label(gap.language.as_ref(), locale),
                    capability_label(gap.capability, locale),
                    capability_state_label(gap.state, locale),
                    gap.reason,
                    display_strings(&gap.affected_areas, locale),
                    gap.usable_remainder.as_deref().unwrap_or("보고되지 않음"),
                ),
            },
            source_basis: source_basis.clone(),
            decision_basis: Vec::new(),
            analysis_basis: vec![gap.analysis_snapshot],
            explicit_inference: false,
            historical_uncertainty: Vec::new(),
            uncertainty: vec![gap.reason.clone()],
        }),
    );
    claims.extend(issues.iter().take(PRIMARY_ISSUE_LIMIT).map(|issue| {
        GeneratedDocumentClaim {
            identity: format!("omission:{}:{}", issue.affected_scope, issue.identity),
            class: ClaimClass::RepositoryObservation,
            text: match locale {
                FixedLocale::English => format!(
                    "{} is affected by {}: {}. Exact omitted count: {}.",
                    issue.affected_scope,
                    projection_issue_kind_label(issue.kind, locale),
                    issue.reason,
                    issue.omitted_count,
                ),
                FixedLocale::Korean => format!(
                    "{}에는 {} 문제가 있습니다. {}. 정확한 생략 수: {}.",
                    issue.affected_scope,
                    projection_issue_kind_label(issue.kind, locale),
                    issue.reason,
                    issue.omitted_count,
                ),
            },
            source_basis: projection
                .source_catalog
                .iter()
                .find(|source| source.source.id.to_string() == issue.identity)
                .map(|source| vec![source.source.id])
                .unwrap_or_default(),
            decision_basis: Vec::new(),
            analysis_basis: Vec::new(),
            explicit_inference: true,
            historical_uncertainty: Vec::new(),
            uncertainty: vec![issue.reason.clone()],
        }
    }));
    let omitted = gaps.len().saturating_sub(PRIMARY_GAP_LIMIT)
        + issues.len().saturating_sub(PRIMARY_ISSUE_LIMIT);
    if omitted > 0 {
        claims.push(GeneratedDocumentClaim {
            identity: "coverage-primary-omission".to_owned(),
            class: ClaimClass::DeterministicDerived,
            text: format!(
                "{} {}.",
                omitted,
                fixed(
                    locale,
                    "additional coverage or omission details remain inspectable in the audit metadata",
                    "개의 추가 coverage 또는 누락 상세가 감사 metadata에서 계속 검사 가능합니다",
                ),
            ),
            source_basis,
            decision_basis: Vec::new(),
            analysis_basis,
            explicit_inference: false,
            historical_uncertainty: Vec::new(),
            uncertainty: Vec::new(),
        });
    }
    section(
        "gaps",
        fixed(
            locale,
            "Coverage, gaps, and omissions",
            "Coverage, 빈틈 및 누락",
        ),
        claims,
    )
}

const fn capability_gap_priority(state: CapabilityState) -> usize {
    match state {
        CapabilityState::Failed => 0,
        CapabilityState::Stale => 1,
        CapabilityState::Partial => 2,
        CapabilityState::Unavailable => 3,
        CapabilityState::Unsupported => 4,
        CapabilityState::Available => 5,
    }
}

fn inference_claim(
    identity: impl Into<String>,
    text: impl Into<String>,
    source_basis: Vec<SourceId>,
) -> GeneratedDocumentClaim {
    GeneratedDocumentClaim {
        identity: identity.into(),
        class: ClaimClass::AgentInterpretation,
        text: text.into(),
        source_basis,
        decision_basis: Vec::new(),
        analysis_basis: Vec::new(),
        explicit_inference: true,
        historical_uncertainty: Vec::new(),
        uncertainty: Vec::new(),
    }
}

fn section(key: &str, title: &str, claims: Vec<GeneratedDocumentClaim>) -> DocumentSection {
    DocumentSection {
        role: DocumentSectionRole::Reading,
        key: key.to_owned(),
        title: title.to_owned(),
        claims,
    }
}

fn evidence_heading(section: &DocumentSection, locale: FixedLocale) -> &str {
    match section.key.as_str() {
        "work-limit-originals" | "work-learning-recall" => &section.title,
        _ => fixed(locale, "Supporting evidence", "뒷받침 근거"),
    }
}

fn bound_rendered_body(body: &mut DocumentBody, locale: FixedLocale) {
    for section in &mut body.sections {
        let limit = if section.key == "timeline" {
            RENDERED_BODY_CLAIM_LIMIT * CHECKPOINT_SEMANTIC_CLAIM_COUNT
        } else {
            RENDERED_BODY_CLAIM_LIMIT
        };
        if section.claims.len() <= limit {
            continue;
        }
        let omitted_count = section.claims.len() - limit;
        section.claims.truncate(limit);
        section.claims.push(inference_claim(
            format!("render-bound:{}", section.key),
            format!(
                "{} {} {}.",
                omitted_count,
                fixed(
                    locale,
                    "additional grounded items are omitted from this rendered section",
                    "개의 추가 근거 항목을 이 렌더링 섹션에서 생략했습니다"
                ),
                fixed(
                    locale,
                    "Full typed grounding remains available to internal callers",
                    "전체 typed grounding은 내부 호출자에게 계속 제공됩니다"
                )
            ),
            Vec::new(),
        ));
    }
}

/// The display catalogue is bounded independently of already materialized Work
/// and Decision reading. Their canonical Source-status witnesses remain exact
/// membership/freshness evidence; neither IDs alone nor prose establish it.
fn document_source_freshness(
    projection: &ProjectProjection,
) -> BTreeMap<SourceId, SourceFreshness> {
    let mut known = projection
        .source_catalog
        .iter()
        .map(|source| (source.source.id, source.freshness))
        .collect::<BTreeMap<_, _>>();
    let work_sources = projection
        .work_history
        .iter()
        .chain(projection.selected_work.iter())
        .chain(&projection.work_overview.current.items)
        .chain(&projection.work_overview.completed.items)
        .chain(&projection.work_overview.remaining.items)
        .chain(&projection.work_overview.next_steps.items)
        .flat_map(|work| &work.reading.evidence_source_status);
    let decision_sources = projection.resume.decisions.iter().flat_map(|decision| {
        decision
            .question_source_status
            .iter()
            .chain(&decision.user_source_status)
            .chain(&decision.recommendation_source_status)
    });
    for source in work_sources
        .chain(decision_sources)
        .chain(&projection.repository_explanation_sources)
        .chain(&projection.work_explanation_sources)
        .filter(|source| source.availability.is_some())
    {
        known
            .entry(source.source_id)
            .and_modify(|freshness| {
                if *freshness != source.freshness {
                    *freshness = SourceFreshness::Unknown;
                }
            })
            .or_insert(source.freshness);
    }
    known
}

fn validate_claim_grounding(
    projection: &ProjectProjection,
    body: &DocumentBody,
) -> Result<(), DocumentError> {
    let valid_sources = document_source_freshness(projection);
    let valid_decisions = projection
        .resume
        .decisions
        .iter()
        .map(|decision| decision.decision_id)
        .collect::<BTreeSet<_>>();
    let valid_analyses = projection
        .resume
        .snapshots
        .iter()
        .map(|snapshot| snapshot.analysis_snapshot)
        .chain(
            projection
                .repository_map
                .entities
                .iter()
                .map(|entity| entity.analysis_snapshot),
        )
        // A readable Repository publication can retain an older, exact analysis
        // basis after a new analysis replaces the current topology. Its admitted
        // evidence, rather than its claim or subject ID alone, witnesses that
        // historical membership. This never selects historical topology.
        .chain(
            projection
                .repository_explanations
                .iter()
                .filter_map(|reading| {
                    let retained = reading
                        .content
                        .as_ref()
                        .filter(|_| reading.state == crate::ExplanationState::Current)?;
                    let crate::ExplanationSubject::Repository(id) = retained.subject else {
                        return None;
                    };
                    retained
                        .evidence
                        .iter()
                        .any(|e| {
                            e.key == "repository_basis"
                                && e.record_kind == "analysis_snapshot"
                                && e.identity == id.to_string()
                                && e.revision == 1
                                && e.field == "repository_scope"
                        })
                        .then_some(id)
                }),
        )
        .collect::<BTreeSet<_>>();
    for claim in body.sections.iter().flat_map(|section| &section.claims) {
        if claim.source_basis.is_empty()
            && claim.decision_basis.is_empty()
            && claim.analysis_basis.is_empty()
            && !claim.explicit_inference
        {
            return Err(DocumentError::new(format!(
                "claim {} has no Source basis or explicit inference marker",
                claim.identity
            )));
        }
        if let Some(source) = claim
            .source_basis
            .iter()
            .find(|source| !valid_sources.contains_key(source))
        {
            return Err(DocumentError::new(format!(
                "claim {} refers to unknown Source {}",
                claim.identity, source
            )));
        }
        if let Some(decision) = claim
            .decision_basis
            .iter()
            .find(|decision| !valid_decisions.contains(decision))
        {
            return Err(DocumentError::new(format!(
                "claim {} refers to omitted Decision {}",
                claim.identity, decision
            )));
        }
        if let Some(analysis) = claim
            .analysis_basis
            .iter()
            .find(|analysis| !valid_analyses.contains(analysis))
        {
            return Err(DocumentError::new(format!(
                "claim {} refers to unknown Analysis Snapshot {}",
                claim.identity, analysis
            )));
        }
    }
    Ok(())
}

fn build_metadata(
    kind: DocumentKind,
    projection: &ProjectProjection,
    request: &DocumentRequest,
    body: &DocumentBody,
) -> DocumentMetadata {
    let mut repository_snapshots = projection
        .resume
        .snapshots
        .iter()
        .map(|snapshot| snapshot.repository_snapshot)
        .chain(
            projection
                .repository_map
                .entities
                .iter()
                .map(|entity| entity.repository_snapshot),
        )
        .chain(
            projection
                .repository_map
                .relations
                .iter()
                .map(|relation| relation.repository_snapshot),
        )
        .chain(
            projection
                .repository_map
                .gaps
                .iter()
                .map(|gap| gap.repository_snapshot),
        )
        .chain(
            projection
                .repository_map
                .capabilities
                .iter()
                .map(|report| report.repository_snapshot),
        )
        .collect::<Vec<_>>();
    repository_snapshots.sort();
    repository_snapshots.dedup();
    let mut analysis_snapshots = body
        .sections
        .iter()
        .flat_map(|section| &section.claims)
        .flat_map(|claim| claim.analysis_basis.iter().copied())
        .chain(
            projection
                .resume
                .snapshots
                .iter()
                .map(|snapshot| snapshot.analysis_snapshot),
        )
        .chain(
            projection
                .repository_map
                .entities
                .iter()
                .map(|entity| entity.analysis_snapshot),
        )
        .chain(
            projection
                .repository_map
                .relations
                .iter()
                .map(|relation| relation.analysis_snapshot),
        )
        .chain(
            projection
                .repository_map
                .gaps
                .iter()
                .map(|gap| gap.analysis_snapshot),
        )
        .collect::<Vec<_>>();
    analysis_snapshots.sort();
    analysis_snapshots.dedup();
    let mut used_source_ids = body
        .sections
        .iter()
        .flat_map(|section| &section.claims)
        .flat_map(|claim| claim.source_basis.iter().copied())
        .collect::<Vec<_>>();
    used_source_ids.sort();
    used_source_ids.dedup();
    let source_freshness = document_source_freshness(projection);
    let used_sources = used_source_ids
        .into_iter()
        .map(|source_id| DocumentSourceBasis {
            source_id,
            freshness: source_freshness
                .get(&source_id)
                .copied()
                .unwrap_or(SourceFreshness::Unknown),
        })
        .collect();
    let included_decisions = projection
        .resume
        .decisions
        .iter()
        .map(|decision| DocumentDecisionBasis {
            decision_id: decision.decision_id,
            revision: decision.revision,
            state: decision.state,
        })
        .collect();
    let requested_destination_basis = request
        .requested_destinations
        .iter()
        .filter(|destination| destination.document_kind == kind)
        .map(|destination| {
            format!(
                "{}:{}",
                output_format_key(destination.output_format),
                destination.path
            )
        })
        .collect();
    DocumentMetadata {
        format_kind: GENERATED_DOCUMENT_FORMAT_KIND.to_owned(),
        format_version: GENERATED_DOCUMENT_METADATA_VERSION,
        document_kind: kind,
        project_id: projection.overview.project_id,
        canonical_revision: projection.overview.canonical_revision,
        canonical_read_fingerprint: projection.canonical_read_fingerprint.clone(),
        generated_at: request.generated_at,
        generator: request.generator.clone(),
        requested_language: request.requested_language.clone(),
        html_language_tag: normalized_html_language_tag(
            &request.requested_language,
            request.fixed_locale,
        ),
        fixed_locale: request.fixed_locale,
        explanations: document_work_items(projection)
            .into_iter()
            .flat_map(|work| {
                [
                    &work.reading.explanations,
                    &work.reading.name_explanations,
                    &work.reading.summary_explanations,
                ]
            })
            .filter_map(|items| {
                crate::explanation_answers(items, &request.requested_language, request.fixed_locale)
                    .provenance
            })
            .chain(projection.resume.decisions.iter().filter_map(|d| {
                crate::decision_answers(d, &request.requested_language, request.fixed_locale)
                    .provenance
            }))
            .chain(
                (kind == DocumentKind::ProjectArchitectureGuide)
                    .then(|| {
                        crate::explanation_answers(
                            &projection.repository_explanations,
                            &request.requested_language,
                            request.fixed_locale,
                        )
                        .provenance
                    })
                    .flatten(),
            )
            .fold(Vec::new(), |mut values, e| {
                if !values
                    .iter()
                    .any(|old: &crate::ExplanationProvenance| old.subject == e.subject)
                {
                    values.push(e);
                }
                values
            }),
        narrative_realization: if fixed_realization_available(request) {
            NarrativeRealizationState::FixedLocale
        } else {
            NarrativeRealizationState::Unavailable {
                reason: "no active-host narrative realizer was supplied for the requested language"
                    .to_owned(),
            }
        },
        repository_snapshots,
        analysis_snapshots,
        included_decisions,
        used_sources,
        capability_coverage: projection.repository_map.capabilities.clone(),
        capability_gaps: projection.repository_map.gaps.clone(),
        omissions: projection.issues.clone(),
        requested_destination_basis,
    }
}

fn generated_document(
    kind: DocumentKind,
    request: &DocumentRequest,
    metadata: DocumentMetadata,
    body: DocumentBody,
) -> Result<GeneratedDocument, DocumentError> {
    let markdown_content = render_markdown(&metadata, &body, metadata.fixed_locale);
    let html_content = render_html(&metadata, &body, metadata.fixed_locale);
    validate_rendered_size(OutputFormat::Markdown, &markdown_content)?;
    validate_rendered_size(OutputFormat::Html, &html_content)?;
    Ok(GeneratedDocument {
        markdown: PublicationArtifact {
            format: OutputFormat::Markdown,
            media_type: "text/markdown; charset=utf-8".to_owned(),
            suggested_file_name: format!("{}.md", kind.slug()),
            requested_destination: destination(request, kind, OutputFormat::Markdown),
            content: markdown_content,
        },
        html: PublicationArtifact {
            format: OutputFormat::Html,
            media_type: "text/html; charset=utf-8".to_owned(),
            suggested_file_name: format!("{}.html", kind.slug()),
            requested_destination: destination(request, kind, OutputFormat::Html),
            content: html_content,
        },
        metadata,
        body,
    })
}

fn fixed_realization_available(request: &DocumentRequest) -> bool {
    let language = request.requested_language.trim().to_ascii_lowercase();
    match request.fixed_locale {
        FixedLocale::English => language == "en" || language.starts_with("en-"),
        FixedLocale::Korean => language == "ko" || language.starts_with("ko-"),
    }
}

fn validate_realized_text(field: &str, value: &str) -> Result<(), DocumentError> {
    if value.trim().is_empty() {
        return Err(DocumentError::new(format!(
            "realized {field} must not be empty"
        )));
    }
    if value.len() > RENDERED_DOCUMENT_FIELD_BYTE_LIMIT {
        return Err(DocumentError::new(format!(
            "realized {field} exceeds the bounded field limit"
        )));
    }
    Ok(())
}

fn narrative_plan_claim(
    claim: &GeneratedDocumentClaim,
    protected_candidates: &[String],
) -> NarrativePlanClaim {
    let matching_terms = protected_candidates
        .iter()
        .filter(|term| claim.text.contains(term.as_str()))
        .collect::<Vec<_>>();
    let protected_terms = matching_terms
        .iter()
        .filter(|term| term.len() <= NARRATIVE_PLAN_PROTECTED_TERM_BYTE_LIMIT)
        .take(NARRATIVE_PLAN_PROTECTED_TERM_LIMIT)
        .map(|term| (*term).clone())
        .collect::<Vec<_>>();
    let omitted_protected_term_count = matching_terms.len() - protected_terms.len();
    let source_text_omission =
        (claim.text.len() > NARRATIVE_PLAN_SOURCE_TEXT_BYTE_LIMIT).then(|| {
            NarrativeSourceTextOmission {
                exact_source_utf8_bytes: claim.text.len(),
                exact_source_character_count: claim.text.chars().count(),
                source_sha256: format!("sha256:{:x}", Sha256::digest(claim.text.as_bytes())),
            }
        });
    let source_text = source_text_omission.as_ref().map_or_else(
        || claim.text.clone(),
        |omission| {
            let representative_terms = if protected_terms.is_empty() {
                "none".to_owned()
            } else {
                protected_terms.join(", ")
            };
            let remainder = format!(
                "[bounded source remainder; exact source UTF-8 bytes={}; exact source characters={}; source digest={}; representative protected terms=[{}]; omitted protected terms={}; full typed claim remains available from its grounding basis]",
                omission.exact_source_utf8_bytes,
                omission.exact_source_character_count,
                omission.source_sha256,
                representative_terms,
                omitted_protected_term_count,
            );
            bounded_semantic_text(
                &claim.text,
                NARRATIVE_PLAN_SOURCE_TEXT_BYTE_LIMIT,
                "[bounded semantic excerpt]\n",
                &remainder,
            )
        },
    );
    debug_assert!(source_text.len() <= NARRATIVE_PLAN_SOURCE_TEXT_BYTE_LIMIT);

    NarrativePlanClaim {
        identity: claim.identity.clone(),
        source_text,
        source_text_omission,
        protected_terms,
        omitted_protected_term_count,
        class: claim.class,
        source_basis: claim.source_basis.clone(),
        decision_basis: claim.decision_basis.clone(),
        analysis_basis: claim.analysis_basis.clone(),
    }
}

fn protected_candidates(projection: &ProjectProjection) -> Vec<String> {
    let mut values = projection
        .repository_map
        .entities
        .iter()
        .flat_map(|entity| {
            let mut values = vec![entity.identity.clone(), entity.display_name.clone()];
            if let Some(range) = &entity.source_range {
                values.push(range.locator.clone());
            }
            values
        })
        .chain(projection.decision_context_code.iter().flat_map(|link| {
            link.declared_paths
                .iter()
                .chain(&link.declared_components)
                .chain(&link.related_code_entities)
                .cloned()
        }))
        .filter(|value| !value.trim().is_empty())
        .collect::<Vec<_>>();
    values.sort();
    values.dedup();
    values
}

fn narrative_plan_fingerprint(
    kind: DocumentKind,
    request: &DocumentRequest,
    body: &DocumentBody,
    sections: &[NarrativePlanSection],
) -> String {
    let mut digest = Sha256::new();
    hash_plan_field(&mut digest, kind.slug());
    hash_plan_field(&mut digest, &request.requested_language);
    hash_plan_field(&mut digest, &projection_locale_key(request.fixed_locale));
    hash_plan_field(&mut digest, &body.title);
    for section in sections {
        hash_plan_field(&mut digest, &section.key);
        hash_plan_field(&mut digest, &section.source_title);
        for claim in &section.claims {
            hash_plan_field(&mut digest, &claim.identity);
            hash_plan_field(&mut digest, &claim.source_text);
            if let Some(omission) = &claim.source_text_omission {
                hash_plan_field(&mut digest, "source-text-omitted");
                hash_plan_field(&mut digest, &omission.exact_source_utf8_bytes.to_string());
                hash_plan_field(
                    &mut digest,
                    &omission.exact_source_character_count.to_string(),
                );
                hash_plan_field(&mut digest, &omission.source_sha256);
            } else {
                hash_plan_field(&mut digest, "source-text-complete");
            }
            hash_plan_field(&mut digest, &claim.omitted_protected_term_count.to_string());
            hash_plan_field(&mut digest, &format!("{:?}", claim.class));
            for source in &claim.source_basis {
                hash_plan_field(&mut digest, &source.to_string());
            }
            for decision in &claim.decision_basis {
                hash_plan_field(&mut digest, &decision.to_string());
            }
            for analysis in &claim.analysis_basis {
                hash_plan_field(&mut digest, &analysis.to_string());
            }
            for term in &claim.protected_terms {
                hash_plan_field(&mut digest, term);
            }
        }
    }
    format!("sha256:{:x}", digest.finalize())
}

fn hash_plan_field(digest: &mut Sha256, value: &str) {
    digest.update(value.len().to_le_bytes());
    digest.update(value.as_bytes());
}

fn projection_locale_key(locale: FixedLocale) -> String {
    match locale {
        FixedLocale::English => "en",
        FixedLocale::Korean => "ko",
    }
    .to_owned()
}

fn render_markdown(
    metadata: &DocumentMetadata,
    body: &DocumentBody,
    locale: FixedLocale,
) -> String {
    let work_targets = document_work_targets(body);
    let mut output = String::new();
    output.push_str("# ");
    output.push_str(&escape_markdown(&bounded_rendered_field(
        &body.title,
        "document title",
        locale,
    )));
    output.push_str("\n\n");
    for section in &body.sections {
        if section.role == DocumentSectionRole::Evidence && section.key == "timeline" {
            output.push_str("## ");
            output.push_str(&escape_markdown(&bounded_rendered_field(
                &section.title,
                "section title",
                locale,
            )));
            let count = section
                .claims
                .iter()
                .filter(|claim| {
                    claim.identity.starts_with("checkpoint:") && claim.identity.ends_with(":work")
                })
                .count();
            output.push_str(&match locale {
                FixedLocale::English => {
                    format!("\n\nThis document includes {count} Checkpoint records. ")
                }
                FixedLocale::Korean => format!("\n\n이 문서의 체크포인트 기록은 {count}개입니다. "),
            });
            let path = if matches!(
                &metadata.narrative_realization,
                NarrativeRealizationState::FixedLocale
            ) {
                fixed(locale,
                    "Read their original directions and verification in the matching HTML or the audit JSON from `--with-audit`.",
                    "당시 지시와 검증은 같은 HTML 문서 또는 `--with-audit`로 내보낸 감사 JSON에서 확인할 수 있습니다.")
            } else {
                fixed(locale,
                    "Read their original directions and verification in the HTML with the same plan and body fingerprints.",
                    "당시 지시와 검증은 계획과 본문 지문이 같은 HTML에서 확인할 수 있습니다.")
            };
            output.push_str(path);
            output.push_str("\n\n");
            continue;
        }
        if section.role == DocumentSectionRole::Evidence {
            output.push_str("<details><summary>");
            output.push_str(&escape_html(evidence_heading(section, locale)));
            output.push_str("</summary>\n\n");
        }
        output.push_str("## ");
        output.push_str(&escape_markdown(&bounded_rendered_field(
            &section.title,
            "section title",
            locale,
        )));
        output.push_str("\n\n");
        if section.claims.is_empty() {
            output.push_str(empty_section_label(&section.key, locale));
            output.push_str("\n\n");
        }
        for claim in &section.claims {
            if let Some(id) = claim_work_target(claim, &work_targets) {
                output.push_str(&format!("<a id=\"work-{id}\"></a>\n\n"));
            }
            output.push_str("- ");
            if claim.explicit_inference {
                output.push_str("**[");
                output.push_str(fixed(locale, "Inference", "추론"));
                output.push_str("]** ");
            }
            output.push_str(&render_markdown_claim(
                &bounded_rendered_field(&claim.text, "claim text", locale),
                if section.role == DocumentSectionRole::Reading {
                    Some((&work_targets, locale))
                } else {
                    None
                },
            ));
            if !claim.uncertainty.is_empty() {
                output.push_str("  \n  ");
                output.push_str(fixed(
                    locale,
                    "Known limit or uncertainty: ",
                    "알려진 한계 또는 불확실성: ",
                ));
                output.push_str(&escape_markdown(&bounded_rendered_field(
                    &claim.uncertainty.join("; "),
                    "claim uncertainty",
                    locale,
                )));
            }
            output.push('\n');
        }
        output.push('\n');
        if section.role == DocumentSectionRole::Evidence {
            output.push_str("\n</details>\n\n");
        }
    }
    render_metadata_markdown(&mut output, metadata, body, locale);
    output
}

fn render_html(metadata: &DocumentMetadata, body: &DocumentBody, locale: FixedLocale) -> String {
    let work_targets = document_work_targets(body);
    let mut output = String::from("<!doctype html><html lang=\"");
    output.push_str(&metadata.html_language_tag);
    output.push_str(
        "\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><style>body{font-family:system-ui,sans-serif;max-width:72rem;margin:2rem auto;padding:0 1rem;line-height:1.5;color:#17202a}dl{display:grid;grid-template-columns:max-content 1fr;gap:.25rem 1rem}dt{font-weight:700}.claim{border-left:.3rem solid #667085;padding:.6rem 1rem;margin:.75rem 0;background:#f8fafc}.claim p{white-space:pre-wrap;overflow-wrap:anywhere}.basis,.uncertainty,.audit-meta{color:#475467;font-size:.92rem}.inference{font-weight:700;color:#9a3412}.audit{margin-top:2rem;border-top:1px solid #d0d5dd;padding-top:1rem}.audit>summary{cursor:pointer;font-weight:700}.audit-claim{padding:.5rem 0;border-top:1px solid #e4e7ec}code{overflow-wrap:anywhere}</style><title>",
    );
    output.push_str(&escape_html(&bounded_rendered_field(
        &body.title,
        "document title",
        locale,
    )));
    output.push_str("</title></head><body><main><h1>");
    output.push_str(&escape_html(&bounded_rendered_field(
        &body.title,
        "document title",
        locale,
    )));
    output.push_str("</h1>");
    for section in &body.sections {
        if section.role == DocumentSectionRole::Evidence {
            output.push_str("<details class=\"supporting-evidence\"><summary>");
            output.push_str(&escape_html(evidence_heading(section, locale)));
            output.push_str("</summary>");
        }
        output.push_str("<section data-section=\"");
        output.push_str(&escape_html(&bounded_rendered_field(
            &section.key,
            "section identity",
            locale,
        )));
        output.push_str("\"><h2>");
        output.push_str(&escape_html(&bounded_rendered_field(
            &section.title,
            "section title",
            locale,
        )));
        output.push_str("</h2>");
        if section.claims.is_empty() {
            output.push_str("<p>");
            output.push_str(&escape_html(empty_section_label(&section.key, locale)));
            output.push_str("</p>");
        }
        for claim in &section.claims {
            if let Some(id) = claim_work_target(claim, &work_targets) {
                output.push_str(&format!("<article class=\"claim\" id=\"work-{id}\">"));
            } else {
                output.push_str("<article class=\"claim\">");
            }
            if claim.explicit_inference {
                output.push_str("<span class=\"inference\">[");
                output.push_str(&escape_html(fixed(locale, "Inference", "추론")));
                output.push_str("]</span> ");
            }
            let mut fenced = false;
            for paragraph in claim.text.split("\n\n") {
                output.push_str("<p>");
                for line in paragraph.split_inclusive('\n') {
                    if line.starts_with("```") {
                        fenced = if fenced { line.trim() != "```" } else { true };
                        output.push_str(&escape_html(line));
                    } else if !fenced && section.role == DocumentSectionRole::Reading {
                        output.push_str(&render_work_references(line, &work_targets, locale, true));
                    } else {
                        output.push_str(&escape_html(line));
                    }
                }
                output.push_str("</p>");
            }
            if !claim.uncertainty.is_empty() {
                output.push_str("<div class=\"uncertainty\"><strong>");
                output.push_str(&escape_html(fixed(
                    locale,
                    "Known limit or uncertainty:",
                    "알려진 한계 또는 불확실성:",
                )));
                output.push_str("</strong> ");
                output.push_str(&escape_html(&bounded_rendered_field(
                    &claim.uncertainty.join("; "),
                    "claim uncertainty",
                    locale,
                )));
                output.push_str("</div>");
            }
            output.push_str("</article>");
        }
        output.push_str("</section>");
        if section.role == DocumentSectionRole::Evidence {
            output.push_str("</details>");
        }
    }
    render_metadata_html(&mut output, metadata, body, locale);
    output.push_str("</main></body></html>\n");
    output
}

fn render_metadata_markdown(
    output: &mut String,
    metadata: &DocumentMetadata,
    body: &DocumentBody,
    locale: FixedLocale,
) {
    output.push_str("## ");
    output.push_str(fixed(
        locale,
        "Grounding and audit appendix",
        "Grounding 및 감사 부록",
    ));
    output.push_str("\n\n");
    let sources = [
        SourceFreshness::Current,
        SourceFreshness::Stale,
        SourceFreshness::Unavailable,
        SourceFreshness::Unknown,
    ]
    .into_iter()
    .map(|state| {
        let count = metadata
            .used_sources
            .iter()
            .filter(|source| source.freshness == state)
            .count();
        format!("{}={count}", source_freshness_label(state, locale))
    })
    .collect::<Vec<_>>()
    .join(", ");
    for (label, value) in [
        (
            fixed(locale, "metadata version", "메타데이터 버전"),
            metadata.format_version.to_string(),
        ),
        (
            fixed(locale, "canonical revision", "정식 리비전"),
            metadata.canonical_revision.to_string(),
        ),
        (
            fixed(locale, "requested language", "요청 언어"),
            metadata.requested_language.clone(),
        ),
        (
            fixed(locale, "generator", "생성기"),
            generator_label(&metadata.generator),
        ),
        (
            fixed(locale, "narrative realization", "서술 실현"),
            narrative_realization_label(&metadata.narrative_realization, locale),
        ),
        (fixed(locale, "used Sources", "사용한 Source"), sources),
        (
            fixed(locale, "included Decisions", "포함된 결정"),
            metadata.included_decisions.len().to_string(),
        ),
        (
            fixed(locale, "Analysis Snapshots", "분석 스냅샷"),
            metadata.analysis_snapshots.len().to_string(),
        ),
        (
            fixed(locale, "explanation publications", "설명 게시"),
            metadata.explanations.len().to_string(),
        ),
        (
            fixed(locale, "capability coverage", "기능 범위"),
            coverage_summary(&metadata.capability_coverage, locale),
        ),
        (
            fixed(locale, "known gaps", "알려진 빈틈"),
            gap_summary(&metadata.capability_gaps, locale),
        ),
        (
            fixed(locale, "omissions", "생략"),
            omission_summary(&metadata.omissions, locale),
        ),
    ] {
        output.push_str("- **");
        output.push_str(label);
        output.push_str(":** ");
        output.push_str(&escape_markdown(&bounded_rendered_field(
            &value,
            "metadata value",
            locale,
        )));
        output.push('\n');
    }
    output.push('\n');
    if !metadata.explanations.is_empty() {
        output.push_str(fixed(
            locale,
            "Generator identities for explanations are self-reported. The publication records indicate whether semantic approval has been established.\n\n",
            "설명 생성기 식별 정보는 자체 보고입니다. 의미 검토의 승인 여부는 게시 기록에 표시됩니다.\n\n",
        ));
    }
    let claims = body
        .sections
        .iter()
        .flat_map(|section| &section.claims)
        .collect::<Vec<_>>();
    let source_grounded = claims
        .iter()
        .filter(|claim| !claim.source_basis.is_empty())
        .count();
    let decision_grounded = claims
        .iter()
        .filter(|claim| !claim.decision_basis.is_empty())
        .count();
    let analysis_grounded = claims
        .iter()
        .filter(|claim| !claim.analysis_basis.is_empty())
        .count();
    let inferred = claims
        .iter()
        .filter(|claim| claim.explicit_inference)
        .count();
    let historical = claims
        .iter()
        .filter(|claim| !claim.historical_uncertainty.is_empty())
        .count();
    output.push_str("### ");
    output.push_str(fixed(locale, "Grounding summary", "Grounding 요약"));
    output.push_str("\n\n");
    output.push_str(&format!(
        "- {}={}; {}={}; {}={}; {}={}; {}={}; {}={}\n",
        fixed(locale, "claims", "주장"),
        claims.len(),
        fixed(locale, "Source-grounded", "Source 근거"),
        source_grounded,
        fixed(locale, "Decision-grounded", "Decision 근거"),
        decision_grounded,
        fixed(locale, "Analysis-grounded", "Analysis 근거"),
        analysis_grounded,
        fixed(locale, "explicit inferences", "명시적 추론"),
        inferred,
        fixed(locale, "historical ambiguity records", "과거 모호성 기록"),
        historical,
    ));
    let detail = match metadata.narrative_realization {
        NarrativeRealizationState::HostRealized { .. } => fixed(
            locale,
            "- For detailed evidence, use the HTML audit disclosure with the matching plan and body fingerprints above.\n",
            "- 상세 근거는 위의 계획 및 본문 지문이 일치하는 HTML의 감사 부록에서 확인할 수 있습니다.\n",
        ),
        _ => fixed(
            locale,
            "- For detailed claim and publication evidence, use the HTML audit disclosure or export Markdown with `--with-audit`. The audit JSON includes the structured `GeneratedDocument.body` and its publication metadata.\n",
            "- 주장별 상세 근거와 게시 이력은 HTML 감사 부록에서 확인하거나 `--with-audit`로 Markdown과 함께 내보낼 수 있습니다. 감사 JSON은 구조화된 `GeneratedDocument.body`와 게시 메타데이터를 담습니다.\n",
        ),
    };
    output.push_str(detail);
    output.push('\n');
}

fn render_metadata_html(
    output: &mut String,
    metadata: &DocumentMetadata,
    body: &DocumentBody,
    locale: FixedLocale,
) {
    output.push_str("<details class=\"audit\" data-section=\"grounding-audit\"><summary>");
    output.push_str(&escape_html(fixed(
        locale,
        "Grounding and audit appendix",
        "Grounding 및 감사 부록",
    )));
    output.push_str("</summary><p class=\"audit-meta\">");
    output.push_str(&escape_html(fixed(
        locale,
        "Bounded technical basis for this document.",
        "이 문서의 범위 제한 기술 근거입니다.",
    )));
    output.push_str("</p><dl>");
    for (label, value) in metadata_pairs(metadata, locale) {
        output.push_str("<dt>");
        output.push_str(&escape_html(label));
        output.push_str("</dt><dd>");
        output.push_str(&escape_html(&bounded_rendered_field(
            &value,
            "metadata value",
            locale,
        )));
        output.push_str("</dd>");
    }
    output.push_str("</dl>");
    for explanation in &metadata.explanations {
        output.push_str(&format!(
            "<pre class=\"explanation-provenance\">{}</pre>",
            escape_html(&format!("{explanation:?}"))
        ));
    }
    output.push_str("<h3>");
    output.push_str(&escape_html(fixed(
        locale,
        "Direct claim basis",
        "직접 주장 근거",
    )));
    output.push_str("</h3>");
    for claim in body.sections.iter().flat_map(|section| &section.claims) {
        output.push_str("<article class=\"audit-claim\" data-claim-id=\"");
        output.push_str(&escape_html(&bounded_rendered_field(
            &claim.identity,
            "claim identity",
            locale,
        )));
        output.push_str("\"><strong>");
        output.push_str(&escape_html(&bounded_rendered_field(
            &claim.identity,
            "claim identity",
            locale,
        )));
        output.push_str("</strong> · ");
        output.push_str(claim_class_label(claim.class, locale));
        output.push_str("<div class=\"basis\">");
        output.push_str(&escape_html(&bounded_rendered_field(
            &claim_basis(claim),
            "claim basis",
            locale,
        )));
        output.push_str("</div>");
        if !claim.historical_uncertainty.is_empty() {
            output.push_str("<div class=\"uncertainty\"><strong>");
            output.push_str(&escape_html(fixed(
                locale,
                "Resolved Question ambiguity:",
                "해결된 Question 모호성:",
            )));
            output.push_str("</strong> ");
            output.push_str(&escape_html(&bounded_rendered_field(
                &claim.historical_uncertainty.join("; "),
                "historical claim uncertainty",
                locale,
            )));
            output.push_str("</div>");
        }
        output.push_str("</article>");
    }
    output.push_str("</details>");
}

fn metadata_pairs(metadata: &DocumentMetadata, locale: FixedLocale) -> Vec<(&'static str, String)> {
    let repository_snapshots = metadata
        .repository_snapshots
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    let analysis_snapshots = metadata
        .analysis_snapshots
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    let decisions = metadata
        .included_decisions
        .iter()
        .map(|decision| {
            format!(
                "{}@{}:{}",
                decision.decision_id,
                decision.revision,
                brief_decision_state_label(decision.state, locale)
            )
        })
        .collect::<Vec<_>>();
    let sources = metadata
        .used_sources
        .iter()
        .map(|source| {
            format!(
                "{}:{}",
                source.source_id,
                source_freshness_label(source.freshness, locale)
            )
        })
        .collect::<Vec<_>>();
    vec![
        (
            fixed(locale, "format", "형식"),
            format!("{}@{}", metadata.format_kind, metadata.format_version),
        ),
        (
            fixed(locale, "document", "문서"),
            document_kind_label(metadata.document_kind, locale).to_owned(),
        ),
        (
            fixed(locale, "project", "프로젝트"),
            metadata.project_id.to_string(),
        ),
        (
            fixed(locale, "canonical revision", "정식 리비전"),
            metadata.canonical_revision.to_string(),
        ),
        (
            fixed(locale, "generated at", "생성 시각"),
            metadata.generated_at.as_unix_micros().to_string(),
        ),
        (
            fixed(locale, "generator", "생성기"),
            generator_label(&metadata.generator),
        ),
        (
            fixed(locale, "requested language", "요청 언어"),
            metadata.requested_language.clone(),
        ),
        (
            fixed(locale, "narrative realization", "서술 실현"),
            narrative_realization_label(&metadata.narrative_realization, locale),
        ),
        (
            fixed(locale, "HTML language tag", "HTML 언어 태그"),
            metadata.html_language_tag.clone(),
        ),
        (
            fixed(locale, "repository snapshots", "저장소 스냅샷"),
            bounded_rendered_list(&repository_snapshots, locale),
        ),
        (
            fixed(locale, "analysis snapshots", "분석 스냅샷"),
            bounded_rendered_list(&analysis_snapshots, locale),
        ),
        (
            fixed(locale, "included Decisions", "포함된 결정"),
            bounded_rendered_list(&decisions, locale),
        ),
        (
            fixed(locale, "used Sources", "사용한 Source"),
            bounded_rendered_list(&sources, locale),
        ),
        (
            fixed(locale, "capability coverage", "기능 범위"),
            coverage_summary(&metadata.capability_coverage, locale),
        ),
        (
            fixed(locale, "known gaps", "알려진 빈틈"),
            gap_summary(&metadata.capability_gaps, locale),
        ),
        (
            fixed(locale, "omissions", "생략"),
            omission_summary(&metadata.omissions, locale),
        ),
        (
            fixed(locale, "requested destinations", "요청 대상"),
            bounded_rendered_list(&metadata.requested_destination_basis, locale),
        ),
    ]
}

fn generator_label(generator: &GeneratorIdentity) -> String {
    format!(
        "{}; agent={}; model={}",
        generator.generator,
        generator.agent.as_deref().unwrap_or("—"),
        generator.model.as_deref().unwrap_or("—"),
    )
}

fn narrative_realization_label(state: &NarrativeRealizationState, locale: FixedLocale) -> String {
    match state {
        NarrativeRealizationState::FixedLocale => {
            fixed(locale, "fixed locale body", "고정 locale 본문").to_owned()
        }
        NarrativeRealizationState::Unavailable { reason } => {
            format!("{}: {reason}", fixed(locale, "unavailable", "사용 불가"))
        }
        NarrativeRealizationState::HostRealized {
            plan_fingerprint,
            body_fingerprint,
            requested_language,
        } => format!(
            "{}: language={requested_language}; plan={plan_fingerprint}; body={body_fingerprint}",
            fixed(locale, "active-host realized", "현재 host 실현")
        ),
    }
}

fn claim_basis(claim: &GeneratedDocumentClaim) -> String {
    format!(
        "claim={}; sources=[{}]; decisions=[{}]; analyses=[{}]",
        claim.identity,
        join_display(&claim.source_basis),
        join_display(&claim.decision_basis),
        join_display(&claim.analysis_basis)
    )
}

fn destination(
    request: &DocumentRequest,
    kind: DocumentKind,
    format: OutputFormat,
) -> Option<String> {
    request
        .requested_destinations
        .iter()
        .find(|destination| {
            destination.document_kind == kind && destination.output_format == format
        })
        .map(|destination| destination.path.clone())
}

const fn output_format_key(format: OutputFormat) -> &'static str {
    match format {
        OutputFormat::Markdown => "markdown",
        OutputFormat::Html => "html",
    }
}

fn join_display<T: fmt::Display>(values: &[T]) -> String {
    values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

fn bounded_rendered_field(value: &str, field: &str, locale: FixedLocale) -> String {
    if field == "claim text" || value.len() <= RENDERED_DOCUMENT_FIELD_BYTE_LIMIT {
        return value.to_owned();
    }
    format!(
        "[{}: {}; {}={}; {}={}]",
        fixed(locale, "omitted oversized field", "크기 초과 필드 생략"),
        field,
        fixed(locale, "exact UTF-8 bytes", "정확한 UTF-8 바이트"),
        value.len(),
        fixed(locale, "rendered byte limit", "렌더링 바이트 제한"),
        RENDERED_DOCUMENT_FIELD_BYTE_LIMIT
    )
}

fn bounded_semantic_text(value: &str, limit: usize, heading: &str, remainder: &str) -> String {
    let fixed_bytes = heading.len() + remainder.len() + 4;
    let available = limit.saturating_sub(fixed_bytes);
    let prefix = meaningful_utf8_prefix(value, available);
    let ellipsis = if prefix.len() < value.len() {
        "…\n"
    } else {
        "\n"
    };
    let rendered = format!("{heading}{prefix}{ellipsis}{remainder}");
    debug_assert!(rendered.len() <= limit);
    rendered
}

fn meaningful_utf8_prefix(value: &str, byte_limit: usize) -> &str {
    if value.len() <= byte_limit {
        return value.trim_end();
    }
    let mut end = byte_limit.min(value.len());
    while !value.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    let candidate = &value[..end];
    let minimum = candidate.len() / 3;
    let structured_end = ["\n\n", "\n", ". ", "! ", "? ", "; "]
        .iter()
        .filter_map(|delimiter| {
            candidate
                .rfind(delimiter)
                .map(|position| position + delimiter.trim_end().len())
        })
        .filter(|position| *position >= minimum)
        .max();
    let end = structured_end.or_else(|| {
        candidate
            .rfind(char::is_whitespace)
            .filter(|position| *position >= minimum)
    });
    end.map_or(candidate, |position| &candidate[..position])
        .trim_end()
}

fn normalized_html_language_tag(requested: &str, locale: FixedLocale) -> String {
    let fallback = match locale {
        FixedLocale::English => "en",
        FixedLocale::Korean => "ko",
    };
    let candidate = requested.trim().replace('_', "-");
    if candidate.is_empty() || candidate.len() > 63 || !candidate.is_ascii() {
        return fallback.to_owned();
    }
    let subtags = candidate.split('-').collect::<Vec<_>>();
    let Some(language) = subtags.first() else {
        return fallback.to_owned();
    };
    if !(2..=8).contains(&language.len())
        || !language.bytes().all(|byte| byte.is_ascii_alphabetic())
    {
        return fallback.to_owned();
    }
    if subtags.iter().skip(1).any(|subtag| {
        subtag.is_empty()
            || subtag.len() > 8
            || !subtag.bytes().all(|byte| byte.is_ascii_alphanumeric())
    }) || subtags.last().is_some_and(|subtag| subtag.len() == 1)
    {
        return fallback.to_owned();
    }

    let mut normalized = Vec::with_capacity(subtags.len());
    normalized.push(language.to_ascii_lowercase());
    for subtag in subtags.into_iter().skip(1) {
        let value = if subtag.len() == 4 && subtag.bytes().all(|byte| byte.is_ascii_alphabetic()) {
            let mut value = subtag.to_ascii_lowercase();
            value.replace_range(0..1, &subtag[0..1].to_ascii_uppercase());
            value
        } else if (subtag.len() == 2 && subtag.bytes().all(|byte| byte.is_ascii_alphabetic()))
            || (subtag.len() == 3 && subtag.bytes().all(|byte| byte.is_ascii_digit()))
        {
            subtag.to_ascii_uppercase()
        } else {
            subtag.to_ascii_lowercase()
        };
        normalized.push(value);
    }
    normalized.join("-")
}

fn bounded_rendered_list(values: &[String], locale: FixedLocale) -> String {
    if values.is_empty() {
        return fixed(locale, "none", "없음").to_owned();
    }
    let mut rendered = values
        .iter()
        .take(RENDERED_METADATA_ITEM_LIMIT)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let omitted = values.len().saturating_sub(RENDERED_METADATA_ITEM_LIMIT);
    if omitted > 0 {
        rendered.push_str(&format!(
            "; {} {}",
            omitted,
            fixed(
                locale,
                "additional items omitted from rendered metadata",
                "개 추가 항목을 렌더링 메타데이터에서 생략"
            )
        ));
    }
    rendered
}

fn coverage_summary(reports: &[CapabilityReport], locale: FixedLocale) -> String {
    let values = reports
        .iter()
        .map(|report| {
            format!(
                "{}/{}/{}={} files:{} entities:{} relations:{}",
                optional_language_label(report.language.as_ref(), locale),
                capability_label(report.capability, locale),
                report.area.path,
                capability_state_label(report.state, locale),
                report.coverage.covered_file_count,
                report.coverage.covered_entity_count,
                report.coverage.covered_relation_count
            )
        })
        .collect::<Vec<_>>();
    bounded_rendered_list(&values, locale)
}

fn gap_summary(gaps: &[CapabilityGap], locale: FixedLocale) -> String {
    let values = gaps
        .iter()
        .map(|gap| {
            format!(
                "{}/{}/{}={}: {}",
                optional_language_label(gap.language.as_ref(), locale),
                capability_label(gap.capability, locale),
                gap.area,
                capability_state_label(gap.state, locale),
                gap.reason
            )
        })
        .collect::<Vec<_>>();
    bounded_rendered_list(&values, locale)
}

fn omission_summary(issues: &[ProjectionIssue], locale: FixedLocale) -> String {
    let bounded = issues
        .iter()
        .filter(|issue| issue.omitted_count > 0)
        .map(|issue| {
            format!(
                "{}: {}={}",
                issue.affected_scope,
                fixed(locale, "exact omitted count", "정확한 생략 수"),
                issue.omitted_count
            )
        })
        .collect::<Vec<_>>();
    let mut other_counts = BTreeMap::<&'static str, usize>::new();
    for issue in issues.iter().filter(|issue| issue.omitted_count == 0) {
        *other_counts
            .entry(projection_issue_kind_label(issue.kind, locale))
            .or_default() += 1;
    }
    let mut values = bounded;
    values.extend(other_counts.into_iter().map(|(kind, count)| {
        format!(
            "{}: {} {}",
            kind,
            count,
            fixed(locale, "reported issues", "건의 보고된 문제")
        )
    }));
    if values.is_empty() {
        return fixed(locale, "none", "없음").to_owned();
    }
    values.join("; ")
}

const fn claim_class_label(class: ClaimClass, locale: FixedLocale) -> &'static str {
    match class {
        ClaimClass::CanonicalContext => fixed(locale, "Canonical Context", "정식 맥락"),
        ClaimClass::RepositoryObservation => fixed(locale, "Repository Observation", "저장소 관찰"),
        ClaimClass::StructuralFact => fixed(locale, "Structural Fact", "구조 사실"),
        ClaimClass::SemanticResult => fixed(locale, "Semantic Result", "의미 분석 결과"),
        ClaimClass::DeterministicDerived => {
            fixed(locale, "Deterministic Explanation", "결정적 설명")
        }
        ClaimClass::AgentInterpretation => fixed(locale, "Agent Interpretation", "에이전트 해석"),
    }
}

const fn document_kind_label(kind: DocumentKind, locale: FixedLocale) -> &'static str {
    match kind {
        DocumentKind::ProjectArchitectureGuide => fixed(
            locale,
            "Project & Architecture Guide",
            "프로젝트 및 아키텍처 가이드",
        ),
        DocumentKind::DecisionReport => fixed(locale, "Decision Report", "결정 보고서"),
        DocumentKind::ImplementationPlan => fixed(locale, "Implementation Plan", "구현 계획"),
        DocumentKind::HandoffResume => fixed(locale, "Handoff / Resume", "인계 / 재개"),
    }
}

fn decision_choice_label(choice: &DecisionChoice, locale: FixedLocale) -> String {
    match choice {
        DecisionChoice::Alternative { alternative_key } => format!(
            "{}: {}",
            fixed(locale, "alternative", "대안"),
            alternative_key
        ),
        DecisionChoice::Delegation { delegate_to } => format!(
            "{}: {}",
            fixed(locale, "delegated to", "위임 대상"),
            delegate_to
        ),
    }
}

pub(crate) fn decision_choice_attribution(decision: &BriefDecision, locale: FixedLocale) -> String {
    match decision.chosen_alternative_key.as_deref() {
        Some(key) => decision
            .displayed_alternatives
            .iter()
            .find(|alternative| alternative.key == key)
            .map_or_else(
                || decision_choice_label(&decision.choice, locale),
                |alternative| format!("{} [{}]", alternative.label, alternative.key),
            ),
        None => decision_choice_label(&decision.choice, locale),
    }
}

pub(crate) fn recommendation_attribution(decision: &BriefDecision, locale: FixedLocale) -> String {
    decision
        .recommended_alternative_key
        .as_deref()
        .map(|key| {
            decision
                .displayed_alternatives
                .iter()
                .find(|alternative| alternative.key == key)
                .map_or_else(
                    || format!("{} [{}]", fixed(locale, "alternative", "대안"), key),
                    |alternative| format!("{} [{}]", alternative.label, alternative.key),
                )
        })
        .unwrap_or_else(|| fixed(locale, "none recorded", "기록 없음").to_owned())
}

pub(crate) fn alternative_consequences(decision: &BriefDecision, locale: FixedLocale) -> String {
    if decision.displayed_alternatives.is_empty() {
        return fixed(locale, "none recorded", "기록 없음").to_owned();
    }
    decision
        .displayed_alternatives
        .iter()
        .map(|alternative| {
            format!(
                "{} [{}]: {}",
                alternative.label, alternative.key, alternative.consequence
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

pub(crate) const fn brief_decision_state_label(
    state: BriefDecisionState,
    locale: FixedLocale,
) -> &'static str {
    match state {
        BriefDecisionState::Current => fixed(locale, "current", "현재 적용"),
        BriefDecisionState::StaleBasis => fixed(locale, "stale basis", "오래된 근거"),
        BriefDecisionState::ReviewRequired => fixed(locale, "review required", "검토 필요"),
        BriefDecisionState::Superseded => fixed(locale, "superseded", "대체됨"),
        BriefDecisionState::UnavailableBasis => {
            fixed(locale, "basis unavailable", "근거 사용 불가")
        }
    }
}

const fn source_freshness_label(state: SourceFreshness, locale: FixedLocale) -> &'static str {
    match state {
        SourceFreshness::Current => fixed(locale, "current", "현재"),
        SourceFreshness::Stale => fixed(locale, "stale", "오래됨"),
        SourceFreshness::Unavailable => fixed(locale, "unavailable", "사용 불가"),
        SourceFreshness::Unknown => fixed(locale, "unknown", "알 수 없음"),
    }
}

const fn capability_label(capability: Capability, locale: FixedLocale) -> &'static str {
    match capability {
        Capability::Inventory => fixed(locale, "inventory", "목록"),
        Capability::AgentAssisted => fixed(locale, "agent-assisted", "에이전트 보조"),
        Capability::Structural => fixed(locale, "structural", "구조 분석"),
        Capability::Semantic => fixed(locale, "semantic", "의미 분석"),
        Capability::Ecosystem => fixed(locale, "ecosystem", "생태계 분석"),
    }
}

const fn capability_key(capability: Capability) -> &'static str {
    match capability {
        Capability::Inventory => "inventory",
        Capability::AgentAssisted => "agent_assisted",
        Capability::Structural => "structural",
        Capability::Semantic => "semantic",
        Capability::Ecosystem => "ecosystem",
    }
}

const fn capability_state_label(state: CapabilityState, locale: FixedLocale) -> &'static str {
    match state {
        CapabilityState::Available => fixed(locale, "available", "사용 가능"),
        CapabilityState::Unavailable => fixed(locale, "unavailable", "사용 불가"),
        CapabilityState::Unsupported => fixed(locale, "unsupported", "지원하지 않음"),
        CapabilityState::Partial => fixed(locale, "partial", "일부 가능"),
        CapabilityState::Failed => fixed(locale, "failed", "실패"),
        CapabilityState::Stale => fixed(locale, "stale", "오래됨"),
    }
}

fn optional_language_label(language: Option<&Language>, locale: FixedLocale) -> String {
    language.map_or_else(
        || fixed(locale, "all languages", "모든 언어").to_owned(),
        |value| language_label(value, locale),
    )
}

fn language_label(language: &Language, locale: FixedLocale) -> String {
    match language {
        Language::Java => "Java".to_owned(),
        Language::Python => "Python".to_owned(),
        Language::JavaScript => "JavaScript".to_owned(),
        Language::TypeScript => "TypeScript".to_owned(),
        Language::C => "C".to_owned(),
        Language::Cpp => "C++".to_owned(),
        Language::Rust => "Rust".to_owned(),
        Language::Markdown => "Markdown".to_owned(),
        Language::Json => "JSON".to_owned(),
        Language::Yaml => "YAML".to_owned(),
        Language::Toml => "TOML".to_owned(),
        Language::Xml => "XML".to_owned(),
        Language::Shell => fixed(locale, "Shell", "셸").to_owned(),
        Language::Go => "Go".to_owned(),
        Language::OtherText(name) => name.clone(),
        Language::UnknownText => fixed(locale, "unknown text", "알 수 없는 텍스트").to_owned(),
    }
}

fn language_key(language: &Language) -> String {
    match language {
        Language::Java => "java".to_owned(),
        Language::Python => "python".to_owned(),
        Language::JavaScript => "javascript".to_owned(),
        Language::TypeScript => "typescript".to_owned(),
        Language::C => "c".to_owned(),
        Language::Cpp => "cpp".to_owned(),
        Language::Rust => "rust".to_owned(),
        Language::Markdown => "markdown".to_owned(),
        Language::Json => "json".to_owned(),
        Language::Yaml => "yaml".to_owned(),
        Language::Toml => "toml".to_owned(),
        Language::Xml => "xml".to_owned(),
        Language::Shell => "shell".to_owned(),
        Language::Go => "go".to_owned(),
        Language::OtherText(value) => format!("other:{value}"),
        Language::UnknownText => "unknown_text".to_owned(),
    }
}

const fn context_role_label(role: ContextItemRole, locale: FixedLocale) -> &'static str {
    match role {
        ContextItemRole::ProjectPurpose => fixed(locale, "project purpose", "프로젝트 목적"),
        ContextItemRole::Goal => fixed(locale, "goal", "목표"),
        ContextItemRole::Fact => fixed(locale, "fact", "사실"),
        ContextItemRole::Assumption => fixed(locale, "assumption", "가정"),
        ContextItemRole::Constraint => fixed(locale, "constraint", "제약"),
        ContextItemRole::Preference => fixed(locale, "preference", "선호"),
        ContextItemRole::Risk => fixed(locale, "risk", "위험"),
        ContextItemRole::Learning => fixed(locale, "learning", "학습"),
        ContextItemRole::KnownLimit => fixed(locale, "known limit", "알려진 한계"),
    }
}

pub const fn work_state_label(state: WorkState, locale: FixedLocale) -> &'static str {
    match state {
        WorkState::InProgress => fixed(locale, "in progress", "진행 중"),
        WorkState::Paused => fixed(locale, "paused", "일시 중지"),
        WorkState::Completed => fixed(locale, "completed", "완료"),
        WorkState::Abandoned => fixed(locale, "abandoned", "중단"),
        WorkState::Superseded => fixed(locale, "superseded", "대체됨"),
    }
}

pub const fn verification_state_label(
    state: VerificationState,
    locale: FixedLocale,
) -> &'static str {
    match state {
        VerificationState::NotRun => fixed(locale, "not run", "실행하지 않음"),
        VerificationState::Partial => fixed(locale, "partial", "일부 검증"),
        VerificationState::Passed => fixed(locale, "passed", "통과"),
        VerificationState::Failed => fixed(locale, "failed", "실패"),
    }
}

fn verification_fact_label(
    fact: &volicord_context::VerificationFact,
    locale: FixedLocale,
) -> String {
    let mut value = verification_state_label(fact.state, locale).to_owned();
    if let Some(outcome) = &fact.outcome {
        value.push_str(": ");
        value.push_str(outcome);
    }
    if let Some(source) = fact.source_id {
        value.push_str(&format!(" (Source {source})"));
    }
    value
}

pub const fn user_review_label(state: UserReviewState, locale: FixedLocale) -> &'static str {
    match state {
        UserReviewState::NotRequested => fixed(locale, "not requested", "요청하지 않음"),
        UserReviewState::Pending => fixed(locale, "pending", "대기 중"),
        UserReviewState::Reviewed => fixed(locale, "reviewed", "검토됨"),
    }
}

pub const fn user_acceptance_label(
    state: UserAcceptanceState,
    locale: FixedLocale,
) -> &'static str {
    match state {
        UserAcceptanceState::NotRequested => fixed(locale, "not requested", "요청하지 않음"),
        UserAcceptanceState::Pending => fixed(locale, "pending", "대기 중"),
        UserAcceptanceState::Accepted => fixed(locale, "accepted", "수락됨"),
        UserAcceptanceState::Rejected => fixed(locale, "rejected", "거부됨"),
    }
}

const fn projection_issue_kind_label(
    kind: crate::ProjectionIssueKind,
    locale: FixedLocale,
) -> &'static str {
    match kind {
        crate::ProjectionIssueKind::Bound => fixed(locale, "bounded omission", "범위 제한 생략"),
        crate::ProjectionIssueKind::WrongProject => fixed(locale, "wrong Project", "다른 프로젝트"),
        crate::ProjectionIssueKind::PartialCapability => {
            fixed(locale, "partial capability", "일부 기능")
        }
        crate::ProjectionIssueKind::UnavailableCapability => {
            fixed(locale, "unavailable capability", "사용 불가 기능")
        }
        crate::ProjectionIssueKind::UnsupportedCapability => {
            fixed(locale, "unsupported capability", "미지원 기능")
        }
        crate::ProjectionIssueKind::FailedCapability => {
            fixed(locale, "failed capability", "실패한 기능")
        }
        crate::ProjectionIssueKind::StaleCapability => {
            fixed(locale, "stale capability", "오래된 기능")
        }
        crate::ProjectionIssueKind::SourceUnavailable => {
            fixed(locale, "Source unavailable", "Source 사용 불가")
        }
        crate::ProjectionIssueKind::SourceStale => fixed(locale, "Source stale", "Source 오래됨"),
        crate::ProjectionIssueKind::CandidateInspection => {
            fixed(locale, "Candidate inspection", "후보 검사")
        }
        crate::ProjectionIssueKind::CandidateUnavailable => fixed(
            locale,
            "Candidate data unavailable",
            "후보 데이터 사용 불가",
        ),
        crate::ProjectionIssueKind::CandidateUnsupported => {
            fixed(locale, "Candidate data unsupported", "후보 데이터 미지원")
        }
        crate::ProjectionIssueKind::CandidateCorrupt => {
            fixed(locale, "Candidate data corrupt", "후보 데이터 손상")
        }
        crate::ProjectionIssueKind::CandidateRepairRequired => {
            fixed(locale, "Candidate repair required", "후보 복구 필요")
        }
        crate::ProjectionIssueKind::CandidateFailed => {
            fixed(locale, "Candidate read failed", "후보 읽기 실패")
        }
    }
}

fn display_strings(values: &[String], locale: FixedLocale) -> String {
    if values.is_empty() {
        fixed(locale, "none", "없음").to_owned()
    } else {
        let retained = values
            .iter()
            .take(NARRATIVE_SOURCE_LIST_ITEM_LIMIT)
            .map(|value| {
                if value.len() <= NARRATIVE_SOURCE_LIST_ITEM_BYTE_LIMIT {
                    value.clone()
                } else {
                    let remainder = format!(
                        "[{}={}; sha256:{:x}]",
                        fixed(
                            locale,
                            "exact source UTF-8 bytes",
                            "정확한 source UTF-8 바이트"
                        ),
                        value.len(),
                        Sha256::digest(value.as_bytes()),
                    );
                    bounded_semantic_text(
                        value,
                        NARRATIVE_SOURCE_LIST_ITEM_BYTE_LIMIT,
                        fixed(locale, "[excerpt] ", "[발췌] "),
                        &remainder,
                    )
                }
            })
            .collect::<Vec<_>>();
        let omitted = values
            .len()
            .saturating_sub(NARRATIVE_SOURCE_LIST_ITEM_LIMIT);
        let mut rendered = retained.join(", ");
        if omitted > 0 {
            if !rendered.is_empty() {
                rendered.push_str(", ");
            }
            rendered.push_str(&format!(
                "[{}={}; {}={}; {}={}]",
                fixed(locale, "exact omitted item count", "정확한 생략 항목 수"),
                omitted,
                fixed(locale, "item limit", "항목 제한"),
                NARRATIVE_SOURCE_LIST_ITEM_LIMIT,
                fixed(
                    locale,
                    "per-item UTF-8 byte limit",
                    "항목별 UTF-8 바이트 제한"
                ),
                NARRATIVE_SOURCE_LIST_ITEM_BYTE_LIMIT,
            ));
        }
        rendered
    }
}

const fn yes_no(value: bool, locale: FixedLocale) -> &'static str {
    if value {
        fixed(locale, "yes", "예")
    } else {
        fixed(locale, "no", "아니요")
    }
}

const fn fixed(locale: FixedLocale, english: &'static str, korean: &'static str) -> &'static str {
    match locale {
        FixedLocale::English => english,
        FixedLocale::Korean => korean,
    }
}

/// Document claims can contain several complete authored units. Markdown
/// escaping belongs to ordinary text, never to the literal bytes of an example.
/// Only closed, explicit fences are recognized; no HTML or general
/// Markdown interpretation is introduced for the remaining text.
fn render_markdown_claim(
    value: &str,
    references: Option<(&BTreeSet<&str>, FixedLocale)>,
) -> String {
    let lines: Vec<_> = value.split_inclusive('\n').collect();
    let mut output = String::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index].trim_end_matches(['\r', '\n']);
        let opening = line.strip_prefix("```").filter(|language| {
            language
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "_-".contains(character))
        });
        let closing = opening.and_then(|_| {
            lines[index + 1..]
                .iter()
                .position(|line| line.trim_end_matches(['\r', '\n']) == "```")
                .map(|offset| index + 1 + offset)
                .filter(|closing| *closing > index + 1)
        });
        if let Some(closing) = closing {
            // A leading example must start its own list-continuation block,
            // after the optional inference label emitted by the caller.
            if index == 0 {
                output.push_str("\n\n  ");
            }
            for line in &lines[index..=closing] {
                output.push_str(line);
                if line.ends_with('\n') {
                    output.push_str("  ");
                }
            }
            index = closing + 1;
        } else if line.starts_with("```") {
            // An incomplete or malformed example cannot consume later claims
            // or turn an apparent closing delimiter into another opening one.
            output.push_str(
                &escape_markdown(&lines[index..].concat())
                    .replace('`', "\\`")
                    .replace('\n', "  \n  "),
            );
            break;
        } else {
            let rendered = references.map_or_else(
                || escape_markdown(lines[index]).replace('`', "\\`"),
                |(targets, locale)| render_work_references(lines[index], targets, locale, false),
            );
            output.push_str(&rendered.replace('\n', "  \n  "));
            index += 1;
        }
    }
    output
}

fn empty_section_label(key: &str, locale: FixedLocale) -> &'static str {
    match key {
        "questions" => fixed(
            locale,
            "No open Questions are recorded.",
            "기록된 열린 질문이 없습니다.",
        ),
        _ => fixed(
            locale,
            "No items are recorded for this section.",
            "이 섹션에 기록된 항목이 없습니다.",
        ),
    }
}

fn valid_work_reference(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn document_work_targets(body: &DocumentBody) -> BTreeSet<&str> {
    let mut counts = BTreeMap::new();
    for id in body
        .sections
        .iter()
        .flat_map(|section| &section.claims)
        .filter_map(|claim| claim.identity.strip_prefix("work-summary:"))
        .filter(|id| valid_work_reference(id))
    {
        *counts.entry(id).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .filter_map(|(id, count)| (count == 1).then_some(id))
        .collect()
}

fn claim_work_target<'a>(
    claim: &'a GeneratedDocumentClaim,
    targets: &BTreeSet<&str>,
) -> Option<&'a str> {
    claim
        .identity
        .strip_prefix("work-summary:")
        .filter(|id| targets.contains(id))
}

fn work_reference_at(text: &str) -> Option<(&str, &str, &str)> {
    let (label, suffix) = text.strip_prefix('[')?.split_once("](work:")?;
    let (id, tail) = suffix.split_once(')')?;
    (!label.trim().is_empty()
        && !label.contains(['[', ']', '`', '\r', '\n'])
        && valid_work_reference(id))
    .then_some((label, id, tail))
}

fn render_work_references(
    line: &str,
    targets: &BTreeSet<&str>,
    locale: FixedLocale,
    html: bool,
) -> String {
    let escape = |value: &str| {
        if html {
            escape_html(value)
        } else {
            escape_markdown(value).replace('`', "\\`")
        }
    };
    let mut output = String::new();
    let mut rest = line;
    let mut ticks = 0;
    while let Some(index) = rest.find(['[', '`']) {
        let literal = rest[..index].ends_with(['!', '\\']);
        output.push_str(&escape(&rest[..index]));
        rest = &rest[index..];
        if rest.starts_with('`') {
            let run = rest.bytes().take_while(|byte| *byte == b'`').count();
            if ticks == 0 {
                ticks = run;
            } else if ticks == run {
                ticks = 0;
            }
            output.push_str(&escape(&rest[..run]));
            rest = &rest[run..];
            continue;
        }
        if let Some((label, id, tail)) = (ticks == 0 && !literal)
            .then(|| work_reference_at(rest))
            .flatten()
        {
            let label = escape(label);
            if !targets.contains(id) {
                output.push_str(&label);
                output.push_str(fixed(
                    locale,
                    " (Work not included in this document)",
                    " (이 문서에 포함되지 않은 작업)",
                ));
            } else if html {
                output.push_str(&format!("<a href=\"#work-{id}\">{label}</a>"));
            } else {
                output.push_str(&format!("[{label}](#work-{id})"));
            }
            rest = tail;
            continue;
        }
        output.push_str(&escape("["));
        rest = &rest[1..];
    }
    output.push_str(&escape(rest));
    output
}

fn escape_markdown(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('*', "\\*")
        .replace('_', "\\_")
        .replace('[', "\\[")
        .replace(']', "\\]")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod work_reference_tests {
    use super::*;

    #[test]
    fn only_an_included_work_gets_an_escaped_local_link() {
        let included = "0123456789abcdef0123456789abcdef";
        let missing = "fedcba9876543210fedcba9876543210";
        let targets = BTreeSet::from([included]);
        let input = format!("[작업 <a>](work:{included})와 [다른 작업](work:{missing})");
        let html = render_work_references(&input, &targets, FixedLocale::Korean, true);
        assert_eq!(html, format!("<a href=\"#work-{included}\">작업 &lt;a&gt;</a>와 다른 작업 (이 문서에 포함되지 않은 작업)"));
        let markdown = render_work_references(&input, &targets, FixedLocale::English, false);
        assert_eq!(markdown, format!("[작업 &lt;a&gt;](#work-{included})와 다른 작업 (Work not included in this document)"));
    }

    #[test]
    fn source_literals_and_untrusted_link_syntax_remain_text() {
        let id = "0123456789abcdef0123456789abcdef";
        let input = format!("`[ex](work:{id})` ![image](work:{id}) \\[escaped](work:{id}) [other](javascript:a) [broken](work:bad) <a>");
        let rendered =
            render_work_references(&input, &BTreeSet::from([id]), FixedLocale::English, true);
        assert_eq!(rendered, input.replace("<a>", "&lt;a&gt;"));
    }
}
