use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error as StdError,
    fmt,
    io::{BufRead, Write},
    path::PathBuf,
};
use volicord_context::{
    AgentRecommendation, ApplicabilityScope, CanonicalRecordId, CheckpointId, CheckpointKind,
    Clock, CommandTermination, ContextItemCorrectionDraft, ContextItemId, ContextItemRole,
    CorrectionKind, DecisionCorrectionDraft, DecisionId, DecisionWorkScope, NonUserQuestionOutcome,
    OperationId, Principal, PrincipalKind, ProjectId, QuestionAlternative, QuestionEstablishedFact,
    QuestionEvidenceFreshness, QuestionId, QuestionResearchState, SourceId, SystemClock,
    TimestampMicros, VerificationState, WorkState,
};
use volicord_inquiry::{
    BatchResponseItem, BehavioralContextBasis, CandidateCollectionMode, CandidateCollectionScope,
    CandidateContent, CandidateDisposition, CandidateDraft, CandidateFreshness, CandidateId,
    CandidateKind, CandidateObservationBasis, CandidateOrigin, CandidateRetention,
    CoupledArtifactAssessment, CoupledArtifactCategory, CoupledArtifactDisposition,
    CoupledArtifactReview, CurrentHostResponse, DiscoveredAlternativeAccounting,
    DiscoveredAlternativeResolution, DisplayedQuestion, DuplicateAssessment,
    EngineeringAlternative, EngineeringChoice, EngineeringChoiceEvidenceState,
    EngineeringChoiceRelationship, EngineeringEffectCategory, LearningAlternativeSelection,
    LearningDeliberation, LearningDeliberationState, LearningInitialResponse,
    LearningParticipation, LearningRecommendation, LearningValueAssessment,
    LearningValueRevisionBasis, LearningValueRevisionRequest, MaterialBoundaryConclusion,
    MaterialBoundaryReview, MaterialOutcomeOwnershipAssessment, MaterialityAssessment,
    MaterialityStatus, QuestionCandidate, ResponseMapping, SubmissionOutcome,
};
use volicord_operations::{
    bounded_repository_analysis_json, AnalysisSnapshotId, BackgroundProviderOperationDraft,
    CandidateRepositoryResearchDraft, CommandVerificationDraft, ConfirmationDecision,
    ConfirmationRejection, ConfirmationRequestId, EngineeringChoiceDiscoveryDraft,
    ExactAuthoritySufficiency, ExploratoryDisposition, FilterOutcome, GroundedCheckpointDraft,
    GuardedOperationId, GuardedOperationOutcome, GuardedProviderInspection,
    GuardedProviderPreparation, GuardedProviderPreparationOutcome, HealthState,
    LearningDeliberationDraft, LearningFeedbackDraft, LearningReconsiderationDraft,
    LearningResponseDraft, LocalOperations, MaterialOutcomeSignal, MaterialityDimension,
    MaterialityDisposition, MaterialityReviewDraft, MaterialityReviewRevisionDraft,
    ProjectResolution, ProviderRequestId, ProviderRequestOutcome, ProviderRequestRecord,
    RequestingProvenance, ScopeOutcome, SourceClass, TransmissionOutcome, WorkAuthorityBasis,
    WorkAuthorityBasisKind, WorkflowDirective, WorkflowDisposition, WorkflowStage,
};
use volicord_projections::{
    build_learning_explanation_basis, build_project_understanding, CandidateDependencyState,
    DocumentKind, DocumentRequest, ExplanationRealization, ExplanationSubject, FixedLocale,
    GeneratorIdentity, LearningExplanationAvailability, LearningExplanationBasis,
    LearningSelectionOutcome, NarrativePlan, NarrativeRealization, NarrativeRealizationState,
    OutputFormat, ProjectUnderstanding, RealizedNarrativeClaim, RealizedNarrativeSection,
    UnderstandingArchitectureSelectionBasis, UnderstandingBound, UnderstandingWork,
};

pub const HOST_TOOL_NAMES: [&str; 28] = [
    "project_resolve",
    "project_initialize",
    "project_health",
    "recall",
    "repository_understanding",
    "repository_analyze",
    "work_source",
    "work_explanation",
    "decision_explanation",
    "explanation_read",
    "engineering_choice_discovery",
    "materiality_review",
    "learning_deliberation",
    "inquiry_frontier",
    "decision_record",
    "context_record",
    "checkpoint_record",
    "canonical_inspect",
    "canonical_mutate",
    "candidate_inspect",
    "candidate_manage",
    "candidate_collection",
    "privacy_status",
    "expiry_cleanup",
    "semantic_annotation_delete",
    "background_semantic_operation",
    "document_preview",
    "guarded_interaction",
];

const PUBLIC_CONTRACT_REVIEW: &str = "For a changed caller-visible contract, enumerate presence, null/empty/default meanings, exact names and values, and failure or partial results. For a material default, compare retaining it with each credible changed default and explicit access to the alternative behavior. Compare measured cost, caller compatibility and limitations before presenting choices. Vary the material behavior in the options themselves, not just ancillary features. Internal representation or another interface settles the exact contract only with applicable Source authority. Apply an exact prior user choice when available. For a new option supplied in Other, preserve the exact user statement, reassess the changed scope and obtain any still-required presentation and authority. Never map it to a different recorded option. Route unresolved public outcomes through Materiality Review and Question.";

fn repository_production_followup(project: ProjectId) -> Value {
    json!({
        "inspect":{"tool":"repository_understanding","arguments":{"project_id":project.to_string(),"reading_focus":"repository_explanation"}},
        "handoff_check":{"independent_of":"work", "language_argument":"requested_language", "expected_prose":["overview_introduction", "repository_article"], "completion_evidence":"current_same_language_publication_readback"},
        "analysis_inspect":{"tool":"repository_understanding","arguments":{"project_id":project.to_string()}},
        "authoring":{"interface":"local_cli","project_id":project.to_string(),"analysis_basis":"Use the analysis identity returned by the scoped read. The local CLI revalidates it against the repository before production.","commands":["repository explain produce","repository explain compose","repository explain production-assess","repository explain production-review","repository explain record"]},
        "instruction":"Before closing an authorized reading handoff, run inspect for each requested repository language. Close each requested repository edition independently of Work: check the Overview introduction and the substantive article in the same publication. Use authoring_handoff for missing or stale prose when authorized, investigate representative repository journeys and permitted Sources, then explicitly compose, assess diagrams, review and record. Re-run inspect after recording. If blocked, report which language and why. A probe, an authoring handoff, or a current Work publication leaves repository reading open. This handoff grants no authority and starts no authoring or retention."})
}

fn work_production_followup(project: ProjectId, work: ContextItemId, reason: &str) -> Value {
    let mut followup = json!({"tool":"work_explanation","action":"produce","project_id":project.to_string(),"work_item_id":work.to_string(),"reason":reason,
        "scopes":if reason == "boundary" {vec!["article","summary"]} else {vec!["name","summary"]},
        "instruction":"The authorized host authors names at initiation and summaries after meaningful progress. At final reading handoff inspect editions for existing and requested languages after the final canonical change. In each language finalize the article before the final summary review. Read back both, compare current state and remaining action, and account for completed delivery. Inspect summary content_complete, reader_review_required and comparison_article_publication; if the article changed, explicitly review the summary against its final edition. Report missing, stale or blocked scope/languages. For articles reassess needed figures and review the exact realization. Skip unchanged complete editions. This handoff grants no authority, starts no authoring and imposes no per-Checkpoint quota or work blocker."});
    followup["inspect_editions"] = json!({
        "tool":"work_explanation",
        "arguments":{"action":"editions","project_id":project.to_string(),"work_item_id":work.to_string()},
        "scopes":["name","summary","article"],
        "instruction":"Call once per relevant scope. Follow next_after_language, then inspect status for each needed scope and exact language."
    });
    if reason == "boundary" {
        followup["repository_reading"] = repository_production_followup(project);
        followup["related_decision_reading"] = json!({
            "tool":"decision_explanation","action":"produce","project_id":project.to_string(),
            "selection":"Only actual canonical Decisions related to this Work; use each exact decision_id and requested language",
            "instruction":"Assess independently available explanations and needed diagrams; preserve the recorded question, alternatives, recommendation, actual choice and reasons. Missing prose is not missing Decision authority. No fabricated relation or new Decision."});
    }
    followup
}

fn server_instructions() -> String {
    "Project work starts with project_resolve. For ordinary implementation follow workflow.required_next_action; never bypass a blocker. Failed required transitions stay blocking; prose is not canonical resolution. Relevant evidence is not authority; material outcomes need exact current Goal/Decision/delegation. Destructive scope separates canonical, Candidate, derived/local, provider and Project/binding effects; execution confirmation never selects scope. A Goal delegates only via explicit current-host statements covering the exact dimension or containing scope. Decisions need explicit current-host responses. Learning is not authority. Background transmission needs separate authorization. Checkpoints report observed outcomes. Authorized explanation-only production needs no new Goal, Discovery, Decision or Checkpoint; it never clears ordinary-work blockers. work_explanation produce/compose/assess/review/record: review exact text/language. Currentness is not approval; unchanged bases skip; reads never generate.".into()
}

#[derive(Debug)]
pub struct HostError {
    message: String,
    details: Option<Value>,
}

impl HostError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            details: None,
        }
    }

    fn with_details(message: impl Into<String>, details: Value) -> Self {
        Self {
            message: message.into(),
            details: Some(details),
        }
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl StdError for HostError {}

pub struct HostAdapter {
    operations: LocalOperations,
    initialized: bool,
    client_supports_elicitation: bool,
    host_session: String,
    presented_questions: BTreeMap<String, PresentedQuestion>,
    pending_provider_operations: BTreeMap<ConfirmationRequestId, GuardedProviderPreparation>,
    explanation_requests: BTreeMap<String, HostExplanationRequest>,
}

struct HostExplanationRequest {
    project: ProjectId,
    subject: ExplanationSubject,
    language: String,
    fingerprint: String,
    retrieved: BTreeSet<(String, String)>,
    started: std::time::Instant,
    production_id: Option<String>,
}

#[derive(Clone, Debug)]
struct PresentedQuestion {
    project_id: ProjectId,
    displayed: DisplayedQuestion,
}

impl HostAdapter {
    pub fn new(operations: LocalOperations) -> Self {
        Self {
            operations,
            initialized: false,
            client_supports_elicitation: false,
            host_session: new_identity_text().unwrap_or_else(|_| "unavailable-session".into()),
            presented_questions: BTreeMap::new(),
            pending_provider_operations: BTreeMap::new(),
            explanation_requests: BTreeMap::new(),
        }
    }

    /// Server-generated correlation, never host authentication or user authority.
    pub fn host_session(&self) -> &str {
        &self.host_session
    }

    pub fn operations(&self) -> &LocalOperations {
        &self.operations
    }

    pub fn handle(&mut self, message: Value) -> Option<Value> {
        self.cleanup_expired_provider_operations();
        let method = message.get("method").and_then(Value::as_str)?;
        let id = message.get("id").cloned();
        if id.is_none() {
            if method == "notifications/initialized" {
                self.initialized = true;
            }
            return None;
        }
        let id = id.unwrap_or(Value::Null);
        let response = match method {
            "initialize" => self.initialize(message.get("params")),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tool_catalog()})),
            "tools/call" => self.call_tool(message.get("params")),
            _ => return Some(rpc_error(id, -32601, "method not found")),
        };
        Some(match response {
            Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
            Err(error) => rpc_host_error(id, error),
        })
    }

    fn initialize(&mut self, params: Option<&Value>) -> Result<Value, HostError> {
        self.client_supports_elicitation = params
            .and_then(|value| value.get("capabilities"))
            .and_then(|value| value.get("elicitation"))
            .is_some();
        Ok(json!({
            "protocolVersion": params.and_then(|value| value.get("protocolVersion")).and_then(Value::as_str).unwrap_or("2025-06-18"),
            "capabilities":{"tools":{"listChanged":false}},
            "serverInfo":{"name":"volicord","version":env!("CARGO_PKG_VERSION")},
            "instructions":server_instructions()
        }))
    }

    fn call_tool(&mut self, params: Option<&Value>) -> Result<Value, HostError> {
        let params = params.ok_or_else(|| HostError::new("tools/call params are required"))?;
        let name = required_str(params, "name")?;
        let arguments = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let result = match tool_contract(name) {
            Some(contract) => contract.validate(&arguments).and_then(|()| match name {
                "project_resolve" => self.project_resolve(&arguments),
                "project_initialize" => self.project_initialize(&arguments),
                "project_health" => self.project_health(&arguments),
                "recall" => self.recall(&arguments),
                "repository_understanding" => self.repository_understanding(&arguments),
                "repository_analyze" => self.repository_analyze(&arguments),
                "work_source" => self.work_source(&arguments),
                "work_explanation" | "decision_explanation" => self.work_explanation(&arguments),
                "explanation_read" => self.explanation_read(&arguments),
                "engineering_choice_discovery" => self.engineering_choice_discovery(&arguments),
                "materiality_review" => self.materiality_review(&arguments),
                "learning_deliberation" => self.learning_deliberation(&arguments),
                "inquiry_frontier" => self.inquiry_frontier(&arguments),
                "decision_record" => self.decision_record(&arguments),
                "context_record" => self.context_record(&arguments),
                "checkpoint_record" => self.checkpoint_record(&arguments),
                "canonical_inspect" => self.canonical_inspect(&arguments),
                "canonical_mutate" => self.canonical_mutate(&arguments),
                "candidate_inspect" => self.candidate_inspect(&arguments),
                "candidate_manage" => self.candidate_manage(&arguments),
                "candidate_collection" => self.candidate_collection(&arguments),
                "privacy_status" => self.privacy_status(&arguments),
                "semantic_annotation_delete" => self.semantic_annotation_delete(&arguments),
                "expiry_cleanup" => self
                    .operations
                    .cleanup_expired(
                        project(&arguments)?,
                        usize::try_from(required_u64(&arguments, "limit")?)
                            .map_err(|_| HostError::new("cleanup limit out of range"))?,
                    )
                    .map(|result| json!(result))
                    .map_err(operation_error),
                "background_semantic_operation" => self.background_semantic_operation(&arguments),
                "document_preview" => self.document_preview(&arguments),
                "guarded_interaction" => self.guarded_interaction(&arguments),
                _ => Err(HostError::new("tool contract has no handler")),
            }),
            None => Err(HostError::new("unknown high-level tool")),
        };
        match result {
            Ok(value)
                if name == "repository_understanding"
                    && (arguments["reading_focus"] == "repository_explanation"
                        || value["repository_explanation"]["explanation_state"] == "current") =>
            {
                repository_read_tool_result(value, &arguments, |project, analysis, language| {
                    self.operations
                        .read_explanation_page(
                            project,
                            ExplanationSubject::Repository(analysis),
                            language,
                            0,
                            None,
                        )
                        .map_err(operation_error)
                })
            }
            Ok(value)
                if name == "work_explanation"
                    || name == "decision_explanation"
                    || name == "explanation_read" =>
            {
                explanation_tool_result(value)
            }
            Ok(value) if name == "repository_analyze" => Ok(tool_result(
                volicord_operations::bounded_read_section(value, 24 * 1024),
                false,
            )),
            Ok(value)
                if name == "recall"
                    || name == "canonical_inspect"
                    || name == "candidate_inspect"
                    || ((name == "materiality_review"
                        || name == "engineering_choice_discovery")
                        && arguments["action"] == "draft") =>
            {
                Ok(compact_read_tool_result(value))
            }
            Ok(value) => Ok(tool_result(value, false)),
            Err(mut error) => {
                if name == "materiality_review" && error.details.is_none() {
                    error.details = Some(json!({
                        "diagnostic":"materiality_contract_failure",
                        "problem":error.to_string(),
                        "bound_identities":{
                            "project_id":arguments.get("project_id"),
                            "engineering_choice_discovery_candidate_id":arguments.get("engineering_choice_discovery_candidate_id"),
                            "materiality_review_candidate_id":arguments.get("review_candidate_id"),
                        },
                        "missing_prerequisite_or_evidence":"The problem names the failed typed invariant; call draft to recover current identities and disposition contracts.",
                    }));
                }
                if name == "engineering_choice_discovery" || name == "materiality_review" {
                    let problem = error.to_string();
                    let details = error.details.get_or_insert_with(|| {
                        json!({
                            "diagnostic":"authoring_contract_failure", "problem":problem,
                        })
                    });
                    if let Some(object) = details.as_object_mut() {
                        let mut bound = json!({"project_id":arguments.get("project_id")});
                        if name == "materiality_review" {
                            let candidate_id = arguments
                                .get("engineering_choice_discovery_candidate_id")
                                .or_else(|| arguments.get("review_candidate_id"))
                                .and_then(Value::as_str);
                            if let (Ok(project_id), Some(Ok(candidate_id))) =
                                (project(&arguments), candidate_id.map(parse_candidate))
                            {
                                if let Ok(candidate) = self
                                    .operations
                                    .inspect_workflow_candidate(project_id, candidate_id)
                                {
                                    if let Some(content) = candidate.content.as_ref() {
                                        if let Some(discovery) =
                                            content.engineering_choice_discovery.as_ref()
                                        {
                                            bound["goal_context_id"] =
                                                json!(discovery.goal_context_id.to_string());
                                            bound["baseline_analysis_snapshot_id"] =
                                                json!(discovery
                                                    .baseline_analysis_snapshot_id
                                                    .to_string());
                                            bound["engineering_choice_discovery_candidate_id"] =
                                                json!(candidate_id.to_string());
                                            bound["engineering_choice_discovery_revision"] =
                                                json!(candidate.revision);
                                        } else if let Some(review) =
                                            content.materiality_review.as_ref()
                                        {
                                            bound["goal_context_id"] =
                                                json!(review.goal_context_id.to_string());
                                            bound["baseline_analysis_snapshot_id"] = json!(review
                                                .baseline_analysis_snapshot_id
                                                .to_string());
                                            bound["engineering_choice_discovery_candidate_id"] =
                                                json!(review
                                                    .engineering_choice_discovery_candidate_id
                                                    .to_string());
                                            bound["review_candidate_id"] =
                                                json!(candidate_id.to_string());
                                            bound["review_revision"] = json!(candidate.revision);
                                        }
                                    }
                                }
                            }
                        } else {
                            bound["goal_context_id"] = arguments
                                .get("goal_context_id")
                                .cloned()
                                .unwrap_or(Value::Null);
                            bound["baseline_analysis_snapshot_id"] = arguments
                                .get("baseline_analysis_snapshot_id")
                                .cloned()
                                .unwrap_or(Value::Null);
                        }
                        object.insert("bound_identities".into(), bound.clone());
                        if object
                            .get("next_supported_action")
                            .is_none_or(|action| action["action"] == "draft")
                        {
                            let identity_field = if name == "materiality_review" {
                                "engineering_choice_discovery_candidate_id"
                            } else {
                                "baseline_analysis_snapshot_id"
                            };
                            let next = if bound["project_id"].is_string()
                                && bound[identity_field].is_string()
                            {
                                let mut next = json!({"tool":name,"action":"draft","project_id":bound["project_id"]});
                                next[identity_field] = bound[identity_field].clone();
                                next
                            } else {
                                json!({"method":"tools/list"})
                            };
                            object.insert("next_supported_action".into(), next);
                        }
                        if let Some(location) = object.get("authoring_location") {
                            let domain_path = location["field_path"]
                                .as_str()
                                .unwrap_or_default()
                                .to_owned();
                            let host_path = if name == "materiality_review" {
                                let choice_id = location["choice_id"].as_str();
                                if choice_id.is_none() {
                                    Some(format!("arguments.{domain_path}"))
                                } else {
                                    arguments["judgments"]
                                        .as_array()
                                        .and_then(|judgments| {
                                            judgments.iter().position(|judgment| {
                                                judgment["choice_id"].as_str() == choice_id
                                            })
                                        })
                                        .map(|index| {
                                            format!(
                                                "arguments.judgments[{index}].{}",
                                                domain_path.replace("source_basis", "source_ids")
                                            )
                                        })
                                }
                            } else {
                                Some(format!("arguments.{domain_path}"))
                            };
                            if let Some(host_path) = host_path {
                                object.insert("field_path".into(), json!(host_path));
                            }
                            if name == "materiality_review"
                                && arguments["action"] == "record"
                                && domain_path == "baseline_analysis_snapshot_id"
                            {
                                object.insert(
                                    "field_path".into(),
                                    json!("arguments.engineering_choice_discovery_candidate_id"),
                                );
                                object.insert("next_supported_action".into(), json!({"tool":"candidate_inspect",
                                    "project_id":bound["project_id"],"candidate_id":bound["engineering_choice_discovery_candidate_id"]}));
                                object.insert("recovery_constraint".into(), json!("The first review is after repository mutation. Inspect the retained discovery/baseline and changed paths; restore only the bounded work's changes before reviewing. A post-write snapshot or a new review cannot authorize earlier writes. An unchanged record retry remains rejected."));
                            }
                        }
                        object.insert(
                            "request_contract".into(),
                            json!({"method":"tools/list","tool":name,"field":"inputSchema"}),
                        );
                    }
                }
                if name == "candidate_manage" {
                    let problem = error.to_string();
                    let details = error
                        .details
                        .get_or_insert_with(|| json!({"problem":problem}));
                    details["request_contract"] =
                        json!({"method":"tools/list","tool":name,"field":"inputSchema"});
                    details["next_supported_action"] = match (
                        arguments.get("project_id"),
                        arguments
                            .get("candidate_id")
                            .or_else(|| arguments.get("review_candidate_id")),
                    ) {
                        (Some(project), Some(candidate))
                            if project.is_string() && candidate.is_string() =>
                        {
                            json!({"tool":"candidate_inspect","project_id":project,"candidate_id":candidate})
                        }
                        _ => json!({"method":"tools/list"}),
                    };
                    if let Some(location) = details.get("authoring_location") {
                        details["field_path"] = json!(format!(
                            "arguments.{}",
                            location["field_path"].as_str().unwrap_or_default()
                        ));
                    }
                    if let (Ok(project_id), Some(Ok(candidate_id))) = (
                        project(&arguments),
                        arguments
                            .get("candidate_id")
                            .or_else(|| arguments.get("review_candidate_id"))
                            .and_then(Value::as_str)
                            .map(parse_candidate),
                    ) {
                        match self
                            .operations
                            .inspect_workflow_candidate(project_id, candidate_id)
                        {
                            Ok(candidate) => {
                                let mut bound = json!({"project_id":project_id.to_string(),"candidate_id":candidate_id.to_string(),"revision":candidate.revision});
                                if let Some(review) = candidate
                                    .content
                                    .as_ref()
                                    .and_then(|content| content.materiality_review.as_ref())
                                {
                                    bound["goal_context_id"] =
                                        json!(review.goal_context_id.to_string());
                                    bound["baseline_analysis_snapshot_id"] =
                                        json!(review.baseline_analysis_snapshot_id.to_string());
                                }
                                details["bound_identities"] = bound;
                            }
                            Err(_) => {
                                details["next_supported_action"] = json!({"method":"tools/list"})
                            }
                        }
                    }
                }
                // Recovery metadata must itself satisfy the published schema.
                // This validates shape only; it never executes or retries a tool.
                if matches!(
                    name,
                    "engineering_choice_discovery"
                        | "materiality_review"
                        | "candidate_manage"
                        | "checkpoint_record"
                ) {
                    if let Some(details) = error.details.as_mut() {
                        if let Some(next) = details.get("next_supported_action") {
                            if let Some(tool) = next.get("tool").and_then(Value::as_str) {
                                let mut args = next.clone();
                                if let Some(args) = args.as_object_mut() {
                                    args.remove("tool");
                                }
                                if tool_contract(tool)
                                    .is_none_or(|contract| contract.validate(&args).is_err())
                                {
                                    details["next_supported_action"] =
                                        json!({"method":"tools/list"});
                                }
                            }
                        }
                    }
                }
                let mut payload = json!({"error":error.to_string()});
                if let (Some(object), Some(details)) = (payload.as_object_mut(), error.details) {
                    object.insert("details".into(), details);
                }
                Ok(tool_result(payload, true))
            }
        }
    }

    fn cleanup_expired_provider_operations(&mut self) {
        let Ok(now) = SystemClock.now() else {
            return;
        };
        self.pending_provider_operations
            .retain(|_, preparation| now < preparation.candidate.expires_at);
    }

    fn project_initialize(&self, args: &Value) -> Result<Value, HostError> {
        let repository = args
            .get("repository")
            .and_then(Value::as_str)
            .map(PathBuf::from);
        let display_name = optional_string(args, "display_name")?;
        let value = match (display_name, repository.as_deref()) {
            (Some(display_name), repository) => {
                self.operations.initialize_project(display_name, repository)
            }
            (None, Some(repository)) => self
                .operations
                .initialize_project_from_repository(repository),
            (None, None) => return Err(HostError::new("display_name or repository is required")),
        }
        .map_err(operation_error)?;
        let workflow = LocalOperations::workflow_after_initialization(value.project.id);
        Ok(with_workflow(
            json!({"project_id":value.project.id.to_string(),"display_name":value.project.display_name,"binding":value.binding.map(|binding| binding.binding.absolute_path)}),
            workflow,
        ))
    }

    fn project_resolve(&self, args: &Value) -> Result<Value, HostError> {
        let value = self
            .operations
            .resolve_project(&PathBuf::from(required_str(args, "repository")?))
            .map_err(operation_error)?;
        Ok(match value {
            ProjectResolution::Found { project, binding } => with_workflow(
                json!({
                    "status":"found",
                    "project_id":project.id.to_string(),
                    "display_name":project.display_name,
                    "project_revision":project.revision,
                    "binding":{
                        "binding_id":binding.binding.id.to_string(),
                        "revision":binding.binding.revision,
                        "canonical_repository_path":binding.binding.absolute_path,
                        "availability":format!("{:?}", binding.binding.availability).to_lowercase(),
                        "clone_identity":binding.clone_identity,
                        "worktree_identity":binding.worktree_identity,
                    }
                }),
                LocalOperations::workflow_project_found(project.id),
            ),
            ProjectResolution::NotFound {
                canonical_repository_path,
            } => with_workflow(
                json!({
                    "status":"not_found",
                    "canonical_repository_path":canonical_repository_path,
                }),
                LocalOperations::workflow_project_not_found(),
            ),
        })
    }

    fn project_health(&self, args: &Value) -> Result<Value, HostError> {
        let project = optional_project(args, "project_id")?;
        let report = self.operations.health(project);
        Ok(json!({
            "connection":"connected",
            "capability_state":match report.state { HealthState::Healthy=>"healthy",HealthState::Degraded=>"degraded",HealthState::Failed=>"failed" },
            "runtime_root":report.runtime_root,
            "canonical_available":report.canonical_available,
            "repository_available":report.repository_available,
            "issues":report.issues.into_iter().map(|issue| json!({"kind":format!("{:?}",issue.kind).to_lowercase(),"scope":issue.scope,"detail":issue.detail})).collect::<Vec<_>>()
        }))
    }

    fn recall(&self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        let learning_goal = optional_string(args, "learning_goal_context_id")?
            .as_deref()
            .map(parse_context_item)
            .transpose()?;
        let brief = self
            .operations
            .recall(project_id)
            .map_err(operation_error)?;
        let (learning_context, learning_context_health) = match self
            .operations
            .candidate_basis(project_id)
        {
            Ok(basis) => {
                let projection = volicord_projections::learning_resume_for_goal(
                    &basis,
                    SystemClock
                        .now()
                        .map_err(|error| HostError::new(error.to_string()))?,
                    learning_goal,
                );
                let items = projection.items.into_iter().map(|item| json!({
                    "candidate_id":item.candidate_id.to_string(), "revision":item.revision,
                    "goal_context_id":item.goal_context_id.to_string(),
                    "baseline_analysis_snapshot_id":item.baseline_analysis_snapshot_id.to_string(),
                    "engineering_choice_discovery_candidate_id":item.discovery_candidate_id.to_string(),
                    "materiality_review_candidate_id":item.review_candidate_id.to_string(),
                    "dimension_id":item.dimension_id,
                    "state":learning_deliberation_state_json(&item.state),
                    "response_source_id":item.response_source_id.map(|id| id.to_string()),
                    "current_implication":item.current_implication,
                    "implication_omitted":item.implication_omitted,
                    "canonical_decision":false,
                    "inspect":{"tool":"candidate_inspect","project_id":project_id.to_string(),"candidate_id":item.candidate_id.to_string(),
                        "revision":item.revision,"field":"learning_deliberation"},
                })).collect::<Vec<_>>();
                (
                    json!(items),
                    json!({"state":if projection.withheld_count == 0 { "available" } else { "degraded" },
                    "omitted_count":projection.omitted_count, "withheld_count":projection.withheld_count,
                    "scope":"LearningDeliberation candidates; pending first, newest observation then identity",
                    "goal_context_id":learning_goal.map(|id| id.to_string()),
                    "inspect":{"tool":"candidate_inspect","project_id":project_id.to_string()}}),
                )
            }
            Err(_) => (
                json!([]),
                json!({"state":"degraded", "reason":"Candidate inspection unavailable; retry candidate_inspect"}),
            ),
        };
        let workflow = self
            .operations
            .workflow_after_recall(brief.project_id)
            .map_err(operation_error)?;
        let mut output = volicord_operations::resume_brief_json(
            &brief,
            args.get("requested_language")
                .and_then(Value::as_str)
                .unwrap_or("en"),
            match args.get("fixed_locale").and_then(Value::as_str) {
                Some("ko") => FixedLocale::Korean,
                _ => FixedLocale::English,
            },
        );
        output["learning_context"] =
            volicord_operations::bounded_read_section(learning_context, 15 * 1024);
        output["learning_context_health"] = learning_context_health;
        output["workflow"] =
            volicord_operations::bounded_read_section(workflow_json(workflow), 8 * 1024);
        Ok(output)
    }

    fn repository_understanding(&self, args: &Value) -> Result<Value, HostError> {
        if args["reading_focus"] == "repository_explanation" {
            let project = project(args)?;
            let language = args["requested_language"].as_str().unwrap_or("en");
            let (projection, _) = self
                .operations
                .project_projection_read_profiled(
                    project,
                    volicord_projections::WorkSelector::Repository,
                    volicord_projections::ProjectionDetail::default(),
                    volicord_projections::ProjectionReadRequirements {
                        code: false,
                        inspection: false,
                    },
                )
                .map_err(operation_error)?;
            let answers = volicord_projections::explanation_answers(
                &projection.repository_explanations,
                language,
                if args["fixed_locale"] == "ko" {
                    FixedLocale::Korean
                } else {
                    FixedLocale::English
                },
            );
            let analysis = &projection.repository_analysis;
            use volicord_projections::{AnswerRole, ExplanationState};
            let overview_intro = answers.repository_introduction().is_some();
            let article_body = answers.prose.iter().any(|unit| {
                unit.role == AnswerRole::GeneratedInterpretation
                    && !matches!(
                        unit.question.as_str(),
                        "Heading" | "Synopsis" | "SectionHeading" | "Limits"
                    )
            });
            let publication = answers
                .provenance
                .as_ref()
                .and_then(|p| p.publication_id.as_deref());
            let reading_complete = answers.explanation_state == ExplanationState::Current
                && overview_intro
                && article_body
                && publication.is_some();
            let mut output = json!({"project_id":project.to_string(),
                "reading_focus":"repository_explanation","repository_explanation":answers,
                "handoff_readback":{"language":language,"article_state":answers.explanation_state,
                    "has_overview_introduction":overview_intro,"has_article_body":article_body,
                    "reading_complete":reading_complete,"publication_id":publication},
                "analysis_snapshot_id":analysis.analysis_snapshot,"analysis_state":analysis.state,
                "read_only":true});
            let reason = match answers.explanation_state {
                ExplanationState::Missing | ExplanationState::Stale => Some("boundary"),
                ExplanationState::Current if !reading_complete => Some("refinement"),
                _ => None,
            };
            if let Some((snapshot, reason)) = analysis.current_snapshot().zip(reason) {
                output["authoring_handoff"] = json!({
                    "condition":"Use only with existing explicit local authoring authority and permitted Sources.",
                    "cli_arguments":["--project",project.to_string(),"repository","explain","produce",
                        "--analysis",snapshot.to_string(),"--language",language,"--reason",reason],
                    "runtime":"Use the installed CLI and the Runtime selected by this MCP connection. Production revalidates the analysis and does not run a model."
                });
            }
            return Ok(output);
        }
        let projection = self
            .operations
            .project_projection(project(args)?)
            .map_err(operation_error)?;
        let understanding = build_project_understanding(&projection, UnderstandingBound::default());
        Ok(project_understanding_json(
            &understanding,
            &projection,
            args.get("requested_language")
                .and_then(Value::as_str)
                .unwrap_or("en"),
            match args.get("fixed_locale").and_then(Value::as_str) {
                Some("ko") => FixedLocale::Korean,
                _ => FixedLocale::English,
            },
        ))
    }

    fn explanation_read(&self, args: &Value) -> Result<Value, HostError> {
        let identity = required_str(args, "subject_id")?;
        let subject = match required_str(args, "subject_kind")? {
            "repository" => ExplanationSubject::Repository(
                AnalysisSnapshotId::from_hex(identity).map_err(HostError::new)?,
            ),
            "work" => {
                ExplanationSubject::Work(ContextItemId::from_bytes(parse_identity(identity)?))
            }
            "work_name" => {
                ExplanationSubject::WorkName(ContextItemId::from_bytes(parse_identity(identity)?))
            }
            "work_summary" => ExplanationSubject::WorkSummary(ContextItemId::from_bytes(
                parse_identity(identity)?,
            )),
            "decision" => {
                ExplanationSubject::Decision(DecisionId::from_bytes(parse_identity(identity)?))
            }
            _ => return Err(HostError::new("unsupported explanation subject")),
        };
        let language = required_str(args, "language")?;
        if args["action"] == "citation" {
            return self
                .operations
                .read_explanation_citation(
                    project(args)?,
                    subject,
                    language,
                    &volicord_operations::ExplanationCitationSelection {
                        publication_id: required_str(args, "publication_id")?.into(),
                        realization_fingerprint: required_str(args, "realization_fingerprint")?
                            .into(),
                        unit_index: args["unit_index"].as_u64().unwrap_or(0) as usize,
                        citation_index: args["citation_index"].as_u64().unwrap_or(0) as usize,
                        offset: args["offset"].as_u64().unwrap_or(0) as usize,
                    },
                )
                .map_err(operation_error);
        }
        self.operations
            .read_explanation_page(
                project(args)?,
                subject,
                language,
                args["offset"].as_u64().unwrap_or(0) as usize,
                args["expected_fingerprint"].as_str(),
            )
            .map_err(operation_error)
    }

    fn repository_analyze(&self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        let selected_goal = optional_string(args, "goal_context_id")?
            .as_deref()
            .map(parse_context_item)
            .transpose()?;
        if let Some(goal) = selected_goal {
            self.operations
                .transition_work(
                    project_id,
                    volicord_operations::WorkTransition::Continue {
                        goal_context_id: goal,
                    },
                )
                .map_err(operation_error)?;
        }
        let excludes = args
            .get("excluded_paths")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let result = self
            .operations
            .analyze(project_id, excludes)
            .map_err(operation_error)?;
        let analysis_snapshot_id = result
            .value
            .as_ref()
            .map(|value| value.analysis.identity.to_string());
        let repository_snapshot_id = result
            .value
            .as_ref()
            .map(|value| value.repository.identity.to_string());
        let repository_source_id = result
            .value
            .as_ref()
            .map(|value| value.analysis.repository_source.identity().to_string());
        let repository_observation_basis = result
            .value
            .as_ref()
            .and_then(|value| value.repository_observation_basis.as_deref());
        let analysis_summary = result
            .value
            .as_ref()
            .map(|value| bounded_repository_analysis_json(&value.analysis))
            .unwrap_or_else(
                || json!({"capability_reports":[],"diagnostics":[],"diagnostics_omitted_count":0}),
            );
        let workflow = match (result.value.as_ref(), selected_goal) {
            (Some(value), Some(goal)) => self
                .operations
                .workflow_after_work_observation(project_id, goal, value.analysis.identity)
                .map_err(operation_error)?,
            (Some(value), None) => self
                .operations
                .workflow_after_analysis(project_id, value.analysis.identity)
                .map_err(operation_error)?,
            (None, _) => self
                .operations
                .workflow_after_recall(project_id)
                .map_err(operation_error)?,
        };
        let mut response = json!({"project_id":project_id.to_string(),"operation_id":result.operation_id.to_string(),"state":format!("{:?}",result.state).to_lowercase(),"duration_micros":result.duration_micros,"analysis_snapshot_id":analysis_snapshot_id,"repository_snapshot_id":repository_snapshot_id,"repository_source_id":repository_source_id,"repository_observation_basis":repository_observation_basis,"completed_scopes":result.partial.completed_scopes,"partial_scopes":result.partial.partial_scopes,"failed_scopes":result.partial.failed_scopes,"omitted_scopes":result.partial.omitted_scopes,"capability_reports":analysis_summary["capability_reports"],"diagnostics":analysis_summary["diagnostics"],"diagnostics_omitted_count":analysis_summary["diagnostics_omitted_count"],"diagnostic":result.diagnostic});
        if analysis_snapshot_id.is_some() {
            response["repository_reading"] = repository_production_followup(project_id);
        }
        Ok(with_workflow(response, workflow))
    }

    fn engineering_choice_discovery(&self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        if args.get("action").and_then(Value::as_str) == Some("draft") {
            let baseline =
                parse_analysis_snapshot(required_str(args, "baseline_analysis_snapshot_id")?)?;
            let basis = self
                .operations
                .draft_engineering_choice_discovery(project_id, baseline)
                .map_err(operation_error)?;
            let workflow = self
                .operations
                .workflow_for_work_basis(
                    project_id,
                    basis.goal.id,
                    baseline,
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                    Vec::new(),
                )
                .map_err(operation_error)?;
            let mut draft = with_workflow(engineering_choice_authoring_json(&basis), workflow);
            draft["public_contract_review"] = json!(PUBLIC_CONTRACT_REVIEW);
            if draft.to_string().len() > volicord_operations::HOST_READ_STRUCTURED_BYTE_BUDGET {
                return Err(HostError::with_details(
                    "Discovery draft exceeds the bounded authoring budget",
                    json!({"diagnostic":"discovery_draft_budget_exceeded", "next_supported_action":{
                        "tool":"canonical_inspect","project_id":project_id.to_string()},
                        "assembly":"Use tools/list engineering_choice_discovery inputSchema and exact analysis/Goal identities; do not retry the unchanged draft."}),
                ));
            }
            return Ok(draft);
        }
        let goal_context_id = parse_context_item(required_str(args, "goal_context_id")?)?;
        let baseline_analysis_snapshot_id =
            parse_analysis_snapshot(required_str(args, "baseline_analysis_snapshot_id")?)?;
        let outcome = self
            .operations
            .record_engineering_choice_discovery(EngineeringChoiceDiscoveryDraft {
                project_id,
                goal_context_id,
                baseline_analysis_snapshot_id,
                session: self.host_session.clone(),
                source_operation: required_str(args, "source_operation")?.to_owned(),
                summary: required_str(args, "summary")?.to_owned(),
                choices: engineering_choices(args)?,
                material_boundary_review: material_boundary_review(args)?,
                interaction_review: parse_interaction_review(&args["interaction_review"])?,
            })
            .map_err(operation_error)?;
        let workflow = self
            .operations
            .workflow_for_work_basis(
                project_id,
                goal_context_id,
                baseline_analysis_snapshot_id,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            )
            .map_err(operation_error)?;
        Ok(with_workflow(
            json!({
                "action":"record",
                "project_id":project_id.to_string(),
                "goal_context_id":outcome.goal_context_id.to_string(),
                "baseline_analysis_snapshot_id":outcome.baseline_analysis_snapshot_id.to_string(),
                "discovery_candidate_id":outcome.discovery_candidate_id.to_string(),
                "canonical_mutation":false,
            }),
            workflow,
        ))
    }

    fn materiality_review(&self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        match required_str(args, "action")? {
            "draft" => {
                let candidate_id = parse_candidate(required_str(
                    args,
                    "engineering_choice_discovery_candidate_id",
                )?)?;
                let candidate = self
                    .operations
                    .inspect_workflow_candidate(project_id, candidate_id)
                    .map_err(operation_error)?;
                let discovery = candidate
                    .content
                    .as_ref()
                    .and_then(|content| content.engineering_choice_discovery.as_ref())
                    .ok_or_else(|| {
                        HostError::new("Engineering Choice Discovery content is unavailable")
                    })?;
                let canonical = self
                    .operations
                    .canonical_basis(project_id)
                    .map_err(operation_error)?;
                let current_review = self
                    .operations
                    .candidate_basis(project_id)
                    .map_err(operation_error)?
                    .candidates
                    .into_iter()
                    .filter(|candidate| {
                        candidate.kind == CandidateKind::MaterialityReview
                            && matches!(
                                candidate.disposition,
                                CandidateDisposition::PendingOrRetained
                            )
                            && candidate.content.as_ref().is_some_and(|content| {
                                content.materiality_review.as_ref().is_some_and(|review| {
                                    review.engineering_choice_discovery_candidate_id == candidate_id
                                })
                            })
                    })
                    .max_by_key(|candidate| (candidate.created_at, candidate.id));
                let mut draft = materiality_draft_json(
                    project_id,
                    candidate_id,
                    discovery,
                    &canonical,
                    current_review.as_ref().map(|candidate| candidate.id),
                );
                draft["engineering_choice_discovery_revision"] = json!(candidate.revision);
                draft["current_review"] = current_review.as_ref().map_or(Value::Null, |record| json!({"candidate_id":record.id.to_string(),"revision":record.revision}));
                draft["pre_write_materiality_closure"] = json!({
                    "closure_variants":schema_alternatives(pre_write_materiality_closure_schema()),
                    "artifact_categories":coupled_artifact_review_schema()["properties"]["assessments"]["items"]["properties"]["category"]["enum"],
                    "reviewed_interactions":discovery.interaction_review.iter().map(|review| json!({
                        "axis":review.axis,
                        "outcomes":review.outcomes.iter().map(|outcome| json!({
                            "outcome_id":outcome.outcome_id,
                            "result_ids":outcome.credible_outcomes.iter().map(|result| &result.result_id).collect::<Vec<_>>(),
                            "closure":match &outcome.conclusion {
                                volicord_inquiry::InteractionConclusion::RepresentedByChoices { choice_ids } => json!({"state":"represented_by_choices","choice_ids":choice_ids}),
                                volicord_inquiry::InteractionConclusion::NoIndependentFork { basis, result_id, .. } => json!({"state":"no_independent_fork","basis":basis,"result_id":result_id}),
                            },
                        })).collect::<Vec<_>>(),
                    })).collect::<Vec<_>>(),
                    "current_authority_dimensions":current_review.as_ref().and_then(|r| r.content.as_ref()).and_then(|c| c.materiality_review.as_ref()).map(|r| r.dimensions.iter().map(|d| json!({"dimension_id":d.dimension_id,"choice_ids":d.discovered_choice_ids,"learning_authority":match &d.learning_authority { volicord_inquiry::LearningAuthorityAssessment::Inactive => json!({"state":"inactive"}), volicord_inquiry::LearningAuthorityAssessment::Assessed { independent_user_authority, .. } => json!({"state":"assessed","independent_user_authority":independent_user_authority}) },"disposition":materiality_disposition_json(&d.disposition),"alternative_accounting":d.alternative_accounting.iter().map(|a| json!({"choice_id":a.choice_id,"alternative_id":a.alternative_id,"resolution":alternative_accounting_json(a)["status"]})).collect::<Vec<_>>()})).collect::<Vec<_>>()),
                    "temporal_effect_variants":schema_alternatives(planned_temporal_effect_schema()),
                    "assembly":"For temporal commitments bind temporal_effect to a current temporal_and_lifetime outcome/result; the primary binding must cover the same result. After record/revise resolve authority and learning, then fill inspect's exact planned scope and six artifact assessments. Bind commitments to current dimension/choice/alternative or interaction/result identities. New material outcomes require rediscovery; private_equivalent preserves the entire current graph.",
                    "inspect_request":current_review.as_ref().map(|record| {
                        let schema = &materiality_review_schemas()[3];
                        let prefilled = json!({"action":"inspect","project_id":project_id.to_string(),
                            "review_candidate_id":record.id.to_string(),"goal_context_id":discovery.goal_context_id.to_string(),
                            "baseline_analysis_snapshot_id":discovery.baseline_analysis_snapshot_id.to_string()});
                        json!({"prefilled_fields":prefilled,"skeleton":request_skeleton(schema, prefilled.clone()),
                            "required_fields":schema_required_fields(schema)})
                    }),
                });
                if let Some(review) = &current_review {
                    let workflow = workflow_json(
                        self.operations
                            .workflow_for_review_candidate(project_id, review.id)
                            .map_err(operation_error)?,
                    );
                    draft["continuation"] = json!({"stage":workflow["stage"],"blocks_ordinary_work":workflow["blocks_ordinary_work"],
                        "reason":workflow["reason"],"required_next_action":workflow["required_next_action"]});
                }
                // Required choice/dimension/variant identities are never silently
                // trimmed into an incomplete request. Exceptional states report a
                // structured failure with the authoritative inspection basis.
                check_materiality_draft_budget(
                    &draft,
                    project_id,
                    candidate_id,
                    current_review.as_ref().map(|record| record.id),
                )?;
                Ok(draft)
            }
            "record" => {
                let discovery_candidate_id = parse_candidate(required_str(
                    args,
                    "engineering_choice_discovery_candidate_id",
                )?)?;
                let discovery_candidate = self
                    .operations
                    .inspect_workflow_candidate(project_id, discovery_candidate_id)
                    .map_err(operation_error)?;
                let discovery = discovery_candidate
                    .content
                    .as_ref()
                    .and_then(|content| content.engineering_choice_discovery.as_ref())
                    .ok_or_else(|| {
                        HostError::new("Engineering Choice Discovery content is unavailable")
                    })?;
                let canonical = self
                    .operations
                    .canonical_basis(project_id)
                    .map_err(operation_error)?;
                let dimensions = materiality_judgments(args, discovery, &canonical)?;
                let outcome =
                    self.operations
                        .record_materiality_review(MaterialityReviewDraft {
                            project_id,
                            goal_context_id: discovery.goal_context_id,
                            baseline_analysis_snapshot_id: discovery
                                .baseline_analysis_snapshot_id,
                            session: self.host_session.clone(),
                            source_operation: format!(
                                "MCP Materiality Review for Engineering Choice Discovery {discovery_candidate_id}"
                            ),
                            rationale: required_str(args, "rationale")?.to_owned(),
                            behavioral_context_basis: behavioral_context_basis(args)?,
                            learning_participation: learning_participation(args)?,
                            engineering_choice_discovery_candidate_id: discovery_candidate_id,
                            dimensions,
                        })
                        .map_err(|error| materiality_authoring_error(error, args, discovery_candidate_id))?;
                let workflow = self
                    .operations
                    .workflow_for_review_candidate(project_id, outcome.review_candidate_id)
                    .map_err(operation_error)?;
                Ok(with_workflow(
                    materiality_review_outcome_json("record", outcome),
                    workflow,
                ))
            }
            "revise" => {
                let review_candidate_id =
                    parse_candidate(required_str(args, "review_candidate_id")?)?;
                let review_candidate = self
                    .operations
                    .inspect_workflow_candidate(project_id, review_candidate_id)
                    .map_err(operation_error)?;
                let review = review_candidate
                    .content
                    .as_ref()
                    .and_then(|content| content.materiality_review.as_ref())
                    .ok_or_else(|| HostError::new("Materiality Review content is unavailable"))?;
                let discovery_candidate = self
                    .operations
                    .inspect_workflow_candidate(
                        project_id,
                        review.engineering_choice_discovery_candidate_id,
                    )
                    .map_err(operation_error)?;
                let discovery = discovery_candidate
                    .content
                    .as_ref()
                    .and_then(|content| content.engineering_choice_discovery.as_ref())
                    .ok_or_else(|| {
                        HostError::new("Engineering Choice Discovery content is unavailable")
                    })?;
                let canonical = self
                    .operations
                    .canonical_basis(project_id)
                    .map_err(operation_error)?;
                let dimensions = materiality_judgments(args, discovery, &canonical)?;
                let outcome = self
                    .operations
                    .revise_materiality_review(MaterialityReviewRevisionDraft {
                        project_id,
                        review_candidate_id,
                        rationale: required_str(args, "rationale")?.to_owned(),
                        learning_participation: learning_participation(args)?,
                        dimensions,
                        learning_value_revision_bases: learning_value_revision_bases(args)?,
                    })
                    .map_err(|error| {
                        materiality_authoring_error(
                            error,
                            args,
                            review.engineering_choice_discovery_candidate_id,
                        )
                    })?;
                let workflow = self
                    .operations
                    .workflow_for_review_candidate(project_id, outcome.review_candidate_id)
                    .map_err(operation_error)?;
                Ok(with_workflow(
                    materiality_review_outcome_json("revise", outcome),
                    workflow,
                ))
            }
            "inspect" => {
                let goal_context_id = parse_context_item(required_str(args, "goal_context_id")?)?;
                let baseline_analysis_snapshot_id =
                    parse_analysis_snapshot(required_str(args, "baseline_analysis_snapshot_id")?)?;
                let review_candidate_id =
                    parse_candidate(required_str(args, "review_candidate_id")?)?;
                let mut paths = string_array(args, "paths")?;
                let mut components = string_array(args, "components")?;
                let mut work_contexts = string_array(args, "work_contexts")?;
                paths.sort();
                paths.dedup();
                components.sort();
                components.dedup();
                work_contexts.sort();
                work_contexts.dedup();
                let met_revisit_triggers = string_array(args, "met_revisit_triggers")?;
                let coupled_artifact_review = coupled_artifact_review(args)?;
                let outcome = self
                    .operations
                    .bind_executable_work_scope(
                        project_id,
                        goal_context_id,
                        baseline_analysis_snapshot_id,
                        review_candidate_id,
                        volicord_context::ApplicabilityScope {
                            paths: paths.clone(),
                            components: components.clone(),
                            work_contexts: work_contexts.clone(),
                        },
                        coupled_artifact_review.clone(),
                    )
                    .map_err(operation_error)?;
                let workflow = self
                    .operations
                    .workflow_for_work_basis(
                        project_id,
                        goal_context_id,
                        baseline_analysis_snapshot_id,
                        paths.clone(),
                        components.clone(),
                        work_contexts.clone(),
                        met_revisit_triggers,
                    )
                    .map_err(operation_error)?;
                let candidate = self
                    .operations
                    .inspect_workflow_candidate(project_id, review_candidate_id)
                    .map_err(operation_error)?;
                let review = candidate
                    .content
                    .as_ref()
                    .and_then(|content| content.materiality_review.as_ref())
                    .ok_or_else(|| HostError::new("Materiality Review content is unavailable"))?;
                Ok(with_workflow(
                    json!({
                        "action":"inspect",
                        "project_id":project_id.to_string(),
                        "goal_context_id":goal_context_id.to_string(),
                        "baseline_analysis_snapshot_id":baseline_analysis_snapshot_id.to_string(),
                        "review_candidate_id":outcome.review_candidate_id.to_string(),
                        "review_revision":outcome.review_revision,
                        "executable_work_scope":review.executable_work_scope.as_ref().map(executable_work_scope_json),
                        "pending_pre_write_reassessment":review.pending_pre_write_reassessment.as_ref().map(executable_work_scope_json),
                        "read_only":false,
                    }),
                    workflow,
                ))
            }
            _ => Err(HostError::new("unknown Materiality Review action")),
        }
    }

    fn learning_deliberation(&self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        let action = required_str(args, "action")?;
        let origin = declared_response_origin(args)?;
        let candidate_id = match action {
            "begin" => {
                self.operations
                    .begin_learning_deliberation(LearningDeliberationDraft {
                        project_id,
                        review_candidate_id: parse_candidate(required_str(
                            args,
                            "review_candidate_id",
                        )?)?,
                        dimension_id: required_str(args, "dimension_id")?.to_owned(),
                        session: self.host_session.clone(),
                        source_operation: required_str(args, "source_operation")?.to_owned(),
                        problem: required_str(args, "problem")?.to_owned(),
                        established_facts: string_array(args, "established_facts")?,
                    })
                    .map_err(operation_error)?
                    .deliberation_candidate_id
            }
            "inspect" => parse_candidate(required_str(args, "deliberation_candidate_id")?)?,
            "respond_select"
            | "respond_delegate"
            | "respond_skip"
            | "respond_research_or_prototype" => {
                let deliberation_candidate_id =
                    parse_candidate(required_str(args, "deliberation_candidate_id")?)?;
                let response = match action {
                    "respond_select" => LearningInitialResponse::Select {
                        selections: learning_selections(args, "selections")?,
                    },
                    "respond_delegate" => LearningInitialResponse::DelegateToAgent,
                    "respond_skip" => LearningInitialResponse::Skip,
                    "respond_research_or_prototype" => {
                        LearningInitialResponse::RequestResearchOrPrototype {
                            evidence_state: engineering_evidence_state(required_str(
                                args,
                                "evidence_state",
                            )?)?,
                        }
                    }
                    _ => {
                        return Err(HostError::new(
                            "unknown Learning Deliberation response action",
                        ))
                    }
                };
                self.operations
                    .record_learning_response_with_origin(
                        LearningResponseDraft {
                            project_id,
                            deliberation_candidate_id,
                            host: "codex".into(),
                            session: self.host_session.clone(),
                            user_turn: required_str(args, "user_turn")?.to_owned(),
                            response,
                            user_rationale: optional_string(args, "user_rationale")?,
                        },
                        origin,
                    )
                    .map_err(operation_error)?
                    .deliberation_candidate_id
            }
            "feedback" => {
                let deliberation_candidate_id =
                    parse_candidate(required_str(args, "deliberation_candidate_id")?)?;
                self.operations
                    .provide_learning_feedback(LearningFeedbackDraft {
                        project_id,
                        deliberation_candidate_id,
                        feedback: required_str(args, "feedback")?.to_owned(),
                        recommendation: LearningRecommendation {
                            selections: learning_selections(args, "recommendation_selections")?,
                            rationale: required_str(args, "recommendation_rationale")?.to_owned(),
                        },
                    })
                    .map_err(operation_error)?
                    .deliberation_candidate_id
            }
            "complete" => {
                let deliberation_candidate_id =
                    parse_candidate(required_str(args, "deliberation_candidate_id")?)?;
                self.operations
                    .complete_learning_deliberation(project_id, deliberation_candidate_id)
                    .map_err(operation_error)?
                    .deliberation_candidate_id
            }
            "reconsider" => {
                let deliberation_candidate_id =
                    parse_candidate(required_str(args, "deliberation_candidate_id")?)?;
                self.operations
                    .reconsider_learning_deliberation(LearningReconsiderationDraft {
                        project_id,
                        deliberation_candidate_id,
                        host: "codex".into(),
                        session: self.host_session.clone(),
                        user_turn: required_str(args, "user_turn")?.to_owned(),
                        rationale: required_str(args, "rationale")?.to_owned(),
                    })
                    .map_err(operation_error)?
                    .deliberation_candidate_id
            }
            _ => return Err(HostError::new("unknown Learning Deliberation action")),
        };
        let candidate = self
            .operations
            .inspect_workflow_candidate(project_id, candidate_id)
            .map_err(operation_error)?;
        let deliberation = candidate
            .content
            .as_ref()
            .and_then(|content| content.learning_deliberation.as_ref())
            .ok_or_else(|| HostError::new("Learning Deliberation content is unavailable"))?;
        let workflow = self
            .operations
            .workflow_for_review_candidate(project_id, deliberation.materiality_review_candidate_id)
            .map_err(operation_error)?;
        let explanation_basis = build_learning_explanation_basis(
            deliberation,
            &candidate.observation_basis.source_basis,
        );
        let mut response = learning_deliberation_json(
            action,
            candidate_id,
            candidate.revision,
            deliberation,
            &explanation_basis,
        );
        if origin == volicord_context::CurrentHostResponseOrigin::DelegatedTestOperator {
            response["response_origin"] = json!(origin.as_str());
        }
        Ok(with_workflow(response, workflow))
    }

    fn inquiry_frontier(&mut self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        let scope = args
            .get("material_scope")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(ToOwned::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let value = self
            .operations
            .inquiry_frontier(project_id, scope)
            .map_err(operation_error)?;
        let first_question_id = value.questions.first().map(|question| question.question_id);
        let questions = value
            .questions
            .into_iter()
            .map(|question| {
                let presentation_receipt_id = new_identity_text()?;
                let displayed = DisplayedQuestion::from(&question);
                self.presented_questions.insert(
                    presentation_receipt_id.clone(),
                    PresentedQuestion {
                        project_id,
                        displayed,
                    },
                );
                Ok(question_presentation_json(
                    question,
                    presentation_receipt_id,
                ))
            })
            .collect::<Result<Vec<_>, HostError>>()?;
        let response = json!({"questions":questions,"diagnostics":value.diagnostics.into_iter().map(|diagnostic| diagnostic.detail).collect::<Vec<_>>() });
        match first_question_id {
            Some(question_id) => Ok(
                match self
                    .operations
                    .workflow_for_question(project_id, question_id, true)
                {
                    Ok(workflow) => with_workflow(response, workflow),
                    Err(_) => response,
                },
            ),
            None => Ok(response),
        }
    }

    fn decision_record(&mut self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        let question_id = parse_question(required_str(args, "question_id")?)?;
        let revision = required_u64(args, "question_revision")?;
        let presentation_receipt_id = required_str(args, "presentation_receipt_id")?;
        let alternative = required_str(args, "alternative_key")?.to_owned();
        let work_scope = match required_str(args, "work_scope")? {
            "unresolved" => DecisionWorkScope::Unresolved,
            "project_wide" => DecisionWorkScope::ProjectWide,
            "work_item" => DecisionWorkScope::WorkItem(parse_context_item(required_str(
                args,
                "work_item_id",
            )?)?),
            _ => {
                return Err(HostError::new(
                    "work_scope must be unresolved, project_wide, or work_item",
                ))
            }
        };
        let turn = required_str(args, "user_turn")?.to_owned();
        // This MCP boundary receives caller text, not authenticated host events.
        // Never interpret a transport envelope as the user's selected answer.
        if turn.trim_start().starts_with('<')
            || turn.contains("<send_user_message_question_reply>")
            || turn.contains("</send_user_message_question_reply>")
        {
            return Err(HostError::new(
                "user_turn must contain the selected user's answer, never a host envelope",
            ));
        }
        let presented = self
            .presented_questions
            .get(presentation_receipt_id)
            .cloned()
            .ok_or_else(|| {
                HostError::new(
                    "the current host did not present this Question through inquiry_frontier",
                )
            })?;
        let recommendation = self
            .operations
            .canonical_basis(project_id)
            .map_err(operation_error)?
            .active_questions
            .into_iter()
            .find(|question| question.id == question_id)
            .map(|question| question.recommendation)
            .ok_or_else(|| {
                HostError::new("current Question recommendation basis is unavailable")
            })?;
        if presented.project_id != project_id
            || presented.displayed.question_id != question_id
            || presented.displayed.revision != revision
        {
            return Err(HostError::new(
                "presentation receipt does not match the exact current Question revision or Project",
            ));
        }
        let origin = declared_response_origin(args)?;
        let source = self
            .operations
            .record_user_source_with_origin(
                project_id,
                "codex".into(),
                self.host_session.clone(),
                turn.clone(),
                origin,
            )
            .map_err(operation_error)?;
        let source_id = parse_source(&source.identity)?;
        let result = self
            .operations
            .record_inquiry_responses(
                project_id,
                vec![BatchResponseItem {
                    operation_id: new_operation_id()?,
                    response: CurrentHostResponse {
                        project_id,
                        source_id,
                        host: "codex".into(),
                        session: self.host_session.clone(),
                        turn,
                        displayed: presented.displayed,
                        mapping: ResponseMapping::ExplicitAlternative {
                            alternative_key: alternative,
                            user_rationale: args
                                .get("user_rationale")
                                .and_then(Value::as_str)
                                .map(ToOwned::to_owned),
                        },
                        work_scope,
                        applicability: ApplicabilityScope {
                            paths: Vec::new(),
                            components: Vec::new(),
                            work_contexts: Vec::new(),
                        },
                        assumptions: Vec::new(),
                        revisit_triggers: Vec::new(),
                    },
                }],
            )
            .map_err(operation_error)?;
        let all_succeeded = result.all_succeeded();
        let mut response = json!({"project_id":project_id.to_string(),"user_response_source_id":source_id.to_string(),"user_response_host_session":self.host_session,"user_turn_content_provenance":"caller_supplied_not_host_authenticated","async_reply":args.get("async_reply"),"all_succeeded":all_succeeded,"outcomes":result.items.into_iter().map(|(id,revision,outcome)| json!({"question_id":id.to_string(),"revision":revision,"outcome":format!("{:?}",outcome)})).collect::<Vec<_>>(),"post_choice_agent_feedback":all_succeeded.then(|| json!({"recommendation":recommendation.alternative_key,"rationale":recommendation.rationale,"source_ids":recommendation.source_basis.into_iter().map(|id| id.to_string()).collect::<Vec<_>>() })) });
        if origin == volicord_context::CurrentHostResponseOrigin::DelegatedTestOperator {
            response["response_origin"] = json!(origin.as_str());
        }
        Ok(
            match self
                .operations
                .workflow_for_question(project_id, question_id, false)
            {
                Ok(workflow) => with_workflow(response, workflow),
                Err(_) => response,
            },
        )
    }

    fn checkpoint_record(&self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        let goal_context_id = parse_context_item(required_str(args, "goal_context_id")?)?;
        let baseline_analysis_snapshot_id =
            parse_analysis_snapshot(required_str(args, "baseline_analysis_snapshot_id")?)?;
        let decision_components = string_array(args, "decision_components")?;
        let work_contexts = string_array(args, "work_contexts")?;
        let met_revisit_triggers = string_array(args, "met_revisit_triggers")?;
        let verification = args
            .get("verification")
            .and_then(Value::as_array)
            .ok_or_else(|| HostError::new("verification must be an array"))?
            .iter()
            .map(command_verification)
            .collect::<Result<Vec<_>, _>>()?;
        let result = self
            .operations
            .record_grounded_checkpoint(GroundedCheckpointDraft {
                verification_basis: serde_json::from_value(
                    args.get("verification_basis")
                        .cloned()
                        .ok_or_else(|| HostError::new("verification_basis is required"))?,
                )
                .map_err(|error| HostError::new(format!("invalid verification_basis: {error}")))?,
                project_id,
                goal_context_id,
                baseline_analysis_snapshot_id,
                kind: checkpoint_kind(required_str(args, "kind")?)?,
                work_state: work_state(required_str(args, "work_state")?)?,
                state_change: optional_string(args, "state_change")?,
                applied_decisions: decision_ids(args, "applied_decision_ids")?,
                decision_components: decision_components.clone(),
                work_contexts: work_contexts.clone(),
                met_revisit_triggers: met_revisit_triggers.clone(),
                verification,
                known_limits: string_array(args, "known_limits")?,
                non_goals: string_array(args, "non_goals")?,
                next_step: required_str(args, "next_step")?.to_owned(),
                handoff_to: optional_string(args, "handoff_to")?,
            });
        let result = match result {
            Ok(result) => result,
            Err(error) => {
                if let Some(violation) = error.checkpoint_scope_violation() {
                    let mismatch = &violation.mismatch;
                    return Err(HostError::with_details(
                        error.to_string(),
                        json!({
                            "scope_violations": {
                                "uncovered_paths": mismatch.uncovered_paths,
                                "uncovered_components": mismatch.uncovered_components,
                                "uncovered_work_contexts": mismatch.uncovered_work_contexts,
                                "executable_scope": {
                                    "paths": mismatch.executable_scope.paths,
                                    "components": mismatch.executable_scope.components,
                                    "work_contexts": mismatch.executable_scope.work_contexts,
                                },
                                "basis": {
                                    "review_candidate_id": violation.review_candidate_id.map(|id| id.to_string()),
                                    "review_revision": violation.review_revision,
                                    "materiality_dimension_ids": mismatch.materiality_dimension_ids,
                                    "bound_analysis_snapshot_id": mismatch.bound_analysis_snapshot_id.to_string(),
                                },
                                "required_next_action": violation.workflow.required_next_action.as_ref().map(|action| json!({
                                    "tool": action.tool,
                                    "action": action.action,
                                })),
                            },
                            "workflow": workflow_json(violation.workflow.clone()),
                        }),
                    ));
                }
                let workflow = self
                    .operations
                    .workflow_for_work_basis(
                        project_id,
                        goal_context_id,
                        baseline_analysis_snapshot_id,
                        Vec::new(),
                        decision_components,
                        work_contexts,
                        met_revisit_triggers,
                    )
                    .map(workflow_json)
                    .unwrap_or_else(|workflow_error| {
                        json!({
                            "reason":"work-authority guidance could not be evaluated",
                            "diagnostic":workflow_error.to_string(),
                        })
                    });
                let cause = canonical_cause_json(&error);
                let mut host_error = operation_error(error);
                let details = host_error.details.get_or_insert_with(|| json!({}));
                details["workflow"] = workflow;
                details["cause"] = cause;
                details["bound_identities"] = json!({"project_id":project_id.to_string(),
                    "goal_context_id":goal_context_id.to_string(),"baseline_analysis_snapshot_id":baseline_analysis_snapshot_id.to_string()});
                details["checkpoint_recorded"] = json!(false);
                details["completion_ready"] = json!(false);
                if let Some(location) = details.get("authoring_location") {
                    details["field_path"] = json!(format!(
                        "arguments.{}",
                        location["field_path"].as_str().unwrap_or_default()
                    ));
                    let review_id = details["workflow"]["satisfied_basis_identities"]
                        .as_array()
                        .and_then(|identities| {
                            identities
                                .iter()
                                .find(|identity| identity["kind"] == "materiality_review_candidate")
                        })
                        .map(|identity| identity["identity"].clone());
                    let mut next =
                        json!({"tool":"candidate_inspect","project_id":project_id.to_string()});
                    if let Some(review_id) = review_id {
                        next["candidate_id"] = review_id;
                    }
                    details["next_supported_action"] = next;
                    details["recovery_operation"] = json!({"tool":"checkpoint_record",
                        "instruction":"Correct the named evidence field using actual inspected surfaces and observed focused verification, then resubmit with the same retained Goal/baseline. Do not infer passed evidence or change work_state to conceal a failure."});
                }
                return Err(host_error);
            }
        };
        let workflow = LocalOperations::workflow_after_checkpoint(
            project_id,
            result.checkpoint_id,
            result.goal_context_id,
            result.baseline_analysis_snapshot_id,
        );
        Ok(with_workflow(
            json!({
                "checkpoint_id":result.checkpoint_id.to_string(),
                "revision":result.checkpoint_revision,
                "goal_context_id":result.goal_context_id.to_string(),
                "baseline_analysis_snapshot_id":result.baseline_analysis_snapshot_id.to_string(),
                "current_analysis_snapshot_id":result.current_analysis_snapshot_id.to_string(),
                "baseline_repository_snapshot_id":result.baseline_repository_snapshot_id.to_string(),
                "current_repository_snapshot_id":result.current_repository_snapshot_id.to_string(),
                "current_repository_source_id":result.current_repository_source_id.to_string(),
                "pre_existing_dirty_paths":result.pre_existing_dirty_paths,
                "changed_paths":result.changed_paths,
                "applied_decision_ids":result.applied_decisions.into_iter().map(|id| id.to_string()).collect::<Vec<_>>(),
                "verification_source_ids":result.verification_source_ids.into_iter().map(|id| id.to_string()).collect::<Vec<_>>(),
                "explanation_production":work_production_followup(project_id,result.goal_context_id,"boundary"),
            }),
            workflow,
        ))
    }

    fn context_record(&self, args: &Value) -> Result<Value, HostError> {
        let role = context_item_role(required_str(args, "role")?)?;
        let project_id = project(args)?;
        let transition = args.get("work_transition").and_then(Value::as_str);
        let result = if role == ContextItemRole::Goal {
            let transition = match transition {
                Some("continue") => volicord_operations::WorkTransition::Continue {
                    goal_context_id: parse_context_item(required_str(args, "goal_context_id")?)?,
                },
                Some("start_new") => volicord_operations::WorkTransition::StartNew {
                    host: "codex".into(), session: self.host_session.clone(),
                    user_turn: required_str(args, "user_turn")?.to_owned(),
                    statement: required_str(args, "statement")?.to_owned(),
                },
                None => {
                    let workflow = self.operations.workflow_after_recall(project_id).map_err(operation_error)?;
                    if workflow.stage != WorkflowStage::Goal {
                        return Err(HostError::with_details(
                            "an existing Work requires explicit work_transition: continue or start_new",
                            json!({"diagnostic":"work_transition_required", "workflow":workflow_json(workflow),
                                "next_supported_action":{"tool":"context_record", "work_transition":["continue","start_new"]}}),
                        ));
                    }
                    volicord_operations::WorkTransition::StartNew {
                        host: "codex".into(), session: self.host_session.clone(),
                        user_turn: required_str(args, "user_turn")?.to_owned(),
                        statement: required_str(args, "statement")?.to_owned(),
                    }
                },
                _ => return Err(HostError::new("invalid work_transition")),
            };
            self.operations.transition_work(project_id, transition)
        } else {
            self.operations.record_current_host_user_context(project_id, "codex".into(),
                self.host_session.clone(), required_str(args, "user_turn")?.to_owned(),
                role, required_str(args, "statement")?.to_owned())
        }.map_err(operation_error)?;
        let mut response = json!({
            "project_id": project_id.to_string(),
            "source_id": result.source_id.to_string(),
            "context_item_id": result.context_item_id.to_string(),
            "revision": result.context_item_revision,
            "role": context_item_role_name(result.role),
            "work_transition": if role == ContextItemRole::Goal { Some(transition.unwrap_or("start_new")) } else { None },
            "canonical_mutation": transition != Some("continue"),
            "user_turn_content_provenance": "caller_supplied_not_host_authenticated",
        });
        Ok(if result.role == ContextItemRole::Goal {
            response["explanation_production"] = work_production_followup(
                project_id,
                result.context_item_id,
                if transition == Some("continue") {
                    "progress"
                } else {
                    "initiation"
                },
            );
            let workflow = if transition == Some("continue") {
                self.operations
                    .workflow_after_work_continuation(project_id, result.context_item_id)
                    .map_err(operation_error)?
            } else {
                LocalOperations::workflow_after_goal(project_id, result.context_item_id)
            };
            with_workflow(response, workflow)
        } else {
            response
        })
    }

    fn work_explanation(&mut self, args: &Value) -> Result<Value, HostError> {
        self.explanation_requests
            .retain(|_, r| r.started.elapsed() < std::time::Duration::from_secs(1800));
        let project = project(args)?;
        let subject = if args.get("decision_id").is_some() {
            if args.get("scope").is_some() {
                return Err(HostError::new(
                    "Work publication scope does not belong to Decision",
                ));
            }
            ExplanationSubject::Decision(DecisionId::from_bytes(parse_identity(required_str(
                args,
                "decision_id",
            )?)?))
        } else {
            ExplanationSubject::work_publication(
                parse_context_item(required_str(args, "work_item_id")?)?,
                args.get("scope")
                    .map(|scope| {
                        scope
                            .as_str()
                            .ok_or_else(|| HostError::new("Work publication scope must be text"))
                    })
                    .transpose()?
                    .unwrap_or("article"),
            )
            .map_err(HostError::new)?
        };
        match required_str(args, "action")? {
            "editions" => self
                .operations
                .work_explanation_editions(
                    project,
                    subject,
                    args.get("after_language").and_then(Value::as_str),
                )
                .map_err(operation_error),
            "verification" => {
                let Some(work) = subject.work() else {
                    return Err(HostError::new("Work subject required"));
                };
                Ok(
                    json!({"project_id":project.to_string(),"work_item_id":work.to_string(),"verification_report":self.operations.read_work_verification(project,work).map_err(operation_error)?,"read_only":true}),
                )
            }
            "status" => {
                let mut status = self
                    .operations
                    .explanation_production_status(
                        project,
                        subject,
                        required_str(args, "language")?,
                    )
                    .map_err(operation_error)?;
                let live = status["production_id"].is_string()
                    && self.explanation_requests.values().any(|request| {
                        request.production_id.as_deref() == status["production_id"].as_str()
                            && request.project == project
                            && request.subject == subject
                            && request.language == args["language"]
                    });
                status["live_request"] = json!(live);
                if status["state"] == "awaiting_host_interpretation" && !live {
                    status["state"] = json!("resume_required");
                }
                Ok(status)
            }
            "review" => {
                let request = self
                    .explanation_requests
                    .get(required_str(args, "generation_id")?)
                    .ok_or_else(|| {
                        HostError::new("request unavailable; explicitly produce again")
                    })?;
                if request.project != project || request.subject != subject {
                    return Err(HostError::new("reader review Project/subject mismatch"));
                }
                let production_id = request.production_id.as_deref().ok_or_else(|| {
                    HostError::new("reader review requires an explicit produce request")
                })?;
                let review: volicord_operations::ExplanationReaderReview = serde_json::from_value(
                    json!({"realization":args["realization"],"checks":args["checks"],"comparison_article_publication":args["comparison_article_publication"]}),
                )
                .map_err(|_| HostError::new("invalid exact-realization reader review"))?;
                if review.realization.plan_fingerprint != request.fingerprint
                    || review.realization.language != request.language
                {
                    return Err(HostError::new(
                        "reader review preparation/language mismatch",
                    ));
                }
                for citation in review.realization.citations() {
                    if !request.retrieved.contains(&(
                        citation.source_id.clone(),
                        citation.observation_fingerprint.clone(),
                    )) {
                        return Err(HostError::new("reader review requires exact Source retrieval in this current explanation request"));
                    }
                }
                self.operations
                    .assess_explanation_reader(
                        project,
                        subject,
                        &request.language,
                        production_id,
                        review,
                    )
                    .map_err(operation_error)
            }
            "assess" => {
                let request_id = required_str(args, "generation_id")?;
                let request = self.explanation_requests.get(request_id).ok_or_else(|| {
                    HostError::new(
                        "request unavailable; inspect status and explicitly produce again",
                    )
                })?;
                if request.project != project || request.subject != subject {
                    return Err(HostError::new(
                        "explanation request Project/subject mismatch",
                    ));
                }
                let id = request.production_id.as_deref().ok_or_else(|| {
                    HostError::new("assessment requires an explicit produce request")
                })?;
                let mut assessment: volicord_operations::ExplanationDiagramAssessment =
                    serde_json::from_value(args["assessment"].clone())
                        .map_err(|_| HostError::new("invalid diagram assessment"))?;
                assessment.source_ids = request
                    .retrieved
                    .iter()
                    .map(|(source, _)| source.clone())
                    .collect();
                self.operations
                    .assess_explanation_diagrams(
                        project,
                        subject,
                        &request.language,
                        id,
                        assessment,
                    )
                    .map_err(operation_error)
            }
            "fail" => {
                let request_id = required_str(args, "generation_id")?;
                let request = self.explanation_requests.get(request_id).ok_or_else(|| {
                    HostError::new(
                        "request unavailable; inspect status and explicitly produce again",
                    )
                })?;
                if request.project != project || request.subject != subject {
                    return Err(HostError::new(
                        "explanation request Project/subject mismatch",
                    ));
                }
                let id = request.production_id.as_deref().ok_or_else(|| {
                    HostError::new("failure status requires an explicit produce request")
                })?;
                let failure = serde_json::from_value(args["failure"].clone())
                    .map_err(|_| HostError::new("invalid production failure"))?;
                let result = self
                    .operations
                    .fail_explanation_production(project, subject, &request.language, id, failure)
                    .map_err(operation_error)?;
                self.explanation_requests.remove(request_id);
                Ok(result)
            }
            "prepare" | "generate" | "produce" => {
                let language = required_str(args, "language")?;
                let producing = args["action"] == "produce";
                if args["action"] != "prepare" && self.explanation_requests.len() >= 32 {
                    return Err(HostError::new("active explanation request capacity reached; finish a request or restart; no production started"));
                }
                let production = if producing {
                    let reason = serde_json::from_value(args["reason"].clone())
                        .map_err(|_| HostError::new("production reason required"))?;
                    let result = self
                        .operations
                        .begin_explanation_production(project, subject, language, reason)
                        .map_err(operation_error)?;
                    if result["generation_status"] == "skipped_unchanged_basis" {
                        return Ok(result);
                    }
                    Some(result)
                } else {
                    None
                };
                let plan = if let Some(production) = &production {
                    serde_json::from_value(production["plan"].clone())
                        .map_err(|_| HostError::new("production plan unavailable"))?
                } else {
                    self.operations
                        .prepare_explanation(project, subject, language)
                        .map_err(operation_error)?
                };
                let manifest = self.operations.explanation_source_discovery(&plan);
                let mut result = json!({"plan":plan,"source_inventory":manifest,"generation_status":"not_requested",
                    "read_only":!producing,"semantic_approval":"not_established"});
                if args["action"] == "generate" || producing {
                    result["production_id"] = production
                        .as_ref()
                        .map(|p| p["production_id"].clone())
                        .unwrap_or(Value::Null);
                    if self.explanation_requests.len() >= 32 {
                        return Err(HostError::new("active explanation request capacity reached; finish a request or restart; no generation or recording completed"));
                    }
                    let request_id = new_identity_text()?;
                    result["generation_status"] = json!("awaiting_host_interpretation");
                    result["generation_id"] = json!(request_id.clone());
                    result["host_session_correlation"] = json!(self.host_session);
                    result["next_action"] = json!("The current authorized interactive host must now investigate relevant evidence. Read plan.instructions and question_grounding: every paragraph needs genuinely supporting prepared canonical evidence_keys and the question's required key relationship, independently of Source citations. Follow source_inventory.discovery through canonical_inspect, joining compact JSON chunks with exact selector, next_offset and expected_fingerprint; restart if the list changes. Discover only relevant Source copies; observe additional relevant included files with work_source using explicit permitted retention when needed. Read every selected Source through work_explanation read_source with this generation_id. Author a distinct heading and synopsis connecting the problem, actual approach and supported outcome; then write reader narrative. Use compose with this generation_id and a host-authored draft to derive mechanical citation bindings. A fresh record-only document can omit unavailable technical detail; technical claims keep their Source dependencies. A no-change investigation is not a patch. Host transmission authorization is separate from this canonical plan; missing plan data establishes neither consent nor its absence. Submit the host-created realization through work_explanation record with this generation_id. The user need not author JSON. If host generation/access is unavailable, report that incomplete condition and use recorded facts as a read-only fallback. Preparation alone is not generated prose. No automatic retries or background provider calls.");
                    if matches!(
                        subject,
                        ExplanationSubject::WorkName(_) | ExplanationSubject::WorkSummary(_)
                    ) {
                        result["next_action"] = json!("The authorized active host authors exactly the prepared name or summary scope. Follow plan.instructions and question_grounding; name uses Goal alone, summary binds Goal, selected report and current progress qualifications (state, verification coverage, review/acceptance resets, limits and next direction), and any technical assertion needs permitted Source retrieval with this same generation_id and scope. Compose, then record. Each scope replaces only its own publication; never extract or rebind stale article text. No automatic model dispatch or new authority is granted.");
                    }
                    if producing && matches!(subject, ExplanationSubject::WorkSummary(_)) {
                        if let Some(production) = &production {
                            for field in [
                                "reader_review_obligations",
                                "reader_review_required",
                                "reader_review_guidance",
                                "comparison_article_publication",
                            ] {
                                result[field] = production[field].clone();
                            }
                        }
                        result["next_action"] = json!("Compose the exact authorized summary. At final handoff read the final same-language article and check its publication against comparison_article_publication. Read the card without its title or article. Confirm that its opening states the Work purpose or user-visible contract in terms a caller can use. If packaging, test or operational evidence leads the card, revise it so the actual result comes first. Compare Work state, remaining action and terms with the article and records. Use review with this generation_id, exact composed realization, each returned obligation and the exact comparison_article_publication you reviewed (null before an article exists). Then record. A replaced article needs fresh comparison. Read back both and check content_complete. No background dispatch or new authority.");
                    }
                    if matches!(subject, ExplanationSubject::Work(_)) {
                        let article = result["next_action"].as_str().unwrap_or_default();
                        result["next_action"] = json!(format!("{article} Work card production additionally requires explicit generate/compose/record for scope=name and scope=summary, each from its own current preparation. Article heading/synopsis never substitute for those independently admitted card publications. Do not copy or rebind stale prose."));
                    }
                    if matches!(subject, ExplanationSubject::Decision(_)) {
                        result["next_action"] = json!("The authorized active host authors a reader-directed Decision article from this exact plan: question context, actual alternatives/consequences, recorded recommendation and recommendation rationale, recorded choice and any declared test-response origin separately from the recorded technical rationale, applicability and qualified later interpretation. Use section_heading/narrative in useful order; no compulsory empty sections. Technical Source unavailability limits independent verification, not the retained recommendation. Compose then record with this generation_id. No Work Source authority or automatic model dispatch is granted; host/access failure remains incomplete.");
                    }
                    if producing
                        && matches!(
                            subject,
                            ExplanationSubject::Work(_) | ExplanationSubject::Decision(_)
                        )
                    {
                        let instruction = result["next_action"]
                            .as_str()
                            .unwrap_or_default()
                            .to_owned();
                        result["reader_review_obligations"] =
                            json!(volicord_projections::reader_review_obligations(subject));
                        result["reader_review_required"] = json!(true);
                        result["next_action"] = json!(format!("{instruction} Before record, use assess for diagram applicability: authored, justified not_needed or insufficient_evidence. Then use review with this generation_id, exact composed realization and every returned reader obligation: outcome, concrete rationale and exact unit_indices. For a use or recovery flow, point to grounded action and result units. If the Work changes a machine-facing interface, verify each affected public field, flag and status against its exact spelling in the actual output or contract. Show a minimal representative command and result for each materially different public output mode involved in the change or recovery. Cover the default display and flag-selected format when both apply. Preserve exact diagnostic prefixes, output streams, structure and exit status where they affect recovery. Separate illustrative values from observed ones and explain what the reader does on each material outcome. If completion is paused or refused, identify the grounded reason, the next actor and the exact supported recovery action when known. For Decision review, locate the question before outcomes. For diagram assessment, explain how the reader can follow the actual handoffs, branches or state in prose, or show a cited figure. Missing evidence stays insufficient. Currentness, byte bindings and a positive host review are not independent semantic or Human approval. Inspect content_complete/reader_review_required after record. No automatic reauthoring or Source renewal."));
                    }
                    explanation_tool_result(result.clone())?;
                    self.explanation_requests.insert(
                        request_id,
                        HostExplanationRequest {
                            project,
                            subject,
                            language: language.into(),
                            fingerprint: plan.fingerprint.clone(),
                            retrieved: BTreeSet::new(),
                            started: std::time::Instant::now(),
                            production_id: production
                                .as_ref()
                                .and_then(|p| p["production_id"].as_str())
                                .map(str::to_owned),
                        },
                    );
                }
                Ok(result)
            }
            "read_evidence" => {
                let request = self
                    .explanation_requests
                    .get(required_str(args, "generation_id")?)
                    .ok_or_else(|| {
                        HostError::new(
                            "explanation request unavailable or expired; explicitly generate again",
                        )
                    })?;
                if request.project != project || request.subject != subject {
                    return Err(HostError::new("explanation request Project/Work mismatch"));
                }
                if let Some(id) = &request.production_id {
                    self.operations
                        .validate_explanation_production(
                            project,
                            subject,
                            &request.language,
                            id,
                            &request.fingerprint,
                        )
                        .map_err(operation_error)?;
                }
                self.operations
                    .read_explanation_evidence_page(
                        project,
                        subject,
                        &request.language,
                        &request.fingerprint,
                        required_str(args, "evidence_key")?,
                        volicord_operations::ExplanationEvidencePage {
                            offset: args
                                .get("offset")
                                .and_then(Value::as_u64)
                                .map(usize::try_from)
                                .transpose()
                                .map_err(|_| HostError::new("offset exceeds platform bound"))?
                                .unwrap_or(0),
                            expected_fingerprint: args
                                .get("expected_fingerprint")
                                .and_then(Value::as_str),
                        },
                    )
                    .map_err(operation_error)
            }
            "read_source" => {
                let request_id = required_str(args, "generation_id")?;
                let request = self
                    .explanation_requests
                    .get_mut(request_id)
                    .ok_or_else(|| {
                        HostError::new(
                            "explanation request unavailable or expired; explicitly generate again",
                        )
                    })?;
                if request.project != project || request.subject != subject {
                    return Err(HostError::new("explanation request Project/Work mismatch"));
                }
                if let Some(id) = &request.production_id {
                    self.operations
                        .validate_explanation_production(
                            project,
                            subject,
                            &request.language,
                            id,
                            &request.fingerprint,
                        )
                        .map_err(operation_error)?;
                }
                let Some(work) = subject.work() else {
                    return Err(HostError::new("Decision does not grant Work Source access"));
                };
                let source = parse_source(required_str(args, "source_id")?)?;
                let read = self
                    .operations
                    .read_explanation_source(project, work, source)
                    .map_err(operation_error)?;
                let fingerprint = required_str(&read, "observation_fingerprint")?;
                if request.retrieved.len() >= 128 {
                    return Err(HostError::new("explanation request retrieval capacity reached; finish or explicitly start a fresh request"));
                }
                request
                    .retrieved
                    .insert((source.to_string(), fingerprint.into()));
                Ok(read)
            }
            "compose" | "record" => {
                let request_id = required_str(args, "generation_id")?;
                let request = self.explanation_requests.get(request_id).ok_or_else(|| {
                    HostError::new(
                        "explanation request unavailable or expired; explicitly generate again",
                    )
                })?;
                if request.project != project || request.subject != subject {
                    return Err(HostError::new("explanation request Project/Work mismatch"));
                }
                if let Some(id) = &request.production_id {
                    self.operations
                        .validate_explanation_production(
                            project,
                            subject,
                            &request.language,
                            id,
                            &request.fingerprint,
                        )
                        .map_err(operation_error)?;
                }
                let composing = args["action"] == "compose";
                let response: ExplanationRealization = if composing {
                    let draft: volicord_operations::WorkExplanationDraft =
                        serde_json::from_value(args["draft"].clone())
                            .map_err(|_| HostError::new("invalid host-authored Work draft"))?;
                    if draft.plan_fingerprint != request.fingerprint
                        || draft.language != request.language
                    {
                        return Err(HostError::new(
                            "explanation request preparation/language mismatch",
                        ));
                    }
                    match subject {
                        ExplanationSubject::Work(_)
                        | ExplanationSubject::WorkName(_)
                        | ExplanationSubject::WorkSummary(_) => self
                            .operations
                            .compose_subject_explanation(project, subject, draft),
                        ExplanationSubject::Decision(decision) => self
                            .operations
                            .compose_decision_explanation(project, decision, draft),
                        _ => return Err(HostError::new("unsupported article subject")),
                    }
                    .map_err(operation_error)?
                } else {
                    serde_json::from_value(args["realization"].clone())
                        .map_err(|_| HostError::new("invalid host explanation realization"))?
                };
                if response.plan_fingerprint != request.fingerprint {
                    return Err(HostError::new("explanation request preparation mismatch"));
                }
                for citation in response.citations() {
                    if !request.retrieved.contains(&(
                        citation.source_id.clone(),
                        citation.observation_fingerprint.clone(),
                    )) {
                        return Err(HostError::new("citation requires exact Source retrieval in this current explanation request"));
                    }
                }
                if composing {
                    return Ok(
                        json!({"generation_status":"composed_host_interpretation", "realization":response,
                        "retained":false,"semantic_approval":"not_established"}),
                    );
                }
                let retained = self
                    .operations
                    .record_explanation_for_production(
                        project,
                        subject,
                        &request.language,
                        response,
                        request.production_id.as_deref(),
                    )
                    .map_err(operation_error)?;
                self.explanation_requests.remove(request_id);
                Ok(
                    json!({"generation_status":"recorded_host_interpretation","publication_id":retained.publication_id,"explanation":retained,
                    "host_session_correlation":self.host_session,"host_session_status":"server_generated_correlation_not_authentication",
                    "semantic_approval":"not_established"}),
                )
            }
            "delete" => {
                let deleted = self
                    .operations
                    .delete_explanations(project, subject)
                    .map_err(operation_error)?;
                self.explanation_requests
                    .retain(|_, r| r.project != project || r.subject != subject);
                Ok(json!({"deleted":deleted,"canonical_mutated":false}))
            }
            _ => Err(HostError::new("unsupported explanation action")),
        }
    }

    fn work_source(&self, args: &Value) -> Result<Value, HostError> {
        let project = project(args)?;
        let work = parse_context_item(required_str(args, "work_item_id")?)?;
        match required_str(args, "action")? {
            "record_check" => {
                let request: volicord_operations::WorkCheckRecording =
                    serde_json::from_value(args["recording"].clone())
                        .map_err(|e| HostError::new(format!("invalid check recording: {e}")))?;
                if request.work_item_id != work {
                    return Err(HostError::new(
                        "recording Work differs from authorized Work",
                    ));
                }
                let receipt = self
                    .operations
                    .record_work_check(project, request)
                    .map_err(operation_error)?;
                Ok(json!({
                    "receipt":receipt,
                    "effective_work_state":receipt.effective_work_state,
                    "explanation_production":work_production_followup(project,work,"boundary"),
                }))
            }
            "observe_file" => {
                let receipt = self
                    .operations
                    .observe_work_file(volicord_operations::FileObservationRequest {
                        byte_range: args
                            .get("byte_range")
                            .map(|v| {
                                serde_json::from_value(v.clone())
                                    .map_err(|_| HostError::new("invalid explicit file byte range"))
                            })
                            .transpose()?,
                        project_id: project,
                        work_item_id: work,
                        analysis_snapshot_id: parse_analysis_snapshot(required_str(
                            args,
                            "analysis_snapshot_id",
                        )?)?,
                        path: required_str(args, "path")?.into(),
                        before_source_id: args
                            .get("before_source_id")
                            .and_then(Value::as_str)
                            .map(parse_source)
                            .transpose()?,
                        retain_seconds: required_u64(args, "retain_seconds")?,
                    })
                    .map_err(operation_error)?;
                Ok(
                    json!({"project_id":project.to_string(),"work_item_id":work.to_string(),"source_id":receipt.source_id.to_string(),
                    "revision":receipt.source_revision,"observed_at_unix_micros":receipt.observed_at_unix_micros,
                    "retained_until_unix_micros":receipt.retained_until_unix_micros,
                    "inspect":{"tool":"canonical_inspect","project_id":project.to_string(),"work_item_id":work.to_string(),
                        "record_kind":"source","record_id":receipt.source_id.to_string(),"revision":receipt.source_revision,"field":"body"}}),
                )
            }
            _ => Err(HostError::new("unknown Work Source action")),
        }
    }

    fn canonical_inspect(&self, args: &Value) -> Result<Value, HostError> {
        if args.get("field").is_some() {
            return self
                .operations
                .canonical_evidence_detail(project(args)?, &evidence_detail_request(args, None)?)
                .map_err(operation_error);
        }
        if args.get("offset").is_some() {
            return self
                .operations
                .canonical_inspection_page(
                    project(args)?,
                    usize::try_from(required_u64(args, "offset")?)
                        .map_err(|_| HostError::new("offset exceeds platform bound"))?,
                    args.get("expected_fingerprint").and_then(Value::as_str),
                )
                .map_err(operation_error);
        }
        let projection = self
            .operations
            .memory_inspection(project(args)?)
            .map_err(operation_error)?;
        Ok(
            json!({"detail_inspection":{"tool":"canonical_inspect","offset":0,"purpose":"page all retained record identities, revisions and detail_fields"},"records":projection.canonical_inspection.into_iter().map(|record| json!({"kind":format!("{:?}",record.kind).to_lowercase(),"identity":record.identity,"revision":record.revision,"lifecycle_state":record.lifecycle_state,"statement_role":record.statement_role,"summary":record.summary,"source_basis":record.source_basis.into_iter().map(|source| source.to_string()).collect::<Vec<_>>()})).collect::<Vec<_>>(),"read_only":true}),
        )
    }

    fn canonical_mutate(&self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        let source = self
            .operations
            .record_user_source(
                project_id,
                "codex".into(),
                self.host_session.clone(),
                required_str(args, "user_turn")?.to_owned(),
            )
            .map_err(operation_error)?;
        let authorization = parse_source(&source.identity)?;
        let action = required_str(args, "action")?;
        if action == "forget" {
            let bytes = parse_identity(required_str(args, "record_id")?)?;
            let record = match required_str(args, "record_kind")? {
                "source" => CanonicalRecordId::Source(SourceId::from_bytes(bytes)),
                "question" => CanonicalRecordId::Question(QuestionId::from_bytes(bytes)),
                "decision" => CanonicalRecordId::Decision(DecisionId::from_bytes(bytes)),
                "context_item" => CanonicalRecordId::ContextItem(ContextItemId::from_bytes(bytes)),
                "checkpoint" => CanonicalRecordId::Checkpoint(CheckpointId::from_bytes(bytes)),
                _ => return Err(HostError::new("record kind is not forgettable")),
            };
            let outcome = self
                .operations
                .forget_record(project_id, record, authorization)
                .map_err(operation_error)?;
            return Ok(json!({
                "action": action,
                "record_kind": outcome.record_kind,
                "identity": outcome.identity,
                "operation_id": outcome.operation_id.to_string(),
                "state": format!("{:?}", outcome.state).to_lowercase(),
                "canonical_committed": outcome.canonical_committed,
                "candidate_cleanup_completed": outcome.candidate_cleanup_completed,
                "managed_derived_cleanup_completed": outcome.managed_derived_cleanup_completed,
                "residue_verified": outcome.residue_verified,
                "replayed": outcome.replayed,
                "provider_deletion": format!("{:?}", outcome.provider_deletion).to_lowercase(),
                "diagnostic": outcome.diagnostic,
                "user_response_source_id": authorization.to_string(),
            }));
        }
        let outcome = match action {
            "correct_context" => self.operations.correct_context_item(
                project_id,
                ContextItemId::from_bytes(parse_identity(required_str(args, "record_id")?)?),
                ContextItemCorrectionDraft {
                    expected_revision: required_u64(args, "expected_revision")?,
                    corrected_statement: required_str(args, "corrected_text")?.to_owned(),
                    kind: CorrectionKind::Expression,
                    user_authorization_source_id: authorization,
                },
            ),
            "correct_decision" => self.operations.correct_decision(
                project_id,
                DecisionId::from_bytes(parse_identity(required_str(args, "record_id")?)?),
                DecisionCorrectionDraft {
                    expected_revision: required_u64(args, "expected_revision")?,
                    corrected_user_rationale: Some(
                        required_str(args, "corrected_text")?.to_owned(),
                    ),
                    kind: CorrectionKind::Expression,
                    user_authorization_source_id: authorization,
                },
            ),
            "supersede_decision" => self.operations.supersede_decision_choice(
                project_id,
                DecisionId::from_bytes(parse_identity(required_str(args, "record_id")?)?),
                authorization,
                required_str(args, "alternative_key")?.to_owned(),
                args.get("rationale")
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned),
            ),
            _ => return Err(HostError::new("unknown canonical mutation action")),
        }
        .map_err(operation_error)?;
        Ok(
            json!({"action":action,"record_kind":outcome.record_kind,"identity":outcome.identity,"revision":outcome.revision,"user_response_source_id":authorization.to_string()}),
        )
    }

    fn candidate_inspect(&self, args: &Value) -> Result<Value, HostError> {
        if args.get("field").is_some() {
            let candidate = parse_candidate(required_str(args, "candidate_id")?)?;
            return self
                .operations
                .candidate_evidence_detail(
                    project(args)?,
                    candidate,
                    &evidence_detail_request(args, Some(candidate))?,
                )
                .map_err(operation_error);
        }
        if let Some(identity) = args.get("candidate_id").and_then(Value::as_str) {
            let basis = self
                .operations
                .candidate_basis(project(args)?)
                .map_err(operation_error)?;
            let inspection = volicord_projections::inspect_candidate(
                &basis,
                parse_candidate(identity)?,
                volicord_projections::CandidateContentAccess::AllowBoundedSummary,
                SystemClock
                    .now()
                    .map_err(|error| HostError::new(error.to_string()))?,
            );
            return Ok(
                json!({"health":format!("{:?}",inspection.health).to_lowercase(),
                "candidates":[candidate_inspection_json(inspection)],"read_only":true}),
            );
        }
        let projection = self
            .operations
            .memory_inspection(project(args)?)
            .map_err(operation_error)?;
        Ok(json!({
            "health": candidate_dependency_key(projection.candidate_dependency),
            "issues": projection
                .issues
                .iter()
                .filter(|issue| issue.affected_scope == "candidate_inspection")
                .map(|issue| json!({
                    "kind": format!("{:?}", issue.kind).to_lowercase(),
                    "scope": issue.affected_scope,
                    "reason": issue.reason,
                    "omitted_count": issue.omitted_count,
                }))
                .collect::<Vec<_>>(),
            "candidates": projection
                .candidate_inspection
                .into_iter()
                .map(candidate_inspection_json)
                .collect::<Vec<_>>(),
            "read_only": true
        }))
    }

    fn candidate_manage(&self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        match required_str(args, "action")? {
            "submit_question" => {
                let source_basis = source_ids(args, "source_ids")?;
                let research_state =
                    question_research_state(required_str(args, "research_state")?)?;
                let research_state_basis = required_str(args, "research_state_basis")?.to_owned();
                let draft = question_candidate_draft(
                    args,
                    project_id,
                    &self.host_session,
                    source_basis,
                    required_str(args, "source_operation")?.to_owned(),
                    string_array(args, "affected_scope")?,
                    required_str(args, "materiality_rationale")?.to_owned(),
                    research_state,
                    &research_state_basis,
                )?;
                match self
                    .operations
                    .submit_candidate(draft)
                    .map_err(operation_error)?
                {
                    SubmissionOutcome::Stored(candidate) => Ok(json!({
                        "action": "submit_question",
                        "state": "stored",
                        "candidate_id": candidate.id.to_string(),
                        "candidate_revision": candidate.revision,
                        "research_state": question_research_state_name(research_state),
                        "research_state_basis": research_state_basis,
                        "collection_mode": "automatic",
                        "disposition": candidate_disposition_json(&candidate.disposition),
                        "canonical_mutation": false
                    })),
                    SubmissionOutcome::CollectionDisabled { matching_scopes } => Ok(json!({
                        "action": "submit_question",
                        "state": "collection_disabled",
                        "matching_opt_out_scopes": matching_scopes.into_iter().map(collection_opt_out_json).collect::<Vec<_>>(),
                        "canonical_mutation": false
                    })),
                }
            }
            "submit_question_from_materiality" => {
                let review_candidate_id =
                    parse_candidate(required_str(args, "review_candidate_id")?)?;
                let dimension_id = required_str(args, "dimension_id")?;
                let research_state =
                    question_research_state(required_str(args, "research_state")?)?;
                let research_state_basis = required_str(args, "research_state_basis")?.to_owned();
                let draft = question_candidate_draft(
                    args,
                    project_id,
                    &self.host_session,
                    Vec::new(),
                    format!("Materiality Review {review_candidate_id} dimension {dimension_id}"),
                    Vec::new(),
                    format!("reused Materiality Review dimension {dimension_id}"),
                    research_state,
                    &research_state_basis,
                )?;
                match self
                    .operations
                    .submit_materiality_question_candidate(review_candidate_id, dimension_id, draft)
                    .map_err(operation_error)?
                {
                    SubmissionOutcome::Stored(candidate) => {
                        let workflow = self
                            .operations
                            .workflow_for_question_candidate(project_id, candidate.id)
                            .map_err(operation_error)?;
                        Ok(with_workflow(
                            json!({
                                "action":"submit_question_from_materiality",
                                "state":"stored",
                                "review_candidate_id":review_candidate_id.to_string(),
                                "dimension_id":dimension_id,
                                "candidate_id":candidate.id.to_string(),
                                "candidate_revision":candidate.revision,
                                "research_state":question_research_state_name(research_state),
                                "research_state_basis":research_state_basis,
                                "collection_mode":"automatic",
                                "disposition":candidate_disposition_json(&candidate.disposition),
                                "canonical_mutation":false,
                            }),
                            workflow,
                        ))
                    }
                    SubmissionOutcome::CollectionDisabled { matching_scopes } => Ok(json!({
                        "action":"submit_question_from_materiality",
                        "state":"collection_disabled",
                        "matching_opt_out_scopes":matching_scopes.into_iter().map(collection_opt_out_json).collect::<Vec<_>>(),
                        "canonical_mutation":false,
                    })),
                }
            }
            "attach_repository_research" => {
                let candidate_id = parse_candidate(required_str(args, "candidate_id")?)?;
                let candidate = self
                    .operations
                    .attach_candidate_repository_research(
                        project_id,
                        candidate_id,
                        CandidateRepositoryResearchDraft {
                            capability: required_str(args, "capability")?.to_owned(),
                            coverage: required_str(args, "coverage")?.to_owned(),
                            freshness: candidate_freshness(required_str(args, "freshness")?)?,
                            source_basis: source_ids(args, "source_ids")?,
                            sufficient: required_str(args, "evidence_assessment")? == "sufficient",
                            limits: string_array(args, "limits")?,
                        },
                    )
                    .map_err(operation_error)?;
                let response =
                    candidate_research_lifecycle_json("attach_repository_research", &candidate)?;
                Ok(
                    match self
                        .operations
                        .workflow_for_question_candidate(project_id, candidate.id)
                    {
                        Ok(workflow) => with_workflow(response, workflow),
                        Err(_) => response,
                    },
                )
            }
            "mark_research_ready" => {
                let candidate_id = parse_candidate(required_str(args, "candidate_id")?)?;
                let candidate = self
                    .operations
                    .mark_candidate_ready_to_ask(project_id, candidate_id)
                    .map_err(operation_error)?;
                let response =
                    candidate_research_lifecycle_json("mark_research_ready", &candidate)?;
                Ok(
                    match self
                        .operations
                        .workflow_for_question_candidate(project_id, candidate.id)
                    {
                        Ok(workflow) => with_workflow(response, workflow),
                        Err(_) => response,
                    },
                )
            }
            "promote_question" => {
                let candidate_id = parse_candidate(required_str(args, "candidate_id")?)?;
                let result = self
                    .operations
                    .promote_question_candidate(project_id, candidate_id)
                    .map_err(operation_error)?;
                let response = json!({
                    "action": "promote_question",
                    "candidate_id": result.candidate_id.to_string(),
                    "question_id": result.question_id.to_string(),
                    "canonical_replayed": result.canonical_replayed,
                    "candidate_reconciled": result.candidate_reconciled
                });
                Ok(
                    match self.operations.workflow_for_question(
                        project_id,
                        result.question_id,
                        false,
                    ) {
                        Ok(workflow) => with_workflow(response, workflow),
                        Err(_) => response,
                    },
                )
            }
            "supersede_question" => {
                let result = self
                    .operations
                    .supersede_work_question(
                        project_id,
                        parse_question(required_str(args, "question_id")?)?,
                        required_u64(args, "question_revision")?,
                        DecisionId::from_bytes(parse_identity(required_str(
                            args,
                            "replacement_decision_id",
                        )?)?),
                        required_str(args, "reason")?.to_owned(),
                        Principal {
                            kind: PrincipalKind::Agent,
                            identity: self.host_session.clone(),
                        },
                    )
                    .map_err(operation_error)?;
                let question = result.value;
                Ok(json!({
                    "action": "supersede_question",
                    "question_id": question.id.to_string(),
                    "question_revision": question.revision,
                    "outcome": "superseded",
                    "replacement_question_id": question.terminal_disposition
                        .and_then(|basis| basis.replacement_question_id)
                        .map(|id| id.to_string()),
                    "canonical_mutation": !result.replayed
                }))
            }
            "dismiss" => {
                let candidate = self
                    .operations
                    .dismiss_candidate(
                        project_id,
                        parse_candidate(required_str(args, "candidate_id")?)?,
                        required_str(args, "reason")?,
                    )
                    .map_err(operation_error)?;
                Ok(json!({
                    "action": "dismiss",
                    "candidate_id": candidate.id.to_string(),
                    "candidate_revision": candidate.revision,
                    "disposition": candidate_disposition_json(&candidate.disposition),
                    "canonical_mutation": false
                }))
            }
            "delete" => {
                let candidate = self
                    .operations
                    .delete_candidate(
                        project_id,
                        parse_candidate(required_str(args, "candidate_id")?)?,
                        required_str(args, "basis")?,
                    )
                    .map_err(operation_error)?;
                Ok(json!({
                    "action": "delete",
                    "candidate_id": candidate.id.to_string(),
                    "candidate_revision": candidate.revision,
                    "content_cleaned": candidate.content.is_none(),
                    "disposition": candidate_disposition_json(&candidate.disposition),
                    "canonical_mutation": false
                }))
            }
            _ => Err(HostError::new("unknown Candidate lifecycle action")),
        }
    }

    fn semantic_annotation_delete(&self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        let ids = required_strings(args, "ids")?
            .iter()
            .map(|id| volicord_operations::parse_managed_id(id).map_err(operation_error))
            .collect::<Result<Vec<_>, _>>()?;
        let request_provider_deletion = args
            .get("request_provider_deletion")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        match required_str(args, "action")? {
            "plan" => self
                .operations
                .annotation_deletion_plan(project_id, &ids, request_provider_deletion)
                .map(|p| json!(p))
                .map_err(operation_error),
            "delete" => self
                .operations
                .delete_semantic_annotations(volicord_operations::AnnotationDeletionRequest {
                    project_id,
                    ids,
                    request_provider_deletion,
                    expected_fingerprint: required_str(args, "expected_fingerprint")?.into(),
                    basis: required_str(args, "basis")?.into(),
                })
                .map_err(operation_error),
            _ => Err(HostError::new("unsupported annotation deletion action")),
        }
    }

    fn candidate_collection(&self, args: &Value) -> Result<Value, HostError> {
        let project_id = project(args)?;
        let action = required_str(args, "action")?;
        let policies = match action {
            "inspect" => self
                .operations
                .collection_policies(project_id)
                .map_err(operation_error)?,
            "enable" | "disable" => vec![self
                .operations
                .set_collection_opt_out(
                    volicord_inquiry::CollectionOptOutScope {
                        project_id,
                        session: args
                            .get("session")
                            .map(|_| required_str(args, "session").map(str::to_owned))
                            .transpose()?,
                        source_operation: args
                            .get("source_operation")
                            .map(|_| required_str(args, "source_operation").map(str::to_owned))
                            .transpose()?,
                        candidate_kind: args
                            .get("candidate_kind")
                            .map(|_| {
                                required_str(args, "candidate_kind").and_then(|kind| {
                                    volicord_operations::parse_collection_kind(kind)
                                        .map_err(operation_error)
                                })
                            })
                            .transpose()?,
                    },
                    action == "disable",
                    required_str(args, "basis")?,
                )
                .map_err(operation_error)?],
            _ => return Err(HostError::new("unsupported collection action")),
        };
        Ok(
            json!({"action":action,"policies":policies.into_iter().map(volicord_operations::collection_policy_json).collect::<Vec<_>>()}),
        )
    }

    fn privacy_status(&self, args: &Value) -> Result<Value, HostError> {
        let status = self
            .operations
            .privacy_status(project(args)?)
            .map_err(operation_error)?;
        Ok(
            json!({"configuration_state":format!("{:?}",status.configuration_state).to_lowercase(),"policy":status.current_opt_in.as_ref().map(|event| json!({"state":format!("{:?}",event.state).to_lowercase(),"provider":event.policy.provider,"model":event.policy.model,"scope":event.policy.allowed_source_scopes})),"requests":status.requests.len(),"managed_derived":status.managed_derived.len(),"managed_records":status.managed_derived.iter().map(volicord_operations::managed_lifecycle_json).collect::<Vec<_>>(),"local_only":status.current_opt_in.is_none()}),
        )
    }

    fn background_semantic_operation(&mut self, args: &Value) -> Result<Value, HostError> {
        match required_str(args, "action")? {
            "prepare" => {
                let expires_at = required_u64(args, "expiration_unix_micros")?;
                let expires_at = i64::try_from(expires_at)
                    .map(TimestampMicros::from_unix_micros)
                    .map_err(|_| {
                        HostError::new("expiration exceeds the supported timestamp range")
                    })?;
                let source_paths = required_strings(args, "source_paths")?;
                let outcome = self
                    .operations
                    .prepare_guarded_provider_operation(BackgroundProviderOperationDraft {
                        project_id: project(args)?,
                        provider: required_str(args, "provider")?.to_owned(),
                        model: required_str(args, "model")?.to_owned(),
                        purpose: required_str(args, "purpose")?.to_owned(),
                        requested_capability: required_str(args, "requested_capability")?
                            .to_owned(),
                        source_paths,
                        expires_at,
                        requesting_provenance: RequestingProvenance {
                            actor: Principal {
                                kind: PrincipalKind::Agent,
                                identity: "codex".into(),
                            },
                            host: Some("codex".into()),
                            session: Some(self.host_session.clone()),
                            basis: vec![
                                "Codex requested a bounded background semantic operation".into()
                            ],
                        },
                    })
                    .map_err(operation_error)?;
                match outcome {
                    GuardedProviderPreparationOutcome::Rejected(record) => Ok(json!({
                        "state":"not_prepared",
                        "provider_request":provider_request_json(&record),
                        "guarded_request":Value::Null,
                        "dispatch_occurred":false,
                        "next_safe_action":"inspect privacy status and establish matching Project opt-in before preparing a new operation"
                    })),
                    GuardedProviderPreparationOutcome::Ready(preparation) => {
                        let preparation = *preparation;
                        let candidate = preparation.candidate.clone();
                        let provider_request = preparation.provider_request.clone();
                        if self
                            .pending_provider_operations
                            .insert(candidate.confirmation_request_identity, preparation)
                            .is_some()
                        {
                            return Err(HostError::new(
                                "generated Guarded request identity collided with a live preparation",
                            ));
                        }
                        Ok(json!({
                            "state":"awaiting_exact_confirmation",
                            "provider_request":provider_request_json(&provider_request),
                            "guarded_request":guarded_candidate_json(&candidate),
                            "dispatch_occurred":false,
                            "next_safe_action":"inspect and answer this exact request with guarded_interaction, then dispatch this live preparation"
                        }))
                    }
                }
            }
            "dispatch" => {
                let request_id =
                    parse_confirmation(required_str(args, "confirmation_request_id")?)?;
                let request_revision = required_u64(args, "request_revision")?;
                let effect_fingerprint = required_str(args, "effect_fingerprint")?;
                let preparation = self
                    .pending_provider_operations
                    .get_mut(&request_id)
                    .ok_or_else(|| {
                        HostError::new(
                            "live provider preparation is unavailable; no provider dispatch occurred",
                        )
                    })?;
                let project_id = preparation.candidate.project_id;
                let provider_request_id = preparation.provider_request.id;
                let dispatch = self
                    .operations
                    .dispatch_guarded_provider_with_configured_adapter(
                        preparation,
                        request_revision,
                        effect_fingerprint,
                    );
                let payload_consumed = !preparation.retains_authorized_payload();
                let terminal = dispatch.as_ref().is_ok_and(provider_dispatch_is_terminal);
                if payload_consumed || terminal {
                    self.pending_provider_operations.remove(&request_id);
                }
                let result = dispatch.map_err(operation_error)?;
                let inspected = self
                    .operations
                    .inspect_guarded_provider_operation(
                        project_id,
                        result.operation_identity,
                        provider_request_id,
                    )
                    .map_err(operation_error)?;
                Ok(guarded_provider_inspection_json(&inspected))
            }
            "inspect" => {
                let inspected = self
                    .operations
                    .inspect_guarded_provider_operation(
                        project(args)?,
                        parse_guarded_operation(required_str(args, "operation_id")?)?,
                        parse_provider_request(required_str(args, "provider_request_id")?)?,
                    )
                    .map_err(operation_error)?;
                Ok(guarded_provider_inspection_json(&inspected))
            }
            _ => Err(HostError::new(
                "background semantic operation action must be prepare, dispatch, or inspect",
            )),
        }
    }

    fn document_preview(&self, args: &Value) -> Result<Value, HostError> {
        let kind = document_kind(required_str(args, "kind")?)?;
        let format = if args.get("format").and_then(Value::as_str) == Some("html") {
            OutputFormat::Html
        } else {
            OutputFormat::Markdown
        };
        let request = DocumentRequest {
            requested_language: args
                .get("language")
                .and_then(Value::as_str)
                .unwrap_or("en")
                .to_owned(),
            fixed_locale: if args.get("locale").and_then(Value::as_str) == Some("ko") {
                FixedLocale::Korean
            } else {
                FixedLocale::English
            },
            generated_at: SystemClock
                .now()
                .map_err(|error| HostError::new(error.to_string()))?,
            generator: GeneratorIdentity {
                generator: "volicord-codex-host".into(),
                agent: Some("codex".into()),
                model: None,
            },
            requested_destinations: Vec::new(),
        };
        let project_id = project(args)?;
        if let Some(value) = args.get("realization") {
            let realization = narrative_realization(value)?;
            let document = self
                .operations
                .realize_document_narrative(project_id, &request, kind, &realization)
                .map_err(operation_error)?;
            let content = if format == OutputFormat::Html {
                document.html.content
            } else {
                document.markdown.content
            };
            return Ok(json!({
                "outcome":"realized",
                "kind":kind.slug(),
                "format":format!("{:?}",format).to_lowercase(),
                "requested_language":document.metadata.requested_language,
                "generator":{
                    "generator":document.metadata.generator.generator,
                    "agent":document.metadata.generator.agent,
                    "model":document.metadata.generator.model,
                },
                "content":content,
                "canonical_mutation":false
            }));
        }
        let set = self
            .operations
            .documents(project_id, &request)
            .map_err(operation_error)?;
        let document = match kind {
            DocumentKind::ProjectArchitectureGuide => set.project_architecture_guide,
            DocumentKind::DecisionReport => set.decision_report,
            DocumentKind::ImplementationPlan => set.implementation_plan,
            DocumentKind::HandoffResume => set.handoff_resume,
        };
        if matches!(
            document.metadata.narrative_realization,
            NarrativeRealizationState::Unavailable { .. }
        ) {
            let plan = self
                .operations
                .document_narrative_plan(project_id, &request, kind)
                .map_err(operation_error)?;
            return Ok(json!({
                "outcome":"realization_required",
                "kind":kind.slug(),
                "format":format!("{:?}",format).to_lowercase(),
                "requested_language":request.requested_language,
                "plan":narrative_plan_json(&plan),
                "canonical_mutation":false
            }));
        }
        let content = if format == OutputFormat::Html {
            document.html.content
        } else {
            document.markdown.content
        };
        Ok(
            json!({"outcome":"fixed_locale","kind":kind.slug(),"format":format!("{:?}",format).to_lowercase(),"content":content,"canonical_mutation":false}),
        )
    }

    fn guarded_interaction(&mut self, args: &Value) -> Result<Value, HostError> {
        let request_id = parse_confirmation(required_str(args, "confirmation_request_id")?)?;
        let request = self
            .operations
            .guarded_request(request_id)
            .map_err(operation_error)?;
        let decision = args.get("decision").and_then(Value::as_str);
        if decision.is_none() {
            return Ok(json!({
                "confirmation_request_id":request.confirmation_request_identity.to_string(),"request_revision":request.request_revision,"effect_fingerprint":request.effect_fingerprint,
                "exact_action":request.exact_action,"target":request.target,"expected_effect":request.expected_effect,"risk":format!("{:?}: {}",request.risk.category,request.risk.concrete_consequence),"scope":request.scope,"expiration_unix_micros":request.expires_at.as_unix_micros(),
                "host_elicitation_available":self.client_supports_elicitation,
                "fallback":if self.client_supports_elicitation { Value::Null } else { json!({"viewer":["volicord-viewer","--runtime",self.operations.layout().root().display().to_string(),"--project",request.project_id.to_string(),"--guarded",request.confirmation_request_identity.to_string()],"cli":["volicord","--runtime",self.operations.layout().root().display().to_string(),"--project",request.project_id.to_string(),"advanced","guarded","confirm",request.confirmation_request_identity.to_string(),"--revision",request.request_revision.to_string(),"--fingerprint",request.effect_fingerprint.clone(),"--host","codex","--session",self.host_session.clone(),"--response","EXPLICIT_USER_RESPONSE"]}) }
            }));
        }
        let revision = required_u64(args, "request_revision")?;
        let fingerprint = required_str(args, "effect_fingerprint")?;
        let user_turn = required_str(args, "user_turn")?.to_owned();
        let decision = match decision {
            Some("confirm") => ConfirmationDecision::Confirmed,
            Some("deny") => ConfirmationDecision::Denied,
            _ => return Err(HostError::new("decision must be confirm or deny")),
        };
        let response = self
            .operations
            .record_confirmation(
                request_id,
                revision,
                fingerprint,
                decision,
                "codex".into(),
                self.host_session.clone(),
                user_turn,
            )
            .map_err(operation_error)?;
        if response.decision == ConfirmationDecision::Denied {
            self.pending_provider_operations.remove(&request_id);
        }
        Ok(
            json!({"confirmation_request_id":response.confirmation_request_identity.to_string(),"request_revision":response.request_revision,"effect_fingerprint":response.effect_fingerprint,"decision":format!("{:?}",response.decision).to_lowercase(),"user_response_source_id":response.user_response_source_id.to_string()}),
        )
    }
}

fn project_understanding_json(
    understanding: &ProjectUnderstanding,
    projection: &volicord_projections::ProjectProjection,
    language: &str,
    locale: FixedLocale,
) -> Value {
    let work_json =
        |work: &UnderstandingWork| volicord_operations::work_reading_json(work, language, locale);
    let context_json = |item: &volicord_projections::BriefContextItem| {
        json!({
            "context_item_id":item.identity.to_string(),
            "role":format!("{:?}",item.role).to_lowercase(),
            "statement":item.statement,
            "source_basis":item.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
        })
    };
    json!({
        "project_id":understanding.project_id.to_string(),
        "project_name":understanding.project_name,
        "canonical_revision":understanding.canonical_revision,
        "health":format!("{:?}",understanding.health).to_lowercase(),
        "candidate_dependency":candidate_dependency_key(projection.candidate_dependency),
        "candidate_inspection":volicord_operations::work_learning_inspection_json(projection),
        "repository_explanation":volicord_projections::explanation_answers(&projection.repository_explanations,language,locale),
        "project_purpose":understanding.project_purpose.iter().map(context_json).collect::<Vec<_>>(),
        "selected_work":understanding.selected_work.as_ref().map(work_json),
        "current_work":understanding.current_work.iter().map(work_json).collect::<Vec<_>>(),
        "completed_work":understanding.completed_work.iter().map(work_json).collect::<Vec<_>>(),
        "remaining_work":understanding.remaining_work.iter().map(work_json).collect::<Vec<_>>(),
        "work_history":understanding.work_history.iter().map(work_json).collect::<Vec<_>>(),
        "unresolved_work_grouping":understanding.unresolved_work_grouping.iter().map(|item| json!({
            "record_kind":item.record_kind,
            "identity":item.identity,
            "reason":item.reason,
        })).collect::<Vec<_>>(),
        "next_steps":understanding.work_overview.next_steps.items.iter().map(work_json).collect::<Vec<_>>(),
        "active_decisions":understanding.active_decisions.iter().map(|d|volicord_operations::decision_reading_json(&d.decision,language,locale)).collect::<Vec<_>>(),
        "open_questions":understanding.open_questions.iter().map(|question| json!({
            "question_id":question.question_id.to_string(),
            "revision":question.revision,
            "prompt":question.prompt,
            "on_current_frontier":question.on_current_frontier,
            "blocked_basis":question.blocked_basis,
            "what_the_answer_unlocks":question.what_the_answer_unlocks,
            "source_basis":question.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "risks_assumptions_and_limits":understanding.risks_assumptions_and_limits.iter().map(context_json).collect::<Vec<_>>(),
        "known_limits":understanding.known_limits,
        "architecture":{
            "components":understanding.architecture.components.iter().map(|entity| json!({
                "identity":entity.identity,
                "display_name":entity.display_name,
                "locator":entity.locator,
                "kind":format!("{:?}",entity.kind),
                "language":format!("{:?}",entity.language),
                "source_id":entity.source_id.to_string(),
                "analysis_snapshot_id":entity.analysis_snapshot.to_string(),
                "repository_snapshot_id":entity.repository_snapshot.to_string(),
                "freshness":format!("{:?}",entity.freshness.state).to_lowercase(),
                "freshness_reason":entity.freshness.reason,
                "uncertainty":{"level":format!("{:?}",entity.uncertainty.level).to_lowercase(),"reasons":entity.uncertainty.reasons},
            })).collect::<Vec<_>>(),
            "relationships":understanding.architecture.relationships.iter().map(|relation| json!({
                "identity":relation.identity,
                "class":format!("{:?}",relation.class).to_lowercase(),
                "kind":relation.kind,
                "source_entity":relation.source_entity,
                "target_entity":relation.target_entity,
                "source_id":relation.source_id.to_string(),
                "analysis_snapshot_id":relation.analysis_snapshot.to_string(),
                "repository_snapshot_id":relation.repository_snapshot.to_string(),
                "freshness":format!("{:?}",relation.freshness.state).to_lowercase(),
                "uncertainty":{"level":format!("{:?}",relation.uncertainty.level).to_lowercase(),"reasons":relation.uncertainty.reasons},
                "diagnostics":relation.diagnostics,
                "source_range":relation.supporting_range,
                "semantic_provenance":relation.semantic_provenance,
            })).collect::<Vec<_>>(),
            "selection_basis":understanding.architecture.selection_basis.iter().map(|selection| json!({
                "entity_identity":selection.entity_identity,
                "basis":selection.basis.iter().map(architecture_selection_basis_json).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "gaps":understanding.architecture.gaps.iter().map(|gap| json!({
                "analysis_snapshot_id":gap.analysis_snapshot.to_string(),
                "repository_snapshot_id":gap.repository_snapshot.to_string(),
                "capability":format!("{:?}",gap.capability).to_lowercase(),
                "language":gap.language.as_ref().map(|language| format!("{language:?}")),
                "state":format!("{:?}",gap.state).to_lowercase(),
                "area":gap.area,
                "reason":gap.reason,
                "affected_areas":gap.affected_areas,
                "usable_remainder":gap.usable_remainder,
            })).collect::<Vec<_>>(),
        },
        "deterministic_explanations":understanding.deterministic_explanations.iter().map(|explanation| json!({
            "identity":explanation.identity,
            "kind":format!("{:?}",explanation.kind).to_lowercase(),
            "english":explanation.english,
            "korean":explanation.korean,
            "statement_role":"deterministic_derived",
            "evidence_classes":explanation.evidence_classes.iter().map(|class| format!("{class:?}").to_lowercase()).collect::<Vec<_>>(),
            "entity_basis":explanation.entity_basis,
            "relation_basis":explanation.relation_basis,
            "decision_basis":explanation.decision_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "source_basis":explanation.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "analysis_snapshot_basis":explanation.analysis_snapshot_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "repository_snapshot_basis":explanation.repository_snapshot_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "known_gaps":explanation.known_gaps,
        })).collect::<Vec<_>>(),
        "generated_interpretations":understanding.generated_interpretations.iter().map(|interpretation| json!({
            "identity":interpretation.identity,
            "text":interpretation.text,
            "statement_role":"generated_interpretation",
            "source_basis":interpretation.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "analysis_snapshot_id":interpretation.analysis_snapshot.to_string(),
            "repository_snapshot_id":interpretation.repository_snapshot.to_string(),
            "known_gaps":interpretation.known_gaps,
            "uncertainty":{"level":format!("{:?}",interpretation.uncertainty.level).to_lowercase(),"reasons":interpretation.uncertainty.reasons},
        })).collect::<Vec<_>>(),
        "evidence":{
            "sources":understanding.evidence.sources.iter().map(|basis| json!({
                "source_id":basis.source.id.to_string(),
                "availability":format!("{:?}",basis.availability).to_lowercase(),
                "freshness":format!("{:?}",basis.freshness).to_lowercase(),
                "snapshot_basis":basis.snapshot_basis,
            })).collect::<Vec<_>>(),
            "snapshots":understanding.evidence.snapshots.iter().map(|snapshot| json!({
                "analysis_snapshot_id":snapshot.analysis_snapshot.to_string(),
                "repository_snapshot_id":snapshot.repository_snapshot.to_string(),
                "freshness":snapshot.freshness,
                "capabilities":snapshot.capabilities,
            })).collect::<Vec<_>>(),
            "unresolved_relationships":understanding.evidence.unresolved_relationships.iter().map(|relation| json!({
                "identity":relation.identity,
                "class":format!("{:?}",relation.class).to_lowercase(),
                "kind":relation.kind,
                "source_entity":relation.source_entity,
                "unresolved_target":relation.unresolved_target,
                "source_id":relation.source_id.to_string(),
                "analysis_snapshot_id":relation.analysis_snapshot.to_string(),
                "repository_snapshot_id":relation.repository_snapshot.to_string(),
                "diagnostics":relation.diagnostics,
                "source_range":relation.supporting_range,
                "semantic_provenance":relation.semantic_provenance,
                "freshness":relation.freshness,
                "uncertainty":relation.uncertainty,
            })).collect::<Vec<_>>(),
            "source_status":{
                "current":understanding.evidence.source_status.current,
                "stale":understanding.evidence.source_status.stale,
                "unavailable":understanding.evidence.source_status.unavailable,
                "unknown":understanding.evidence.source_status.unknown,
            },
            "issues":understanding.evidence.issues.iter().map(|issue| json!({
                "kind":format!("{:?}",issue.kind).to_lowercase(),
                "identity":issue.identity,
                "scope":issue.affected_scope,
                "reason":issue.reason,
                "omitted_count":issue.omitted_count,
            })).collect::<Vec<_>>(),
        },
        "omissions":understanding.omissions.iter().map(|omission| json!({
            "section":omission.section,
            "omitted_count":omission.omitted_count,
        })).collect::<Vec<_>>(),
        "read_only":true,
    })
}

fn architecture_selection_basis_json(basis: &UnderstandingArchitectureSelectionBasis) -> Value {
    match basis {
        UnderstandingArchitectureSelectionBasis::ChangedPath {
            checkpoint_id,
            path,
        } => json!({"kind":"changed_path","checkpoint_id":checkpoint_id.to_string(),"path":path}),
        UnderstandingArchitectureSelectionBasis::DecisionCodeLink { decision_id } => {
            json!({"kind":"decision_code_link","decision_id":decision_id.to_string()})
        }
        UnderstandingArchitectureSelectionBasis::GoalContextLink { context_item_id } => {
            json!({"kind":"goal_context_link","context_item_id":context_item_id.to_string()})
        }
        UnderstandingArchitectureSelectionBasis::CheckpointLink { checkpoint_id } => {
            json!({"kind":"checkpoint_link","checkpoint_id":checkpoint_id.to_string()})
        }
        UnderstandingArchitectureSelectionBasis::GroundedOneHop {
            relation_id,
            seed_entity,
        } => json!({"kind":"grounded_one_hop","relation_id":relation_id,"seed_entity":seed_entity}),
    }
}

const fn candidate_dependency_key(state: CandidateDependencyState) -> &'static str {
    match state {
        CandidateDependencyState::NotRequested => "not_requested",
        CandidateDependencyState::Available => "available",
        CandidateDependencyState::Unavailable => "unavailable",
        CandidateDependencyState::Unsupported => "unsupported",
        CandidateDependencyState::Corrupt => "corrupt",
        CandidateDependencyState::RepairRequired => "repair_required",
        CandidateDependencyState::Failed => "failed",
    }
}

fn provider_dispatch_is_terminal(result: &volicord_operations::GuardedOperationResult) -> bool {
    match &result.outcome {
        GuardedOperationOutcome::NotDispatched {
            rejection:
                Some(
                    ConfirmationRejection::Stale
                    | ConfirmationRejection::Expired
                    | ConfirmationRejection::Denied
                    | ConfirmationRejection::Reused
                    | ConfirmationRejection::InvalidUserSource,
                ),
            ..
        } => true,
        GuardedOperationOutcome::NotDispatched { .. } => false,
        GuardedOperationOutcome::DispatchedAndCompleted { .. }
        | GuardedOperationOutcome::DispatchedAndFailed { .. }
        | GuardedOperationOutcome::ExecutionOutcomeIndeterminate { .. } => true,
    }
}

pub fn run_stdio(
    adapter: &mut HostAdapter,
    reader: impl BufRead,
    mut writer: impl Write,
) -> Result<(), HostError> {
    for line in reader.lines() {
        let line =
            line.map_err(|error| HostError::new(format!("cannot read MCP input: {error}")))?;
        if line.trim().is_empty() {
            continue;
        }
        let message: Value = serde_json::from_str(&line)
            .map_err(|error| HostError::new(format!("invalid MCP JSON: {error}")))?;
        if let Some(response) = adapter.handle(message) {
            serde_json::to_writer(&mut writer, &response)
                .map_err(|error| HostError::new(format!("cannot encode MCP response: {error}")))?;
            writer
                .write_all(b"\n")
                .and_then(|_| writer.flush())
                .map_err(|error| HostError::new(format!("cannot write MCP response: {error}")))?;
        }
    }
    Ok(())
}

fn work_explanation_schema() -> Value {
    let scope = || {
        vec![
            ("project_id", identity_schema("Project identity")),
            ("work_item_id", identity_schema("Exact Goal-backed Work")),
            (
                "scope",
                enum_schema(
                    "Independent publication scope; default article",
                    &["article", "name", "summary"],
                ),
            ),
        ]
    };
    let mut prepare = scope();
    prepare.extend([
        (
            "action",
            enum_schema(
                "Explicit preparation or current-host generation request",
                &["prepare", "generate"],
            ),
        ),
        ("language", text_schema("Requested prose language", 1, 128)),
    ]);
    let mut produce = scope();
    produce.extend([
        ("action", enum_schema("Explicit authorized host production; skips unchanged current bases", &["produce"])),
        ("language", text_schema("Requested prose language", 1, 128)),
        ("reason", enum_schema("Meaningful host production boundary; refinement explicitly replaces the same basis", &["initiation", "progress", "boundary", "refinement"])),
    ]);
    let mut status = scope();
    status.extend([
        (
            "action",
            enum_schema(
                "Read persistent intent and exact publication status without starting generation",
                &["status"],
            ),
        ),
        ("language", text_schema("Requested prose language", 1, 128)),
    ]);
    let mut fail = scope();
    let mut editions = scope();
    editions.extend([
        ("action", enum_schema("List previously published language identifiers for this Work scope; inspect exact currentness with status", &["editions"])),
        ("after_language", text_schema("Continue after next_after_language from the previous page", 1, 128)),
    ]);
    fail.extend([
        (
            "action",
            enum_schema(
                "Explicitly retain a failed host attempt; preserves publications",
                &["fail"],
            ),
        ),
        (
            "generation_id",
            identity_schema("Current production request"),
        ),
        (
            "failure",
            enum_schema(
                "Observed production failure; no arbitrary private logs",
                &[
                    "host_unavailable",
                    "source_unavailable",
                    "authoring_failed",
                    "interrupted",
                ],
            ),
        ),
    ]);
    let mut assess = scope();
    assess.extend([
        ("action",enum_schema("Retain an explicit diagram applicability/authoring judgment for this production", &["assess"])),
        ("generation_id",identity_schema("Current explicit produce request")),
        ("assessment",{ let mut schema = object_schema(vec![
            ("outcome",enum_schema("Actual diagram outcome; insufficient evidence is incomplete content", &["authored","not_needed","insufficient_evidence"])),
            ("rationale",text_schema("Reader question, relationships/order, and evidence sufficiency; self-reported, not semantic approval",1,2048)),
        ], &["outcome","rationale"]); schema["description"] = json!("Explicit diagram applicability and actual authoring outcome for this production; no Source authority or semantic approval"); schema }),
    ]);
    let mut review = scope();
    review.extend([
        ("action", enum_schema("Explicit active-host review before recording a Work summary or article; never independent or Human approval", &["review"])),
        ("generation_id", identity_schema("Current explicit produce request")),
        ("realization", explanation_realization_schema()),
        ("comparison_article_publication", json!({"description":"Exact same-language Work article publication read for the summary review. Use null when no current article exists.","oneOf":[identity_schema("Current Work article publication"),{"type":"null"}]})),
        ("checks", json!({"type":"array","description":"Exact-realization obligations reviewed once in the requested language; host declarations are not independent semantic approval","maxItems":16,"items":object_schema(vec![
            ("obligation", enum_schema("Exact inventory from production/status; cover each once", &[
                "problem_change_result","use_and_effect","state_and_next_action","related_decisions",
                "purpose_and_journey","responsibilities_and_entry_points","local_and_baseline_scope","known_related_work_navigation",
                "question_and_alternatives","choice_and_recommendation","reason_effect_scope",
                "grounding_and_limits","readable_structure","language_review"])),
            ("outcome", enum_schema("Actual host judgment; missing evidence is insufficient, not non-applicability", &["addressed","not_applicable","insufficient_evidence","needs_revision"])),
            ("rationale", text_schema("Concrete rationale within1536 UTF-8 bytes; examples/tables are useful only when applicable; no quality inference from formatting",1,1536)),
            ("unit_indices", json!({"type":"array","maxItems":128,"uniqueItems":true,"items":{"type":"integer","minimum":0},"description":"Exact realization units; addressed requires nonempty references"})),
        ], &["obligation","outcome","rationale","unit_indices"]) })),
    ]);
    let mut read = scope();
    read.extend([
        (
            "action",
            enum_schema("Exact Source retrieval", &["read_source"]),
        ),
        (
            "generation_id",
            identity_schema("Current ephemeral host request"),
        ),
        (
            "source_id",
            identity_schema("Explicitly observed same-Work Source"),
        ),
    ]);
    let mut evidence_read = scope();
    evidence_read.extend([
        (
            "action",
            enum_schema(
                "Read complete canonical evidence without generation or retention writes",
                &["read_evidence"],
            ),
        ),
        (
            "generation_id",
            identity_schema("Current ephemeral explanation request"),
        ),
        (
            "evidence_key",
            text_schema("Exact prepared canonical evidence key", 1, 512),
        ),
        (
            "offset",
            json!({"type":"integer","minimum":0,"description":"UTF-8 byte offset into the exact canonical field; start at zero, then use returned next_offset with expected_fingerprint"}),
        ),
        (
            "expected_fingerprint",
            text_schema("Exact field continuation fingerprint", 1, 128),
        ),
    ]);
    let mut record = scope();
    record.extend([
        (
            "action",
            enum_schema("Explicit local retention", &["record"]),
        ),
        (
            "generation_id",
            identity_schema("Current ephemeral host request"),
        ),
        ("realization", explanation_realization_schema()),
    ]);
    let mut compose = scope();
    compose.extend([
        (
            "action",
            enum_schema(
                "Bind a host-authored name, summary and narrative",
                &["compose"],
            ),
        ),
        (
            "generation_id",
            identity_schema("Current ephemeral host request"),
        ),
        ("draft", work_explanation_draft_schema()),
    ]);
    let mut delete = scope();
    delete.push((
        "action",
        enum_schema("Delete subject explanation history", &["delete"]),
    ));
    let mut verification = scope();
    verification.push((
        "action",
        enum_schema(
            "Read independent typed verification without generation",
            &["verification"],
        ),
    ));
    json!({"oneOf":[object_schema(review,&["action","project_id","work_item_id","generation_id","realization","checks"]),object_schema(evidence_read,&["action","project_id","work_item_id","generation_id","evidence_key"]),object_schema(assess,&["action","project_id","work_item_id","generation_id","assessment"]),object_schema(produce,&["action","project_id","work_item_id","language","reason"]),object_schema(status,&["action","project_id","work_item_id","language"]),object_schema(editions,&["action","project_id","work_item_id"]),object_schema(fail,&["action","project_id","work_item_id","generation_id","failure"]),object_schema(verification,&["action","project_id","work_item_id"]),object_schema(prepare,&["action","project_id","work_item_id","language"]),
        object_schema(read,&["action","project_id","work_item_id","generation_id","source_id"]),
        object_schema(record,&["action","project_id","work_item_id","generation_id","realization"]),
        object_schema(compose,&["action","project_id","work_item_id","generation_id","draft"]),
        object_schema(delete,&["action","project_id","work_item_id"])]})
}

fn decision_explanation_schema() -> Value {
    let mut schema = work_explanation_schema();
    if let Some(variants) = schema["oneOf"].as_array_mut() {
        variants.retain(|v| {
            v["properties"]["action"]["enum"] != json!(["read_source"])
                && v["properties"]["action"]["enum"] != json!(["verification"])
                && v["properties"]["action"]["enum"] != json!(["editions"])
        });
        for variant in variants {
            if let Some(properties) = variant["properties"].as_object_mut() {
                properties.remove("scope");
                properties.remove("work_item_id");
                properties.remove("comparison_article_publication");
                properties.insert(
                    "decision_id".into(),
                    identity_schema("Exact recorded Decision"),
                );
            }
            if let Some(required) = variant["required"].as_array_mut() {
                for key in required {
                    if *key == "work_item_id" {
                        *key = json!("decision_id");
                    }
                }
            }
        }
    }
    schema
}

fn file_byte_range_schema() -> Value {
    let mut schema = object_schema(
        vec![
            (
                "start_byte",
                json!({"type":"integer","minimum":0,"maximum":16777216,
            "description":"Inclusive absolute UTF-8 byte offset in the observed repository file"}),
            ),
            (
                "end_byte",
                json!({"type":"integer","minimum":1,"maximum":16777216,
            "description":"Exclusive absolute UTF-8 byte offset in the observed repository file"}),
            ),
        ],
        &["start_byte", "end_byte"],
    );
    schema["description"] = json!("Explicit half-open file byte interval; at most 16384 bytes are retained, with surrounding context unobserved");
    schema
}

fn grounded_diagrams_schema() -> Value {
    let mut label = object_schema(
        vec![
            ("text", text_schema("Authored display wording, independently grounded by the supporting claim; at most 96 printable characters, no separator-based role grammar", 1, 384)),
            ("unit", unsigned_schema("Original grounded unit index", 0)),
            (
                "start_byte",
                unsigned_schema("Inclusive UTF-8 supporting claim offset in that unit", 0),
            ),
            (
                "end_byte",
                unsigned_schema(
                    "Exclusive UTF-8 supporting claim offset; requires a covering Source citation",
                    1,
                ),
            ),
        ],
        &["text", "unit", "start_byte", "end_byte"],
    );
    label["description"] =
        json!("Display wording with an exact Source-grounded explanatory claim. Prose need not repeat the display wording. Compose seals both; bindings do not establish entailment.");
    let condition = json!({"oneOf":[label.clone(), {"type":"null"}], "description":"Grounded condition, or unconditional"});
    let id = || {
        text_schema(
            "Figure-local lowercase ASCII identifier, digits/hyphens; never a display label",
            1,
            48,
        )
    };
    let node = object_schema(
        vec![
            ("id", id()),
            (
                "kind",
                enum_schema(
                    "Explanatory class, not inferred canonical storage",
                    &[
                        "record",
                        "context_role",
                        "reading_group",
                        "component",
                        "participant",
                        "process",
                        "branch",
                        "initial",
                        "final",
                        "state",
                    ],
                ),
            ),
            ("label", label.clone()),
            (
                "identifier",
                json!({"oneOf":[label.clone(),{"type":"null"}],"description":"Exact supporting identifier; label is the primary reader name. Equal names require distinct grounded identifiers."}),
            ),
        ],
        &["id", "kind", "label", "identifier"],
    );
    let edge = |sequence: bool| {
        let mut fields = vec![
            ("id", id()),
            ("from", id()),
            ("to", id()),
            ("label", label.clone()),
            (
                "kind",
                if sequence {
                    enum_schema(
                        "Message meaning",
                        &["call", "return", "await", "state_change"],
                    )
                } else {
                    enum_schema(
                        "Directed relation meaning",
                        &[
                            "references",
                            "groups",
                            "role_of",
                            "depends_on",
                            "produces",
                            "data_flow",
                            "control_flow",
                            "transition",
                        ],
                    )
                },
            ),
        ];
        let mut required = vec!["id", "from", "to", "kind", "label"];
        if !sequence {
            fields.push(("condition", condition.clone()));
            required.push("condition");
        }
        object_schema(fields, &required)
    };
    let group = object_schema(
        vec![
            (
                "order",
                enum_schema(
                    "Groups occur in vector order; parallel messages assert no relative order",
                    &["sequential", "parallel"],
                ),
            ),
            ("condition", condition.clone()),
            (
                "messages",
                json!({"type":"array","minItems":1,"maxItems":20,"description":"Messages between declared participant IDs; relative ordering follows this group's order","items":edge(true)}),
            ),
        ],
        &["order", "condition", "messages"],
    );
    let meaning = json!({"description":"One grounded concept, component, guarded flowchart, state or sequence; topology and ordering are semantic, with no layout coordinates","oneOf":[
        object_schema(vec![("kind",enum_schema("component figure; typed endpoints/edges validated at admission", &["component"])), ("nodes",json!({"type":"array","minItems":1,"maxItems":12,"description":"Distinct typed nodes; relation endpoints reference their figure-local IDs","items":node.clone()})), ("relations",json!({"type":"array","minItems":1,"maxItems":20,"description":"Directed semantic relations between declared nodes; array order is not an execution trace","items":edge(false)}))], &["kind","nodes","relations"]),
        object_schema(vec![("kind",enum_schema("flowchart figure; typed endpoints/edges validated at admission", &["flowchart"])), ("nodes",json!({"type":"array","minItems":1,"maxItems":12,"description":"Distinct typed nodes; relation endpoints reference their figure-local IDs","items":node.clone()})), ("relations",json!({"type":"array","minItems":1,"maxItems":20,"description":"Directed semantic relations between declared nodes; array order is not an execution trace","items":edge(false)}))], &["kind","nodes","relations"]),
        object_schema(vec![("kind",enum_schema("state figure; typed endpoints/edges validated at admission", &["state"])), ("nodes",json!({"type":"array","minItems":1,"maxItems":12,"description":"Distinct typed nodes; relation endpoints reference their figure-local IDs","items":node.clone()})), ("relations",json!({"type":"array","minItems":1,"maxItems":20,"description":"Directed semantic relations between declared nodes; array order is not an execution trace","items":edge(false)})), ("owner",label.clone())], &["kind","nodes","relations","owner"]),
        object_schema(vec![("kind",enum_schema("Concept relationship figure", &["concept"])), ("nodes",json!({"type":"array","minItems":1,"maxItems":12,"description":"Distinct typed nodes; relation endpoints reference their figure-local IDs","items":node.clone()})), ("relations",json!({"type":"array","minItems":1,"maxItems":20,"description":"Directed semantic relations between declared nodes; array order is not an execution trace","items":edge(false)}))], &["kind","nodes","relations"]),
        object_schema(vec![("kind",enum_schema("UML implementation sequence; execution requires separate evidence", &["sequence"])), ("participants",json!({"type":"array","minItems":1,"maxItems":12,"description":"Distinct sequence participants; equal labels do not merge their identities","items":node})), ("groups",json!({"type":"array","minItems":1,"maxItems":12,"description":"Sequence groups in vector order, each with sequential or parallel messages","items":group}))], &["kind","participants","groups"])
    ]});
    json!({"type":"array","maxItems":4,"description":"Admitted diagram semantics, not markup. Whole-publication byte budget applies. Every display text binds an exact grounded claim. Compose seals semantic_fingerprint; omit/empty only in a draft.","items":object_schema(vec![
        ("id",id()),("title",label),("caption_unit",unsigned_schema("Complete grounded scope/uncertainty unit",0)),("semantic_fingerprint",text_schema("Product-computed seal; empty in new drafts",0,71)),("meaning",meaning)
    ], &["id","title","caption_unit","meaning"])})
}

fn explanation_realization_schema() -> Value {
    let integer =
        |description: &str| json!({"type":"integer","minimum":0,"description":description});
    let digest = |description: &str| text_schema(description, 71, 71);
    let context = object_schema(
        vec![
            (
                "analysis_snapshot_id",
                digest_identity_schema("Selected Analysis identity"),
            ),
            (
                "repository_snapshot_id",
                digest_identity_schema("Selected Repository identity"),
            ),
            (
                "repository_source_id",
                identity_schema("Canonical repository Source"),
            ),
        ],
        &[
            "analysis_snapshot_id",
            "repository_snapshot_id",
            "repository_source_id",
        ],
    );
    let source = object_schema(
        vec![
            ("context", integer("Zero-based citation_contexts index")),
            ("source_id", identity_schema("Exact retrieved Source")),
            ("source_revision", integer("Source revision")),
            (
                "observation_fingerprint",
                digest("Returned retrieval fingerprint"),
            ),
            (
                "locator",
                text_schema("Exact file path or command label", 1, 4096),
            ),
            (
                "field",
                enum_schema("Permitted body field", &["body", "stdout", "stderr"]),
            ),
            (
                "use_kind",
                enum_schema(
                    "Evidence role, never semantic approval",
                    &["current_code", "before_code", "observed_execution"],
                ),
            ),
        ],
        &[
            "context",
            "source_id",
            "source_revision",
            "observation_fingerprint",
            "locator",
            "field",
            "use_kind",
        ],
    );
    let citation = json!({"type":"array","minItems":9,"maxItems":9,
        "description":"Exact typed tuple [citation_sources index, start_byte, end_byte, start_line, end_line, range_sha256, claim_start_byte, claim_end_byte, claim_sha256]; use compose to derive it. Position types and exact references are checked before any record.",
        "items":{"oneOf":[integer("Non-negative index or UTF-8/line coordinate"),digest("Exact range or claim hash")]}});
    let paragraph = object_schema(
        vec![
            (
                "question",
                enum_schema(
                    "Reader-unit role listed in plan.question_grounding; author supported sections without filler. Heading/synopsis are derived wording; observation/comparison/reading_point need exact citations; recommendation belongs only to Decision",
                    &[
                        "section_heading",
                        "narrative",
                        "comparison_condition",
                        "comparison_result",
                        "flow_step",
                        "heading",
                        "synopsis",
                        "observation",
                        "comparison",
                        "reading_point",
                        "purpose",
                        "reported_change",
                        "expected_effect",
                        "verification",
                        "next_step",
                        "limits",
                        "user_rationale",
                        "recommendation",
                        "consequences",
                        "applicability",
                    ],
                ),
            ),
            (
                "text",
                text_schema(
                    "Natural prose",
                    1,
                    volicord_projections::EXPLANATION_PARAGRAPH_CHARACTER_LIMIT,
                ),
            ),
            (
                "evidence_keys",
                nonempty_string_array_schema("Nonempty exact plan.evidence keys genuinely supporting this paragraph's canonical meaning; satisfy plan.question_grounding.required_any_evidence_keys for its question. Source citations do not substitute for these keys. Never insert goal merely to pass admission"),
            ),
            (
                "citations",
                json!({"type":"array","maxItems":32,"description":"Exact compact evidence-to-new-wording bindings; empty for record-only units","items":citation}),
            ),
        ],
        &["question", "text", "evidence_keys", "citations"],
    );
    let mut schema = object_schema(
        vec![
            (
                "format_kind",
                enum_schema("Explanation format", &["volicord_explanation"]),
            ),
            (
                "format_version",
                json!({"type":"integer","enum":[volicord_projections::EXPLANATION_VERSION],"description":"Exact current explanation format"}),
            ),
            ("plan_fingerprint", digest("Exact preparation fingerprint")),
            ("language", text_schema("Exact requested language", 1, 128)),
            (
                "generator",
                object_schema(
                    vec![
                        ("host", text_schema("Self-reported host", 1, 4096)),
                        (
                            "session",
                            text_schema("Self-reported active session", 1, 4096),
                        ),
                        (
                            "agent",
                            json!({"description":"Self-reported agent; null when unknown","oneOf":[text_schema("Self-reported agent",1,4096),{"type":"null","description":"Unknown agent"}]}),
                        ),
                        (
                            "model",
                            json!({"description":"Self-reported model; null when unknown","oneOf":[text_schema("Self-reported model",1,4096),{"type":"null","description":"Unknown model"}]}),
                        ),
                    ],
                    &["host", "session", "agent", "model"],
                ),
            ),
            (
                "citation_contexts",
                json!({"type":"array","maxItems":1024,"description":"First-use exact Analysis/Repository context table; omit only when no citations","items":context}),
            ),
            (
                "citation_sources",
                json!({"type":"array","maxItems":1024,"description":"First-use exact Source provenance table; all entries must be used, with no duplicate or aliased provenance","items":source}),
            ),
            ("diagrams", grounded_diagrams_schema()),
            (
                "paragraphs",
                json!({"type":"array","minItems":1,"maxItems":32,"description":"Grounded units in reader order; omit unsupported sections rather than inventing answers","items":paragraph}),
            ),
        ],
        &[
            "format_kind",
            "format_version",
            "plan_fingerprint",
            "language",
            "generator",
            "paragraphs",
            "diagrams",
        ],
    );
    schema["description"] = json!("Host-authored current explanation realization");
    schema["properties"]["generator"]["description"] = json!("Self-reported generator provenance");
    schema
}

fn work_explanation_draft_schema() -> Value {
    // Reuse the same generator/reader-role shape, without a second retained format.
    let mut schema = explanation_realization_schema();
    if let Some(properties) = schema["properties"].as_object_mut() {
        properties.remove("format_kind");
        properties.remove("format_version");
        properties.remove("citation_contexts");
        properties.remove("citation_sources");
    }
    schema["required"] = json!(["plan_fingerprint", "language", "generator", "paragraphs"]);
    schema["description"] = json!("New host-authored content from original evidence. Follow plan.instructions: author task-specific section_heading and supporting units in reader order; short single-topic answers may be unheaded. No empty headings or fixed enum template. Article composition requires one heading and synopsis; independent name/summary scope requires only its own unit. No prior-output salvage.");
    let paragraph = &mut schema["properties"]["paragraphs"]["items"];
    if let Some(properties) = paragraph["properties"].as_object_mut() {
        properties.remove("citations");
        properties.insert("sources".into(), json!({"type":"array","maxItems":32,"description":"Explicit permitted Source selections; empty for record-supported claims", "items": object_schema(vec![
            ("source_id", identity_schema("Exact Source retrieved in this generation request")),
            ("field", enum_schema("Retained field", &["body","stdout","stderr"])),
            ("use_kind", enum_schema("Evidence role", &["current_code","before_code","observed_execution"])),
            ("start_byte", unsigned_schema("Inclusive Source byte",0)),
            ("end_byte", unsigned_schema("Exclusive Source byte",1)),
            ("claim", json!({"description":"Exact UTF-8 claim span, or null for complete unit","oneOf":[file_byte_range_schema(),{"type":"null","description":"Bind the complete authored unit"}]})),
        ], &["source_id","field","use_kind","start_byte","end_byte","claim"])}));
    }
    paragraph["required"] = json!(["question", "text", "evidence_keys", "sources"]);
    schema
}

fn explanation_read_schema() -> Value {
    let common = || {
        vec![
            ("project_id", identity_schema("Exact Project")),
            (
                "subject_kind",
                enum_schema(
                    "Publication subject",
                    &[
                        "repository",
                        "work",
                        "work_name",
                        "work_summary",
                        "decision",
                    ],
                ),
            ),
            (
                "subject_id",
                text_schema(
                    "Exact Analysis Snapshot (repository) or canonical Work/Decision identity",
                    32,
                    64,
                ),
            ),
            (
                "language",
                text_schema("Exact publication language", 1, 128),
            ),
            (
                "offset",
                unsigned_schema("UTF-8 byte offset; start at zero", 0),
            ),
        ]
    };
    let mut page = common();
    page.extend([
        ("action", enum_schema("Read publication", &["page"])),
        ("expected_fingerprint", fingerprint_schema()),
    ]);
    let mut citation = common();
    citation.extend([
        ("action", enum_schema("Read exact citation", &["citation"])),
        (
            "publication_id",
            text_schema(
                "Exact managed publication identity returned by page/record/read",
                1,
                64,
            ),
        ),
        ("realization_fingerprint", fingerprint_schema()),
        (
            "unit_index",
            unsigned_schema("Original zero-based authored unit", 0),
        ),
        (
            "citation_index",
            unsigned_schema("Original zero-based unit citation", 0),
        ),
    ]);
    json!({"oneOf":[
        object_schema(page, &["action","project_id","subject_kind","subject_id","language","offset"]),
        object_schema(citation, &["action","project_id","subject_kind","subject_id","language","offset","publication_id","realization_fingerprint","unit_index","citation_index"])
    ]})
}

fn explanation_tool_result(value: Value) -> Result<Value, HostError> {
    let limit = volicord_operations::HOST_READ_RESULT_BYTE_BUDGET;
    // Full grounding is never shortened to fit transport. Avoid duplicating a
    // 128 KiB plan as escaped JSON in both text and structured content.
    let result = json!({"content":[{"type":"text","text":"Exact Product explanation result is in structuredContent."}],"structuredContent":value,"isError":false});
    let measured_bytes = result.to_string().len();
    if measured_bytes > limit {
        return Err(HostError::with_details(
            "complete explanation result exceeds MCP transport budget; inspect scoped Source metadata through canonical_inspect or use explicit local explanation commands; no grounding was truncated",
            json!({"diagnostic":"explanation_transport_budget_exceeded",
                "measured_result_bytes":measured_bytes,
                "limit_bytes":limit,
                "complete_publication_read":{"tool":"explanation_read","action":"page","offset":0,
                    "selectors":"Use the exact Project, subject kind/identity and language of this publication. tools/list describes continuation."},
                "truncated":false}),
        ));
    }
    Ok(result)
}

fn repository_read_tool_result(
    value: Value,
    arguments: &Value,
    read_first_page: impl FnOnce(ProjectId, AnalysisSnapshotId, &str) -> Result<Value, HostError>,
) -> Result<Value, HostError> {
    let explanation = &value["repository_explanation"];
    let provenance = &explanation["provenance"];
    let subject = provenance["subject"]["identity"].clone();
    let publication_id = provenance["publication_id"].clone();
    let page_available = explanation["explanation_state"] == "current"
        && provenance["subject"]["kind"] == "repository"
        && publication_id.is_string();
    let handoff = value["handoff_readback"].clone();
    let authoring_handoff = value.get("authoring_handoff").cloned();
    let analysis_state = value["analysis_state"].clone();
    let language = arguments["requested_language"].as_str().unwrap_or("en");
    let mut error = match explanation_tool_result(value) {
        Ok(result) => return Ok(result),
        Err(error) => error,
    };
    if page_available {
        let project = project(arguments)?;
        let analysis = AnalysisSnapshotId::from_hex(subject.as_str().unwrap_or_default())
            .map_err(HostError::new)?;
        let page = read_first_page(project, analysis, language)?;
        if page["publication_id"] != publication_id {
            return Err(HostError::new("Repository publication changed during the read; request the current publication again"));
        }
        let continuation = page["next_offset"].as_u64().map(|offset| {
            json!({
            "tool":"explanation_read","arguments":{"action":"page","project_id":project.to_string(),
                "subject_kind":"repository","subject_id":subject,"language":language,
                "offset":offset,"expected_fingerprint":page["fingerprint"]}})
        });
        let mut response = json!({
            "project_id":project.to_string(),"reading_focus":"repository_explanation",
            "analysis_snapshot_id":subject,"analysis_state":analysis_state,"read_only":true,
            "read_status":"publication_page","handoff_readback":handoff,
            "publication_read":page,"continuation":continuation,
            "transport_budget":error.details,
        });
        if let Some(authoring_handoff) = authoring_handoff {
            response["authoring_handoff"] = authoring_handoff;
        }
        return explanation_tool_result(response);
    }
    if let Some(details) = error.details.as_mut() {
        let project = &arguments["project_id"];
        let locale = arguments["fixed_locale"].as_str().unwrap_or("en");
        error.message = "complete explanation result exceeds MCP transport budget; consume the exact publication with explanation_read pages; no grounding was truncated and no regeneration is required".into();
        details["complete_publication_read"] = json!({"tool":"explanation_read",
                "arguments":{"action":"page","project_id":project,"subject_kind":"repository",
                    "subject_id":subject,"language":language,"offset":0}});
        details["read_only_recovery"] = json!({
            "cli_arguments":["--project",project,"repository","explain","read","--language",language],
            "viewer_arguments":["--project",project,"viewer","open","--view","repository","--language",language,"--locale",locale],
            "runtime":"Use the same installed binary and selected Runtime as this MCP connection.",
            "generation_required":false,
        });
        if arguments["reading_focus"] != "repository_explanation" {
            details["scoped_mcp_read"] = json!({"tool":"repository_understanding",
                    "arguments":{"project_id":project,"requested_language":language,
                        "fixed_locale":locale,"reading_focus":"repository_explanation"},
                    "limit_notice":"The scoped document keeps the same transport limit and can return a publication page."});
        }
    }
    Err(error)
}

fn tool_catalog() -> Vec<Value> {
    HOST_TOOL_NAMES
        .iter()
        .filter_map(|name| tool_definition(name))
        .collect()
}

/// The exact tools/list definition, without opening a Runtime or invoking a tool.
pub fn tool_definition(name: &str) -> Option<Value> {
    tool_contract(name).map(|contract| {
        json!({
            "name": contract.name,
            "description": contract.description,
            "inputSchema": contract.input_schema,
            "annotations": contract.behavior.annotations(),
        })
    })
}

struct ToolContract {
    name: &'static str,
    description: &'static str,
    input_schema: Value,
    behavior: ToolBehavior,
}

#[derive(Clone, Copy)]
enum ToolBehavior {
    ReadOnlyClosed,
    AdditiveClosed,
    DestructiveClosed,
    AdditiveOpen,
}

impl ToolBehavior {
    fn annotations(self) -> Value {
        match self {
            Self::ReadOnlyClosed => json!({
                "readOnlyHint": true,
                "openWorldHint": false,
            }),
            Self::AdditiveClosed => json!({
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false,
            }),
            Self::DestructiveClosed => json!({
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": false,
                "openWorldHint": false,
            }),
            Self::AdditiveOpen => json!({
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": true,
            }),
        }
    }
}

impl ToolContract {
    fn validate(&self, arguments: &Value) -> Result<(), HostError> {
        validate_schema(&self.input_schema, arguments, "arguments").map_err(|problems| {
            let summary = problems.join("; ");
            let materiality_context = (self.name == "materiality_review").then(|| json!({
                "bound_identities":{
                    "project_id":arguments.get("project_id"),
                    "engineering_choice_discovery_candidate_id":arguments.get("engineering_choice_discovery_candidate_id"),
                    "materiality_review_candidate_id":arguments.get("review_candidate_id"),
                },
                "missing_or_invalid":"See exact field paths in problems; bounded enum failures include allowed values.",
                "allowed_dispositions":["repository_or_environment_fact","settled_authority","agent_owned_implementation_choice","delegated_implementation_choice","exploratory_uncertainty","unresolved_user_owned_outcome"],
                "next_supported_action":{"tool":"materiality_review","action":"draft","requires":["project_id","engineering_choice_discovery_candidate_id"]},
            }));
            HostError::with_details(
                format!("invalid {} arguments: {summary}", self.name),
                json!({
                    "diagnostic":"aggregate_schema_validation",
                    "tool":self.name,
                    "problems":problems,
                    "materiality_context":materiality_context,
                }),
            )
        })
    }
}

fn tool_contract(name: &str) -> Option<ToolContract> {
    let (description, input_schema, behavior) = match name {
        "explanation_read" => (
            "Consume one complete permitted publication through bounded compact_json_utf8 pages. Start action=page, offset=0 with an exact subject and language. Concatenate chunks in next_offset order and decode only after state=complete; expand unit citation binding indices from bindings. Continue with the same selectors and returned expected_fingerprint. All dependencies are revalidated on every page; changed/replaced/expired/deleted/withheld content rejects rather than splicing. A unit may span chunks. This is transport completion, not semantic approval or currentness beyond this read. action=citation reads an exact unit/citation from that realization, in at most 4096 retained UTF-8 bytes; no filesystem fallback, capture, generation or renewal.",
            explanation_read_schema(),
            ToolBehavior::ReadOnlyClosed,
        ),
        "project_resolve" => (
            "Read-only resolve the existing Volicord Project bound to an absolute local repository path. In a fresh project-scoped session do this before repository inspection, edits, or continuation; after a found result, Recall must succeed before that work. Initialize explicitly only after a not_found result.",
            object_schema(
                vec![("repository", text_schema("Absolute local repository path to canonicalize and resolve", 1, 4096))],
                &["repository"],
            ),
            ToolBehavior::ReadOnlyClosed,
        ),
        "project_initialize" => (
            "Explicitly create and optionally bind a new Volicord Project after resolution found no existing repository binding. When repository is supplied without display_name, prefer the strongest bounded repository slug from local Git origin lineage and fall back through the immediate origin hint to the canonical repository-root basename; when the user supplied display_name, preserve it exactly.",
            json!({"oneOf": [
                object_schema(
                    vec![
                        ("display_name", text_schema("User-supplied Project display name", 1, 1024)),
                        ("repository", text_schema("Optional absolute repository path", 1, 4096)),
                    ],
                    &["display_name"],
                ),
                object_schema(
                    vec![("repository", text_schema("Absolute repository path used to derive a local repository-native Project display name", 1, 4096))],
                    &["repository"],
                ),
            ]}),
            ToolBehavior::AdditiveClosed,
        ),
        "project_health" => (
            "Distinguish MCP connection from Project capability health.",
            object_schema(
                vec![("project_id", identity_schema("Optional Project identity"))],
                &[],
            ),
            ToolBehavior::ReadOnlyClosed,
        ),
        "recall" => (
            "Read a bounded source-grounded Project resume brief, including canonical Learning, Preference, and Constraint items that can change work behavior. In every fresh session with a successfully resolved Project, Recall must succeed before repository inspection, edits, or continued work. If transport omits a relevant current field, inspect that exact field and revision before relying on it.",
            object_schema(vec![("project_id",identity_schema("Project identity")),("requested_language",text_schema("Exact generated language",1,128)),("fixed_locale",enum_schema("Fixed labels", &["en","ko"])),("learning_goal_context_id",identity_schema("Optional exact Work Goal, applied only to learning_context before bounding"))], &["project_id"]),
            ToolBehavior::ReadOnlyClosed,
        ),
        "repository_understanding" => (
            "Read the bounded human-oriented Project Understanding: purpose; current, completed, and remaining Work with stable identities; Decisions and rationale; next steps; current-work code, component, and flow basis; coverage, freshness, gaps, uncertainty, and explicit omissions. Select reading_focus=repository_explanation for the bounded repository article and analysis identity. If read_status=publication_page, join publication_read.chunk with the continuation pages and decode only after complete. A missing or stale explanation with current analysis includes scoped local production arguments for an already authorized host. This read never generates. Repository-wide normal authoring uses local CLI repository explain produce/compose/production-assess/production-review/record with the exact production-id; deliberate prepare/compose/record remains available without invented reader review: investigate the exact analysis and permitted repository Sources across material responsibilities and distinct flows first, following the prepared instructions. A recent Work or a single subsystem is not a repository-wide explanation. This read grants no Source collection, retention or model authority and never mutates canonical or Candidate state.",
            object_schema(vec![("project_id",identity_schema("Project identity")),("requested_language",text_schema("Exact generated language",1,128)),("fixed_locale",enum_schema("Fixed labels", &["en","ko"])),("reading_focus",enum_schema("Read the full overview or only the exact retained repository document", &["overview","repository_explanation"]))], &["project_id"]),
            ToolBehavior::ReadOnlyClosed,
        ),
        "repository_analyze" => (
            "Run authorized local repository inventory, structural, ecosystem, and source-semantic analysis. Take a current observation before the first ordinary repository write. On resume pass the continued goal_context_id and retain the original pre-work Checkpoint baseline returned in workflow.satisfied_basis_identities. The top-level analysis_snapshot_id identifies this observation and can be newer than that authority baseline. This operation creates local repository-observation Sources and publishes analysis state only in the local Runtime Home; use the returned repository_source_id as the canonical source_ids basis for source-grounded repository research. The optional repository_observation_basis is bounded equality evidence for observed repository state and analysis scope across fresh Sources; null cannot establish equivalence. Its source-semantic analyzer is local and performs no background-provider or network transmission. background_semantic_operation is the separate explicit provider boundary.",
            object_schema(
                vec![
                    ("project_id", identity_schema("Project identity")),
                    ("excluded_paths", string_array_schema("Repository-relative paths to exclude")),
                    ("goal_context_id", identity_schema("Optional exact continued Work; keep its retained pre-work basis distinct from this observation")),
                ],
                &["project_id"],
            ),
            ToolBehavior::AdditiveClosed,
        ),
        "engineering_choice_discovery" => (
            "Start with action=draft and Project/pre-work Analysis Snapshot identities to receive the current Goal, original current-host Source/context, ready-to-fill record_request, fixed category/axis inventories and validator-derived variant skeletons. Fill every null semantic placeholder using source inspection; draft invents no conclusions and does not record a Candidate. tools/list owns the single record schema; retained details use candidate_inspect. Record one bounded Engineering Choice Discovery for the current Goal and exact pre-work Analysis Snapshot. Include only consequence-bearing forks with credible alternatives; preserve independent choices separately and declare genuinely coupled peers symmetrically. For destructive or history-clearing work, explicitly compare canonical records, Candidate state, derived/local state, provider-retained state, Project identity, and clone binding, including reversibility and recovery. An execution confirmation cannot settle those product outcomes. This is discovery, not authority or a user Decision.",
            json!({"oneOf":[
                object_schema(vec![
                    ("action", enum_schema("Read-only authoring draft", &["draft"])),
                    ("project_id", identity_schema("Current Project identity")),
                    ("baseline_analysis_snapshot_id", digest_identity_schema("Exact pre-work analysis returned by repository_analyze; never a post-write replacement")),
                ], &["action","project_id","baseline_analysis_snapshot_id"]),
                engineering_choice_discovery_schema(),
            ]}),
            ToolBehavior::AdditiveClosed,
        ),
        "materiality_review" => (
            "Draft, record, revise, or inspect the typed pre-work Materiality Review for one authoritative Goal and exact baseline Analysis Snapshot. Bind every behaviorally relevant Learning, Preference, or Constraint Context identity used by this review; do not duplicate the whole turn as another Goal. Start with draft to receive current Goal/user-turn, discovery/review, choice/alternative and dimension identities, ready-to-fill record/revise and inspect skeletons, and validator-derived closed variant names/required fields. This tool inputSchema from tools/list owns complete nested fields, constraints, interaction outcomes, residual forks, authority, delegation, learning and commitment contracts; draft does not duplicate it. Inspect discovery/review details with candidate_inspect. Never submit null skeleton placeholders or probe schemas with a malformed call. Relevant architecture, repository, library, or convention evidence may constrain alternatives without settling the exact dimension. Repository-fact and settled-authority judgments must state exact coverage, account exactly once for every discovered alternative, ground each elimination in its exact fact, accepted contract, applicable Decision, or exact current-Goal user specification, and explain why one exact outcome is uniquely selected; if a material alternative remains unresolved and no exact current-Goal specification, Decision, or delegation resolves it, use unresolved_user_owned_outcome. Destructive scope must separately assess canonical records, Candidate state, derived/local state, provider-retained state, Project identity, clone binding, reversibility, and recovery; confirmation authorizes only execution of an already-defined effect and never chooses among these outcomes. After authority and any required learning are resolved, inspect explicitly reviews implementation, focused-test, documentation, changelog/release-note, schema/snapshot/generated, and other repository-owned artifact categories and binds only the resulting exact paths, components, and work contexts before ready_for_work. Include predictable coupled artifacts before their first write; add later discoveries prospectively, never by authorizing the repository root. If an artifact introduces a new material product outcome, revise Materiality first rather than treating it as a path-only expansion. Descriptive affected scope is not executable scope, and parent repository paths cover descendants. Authority to perform requested work is not authority to choose every subordinate material product policy: the broad Goal alone is not delegation, and current-task delegation requires an exact verbatim statement plus a semantic rationale showing that it delegates the material outcome itself. Preserve explicit active learning participation and its exact current-host Source even when all dimensions have routine learning value; routine detail requires no Learning Deliberation, Question, or canonical Decision. Without explicit participation, keep inactive. Classify authority and learning value independently; requests to learn, compare, reason, or select an implementation for learning do not establish user-owned product authority. Agent-owned or explicitly delegated active deliberation-worthy learning routes to learning_deliberation, while genuine user-owned material outcomes route to Question/current-host Decision. A product-authority Question does not exercise a separate explicit learning request. Recover any retained learning choice, the user’s actual reason, and its implementation implication before continuing; keep the two histories distinct.",
            json!({"oneOf": materiality_review_schemas()}),
            ToolBehavior::AdditiveClosed,
        ),
        "learning_deliberation" => (
            "Expose one learning-participation interaction for an agent-owned deliberation-worthy choice. Begin or inspect presents facts, alternatives, and consequences without a recommendation; record the current user's initial response before agent feedback, then complete or reconsider. Delegate and skip are terminal learning states. This tool never creates or resolves a canonical Decision; user-owned choices use inquiry_frontier and decision_record.",
            json!({"oneOf": learning_deliberation_schemas()}),
            ToolBehavior::AdditiveClosed,
        ),
        "inquiry_frontier" => (
            "Read and present current promoted material Questions. Each returned Question includes a session-local presentation_receipt_id binding its exact revision and alternatives. The canonical agent recommendation is withheld until the current user makes an initial choice, then decision_record returns it as post-choice feedback. Pass the receipt only after the current user responds to that presentation. For a clear valid answer, call decision_record promptly with the existing valid presentation_receipt_id, exact revision and exact current user_turn. If the answer instead reframes the question, preserve the exact response, record the new formulation and its own decision, then explicitly supersede the displaced Question only if entirely replaced. For asynchronous replies, supply only the selected reply.answer as user_turn plus async_reply request_call_id/question_index; retain the raw envelope in the host rollout. Do not re-present an unchanged Question merely for confirmation. If presentation or another required transition fails, report the blocker and retry the same canonical path; ordinary prose does not resolve the Question. Repository-resolvable facts remain research; accepted Decisions and contracts are applied; delegated choices stay agent-owned; exploratory uncertainty may use research, prototype, deferment, or revisit. Submit, attach source-grounded research, review, mark ready, and explicitly promote material Question Candidates through candidate_manage first.",
            object_schema(
                vec![
                    ("project_id", identity_schema("Project identity")),
                    ("material_scope", string_array_schema("Material scope filters")),
                ],
                &["project_id"],
            ),
            ToolBehavior::ReadOnlyClosed,
        ),
        "decision_record" => (
            "Record one explicit current-host user response against the exact current Question revision previously presented by this host through inquiry_frontier. For a clear valid answer, use the existing valid presentation_receipt_id, exact revision and exact current user_turn promptly. If the answer explicitly supplies a choice reason, copy its bounded verbatim reason into user_rationale and retain the full exact user_turn. Omit user_rationale when no reason is supplied; never substitute an agent recommendation, relay instructions or assumed authorship. Do not re-present an unchanged Question merely for confirmation. Explanation requests before selection are not Decisions; clarify genuinely ambiguous answers. Changed revisions, stale/invalid receipts, rejected calls, or unavailable transitions leave authority unresolved and require the current canonical presentation/response path. This boundary accepts a caller-supplied current-host response and does not authenticate arbitrary chat text; never infer a Decision from recommendation, silence, or ordinary prose. A caller-supplied Question basis, agent recommendation, or implementation preference is not presentation evidence or a user Decision. For request_user_input_async, user_turn is exactly the selected reply.answer, never the <send_user_message_question_reply> envelope. Supply async_reply with its request_call_id and question_index from questionItemId, after verifying the actual request, Question, current session/task and response order; malformed, duplicate, ambiguous, stale or cross-request replies remain unresolved. Keep the exact raw envelope in the host rollout as separate inspectable provenance. async_reply is caller-supplied correlation, not authenticated consent.",
            object_schema(
                vec![
                    ("project_id", identity_schema("Project identity")),
                    ("question_id", identity_schema("Question identity")),
                    ("question_revision", unsigned_schema("Displayed Question revision", 1)),
                    ("presentation_receipt_id", identity_schema("Session-local Inquiry presentation receipt")),
                    ("alternative_key", text_schema("Displayed alternative key", 1, 1024)),
                    ("work_scope", enum_schema("Explicit Decision work grouping", &["unresolved", "project_wide", "work_item"])),
                    ("work_item_id", identity_schema("Goal Context identity required when work_scope is work_item")),
                    ("user_turn", text_schema("Exact selected user answer (plain message or async reply.answer); caller-supplied, never a raw host envelope", 1, 16_384)),
                    ("async_reply", async_reply_schema()),
                    ("response_origin", response_origin_schema()),
                    ("user_rationale", text_schema("Bounded verbatim choice reason explicitly supplied in the current user answer; omit if absent, never infer from recommendation or relay instructions", 1, 16_384)),
                ],
                &["project_id", "question_id", "question_revision", "presentation_receipt_id", "alternative_key", "work_scope", "user_turn"],
            ),
            ToolBehavior::AdditiveClosed,
        ),
        "context_record" => (
            "For an existing Work, use role=goal with work_transition=continue and the exact recalled goal_context_id; this read-only transition preserves Goal/Work identity. Explicit work_transition=start_new records a distinct bounded Work. Omission is allowed only for the first Goal. Record one bounded verbatim statement from the caller-reported current-host user turn as canonical Project Context before affected work. Apply this counterfactual to the whole turn: if losing a statement after fresh Recall could change authority, Question behavior, learning interruption, or bounded work, preserve it under its existing role. One turn may require repeated calls for separate Goal, Learning, Preference, or Constraint statements; do not collapse the whole turn into one Goal or record incidental wording. Use a verbatim excerpt describing the Work outcome for the Goal. The complete user turn still belongs in user_turn. Record publication, verification and learning instructions separately when they change the scope or behavior after Recall. This MCP boundary does not authenticate raw host message content; callers must preserve the host text without reconstructing it.",
            json!({"oneOf":[
                object_schema(vec![
                    ("project_id", identity_schema("Project identity")),
                    ("role", enum_schema("Existing Work Goal", &["goal"])),
                    ("work_transition", enum_schema("Continue without canonical mutation", &["continue"])),
                    ("goal_context_id", identity_schema("Exact currently recalled Goal/Work identity")),
                ], &["project_id","role","work_transition","goal_context_id"]),
                object_schema(vec![
                    ("project_id", identity_schema("Project identity")),
                    ("user_turn", text_schema("Caller-supplied raw current-host user turn; not authenticated by MCP", 1, 16_384)),
                    ("role", enum_schema("New Work Goal", &["goal"])),
                    ("statement", text_schema("Verbatim bounded Goal within user_turn", 1, 16_384)),
                    ("work_transition", enum_schema("Required when a Work already exists; explicitly create a distinct Work", &["start_new"])),
                ], &["project_id","user_turn","role","statement"]),
                object_schema(vec![
                    ("project_id", identity_schema("Project identity")),
                    ("user_turn", text_schema("Caller-supplied raw current-host user turn; not authenticated by MCP", 1, 16_384)),
                    ("role", enum_schema("User-statement Context role", &["project_purpose","assumption","constraint","preference","risk","learning","known_limit"])),
                    ("statement", text_schema("Verbatim bounded statement within user_turn", 1, 16_384)),
                ], &["project_id","user_turn","role","statement"]),
            ]}),
            ToolBehavior::AdditiveClosed,
        ),
        "checkpoint_record" => (
            "Record a grounded Checkpoint from a canonical Goal, the exact pre-work Analysis Snapshot retained for this bounded session, current analysis, applicable Decisions, and truthful verification evidence. Use the exact baseline_analysis_snapshot_id from the Work workflow. On continuation this is the retained pre-write Review basis even when current analysis has a newer ID. Use the current applied Decision identities from the workflow. A post-write observation cannot replace the pre-work baseline. Every executed verification requires the exact transient command_invocation separately from the presentation-only command_label so Volicord can derive a durable fingerprint without retaining raw arguments. An exited command keeps its numeric exit status even when process-tree cleanup is unconfirmed. Include captured_source_id when using a recorded scoped check and use JSON {program,args} for its exact command_invocation. Transcribe the retained process_outcome; describe cleanup and assertion limits independently. For terminal evidence, output-only text is insufficient. Run or poll each terminal check in a separate host call and forward the complete result unchanged. Record meaningful fresh verification in a resumed Work before final reporting even if the implementation did not change. Verified completion or pause after repository changes requires rerunning relevant bounded verification after the final meaningful mutation; a later mutation invalidates earlier verification for that work. Pre-mutation success, inspection, a prior Checkpoint, or prose success cannot certify later changes. Use a standalone bounded verifier as the unambiguous terminal evidence path. Compound commands remain useful for ordinary diagnostics, but validation mixed with unrelated or semantically ambiguous operations must not be the only terminal evidence. Long-running or polled commands keep the same execution identity through terminal completion; record the exact invocation and its actual numeric exit/termination outcome together. Read-only inspection, explanation-only requests, and no-write exploratory continuation have no artificial post-mutation validation requirement. Incidental inspection commands need not be Checkpoint verification facts. For no-write research/prototype conclusions based on execution, first complete the bounded scratch experiment actually supporting the conclusion. Ad-hoc diagnostics may precede that terminal experiment. Afterward normally use only read-only inspection/reporting that does not supersede or obscure its execution basis before the concluding Checkpoint. If later substantive executable diagnostics occur, establish a later bounded exploratory execution with observed numeric completion before recording that Checkpoint; do not reuse an earlier superseded experiment. Truthfully record no repository changed paths and include the terminal bounded experiment in verification facts, with its exact transient command_invocation and actual numeric exit/termination from the same execution. The durable Source retains the fingerprint and outcome, not raw arguments. Never claim success from prose or output alone; preserve failed or indeterminate experiments as such, including known limits. No-write exploratory evidence, repository inspection, repository validation, and post-mutation terminal verification are distinct: never promote arbitrary successful commands to repository validation or use exploration to certify repository mutations. Do not run meaningless extra repository validation merely to create a Checkpoint. Explicitly classify verification_basis: behavior-preserving/refactor completion and Compatibility effects require a source-grounded surface review linked to focused passed commands; inspect affected override hooks and default propagation when repository evidence makes them relevant.",
            object_schema(
                vec![
                    ("project_id", identity_schema("Project identity")),
                    ("goal_context_id", identity_schema("Canonical user-stated Goal Context identity")),
                    ("baseline_analysis_snapshot_id", digest_identity_schema("Baseline Analysis Snapshot identity")),
                    ("kind", enum_schema("Checkpoint kind", &["completion", "pause", "handoff"])),
                    ("work_state", enum_schema("Independent work state", &["in_progress", "paused", "completed", "abandoned", "superseded"])),
                    ("state_change", text_schema("Optional meaningful state change", 1, 16_384)),
                    ("applied_decision_ids", identity_array_schema("Explicit applied Decision identities", 0)),
                    ("decision_components", string_array_schema("Current components used to evaluate Decision applicability")),
                    ("work_contexts", string_array_schema("Current work contexts used to evaluate Decision applicability")),
                    ("met_revisit_triggers", string_array_schema("Decision revisit triggers known to be met")),
                    ("verification_basis", checkpoint_verification_basis_schema()),
                    ("verification", checkpoint_verification_schema()),
                    ("next_step", text_schema("Next meaningful step", 1, 16_384)),
                    ("known_limits", string_array_schema("Known limits")),
                    ("non_goals", string_array_schema("Explicit non-goals")),
                    ("handoff_to", text_schema("Required target for handoff checkpoints", 1, 4096)),
                ],
                &["project_id", "goal_context_id", "baseline_analysis_snapshot_id", "kind", "work_state", "applied_decision_ids", "verification_basis", "verification", "next_step"],
            ),
            ToolBehavior::AdditiveClosed,
        ),
        "canonical_inspect" => (
            "Inspect retained evidence without mutation. Supply offset=0 to page the complete canonical manifest. Supply record_kind, record_id, revision and field for exact-field detail. A Goal context_item source_observations field lists only its explicitly recorded Work Sources. Source body requires the exact work_item_id and returns only its permitted bounded historical observation copy; full user turns and unretained bodies remain unavailable. Join compact_json_utf8 chunks, then decode JSON; continuation requires returned fingerprint and next_offset. Expiry, deletion, correction and unavailable revisions never fall back to current files. Reads do not collect, analyze, generate or transmit.",
            json!({"oneOf":[project_schema(),object_schema(vec![("project_id",identity_schema("Project identity")),("offset",json!({"type":"integer","minimum":0,"description":"Returned UTF-8 byte or manifest record offset"})),("expected_fingerprint",text_schema("Returned manifest fingerprint",64,64))], &["project_id","offset"]),evidence_detail_schema(false)]}),
            ToolBehavior::ReadOnlyClosed,
        ),
        "work_source" => (
            "Explicitly observe one included repository-relative UTF-8 file (at most 16384 retained bytes); optional byte_range explicitly selects a half-open UTF-8 excerpt (at most 16384 bytes) from a file verified in full up to 16 MiB. Excerpts preserve absolute file byte/line coordinates and explicitly omit other context, for an exact Project/Work and Analysis Snapshot, within the current host's already authorized source scope. The observed hash must equal the selected inventory hash. Optional before_source_id must be an available strictly earlier observation of the same Work/path; absent before-state is not reconstructed. retain_seconds explicitly permits local disposable retention for 1..604800 seconds, never background transmission. Read through the returned canonical_inspect selector. This Work Source tool observes files and records checks. Use read-only inspection for publication review and retain original evidence. Source-copy removal is a separate explicit local operator action. record_check attaches an explicit assertion report to one already retained declared local check run; recording includes Work/source, assertion_state (not_observed/passed/failed), optional assertion_evidence (stream, UTF-8 byte interval, sha256), optional exact prior Checkpoint/source retest basis, outcome and next_step. It records a verification-only Checkpoint and reports the effective Work state from the last explicit Work-state record. It returns explicit boundary explanation follow-up without generating content or renewing Sources. It executes nothing and creates no trusted-host attestation. This tool cannot execute commands or read URLs, arbitrary absolute paths, symlinks, excluded files or full user turns.",
            json!({"oneOf":[object_schema(vec![
                ("action",enum_schema("Explicit Source operation", &["record_check"])),
                ("project_id",identity_schema("Project identity")),("work_item_id",identity_schema("Exact Work")),
                ("recording",work_check_recording_schema())
            ], &["action","project_id","work_item_id","recording"]), object_schema(vec![
                ("action",enum_schema("Explicit Source operation", &["observe_file"])),
                ("project_id",identity_schema("Project identity")),("work_item_id",identity_schema("Exact retained Goal-backed Work identity")),
                ("analysis_snapshot_id",digest_identity_schema("Exact selected Analysis Snapshot")),
                ("path",text_schema("Included repository-relative file path",1,4096)),
                ("byte_range",file_byte_range_schema()),
                ("before_source_id",identity_schema("Explicit earlier same-Work/path file Source")),
                ("retain_seconds",json!({"type":"integer","minimum":1,"maximum":604800,"description":"Explicit local Source copy retention period in seconds"}))
            ], &["action","project_id","work_item_id","analysis_snapshot_id","path","retain_seconds"])]}),
            ToolBehavior::AdditiveClosed,
        ),
        "work_explanation" => (
            "Work publications use explicit scope=name|summary|article (default article), with independent preparation, currentness, provenance and replacement for the same canonical Work. Publish name and summary from their own plans; article prose never substitutes for card identity. For ordinary authorized Work, produce explicitly persists host production intent and starts request-local authorship; status reads exact scope/language and restart recovery, fail records an observed interruption. Unchanged current bases skip without renewal; reason=refinement requests another edition. At initiation produce useful names and summaries; update summaries after meaningful progress and assess needed articles at switch/pause/completion. This creates no Learning, user Decision, provider authority or per-turn quota. On an explicit current-user explanation request, generate connects the already authorized active host to exact Product Work facts and scoped Source inventory. It returns awaiting_host_interpretation, never claims model execution or complete prose. The host autonomously investigates relevant permitted callers/helpers/tests, retrieves selected observed bodies with read_source and paged canonical fields with read_evidence (exact generation/key, offset and continuation fingerprint), follows plan.instructions and question_grounding to select genuinely supporting canonical evidence_keys for EVERY paragraph alongside exact Source citations, and records its prose. Source citations never replace canonical keys; goal is not generic evidence for technical claims. Host-level transmission authorization is outside canonical Work facts: missing plan data does not prove absent consent. prepare is read-only and does not request generation. record requires a live request and exact retrieved citation bindings, revalidates current Work/repository/Source dependencies and retains only disposable local interpretation. Model/author identity stays self-reported; grounding is not semantic approval. delete removes retained explanations without canonical changes. Unavailable host/access means incomplete generation with read-only facts. No automatic background generation, provider transmission, canonical Decisions or Learning activation.",
            work_explanation_schema(),
            ToolBehavior::DestructiveClosed,
        ),
        "decision_explanation" => (
            "Explicit active-host Decision article preparation, generation request, composition, retention or deletion. Uses the recorded choice, alternatives, recommendation and its recorded rationale separately from optional user rationale. Missing supporting Source does not erase a recorded reason. No Work Source-body authority, inferred user choice or automatic model invocation. Same exact-version and whole-article grounding/retention barriers as Work.",
            decision_explanation_schema(),
            ToolBehavior::DestructiveClosed,
        ),
        "canonical_mutate" => (
            "Correct, supersede, or forget canonical memory through Local Operations using an explicit current-host user turn.",
            json!({"oneOf": canonical_mutation_schemas()}),
            ToolBehavior::DestructiveClosed,
        ),
        "candidate_inspect" => (
            "Inspect bounded Candidate lifecycle state without mutation. Supply candidate_id for exact inspection beyond the Project list bound. Add revision and field for bounded compact_json_utf8 chunks of retained summary, engineering_choice_discovery, materiality_review, learning_deliberation or repository_research_basis. Join chunks then decode JSON; continuation requires returned fingerprint and next_offset. Retention and forgetting still apply.",
            json!({"oneOf":[object_schema(vec![("project_id", identity_schema("Project identity")),
                ("candidate_id", identity_schema("Optional exact Candidate identity"))], &["project_id"]),evidence_detail_schema(true)]}),
            ToolBehavior::ReadOnlyClosed,
        ),
        "candidate_manage" => (
            "Own the Question Candidate lifecycle when material user authority remains unresolved: submit a Candidate, attach source-grounded repository research when required, mark sufficient research ready, explicitly promote a reviewed ready Candidate to a Question, or disposition Candidate-local content without creating a user Decision. Use supersede_question only when a current Decision in the same Work fully replaces an earlier Question. Check remaining open Questions before completion; do not retire independent unresolved choices. A rejected or unavailable required transition leaves question_required blocking; retry/report that canonical path rather than substituting ordinary prose. Never use a Question Candidate to ask for a repository fact or to add ceremony to delegated, exploratory, or trivial choices.",
            json!({"oneOf": candidate_management_schemas()}),
            ToolBehavior::DestructiveClosed,
        ),
        "candidate_collection" => (
            "Inspect or enable/disable scoped automatic Candidate collection. Omitted filters match all values; combined filters must all match. Enable resets only that exact policy; other opt-outs still apply. Existing Candidates and policy-at-collection evidence are unchanged; explicit user-directed collection is independent.",
            json!({"oneOf":[object_schema(vec![("project_id",identity_schema("Project identity")),("action",enum_schema("Inspect collection policy", &["inspect"]))], &["project_id","action"]), object_schema(vec![
                ("project_id",identity_schema("Project identity")),
                ("action",enum_schema("Automatic collection control", &["enable","disable"])),
                ("session",text_schema("Exact collection session",1,4096)),
                ("source_operation",text_schema("Exact source/operation area",1,4096)),
                ("candidate_kind",enum_schema("Candidate kind",volicord_operations::COLLECTION_KINDS)),
                ("basis",text_schema("Current explicit collection policy intent",1,4096))],
                &["project_id","action","basis"])]}),
            ToolBehavior::DestructiveClosed,
        ),
        "semantic_annotation_delete" => (
            "Plan or delete exact semantic annotation IDs from privacy_status. Delete requires the current plan fingerprint, including provider-deletion intent. Local SQLite sanitization and retained provider outcomes are independent. Default is local-only; request_provider_deletion explicitly requests this exact provider scope, with unsupported/unknown outcomes when no remote erasure capability exists. Neither generation nor provider revocation nor canonical deletion is performed. On local cleanup failure, replan the same IDs and retry; no success is inferred from logical removal.",
            json!({"oneOf":([false,true].map(|deleting|{
                let mut fields=vec![("project_id",identity_schema("Project identity")),
                    ("action",enum_schema("Annotation deletion stage",if deleting { &["delete"] } else { &["plan"] })),
                    ("ids", {
                        let mut schema=identity_array_schema("Exact semantic annotation IDs (1..64 distinct)",1);
                        schema["maxItems"]=json!(64);
                        schema["uniqueItems"]=json!(true);
                        schema
                    }),
                    ("request_provider_deletion",json!({"type":"boolean","description":"Current exact provider deletion request; default false"}))];
                let mut required=vec!["project_id","action","ids"];
                if deleting {fields.extend([("expected_fingerprint",text_schema("Current plan fingerprint",1,128)),("basis",text_schema("Explicit deletion intent",1,4096))]);required.extend(["expected_fingerprint","basis"]);}
                object_schema(fields,&required)
            }))}),
            ToolBehavior::DestructiveClosed,
        ),
        "expiry_cleanup" => (
            "Explicitly remove expired Candidate and managed content, at most limit records per store (1..256). Reports each owner independently, remaining eligible counts and incomplete retry outcomes. Completion guarantees logical body removal only; physical DB/WAL and provider erasure are not certified. No canonical mutation or retention renewal. Repeat until remaining_eligible is zero; inspect and retry incomplete partitions.",
            object_schema(vec![("project_id",identity_schema("Project identity")),("limit",json!({"type":"integer","minimum":1,"maximum":256,"description":"Maximum expired records to remove per owner store"}))], &["project_id","limit"]),
            ToolBehavior::DestructiveClosed,
        ),
        "privacy_status" => (
            "Inspect Project background-provider consent and local-only state.",
            project_schema(),
            ToolBehavior::ReadOnlyClosed,
        ),
        "background_semantic_operation" => (
            "Prepare, Guarded-dispatch, or durably inspect one privacy-authorized background semantic-provider operation.",
            json!({"oneOf": background_semantic_operation_schemas()}),
            ToolBehavior::AdditiveOpen,
        ),
        "document_preview" => (
            "Preview one of four grounded documents without repository write or adoption.",
            object_schema(
                vec![
                    ("project_id", identity_schema("Project identity")),
                    ("kind", enum_schema("Grounded document kind", &["project-architecture-guide", "decision-report", "implementation-plan", "handoff-resume"])),
                    ("format", enum_schema("Preview format", &["markdown", "html"])),
                    ("language", text_schema("Requested generated-content language", 1, 128)),
                    ("locale", enum_schema("Bundled fixed-text locale", &["en", "ko"])),
                    ("realization", narrative_realization_schema()),
                ],
                &["project_id", "kind"],
            ),
            ToolBehavior::ReadOnlyClosed,
        ),
        "guarded_interaction" => (
            "Inspect or answer one exact Guarded request/revision; returns viewer/CLI fallback when host elicitation is unavailable.",
            json!({"oneOf": guarded_interaction_schemas()}),
            ToolBehavior::AdditiveClosed,
        ),
        _ => return None,
    };
    Some(ToolContract {
        name: HOST_TOOL_NAMES
            .iter()
            .copied()
            .find(|candidate| *candidate == name)?,
        description,
        input_schema,
        behavior,
    })
}

fn narrative_realization_schema() -> Value {
    let mut claim = object_schema(
        vec![
            (
                "identity",
                text_schema("Exact grounded claim identity", 1, 4096),
            ),
            ("text", text_schema("Realized claim text", 1, 4096)),
        ],
        &["identity", "text"],
    );
    claim["description"] = json!("One exact realized grounded claim");
    let mut claims = json!({"type":"array","minItems":0,"maxItems":64,"items":claim});
    claims["description"] = json!("Exact ordered realized claims for the grounded section");
    let mut section = object_schema(
        vec![
            ("key", text_schema("Exact grounded section key", 1, 256)),
            ("title", text_schema("Realized section title", 1, 4096)),
            ("claims", claims),
        ],
        &["key", "title", "claims"],
    );
    section["description"] = json!("One exact realized grounded section");
    let mut sections = json!({"type":"array","minItems":1,"maxItems":16,"items":section});
    sections["description"] = json!("Exact ordered realized sections for the grounded plan");
    let mut generator = object_schema(
        vec![
            ("generator", text_schema("Host realizer identity", 1, 256)),
            ("agent", text_schema("Active agent identity", 1, 256)),
            ("model", text_schema("Active model identity", 1, 256)),
        ],
        &["generator", "agent", "model"],
    );
    generator["description"] = json!("Active host/model generator provenance");
    let mut realization = object_schema(
        vec![
            (
                "plan_fingerprint",
                text_schema("Exact prepared narrative plan fingerprint", 71, 71),
            ),
            (
                "requested_language",
                text_schema(
                    "Exact requested generated-content language attested for this body",
                    1,
                    128,
                ),
            ),
            (
                "all_generated_prose_realized",
                json!({
                    "type":"boolean",
                    "description":"Active-host attestation that the title, every section title, and every claim body are realized in requested_language"
                }),
            ),
            ("title", text_schema("Realized document title", 1, 4096)),
            ("sections", sections),
            ("generator", generator),
        ],
        &[
            "plan_fingerprint",
            "requested_language",
            "all_generated_prose_realized",
            "title",
            "sections",
            "generator",
        ],
    );
    realization["description"] =
        json!("Active-host natural-language realization of one prepared grounded plan");
    realization
}

fn background_semantic_operation_schemas() -> Vec<Value> {
    vec![
        object_schema(
            vec![
                (
                    "action",
                    enum_schema("Provider operation action", &["prepare"]),
                ),
                ("project_id", identity_schema("Project identity")),
                (
                    "provider",
                    text_schema("Provider identity from the Project opt-in", 1, 16_384),
                ),
                (
                    "model",
                    text_schema("Model identity from the Project opt-in", 1, 16_384),
                ),
                (
                    "purpose",
                    text_schema("Exact background analysis purpose", 1, 16_384),
                ),
                (
                    "requested_capability",
                    text_schema("Exact requested semantic capability", 1, 16_384),
                ),
                (
                    "source_paths",
                    nonempty_string_array_schema("Explicit repository-relative source paths"),
                ),
                (
                    "expiration_unix_micros",
                    unsigned_schema("Guarded confirmation expiration", 1),
                ),
            ],
            &[
                "action",
                "project_id",
                "provider",
                "model",
                "purpose",
                "requested_capability",
                "source_paths",
                "expiration_unix_micros",
            ],
        ),
        object_schema(
            vec![
                (
                    "action",
                    enum_schema("Provider operation action", &["dispatch"]),
                ),
                (
                    "confirmation_request_id",
                    identity_schema("Guarded confirmation request identity"),
                ),
                (
                    "request_revision",
                    unsigned_schema("Exact displayed request revision", 1),
                ),
                ("effect_fingerprint", fingerprint_schema()),
            ],
            &[
                "action",
                "confirmation_request_id",
                "request_revision",
                "effect_fingerprint",
            ],
        ),
        object_schema(
            vec![
                (
                    "action",
                    enum_schema("Provider operation action", &["inspect"]),
                ),
                ("project_id", identity_schema("Project identity")),
                (
                    "operation_id",
                    identity_schema("Guarded operation identity"),
                ),
                (
                    "provider_request_id",
                    identity_schema("Provider request identity"),
                ),
            ],
            &[
                "action",
                "project_id",
                "operation_id",
                "provider_request_id",
            ],
        ),
    ]
}

fn engineering_choice_discovery_schema() -> Value {
    let alternative = object_schema(
        vec![
            (
                "alternative_id",
                text_schema("Stable alternative identity within this choice", 1, 256),
            ),
            (
                "summary",
                text_schema(
                    "Credible technical approach without authority claims",
                    1,
                    4096,
                ),
            ),
            (
                "technical_consequences",
                nonempty_string_array_schema("Consequences specific to this alternative"),
            ),
            (
                "material_decomposition",
                json!({"description":"Material decomposition closure for this exact alternative", "oneOf":[
                    object_schema(vec![
                        ("state", enum_schema("Closure", &["materially_atomic"])),
                        ("residual_fork_closure", { let mut schema = object_schema(vec![
                            ("interaction_comparisons", json!({"type":"array","description":"Comparisons for all applicable interaction outcomes","maxItems":256,"items":object_schema(vec![("outcome_id",text_schema("Applicable interaction outcome identity",1,256)),("implementation_outcome_ids",nonempty_string_array_schema("One credible result_id per implementation in order; identical for atomic closure")),("equivalence_rationale",text_schema("Why the comparison adequately challenges this interaction and preserves the same material result",1,4096))], &["outcome_id","implementation_outcome_ids","equivalence_rationale"])})),
                            ("fixed_outcome", text_schema("Exact observable/material outcome fixed by this alternative", 1, 4096)),
                            ("credible_implementations", json!({"type":"array","description":"Credible implementations compared for residual material outcomes","minItems":2,"maxItems":64,"uniqueItems":true,"items":text_schema("Credible implementation satisfying this alternative; compare its observable outcome",1,4096)})),
                            ("remaining_material_outcomes", json!({"type":"array","maxItems":0,"items":{"type":"string"},"description":"Must be empty for atomic closure. If comparison leaves an independent material outcome, use decomposed with subordinate choices."})),
                            ("source_basis", identity_array_schema("Current choice Sources supporting equivalence or settlement",1)),
                        ], &["interaction_comparisons","fixed_outcome","credible_implementations","remaining_material_outcomes","source_basis"]); schema["description"] = json!("Residual material outcome counterfactual for this exact alternative"); schema }),
                        ("rationale", text_schema("Active-agent rationale grounded in this choice's Sources: selecting this alternative leaves no further materially distinct product outcome. Private equivalent details may terminate here.", 1, 4096)),
                    ], &["state", "rationale", "residual_fork_closure"]),
                    object_schema(vec![
                        ("state", enum_schema("Closure", &["decomposed"])),
                        ("choice_ids", nonempty_string_array_schema("Subordinate material choices in this discovery; recursively close each alternative")),
                    ], &["state", "choice_ids"]),
                ]}),
            ),
        ],
        &[
            "alternative_id",
            "summary",
            "technical_consequences",
            "material_decomposition",
        ],
    );
    let relationship = json!({"description":"Whether this choice is independent or necessarily coupled to exact peer choices","oneOf":[
        object_schema(
            vec![("state", enum_schema("Choice relationship", &["independent"]))],
            &["state"],
        ),
        object_schema(
            vec![
                ("state", enum_schema("Choice relationship", &["coupled"])),
                ("choice_ids", nonempty_string_array_schema("Exact peer choice identities that must be resolved jointly")),
                ("rationale", text_schema("Why these exact consequences require a joint outcome", 1, 4096)),
            ],
            &["state", "choice_ids", "rationale"],
        ),
    ]});
    let choices = json!({
        "type":"array",
        "description":"Bounded consequence-bearing engineering forks; use an empty set only when the complete Source-grounded material-boundary and interaction reviews establish that no independent fork remains. Never manufacture equivalent details to fill a quota.",
        "minItems":0,
        "maxItems":64,
        "items":object_schema(
            vec![
                ("choice_id", text_schema("Stable discovered choice identity", 1, 256)),
                ("summary", text_schema("Bounded technical choice summary", 1, 4096)),
                ("affected_scope", nonempty_string_array_schema("Repository, product, or operational scope affected by this choice")),
                ("alternatives", json!({"type":"array","description":"Credible alternatives; two are required when evidence is sufficient","minItems":0,"maxItems":64,"items":alternative})),
                ("technical_consequences", nonempty_string_array_schema("Consequences that make this a real engineering fork")),
                ("source_ids", identity_array_schema("Current canonical Source identities grounding discovery", 1)),
                ("effect_categories", json!({"type":"array","description":"Non-authoritative effect signals","minItems":1,"maxItems":11,"items":enum_schema("Engineering effect category", &[
                    "public_api_shape_or_semantics", "compatibility", "failure_or_error_semantics",
                    "persistence_or_lifetime", "privacy_or_disclosure", "security",
                    "user_visible_behavior_or_default", "performance_or_resource_behavior",
                    "concurrency_or_operability", "maintenance_or_support", "implementation_internal"
                ])})),
                ("relationship", relationship),
                ("evidence_state", enum_schema("Current alternative evidence state", &["sufficient", "research_required", "prototype_required"])),
            ],
            &["choice_id", "summary", "affected_scope", "alternatives", "technical_consequences", "source_ids", "effect_categories", "relationship", "evidence_state"],
        ),
    });
    let material_boundary_review = json!({
        "type":"array",
        "description":"Active-agent completeness assertion for every bounded effect category. Link a real discovered choice or explicitly conclude that repository-relevant review found no independent fork; this is semantic evidence, not an automatic classifier.",
        "minItems":11,
        "maxItems":11,
        "items":object_schema(
            vec![
                ("effect_category", enum_schema("Material boundary category reviewed", &[
                    "public_api_shape_or_semantics", "compatibility", "failure_or_error_semantics",
                    "persistence_or_lifetime", "privacy_or_disclosure", "security",
                    "user_visible_behavior_or_default", "performance_or_resource_behavior",
                    "concurrency_or_operability", "maintenance_or_support", "implementation_internal"
                ])),
                ("conclusion", json!({"description":"Explicit semantic conclusion for this category","oneOf":[
                    object_schema(
                        vec![
                            ("state", enum_schema("Boundary-review conclusion", &["represented_by_choices"])),
                            ("choice_ids", nonempty_string_array_schema("Real discovered choice identities representing every independent fork found in this category")),
                        ],
                        &["state", "choice_ids"],
                    ),
                    object_schema(
                        vec![
                            ("state", enum_schema("Boundary-review conclusion", &["no_independent_fork"])),
                            ("basis", enum_schema("Why no independent fork remains", &["mechanically_equivalent", "settled_by_current_sources", "outside_affected_scope"])),
                            ("rationale", text_schema("Why no separate material fork remains after reviewing this category", 1, 4096)),
                        ],
                        &["state", "basis", "rationale"],
                    ),
                ]})),
                ("reviewed_outcomes", nonempty_string_array_schema("Concrete repository-relevant outcomes challenged in this category, including the outcome boundary reviewed for a no-fork conclusion")),
                ("source_ids", identity_array_schema("Current Sources grounding this bounded semantic review", 1)),
            ],
            &["effect_category", "reviewed_outcomes", "conclusion", "source_ids"],
        ),
    });
    object_schema(
        vec![
            (
                "action",
                enum_schema(
                    "Record semantic Discovery (default operation when omitted)",
                    &["record"],
                ),
            ),
            ("project_id", identity_schema("Current Project identity")),
            (
                "goal_context_id",
                identity_schema("Current canonical Goal Context identity"),
            ),
            (
                "baseline_analysis_snapshot_id",
                digest_identity_schema("Exact retained pre-work Analysis Snapshot identity"),
            ),
            (
                "source_operation",
                text_schema("Inspectable discovery operation or bounded scope", 1, 4096),
            ),
            ("summary", text_schema("Bounded discovery summary", 1, 4096)),
            ("choices", choices),
            ("material_boundary_review", material_boundary_review),
            ("interaction_review", interaction_review_schema()),
        ],
        &[
            "project_id",
            "goal_context_id",
            "baseline_analysis_snapshot_id",
            "source_operation",
            "summary",
            "choices",
            "material_boundary_review",
            "interaction_review",
        ],
    )
}

fn interaction_review_schema() -> Value {
    json!({"type":"array", "minItems":5, "maxItems":5,
        "description":"Challenge each interaction axis exactly once; semantic conclusions belong to the active agent, not a classifier",
        "items":object_schema(vec![
            ("axis",enum_schema("Interaction completeness prompt", &["reference_basis","composition_and_precedence","multi_item_effects","failure_and_recovery","temporal_and_lifetime"])),
            ("outcomes",json!({"type":"array","description":"Concrete interaction scenarios and their closure","minItems":1,"maxItems":64,"items":object_schema(vec![
                ("outcome_id",text_schema("Stable interaction outcome identity unique within Discovery",1,256)),
                ("scenario",text_schema("Concrete affected scenario challenging an independent observable or durable result",1,4096)),
                ("credible_outcomes",json!({"type":"array","description":"Credible material result identities","minItems":1,"maxItems":64,"items":object_schema(vec![
                    ("result_id",text_schema("Stable result identity within this outcome",1,256)),
                    ("description",text_schema("Concrete externally observable or durable result",1,4096))
                ], &["result_id","description"])})),
                ("affected_choice_ids",string_array_schema("All choices whose alternatives must account for this outcome; empty for a complete zero-choice Discovery or Source-grounded outside scope")),
                ("source_basis",identity_array_schema("Current Sources grounding the interaction challenge and conclusion",1)),
                ("conclusion",json!({"description":"Source-grounded closure or explicit independent choices","oneOf":[
                    object_schema(vec![("state",enum_schema("Closure", &["represented_by_choices"])),("choice_ids",nonempty_string_array_schema("Real affected choices representing this independent outcome; parent alternatives must decompose subordinate outcomes"))], &["state","choice_ids"]),
                    object_schema(vec![("state",enum_schema("Closure", &["no_independent_fork"])),("basis",enum_schema("Source-grounded no-fork basis", &["mechanically_equivalent","settled_by_current_sources","outside_affected_scope"])),("rationale",text_schema("Why Source fixes or excludes this outcome or establishes material equivalence",1,4096)),("result_id",text_schema("The preserved result identity fixed by this Source-grounded conclusion",1,256))], &["state","basis","rationale","result_id"])
                ]}))
            ], &["outcome_id","scenario","credible_outcomes","affected_choice_ids","source_basis","conclusion"])}))
        ], &["axis","outcomes"])})
}

fn learning_participation_schema() -> Value {
    json!({"description":"Learning participation answers whether the user explicitly requested learning/explanation participation within this bounded Goal; learning value assesses one agent-owned/delegated dimension. Preserve active participation with its exact current-host user-turn Source and verbatim statement even when every current dimension is routine. Routine value remains non-interrupting: active participation alone requires no Learning Deliberation, Question, or canonical Decision. Assess the complete current request semantically: an explicit bounded request to reason through important alternatives together is participation without any Learning keyword. Bind the matching Learning or Preference Context; explanation depth alone is not opt-in. Without explicit participation, inactive is the default; generic coding, agent-generated explanation, or keywords without current-host user provenance do not activate it.","oneOf":[
        object_schema(
            vec![("state", enum_schema("Learning participation for this bounded review", &["inactive"]))],
            &["state"],
        ),
        object_schema(
            vec![
                ("state", enum_schema("Learning participation for this bounded review", &["active"])),
                ("user_turn_source_id", identity_schema("Exact current-host user-turn Source containing the explicit opt-in")),
                ("verbatim_statement", text_schema("Non-empty verbatim learning-participation statement from that Source", 1, 4096)),
            ],
            &["state", "user_turn_source_id", "verbatim_statement"],
        ),
    ]})
}

fn behavioral_context_basis_schema() -> Value {
    let mut schema = object_schema(
        vec![
            (
                "context_item_ids",
                identity_array_schema(
                    "Canonical Learning, Preference, or Constraint Context identities used by this review",
                    0,
                ),
            ),
            (
                "completeness_rationale",
                text_schema(
                    "Why these identities completely cover the non-Goal current-host statements that affect authority, Question behavior, learning interruption, or bounded work",
                    1,
                    4096,
                ),
            ),
        ],
        &["context_item_ids", "completeness_rationale"],
    );
    schema["description"] =
        json!("Complete durable non-Goal Context basis for behavior affected by this review");
    schema
}

fn coupled_artifact_review_schema() -> Value {
    let included = object_schema(
        vec![
            (
                "state",
                enum_schema("Coupled-artifact disposition", &["included"]),
            ),
            (
                "repository_paths",
                nonempty_string_array_schema(
                    "Executable repository paths owned by this artifact category",
                ),
            ),
        ],
        &["state", "repository_paths"],
    );
    let absent = object_schema(
        vec![(
            "state",
            enum_schema("Coupled-artifact disposition", &["no_coupled_artifact"]),
        )],
        &["state"],
    );
    let assessment = object_schema(
        vec![
            (
                "category",
                enum_schema(
                    "Maintained coupled-artifact category",
                    &[
                        "implementation",
                        "focused_tests",
                        "public_or_internal_documentation",
                        "changelog_or_release_notes",
                        "schema_snapshot_or_generated_artifact",
                        "other_repository_owned_artifact",
                    ],
                ),
            ),
            (
                "disposition",
                json!({
                    "description":"Whether this category contributes exact executable repository paths",
                    "oneOf":[included, absent]
                }),
            ),
            (
                "basis_summary",
                text_schema(
                    "Source-grounded reason for the included paths or the no-coupled-artifact conclusion",
                    1,
                    4096,
                ),
            ),
        ],
        &["category", "disposition", "basis_summary"],
    );
    let mut schema = object_schema(
        vec![
            (
                "assessments",
                json!({
                    "type":"array",
                    "description":"Exactly one assessment for every maintained coupled-artifact category",
                    "minItems":6,
                    "maxItems":6,
                    "items":assessment
                }),
            ),
            (
                "materiality_closure",
                pre_write_materiality_closure_schema(),
            ),
        ],
        &["assessments", "materiality_closure"],
    );
    schema["description"] =
        json!("Complete pre-write review of predictable directly coupled repository artifacts");
    schema
}

fn pre_write_materiality_closure_schema() -> Value {
    json!({"description":"Typed prospective conclusion for the exact planned scope and artifact assessments in this inspect request; the server binds current review/discovery identities and current Sources atomically", "oneOf":[
        object_schema(vec![
            ("state", enum_schema("Pre-write conclusion", &["no_new_material_outcome"])),
            ("commitments", planned_commitments_schema()),
            ("rationale", text_schema("Why the exact planned artifacts remain within that reviewed authority",1,4096)),
        ], &["state","commitments","rationale"]),
        object_schema(vec![
            ("state", enum_schema("Pre-write conclusion", &["new_material_outcome"])),
            ("outcomes", nonempty_string_array_schema("New independent material outcomes requiring discovery/materiality reassessment before work")),
            ("rationale", text_schema("What planned artifacts revealed and why current authority does not close it",1,4096)),
        ], &["state","outcomes","rationale"]),
    ]})
}

fn planned_temporal_effect_schema() -> Value {
    json!({"description":"Challenge this concrete plan's temporal/lifetime consequences independently of replacement triggers; never an ownership classifier", "oneOf":[
        object_schema(vec![("state",enum_schema("Temporal consequence", &["no_temporal_change"])),
            ("outcome_id",text_schema("Current temporal_and_lifetime interaction outcome whose fixed result this commitment preserves",1,256)),
            ("result_id",text_schema("Exact fixed temporal result preserved without change",1,256)),
            ("rationale",text_schema("Why this commitment makes no timestamp/age/expiry/lifetime selection and preserves the cited fixed temporal result",1,4096))], &["state","outcome_id","result_id","rationale"]),
        object_schema(vec![("state",enum_schema("Temporal consequence", &["reviewed_temporal_outcome"])),
            ("outcome_id",text_schema("Current temporal_and_lifetime interaction outcome; unknown identities require NewMaterialOutcome rediscovery",1,256)),
            ("result_id",text_schema("Exact preserve/reset/renew/expiry result covered by the primary outcome_binding's current authority",1,256))], &["state","outcome_id","result_id"])
    ]})
}

fn planned_commitments_schema() -> Value {
    json!({"type":"array","description":"Concrete planned observable commitments or explicit private equivalence, covering every planned artifact path","minItems":1,"maxItems":64,
        "items":object_schema(vec![
            ("commitment_id",text_schema("Unique identity within this exact plan",1,256)),
            ("description",text_schema("Concrete observable/durable result introduced, or private change preserving all current material outcomes",1,4096)),
            ("repository_paths",string_array_schema("Exact paths from the planned artifact assessments; empty only for a pathless component/work-context scope")),
            ("temporal_effect",planned_temporal_effect_schema()),
            ("outcome_binding",json!({"description":"Bind a current reviewed material result or explicitly preserve the entire current review graph","oneOf":[
                object_schema(vec![("state",enum_schema("Binding", &["reviewed_choice"])),("dimension_id",text_schema("Current authority dimension",1,256)),("choice_id",text_schema("Current discovered choice",1,256)),("alternative_id",text_schema("Current non-eliminated alternative",1,256))], &["state","dimension_id","choice_id","alternative_id"]),
                object_schema(vec![("state",enum_schema("Binding", &["reviewed_interaction"])),("outcome_id",text_schema("Current reviewed interaction outcome",1,256)),("result_id",text_schema("Source-settled or authority-applicable result identity",1,256))], &["state","outcome_id","result_id"]),
                object_schema(vec![("state",enum_schema("Binding", &["private_equivalent"])),("equivalence_rationale",text_schema("Why this change preserves every observable/durable result in the current server-bound review graph; not authority for a material branch",1,4096))], &["state","equivalence_rationale"])
            ]}))
        ], &["commitment_id","description","repository_paths","temporal_effect","outcome_binding"])})
}

fn learning_value_schema() -> Value {
    json!({"description":"Learning value assessed independently from authority","oneOf":[
        object_schema(
            vec![
                ("state", enum_schema("Independent learning-value assessment", &["routine"])),
                ("rationale", text_schema("Why this choice does not justify interruption", 1, 4096)),
            ],
            &["state", "rationale"],
        ),
        object_schema(
            vec![
                ("state", enum_schema("Independent learning-value assessment", &["deliberation_worthy"])),
                ("rationale", text_schema("Why pre-work user reasoning is worthwhile", 1, 4096)),
                ("consequence_significance", nonempty_string_array_schema("Significant consequences worth understanding")),
                ("transferable_principles", nonempty_string_array_schema("Principles transferable to future engineering work")),
                ("non_obvious_trade_offs", nonempty_string_array_schema("Non-obvious trade-offs between credible alternatives")),
                ("interruption_counterfactual", text_schema("What meaningful transferable understanding requested by the user would be lost if the user did not participate in this exact choice", 1, 4096)),
                ("participation_scope_alignment", text_schema("Why interrupting for this exact choice is consistent with the user's full bounded learning and non-interruption scope in the current Goal/Source", 1, 4096)),
            ],
            &["state", "rationale", "consequence_significance", "transferable_principles", "non_obvious_trade_offs", "interruption_counterfactual", "participation_scope_alignment"],
        ),
    ]})
}

fn learning_value_revision_bases_schema() -> Value {
    let evidence = |kind| {
        object_schema(
            vec![
                ("dimension_id", text_schema("Exact Materiality dimension identity", 1, 256)),
                ("kind", enum_schema("Supported learning-value revision basis", &[kind])),
                ("source_ids", identity_array_schema("Current non-user repository, command, URL, or adopted-artifact Source identities proving the changed learning value", 1)),
                ("evidence_basis", nonempty_string_array_schema("Bounded research or prototype evidence that removes the prior credible trade-off")),
                ("rationale", text_schema("Why this evidence makes the choice routine", 1, 4096)),
            ],
            &["dimension_id", "kind", "source_ids", "evidence_basis", "rationale"],
        )
    };
    json!({
        "type":"array",
        "description":"Required only for each deliberation-worthy-to-routine downgrade; agent preference is not a supported basis",
        "maxItems":64,
        "items":{"oneOf":[
            evidence("research_evidence"),
            evidence("prototype_evidence"),
            object_schema(
                vec![
                    ("dimension_id", text_schema("Exact Materiality dimension identity", 1, 256)),
                    ("kind", enum_schema("Supported learning-value revision basis", &["current_user_withdrawal"])),
                    ("user_turn_source_id", identity_schema("Exact current-host user-turn Source identity")),
                    ("verbatim_statement", text_schema("Verbatim user withdrawal or narrowing of learning participation", 1, 4096)),
                    ("rationale", text_schema("Why the current user statement changes the learning path", 1, 4096)),
                ],
                &["dimension_id", "kind", "user_turn_source_id", "verbatim_statement", "rationale"],
            ),
        ]},
    })
}

fn learning_deliberation_schemas() -> Vec<Value> {
    let project_candidate = || {
        vec![
            ("project_id", identity_schema("Project identity")),
            (
                "deliberation_candidate_id",
                identity_schema("Exact Learning Deliberation Candidate identity"),
            ),
        ]
    };
    let selections = || {
        json!({
            "type":"array",
            "description":"One exact alternative selection for every discovered choice in the deliberation",
            "minItems":1,
            "maxItems":64,
            "items":object_schema(
                vec![
                    ("choice_id", text_schema("Exact discovered choice identity", 1, 256)),
                    ("alternative_id", text_schema("Exact alternative identity", 1, 256)),
                ],
                &["choice_id", "alternative_id"],
            ),
        })
    };
    let simple_candidate = |action: &'static str| {
        let mut fields = project_candidate();
        fields.push((
            "action",
            enum_schema("Learning Deliberation action", &[action]),
        ));
        object_schema(
            fields,
            &["action", "project_id", "deliberation_candidate_id"],
        )
    };
    let user_response = |action: &'static str,
                         mut extra: Vec<(&'static str, Value)>,
                         mut required: Vec<&'static str>| {
        let mut fields = project_candidate();
        fields.push((
            "action",
            enum_schema("Learning Deliberation action", &[action]),
        ));
        fields.push(("user_turn", user_turn_schema()));
        fields.push(("response_origin", response_origin_schema()));
        fields.push((
            "user_rationale",
            text_schema(
                "Optional current-user reasoning preserved before agent feedback",
                1,
                16_384,
            ),
        ));
        fields.append(&mut extra);
        required.extend([
            "action",
            "project_id",
            "deliberation_candidate_id",
            "user_turn",
        ]);
        object_schema(fields, &required)
    };
    vec![
        object_schema(
            vec![
                (
                    "action",
                    enum_schema("Learning Deliberation action", &["begin"]),
                ),
                ("project_id", identity_schema("Project identity")),
                (
                    "review_candidate_id",
                    identity_schema("Exact Materiality Review Candidate identity"),
                ),
                (
                    "dimension_id",
                    text_schema(
                        "Exact agent-owned deliberation-worthy dimension identity",
                        1,
                        256,
                    ),
                ),
                (
                    "source_operation",
                    text_schema("Inspectable bounded learning operation", 1, 4096),
                ),
                (
                    "problem",
                    text_schema(
                        "Neutral problem statement without agent recommendation",
                        1,
                        4096,
                    ),
                ),
                (
                    "established_facts",
                    nonempty_string_array_schema(
                        "Established facts available before user reasoning",
                    ),
                ),
            ],
            &[
                "action",
                "project_id",
                "review_candidate_id",
                "dimension_id",
                "source_operation",
                "problem",
                "established_facts",
            ],
        ),
        simple_candidate("inspect"),
        user_response(
            "respond_select",
            vec![("selections", selections())],
            vec!["selections"],
        ),
        user_response("respond_delegate", Vec::new(), Vec::new()),
        user_response("respond_skip", Vec::new(), Vec::new()),
        user_response(
            "respond_research_or_prototype",
            vec![(
                "evidence_state",
                enum_schema(
                    "Requested evidence path",
                    &["research_required", "prototype_required"],
                ),
            )],
            vec!["evidence_state"],
        ),
        {
            let mut fields = project_candidate();
            fields.extend([
                (
                    "action",
                    enum_schema("Learning Deliberation action", &["feedback"]),
                ),
                (
                    "feedback",
                    text_schema(
                        "Educational feedback recorded only after the initial user response",
                        1,
                        16_384,
                    ),
                ),
                ("recommendation_selections", selections()),
                (
                    "recommendation_rationale",
                    text_schema(
                        "Bounded post-response agent recommendation rationale",
                        1,
                        16_384,
                    ),
                ),
            ]);
            object_schema(
                fields,
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "feedback",
                    "recommendation_selections",
                    "recommendation_rationale",
                ],
            )
        },
        simple_candidate("complete"),
        {
            let mut fields = project_candidate();
            fields.extend([
                (
                    "action",
                    enum_schema("Learning Deliberation action", &["reconsider"]),
                ),
                ("user_turn", user_turn_schema()),
                (
                    "rationale",
                    text_schema("Explicit current-user reconsideration rationale", 1, 16_384),
                ),
            ]);
            object_schema(
                fields,
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                    "rationale",
                ],
            )
        },
    ]
}

fn authority_source_evidence_schema() -> Value {
    let role = |kind| {
        object_schema(
            vec![(
                "kind",
                enum_schema(
                    "Supporting evidence role, not exact settling authority",
                    &[kind],
                ),
            )],
            &["kind"],
        )
    };
    json!({"type":"array", "minItems":1, "maxItems":64,
        "description":"Classify sources used to claim exact authority. Precedent, compatible patterns, recommendations and architecture ownership do not uniquely select a new contract. Cite the actual accepted clause adopting any precedent for this exact dimension, the applicable Decision/unique mechanical fact, or a bounded verbatim current-Goal user specification that selects the exact outcome.",
        "items": object_schema(vec![
            ("source_id", identity_schema("Current Source in this dimension's authority and alternative-accounting basis")),
            ("role", json!({"description":"Source's actual authority role", "oneOf":[
                object_schema(vec![("kind",enum_schema("Normative accepted contract", &["accepted_contract"])), ("contract_reference",text_schema("Exact accepted contract reference from contract_basis",1,4096))], &["kind","contract_reference"]),
                object_schema(vec![("kind",enum_schema("Applicable current Decision", &["applicable_decision"])), ("decision_id",identity_schema("Exact applicable Decision identity"))], &["kind","decision_id"]),
                object_schema(vec![("kind",enum_schema("Exact outcome explicitly selected in the current Goal", &["current_goal_user_specification"])), ("verbatim_statement",text_schema("Bounded verbatim current-Goal statement that uniquely selects the outcome",1,4096))], &["kind","verbatim_statement"]),
                role("unique_mechanical_fact"), role("compatibility_constraint"), role("repository_precedent"), role("recommendation_or_preference")
            ]})),
            ("rationale",text_schema("Identify the source passage and explain whether it requires the exact outcome or merely supports/constrains it. For a precedent adopted by an accepted contract, identify the adopting clause and why it eliminates the other material alternatives.",1,4096)),
        ], &["source_id","role","rationale"])
    })
}

fn learning_authority_schema() -> Value {
    json!({"description":"Independent material ownership without the learning request, bound to the current judgment", "oneOf":[
        object_schema(vec![("state", enum_schema("No active learning participation", &["inactive"]))], &["state"]),
        object_schema(vec![
            ("state", enum_schema("Required for every dimension with active learning", &["assessed"])),
            ("independent_user_authority", json!({"type":"boolean", "description":"Would this exact material outcome be user-owned without the learning request? Must agree with ownership; false forbids canonical Decision authority for this dimension."})),
            ("rationale", text_schema("Source-grounded counterfactual without the learning request. Educational selection alone creates no product authority. Current choice and material outcome identities are derived from this judgment.", 1, 4096)),
            ("source_ids", identity_array_schema("Current ownership Sources supporting independent authority or bounded implementation discretion", 1)),
        ], &["state","independent_user_authority","rationale","source_ids"])
    ]})
}

fn materiality_judgment_schema(
    disposition: &'static str,
    mut fields: Vec<(&'static str, Value)>,
    required_fields: &[&'static str],
) -> Value {
    // Only the two pending research variants can honestly have no discovered
    // alternatives yet. Inquiry still checks exact accounting against Discovery.
    let pending_exploration = disposition == "exploratory_uncertainty"
        && fields.iter().any(|(name, schema)| {
            *name == "exploratory_disposition"
                && matches!(schema["enum"].as_array().map(Vec::as_slice),
                    Some([value]) if matches!(value.as_str(), Some("research_required" | "prototype_required")))
        });
    let mut common = vec![
        (
            "choice_id",
            text_schema("Exact Engineering Choice Discovery identity", 1, 256),
        ),
        (
            "disposition",
            enum_schema("Authority disposition", &[disposition]),
        ),
        (
            "basis_summary",
            text_schema("Why the exact authority disposition applies", 1, 4096),
        ),
        (
            "authority_counterfactual",
            text_schema(
                "State the exact outcome that varies, whether the Goal can be satisfied by materially different outcomes, the exact fact/contract/Decision/delegation that selects among them (or that none exists), and why this authority disposition follows; a request for the encompassing feature is not delegation by itself",
                1,
                4096,
            ),
        ),
        (
            "materially_varying_outcomes",
            nonempty_string_array_schema(
                "Materially observable outcomes that differ across this choice's alternatives",
            ),
        ),
        (
            "contains_user_owned_outcome",
            json!({"type":"boolean","description":"Whether any materially varying outcome is a user-owned product outcome"}),
        ),
        (
            "user_owned_outcomes",
            string_array_schema(
                "Exact materially varying outcomes owned by the user; empty only when every difference is bounded implementation discretion",
            ),
        ),
        (
            "ownership_rationale",
            text_schema(
                "Why the materially varying outcomes are user-owned product policy or bounded agent-owned implementation discretion",
                1,
                4096,
            ),
        ),
        (
            "bounded_implementation_discretion_rationale",
            text_schema(
                "Required only for agent-owned classification: why every materially differing alternative stays within settled product behavior",
                1,
                4096,
            ),
        ),
        (
            "ownership_source_ids",
            identity_array_schema("Current Sources supporting the ownership judgment", 1),
        ),
        ("discretion_counterfactuals", json!({
            "type":"array", "description":"Required for every agent-owned assessment: one source-grounded discretion counterfactual per discovered alternative; empty or omitted for user-owned assessments", "items": object_schema(vec![
                ("choice_id", text_schema("Exact discovered choice", 1, 256)),
                ("alternative_id", text_schema("Exact discovered alternative", 1, 256)),
                ("externally_observable", json!({"type":"boolean", "description":"Can a caller, user, or operator observe this alternative's difference?"})),
                ("observation_rationale", text_schema("Counterfactual against the other alternatives: explain observable API, error, default, compatibility, lifetime, privacy, security, resource, operability or other effects, or why the difference is private/mechanically equivalent", 1, 4096)),
                ("source_id", identity_schema("Current ownership Source supporting the discretion boundary")),
                ("source_supported_boundary", text_schema("Identify the current source passage/contract boundary and explain why the acknowledged differences remain permitted implementation discretion. Implementing internally is not evidence of ownership. Exact delegation uses the delegated disposition.", 1, 4096)),
            ], &["choice_id", "alternative_id", "externally_observable", "observation_rationale", "source_id", "source_supported_boundary"])
        })),
        ("alternative_accounting", alternative_accounting_schema(pending_exploration)),
        (
            "additional_source_ids",
            identity_array_schema(
                "Additional current canonical Source identities beyond discovery-owned Sources",
                0,
            ),
        ),
        (
            "evidence_completion_basis",
            nonempty_string_array_schema(
                "Current bounded research or prototype findings that satisfy a discovery-owned evidence requirement before the selected authority disposition applies",
            ),
        ),
        ("learning_authority", learning_authority_schema()),
        ("learning_value", learning_value_schema()),
    ];
    common.append(&mut fields);
    let mut required = vec![
        "choice_id",
        "disposition",
        "basis_summary",
        "authority_counterfactual",
        "materially_varying_outcomes",
        "contains_user_owned_outcome",
        "user_owned_outcomes",
        "ownership_rationale",
        "ownership_source_ids",
        "alternative_accounting",
        "learning_value",
        "learning_authority",
    ];
    if required_fields.contains(&"authority_coverage") {
        required.push("authority_source_evidence");
    }
    // This disposition always needs the agent-owned proof. Other dispositions
    // may have either ownership assessment; their conditional semantic checks
    // remain with Inquiry.
    if disposition == "agent_owned_implementation_choice" {
        required.extend([
            "bounded_implementation_discretion_rationale",
            "discretion_counterfactuals",
        ]);
        if let Some((_, schema)) = common
            .iter_mut()
            .find(|(name, _)| *name == "discretion_counterfactuals")
        {
            schema["minItems"] = json!(1);
        }
    }
    required.extend_from_slice(required_fields);
    object_schema(common, &required)
}

fn alternative_accounting_schema(pending_exploration: bool) -> Value {
    let common = || {
        vec![
            (
                "choice_id",
                text_schema("Discovered choice identity", 1, 256),
            ),
            (
                "alternative_id",
                text_schema("Discovered alternative identity", 1, 256),
            ),
            (
                "rationale",
                text_schema("Source-grounded status rationale", 1, 4096),
            ),
            (
                "source_ids",
                identity_array_schema("Current Sources supporting this accounting entry", 1),
            ),
        ]
    };
    let variant =
        |status: &'static str, mut extra: Vec<(&'static str, Value)>, required: &[&'static str]| {
            let mut fields = common();
            fields.push((
                "status",
                enum_schema("Alternative authority status", &[status]),
            ));
            fields.append(&mut extra);
            let mut required_fields = vec![
                "choice_id",
                "alternative_id",
                "status",
                "rationale",
                "source_ids",
            ];
            required_fields.extend_from_slice(required);
            object_schema(fields, &required_fields)
        };
    json!({
        "type":"array",
        "minItems":if pending_exploration { 0 } else { 1 },
        "description":"Exactly one identity-linked authority account for every alternative of every referenced discovered choice. Only pending research/prototype may be empty when the bound Discovery has no alternatives; this never grants implementation authority.",
        "items":{"oneOf":[
            variant("selected", Vec::new(), &[]),
            variant("unresolved", Vec::new(), &[]),
            variant("eliminated_by_repository_or_environment_fact", Vec::new(), &[]),
            variant(
                "eliminated_by_accepted_contract",
                vec![("contract_reference", text_schema("Exact accepted contract reference eliminating this alternative", 1, 4096))],
                &["contract_reference"],
            ),
            variant(
                "eliminated_by_applicable_decision",
                vec![("decision_id", identity_schema("Exact applicable Decision eliminating this alternative"))],
                &["decision_id"],
            ),
            variant("eliminated_by_current_goal_user_specification", Vec::new(), &[]),
        ]}
    })
}

#[derive(Clone)]
struct MaterialityJudgmentContract {
    variant_id: &'static str,
    schema: Value,
}

fn materiality_judgment_contracts() -> Vec<MaterialityJudgmentContract> {
    let contract_basis =
        || nonempty_string_array_schema("Exact accepted contract references settling this choice");
    let decision_ids = || identity_array_schema("Exact current applicable Decision identities", 1);
    let research_basis =
        || nonempty_string_array_schema("Bounded research, prototype, defer, or revisit basis");
    let delegation_statement = || {
        text_schema(
            "Bounded verbatim statement from the draft's exact current Goal/user-turn that explicitly delegates this material outcome or a bounded scope containing it; the encompassing feature request alone is not delegation",
            1,
            4096,
        )
    };
    let delegated_scope = || {
        nonempty_string_array_schema(
            "Bounded scope delegated by the verbatim current-task statement",
        )
    };
    let exact_authority_fields = || {
        vec![("authority_source_evidence", authority_source_evidence_schema()),
            (
                "authority_coverage",
                text_schema(
                    "Exact portion of this discovery-owned material dimension selected by the cited fact, contract, Decision, or current-Goal user specification",
                    1,
                    4096,
                ),
            ),
            (
                "unique_outcome_rationale",
                text_schema(
                    "Why the cited authority leaves one uniquely selected material outcome rather than only constraining the alternatives",
                    1,
                    4096,
                ),
            ),
        ]
    };
    let contract = |variant_id, schema| MaterialityJudgmentContract { variant_id, schema };
    vec![
        contract(
            "repository_or_environment_fact",
            materiality_judgment_schema(
                "repository_or_environment_fact",
                exact_authority_fields(),
                &["authority_coverage", "unique_outcome_rationale"],
            ),
        ),
        contract(
            "settled_authority_by_contract",
            materiality_judgment_schema(
                "settled_authority",
                exact_authority_fields()
                    .into_iter()
                    .chain([("contract_basis", contract_basis())])
                    .collect(),
                &[
                    "authority_coverage",
                    "unique_outcome_rationale",
                    "contract_basis",
                ],
            ),
        ),
        contract(
            "settled_authority_by_decision",
            materiality_judgment_schema(
                "settled_authority",
                exact_authority_fields()
                    .into_iter()
                    .chain([("decision_ids", decision_ids())])
                    .collect(),
                &[
                    "authority_coverage",
                    "unique_outcome_rationale",
                    "decision_ids",
                ],
            ),
        ),
        contract(
            "settled_authority_by_contract_and_decision",
            materiality_judgment_schema(
                "settled_authority",
                exact_authority_fields()
                    .into_iter()
                    .chain([
                        ("contract_basis", contract_basis()),
                        ("decision_ids", decision_ids()),
                    ])
                    .collect(),
                &[
                    "authority_coverage",
                    "unique_outcome_rationale",
                    "contract_basis",
                    "decision_ids",
                ],
            ),
        ),
        contract(
            "settled_authority_by_current_goal_user_specification",
            materiality_judgment_schema(
                "settled_authority",
                exact_authority_fields(),
                &["authority_coverage", "unique_outcome_rationale"],
            ),
        ),
        contract(
            "agent_owned_implementation_choice",
            materiality_judgment_schema("agent_owned_implementation_choice", vec![], &[]),
        ),
        contract(
            "delegated_implementation_choice_current_task",
            materiality_judgment_schema(
                "delegated_implementation_choice",
                vec![
                    ("delegation_statement", delegation_statement()),
                    ("delegated_scope", delegated_scope()),
                ],
                &["delegation_statement", "delegated_scope"],
            ),
        ),
        contract(
            "delegated_implementation_choice_inquiry_time",
            materiality_judgment_schema(
                "delegated_implementation_choice",
                vec![("decision_ids", decision_ids())],
                &["decision_ids"],
            ),
        ),
        contract(
            "exploratory_uncertainty_research_required",
            materiality_judgment_schema(
                "exploratory_uncertainty",
                vec![
                    (
                        "exploratory_disposition",
                        enum_schema("Exploratory treatment", &["research_required"]),
                    ),
                    ("research_basis", research_basis()),
                ],
                &["exploratory_disposition", "research_basis"],
            ),
        ),
        contract(
            "exploratory_uncertainty_prototype_required",
            materiality_judgment_schema(
                "exploratory_uncertainty",
                vec![
                    (
                        "exploratory_disposition",
                        enum_schema("Exploratory treatment", &["prototype_required"]),
                    ),
                    ("research_basis", research_basis()),
                ],
                &["exploratory_disposition", "research_basis"],
            ),
        ),
        contract(
            "exploratory_uncertainty_deferred_with_revisit",
            materiality_judgment_schema(
                "exploratory_uncertainty",
                vec![
                    (
                        "exploratory_disposition",
                        enum_schema("Exploratory treatment", &["deferred_with_revisit"]),
                    ),
                    ("research_basis", research_basis()),
                ],
                &["exploratory_disposition", "research_basis"],
            ),
        ),
        contract(
            "exploratory_uncertainty_resolved_by_research",
            materiality_judgment_schema(
                "exploratory_uncertainty",
                vec![
                    (
                        "exploratory_disposition",
                        enum_schema("Exploratory treatment", &["resolved_by_research"]),
                    ),
                    ("research_basis", research_basis()),
                ],
                &["exploratory_disposition", "research_basis"],
            ),
        ),
        contract(
            "unresolved_user_owned_outcome",
            materiality_judgment_schema("unresolved_user_owned_outcome", vec![], &[]),
        ),
        contract(
            "resolved_user_owned_outcome",
            materiality_judgment_schema(
                "unresolved_user_owned_outcome",
                vec![(
                    "resolution_decision_id",
                    identity_schema("Exact applicable current-host Decision resolving this choice"),
                )],
                &["resolution_decision_id"],
            ),
        ),
    ]
}

fn materiality_judgment_schemas() -> Vec<Value> {
    materiality_judgment_contracts()
        .into_iter()
        .map(|contract| contract.schema)
        .collect()
}

fn materiality_judgments_schema() -> Value {
    json!({
        "type":"array",
        "description":"Exactly one caller-owned authority and learning judgment for every discovery-owned choice; empty only when the bound complete Source-grounded Discovery has no choices",
        "minItems":0,
        "maxItems":64,
        "items":{"oneOf":materiality_judgment_schemas()},
    })
}

fn materiality_record_schema() -> Value {
    object_schema(
        vec![
            (
                "action",
                enum_schema("Materiality Review action", &["record"]),
            ),
            ("project_id", identity_schema("Project identity")),
            (
                "engineering_choice_discovery_candidate_id",
                identity_schema("Exact Engineering Choice Discovery Candidate identity"),
            ),
            (
                "rationale",
                text_schema("Bounded review rationale", 1, 4096),
            ),
            ("learning_participation", learning_participation_schema()),
            (
                "behavioral_context_basis",
                behavioral_context_basis_schema(),
            ),
            ("judgments", materiality_judgments_schema()),
        ],
        &[
            "action",
            "project_id",
            "engineering_choice_discovery_candidate_id",
            "rationale",
            "learning_participation",
            "behavioral_context_basis",
            "judgments",
        ],
    )
}

fn materiality_revise_schema() -> Value {
    object_schema(
        vec![
            (
                "action",
                enum_schema("Materiality Review action", &["revise"]),
            ),
            ("project_id", identity_schema("Project identity")),
            (
                "review_candidate_id",
                identity_schema("Materiality Review Candidate identity"),
            ),
            (
                "rationale",
                text_schema("Bounded revision rationale", 1, 4096),
            ),
            ("learning_participation", learning_participation_schema()),
            ("judgments", materiality_judgments_schema()),
            (
                "learning_value_revision_bases",
                learning_value_revision_bases_schema(),
            ),
        ],
        &[
            "action",
            "project_id",
            "review_candidate_id",
            "rationale",
            "learning_participation",
            "judgments",
        ],
    )
}

fn materiality_review_schemas() -> Vec<Value> {
    let mut inspect_fields = vec![
        ("project_id", identity_schema("Project identity")),
        (
            "goal_context_id",
            identity_schema("Canonical Goal Context identity"),
        ),
        (
            "baseline_analysis_snapshot_id",
            digest_identity_schema("Exact pre-work Analysis Snapshot identity"),
        ),
        (
            "review_candidate_id",
            identity_schema("Current Materiality Review Candidate identity"),
        ),
    ];
    inspect_fields.extend([
        (
            "action",
            enum_schema("Materiality Review action", &["inspect"]),
        ),
        (
            "paths",
            string_array_schema("Affected repository paths for Decision applicability"),
        ),
        (
            "components",
            string_array_schema("Affected components for Decision applicability"),
        ),
        (
            "work_contexts",
            string_array_schema("Current work contexts for Decision applicability"),
        ),
        (
            "met_revisit_triggers",
            string_array_schema("Known met Decision revisit triggers"),
        ),
        ("coupled_artifact_review", coupled_artifact_review_schema()),
    ]);
    vec![
        object_schema(
            vec![
                (
                    "action",
                    enum_schema("Materiality Review action", &["draft"]),
                ),
                ("project_id", identity_schema("Project identity")),
                (
                    "engineering_choice_discovery_candidate_id",
                    identity_schema("Exact Engineering Choice Discovery Candidate identity"),
                ),
            ],
            &[
                "action",
                "project_id",
                "engineering_choice_discovery_candidate_id",
            ],
        ),
        materiality_record_schema(),
        materiality_revise_schema(),
        object_schema(
            inspect_fields,
            &[
                "action",
                "project_id",
                "goal_context_id",
                "baseline_analysis_snapshot_id",
                "review_candidate_id",
                "coupled_artifact_review",
            ],
        ),
    ]
}

fn candidate_management_schemas() -> Vec<Value> {
    let submit = object_schema(
        vec![
            (
                "action",
                enum_schema("Candidate lifecycle action", &["submit_question"]),
            ),
            ("project_id", identity_schema("Project identity")),
            (
                "source_ids",
                identity_array_schema("Canonical Source identities supporting the Candidate", 1),
            ),
            (
                "source_operation",
                text_schema(
                    "Inspectable operation or inquiry scope that collected the Candidate",
                    1,
                    4096,
                ),
            ),
            (
                "repository_snapshot",
                text_schema("Optional repository snapshot basis", 1, 4096),
            ),
            (
                "research_state",
                enum_schema(
                    "Explicit repository/environment research requirement",
                    &["research_required", "ready_to_ask"],
                ),
            ),
            (
                "research_state_basis",
                text_schema(
                    "Why repository/environment research is required or unnecessary",
                    1,
                    4096,
                ),
            ),
            (
                "retention_basis",
                text_schema("Candidate retention-policy basis", 1, 4096),
            ),
            (
                "bounded_summary",
                text_schema("Bounded Candidate summary", 1, 4096),
            ),
            (
                "prompt",
                text_schema("Proposed material Question wording", 1, 4096),
            ),
            (
                "why_now",
                text_schema(
                    "Why an externally meaningful user-owned outcome materially matters now",
                    1,
                    4096,
                ),
            ),
            (
                "affected_scope",
                nonempty_string_array_schema("Affected material scopes"),
            ),
            (
                "established_facts",
                string_array_schema("Source-grounded established facts"),
            ),
            ("assumptions", string_array_schema("Known assumptions")),
            ("uncertainty", string_array_schema("Known uncertainty")),
            ("alternatives", candidate_alternatives_schema()),
            (
                "recommendation_key",
                text_schema("Agent-recommended submitted alternative key", 1, 1024),
            ),
            (
                "recommendation_rationale",
                text_schema("Agent recommendation rationale", 1, 4096),
            ),
            (
                "trade_offs",
                string_array_schema("Trade-offs of the material choice"),
            ),
            (
                "known_limits",
                string_array_schema("Known limits of the Candidate basis"),
            ),
            (
                "what_unlocks",
                string_array_schema("Work unlocked by an explicit response"),
            ),
            (
                "materiality_rationale",
                text_schema(
                    "Consequence-and-ownership rationale after owner, Decision, contract, and repository-fact inspection",
                    1,
                    4096,
                ),
            ),
            (
                "duplicate_basis",
                text_schema(
                    "Basis for concluding no canonical duplicate exists",
                    1,
                    4096,
                ),
            ),
            (
                "presentation_order",
                unsigned_schema("Explicit deterministic presentation order", 1),
            ),
        ],
        &[
            "action",
            "project_id",
            "source_ids",
            "source_operation",
            "research_state",
            "research_state_basis",
            "retention_basis",
            "bounded_summary",
            "prompt",
            "why_now",
            "affected_scope",
            "alternatives",
            "recommendation_key",
            "recommendation_rationale",
            "materiality_rationale",
            "duplicate_basis",
            "presentation_order",
        ],
    );
    let candidate_action = |action: &'static str, detail: (&'static str, Value)| {
        let (detail_name, detail_schema) = detail;
        object_schema(
            vec![
                (
                    "action",
                    enum_schema("Candidate lifecycle action", &[action]),
                ),
                ("project_id", identity_schema("Project identity")),
                ("candidate_id", identity_schema("Candidate identity")),
                (detail_name, detail_schema),
            ],
            &["action", "project_id", "candidate_id", detail_name],
        )
    };
    vec![
        submit,
        object_schema(
            vec![
                (
                    "action",
                    enum_schema(
                        "Candidate lifecycle action",
                        &["submit_question_from_materiality"],
                    ),
                ),
                ("project_id", identity_schema("Project identity")),
                (
                    "review_candidate_id",
                    identity_schema("Source Materiality Review Candidate identity"),
                ),
                (
                    "dimension_id",
                    text_schema("Unresolved user-owned Materiality Review dimension", 1, 256),
                ),
                (
                    "research_state",
                    enum_schema(
                        "Explicit repository/environment research requirement",
                        &["research_required", "ready_to_ask"],
                    ),
                ),
                (
                    "research_state_basis",
                    text_schema(
                        "Why repository/environment research is required or unnecessary",
                        1,
                        4096,
                    ),
                ),
                (
                    "retention_basis",
                    text_schema("Candidate retention-policy basis", 1, 4096),
                ),
                (
                    "bounded_summary",
                    text_schema("Bounded Candidate summary", 1, 4096),
                ),
                (
                    "prompt",
                    text_schema("Proposed material Question wording", 1, 4096),
                ),
                (
                    "why_now",
                    text_schema("Why the reviewed user-owned outcome matters now", 1, 4096),
                ),
                (
                    "established_facts",
                    string_array_schema("Source-grounded established facts"),
                ),
                ("assumptions", string_array_schema("Known assumptions")),
                ("uncertainty", string_array_schema("Known uncertainty")),
                ("alternatives", candidate_alternatives_schema()),
                (
                    "recommendation_key",
                    text_schema("Agent-recommended submitted alternative key", 1, 1024),
                ),
                (
                    "recommendation_rationale",
                    text_schema("Agent recommendation rationale", 1, 4096),
                ),
                (
                    "trade_offs",
                    string_array_schema("Trade-offs of the material choice"),
                ),
                (
                    "known_limits",
                    string_array_schema("Known limits of the Candidate basis"),
                ),
                (
                    "what_unlocks",
                    string_array_schema("Work unlocked by an explicit response"),
                ),
                (
                    "duplicate_basis",
                    text_schema(
                        "Basis for concluding no canonical duplicate exists",
                        1,
                        4096,
                    ),
                ),
                (
                    "presentation_order",
                    unsigned_schema("Explicit deterministic presentation order", 1),
                ),
            ],
            &[
                "action",
                "project_id",
                "review_candidate_id",
                "dimension_id",
                "research_state",
                "research_state_basis",
                "retention_basis",
                "bounded_summary",
                "prompt",
                "why_now",
                "alternatives",
                "recommendation_key",
                "recommendation_rationale",
                "duplicate_basis",
                "presentation_order",
            ],
        ),
        object_schema(
            vec![
                (
                    "action",
                    enum_schema(
                        "Candidate lifecycle action",
                        &["attach_repository_research"],
                    ),
                ),
                ("project_id", identity_schema("Project identity")),
                ("candidate_id", identity_schema("Candidate identity")),
                (
                    "capability",
                    text_schema("Repository Intelligence capability used", 1, 4096),
                ),
                (
                    "coverage",
                    text_schema("Inspectable research coverage", 1, 4096),
                ),
                (
                    "freshness",
                    enum_schema("Research freshness", &["current", "stale", "unknown"]),
                ),
                (
                    "source_ids",
                    identity_array_schema("Canonical Sources supporting the research", 1),
                ),
                (
                    "evidence_assessment",
                    enum_schema(
                        "Whether this evidence is sufficient to finish research",
                        &["sufficient", "insufficient"],
                    ),
                ),
                ("limits", string_array_schema("Known research limits")),
            ],
            &[
                "action",
                "project_id",
                "candidate_id",
                "capability",
                "coverage",
                "freshness",
                "source_ids",
                "evidence_assessment",
            ],
        ),
        object_schema(
            vec![
                (
                    "action",
                    enum_schema("Candidate lifecycle action", &["mark_research_ready"]),
                ),
                ("project_id", identity_schema("Project identity")),
                ("candidate_id", identity_schema("Candidate identity")),
            ],
            &["action", "project_id", "candidate_id"],
        ),
        object_schema(
            vec![
                (
                    "action",
                    enum_schema("Candidate lifecycle action", &["promote_question"]),
                ),
                ("project_id", identity_schema("Project identity")),
                ("candidate_id", identity_schema("Candidate identity")),
            ],
            &["action", "project_id", "candidate_id"],
        ),
        candidate_action(
            "dismiss",
            (
                "reason",
                text_schema("Explicit non-promotion disposition reason", 1, 4096),
            ),
        ),
        object_schema(
            vec![
                ("action", enum_schema("Record supersession of an earlier promoted Question", &["supersede_question"])),
                ("project_id", identity_schema("Project identity")),
                ("question_id", identity_schema("Earlier open Question identity")),
                ("question_revision", unsigned_schema("Exact earlier Question revision", 1)),
                ("replacement_decision_id", identity_schema("Current Decision that resolves the reframed Question in the same Work")),
                ("reason", text_schema("Why the reframed Question and its answer replace the earlier formulation completely", 1, 4096)),
            ],
            &["action", "project_id", "question_id", "question_revision", "replacement_decision_id", "reason"],
        ),
        candidate_action(
            "delete",
            (
                "basis",
                text_schema("Explicit Candidate-local content deletion basis", 1, 4096),
            ),
        ),
    ]
}

fn canonical_mutation_schemas() -> Vec<Value> {
    let common = || {
        vec![
            ("project_id", identity_schema("Project identity")),
            ("user_turn", user_turn_schema()),
            ("record_id", identity_schema("Canonical record identity")),
        ]
    };
    let correction = |action: &'static str, description: &'static str| {
        let mut fields = common();
        fields.push((
            "action",
            enum_schema("Canonical mutation action", &[action]),
        ));
        fields.push((
            "expected_revision",
            unsigned_schema("Expected record revision", 1),
        ));
        fields.push(("corrected_text", text_schema(description, 1, 16_384)));
        object_schema(
            fields,
            &[
                "action",
                "project_id",
                "user_turn",
                "record_id",
                "expected_revision",
                "corrected_text",
            ],
        )
    };
    let mut supersede = common();
    supersede.push((
        "action",
        enum_schema("Canonical mutation action", &["supersede_decision"]),
    ));
    supersede.push((
        "alternative_key",
        text_schema("New displayed alternative key", 1, 1024),
    ));
    supersede.push((
        "rationale",
        text_schema("Optional user rationale", 1, 16_384),
    ));
    let mut forget = common();
    forget.push((
        "action",
        enum_schema("Canonical mutation action", &["forget"]),
    ));
    forget.push((
        "record_kind",
        enum_schema(
            "Forgettable canonical record kind",
            &[
                "source",
                "question",
                "decision",
                "context_item",
                "checkpoint",
            ],
        ),
    ));
    vec![
        correction("correct_context", "Corrected Context Item statement"),
        correction("correct_decision", "Corrected Decision rationale"),
        object_schema(
            supersede,
            &[
                "action",
                "project_id",
                "user_turn",
                "record_id",
                "alternative_key",
            ],
        ),
        object_schema(
            forget,
            &[
                "action",
                "project_id",
                "user_turn",
                "record_id",
                "record_kind",
            ],
        ),
    ]
}

fn guarded_interaction_schemas() -> Vec<Value> {
    vec![
        object_schema(
            vec![(
                "confirmation_request_id",
                identity_schema("Guarded confirmation request identity"),
            )],
            &["confirmation_request_id"],
        ),
        object_schema(
            vec![
                (
                    "confirmation_request_id",
                    identity_schema("Guarded confirmation request identity"),
                ),
                (
                    "request_revision",
                    unsigned_schema("Exact displayed request revision", 1),
                ),
                ("effect_fingerprint", fingerprint_schema()),
                (
                    "decision",
                    enum_schema("Explicit current-host response", &["confirm", "deny"]),
                ),
                ("user_turn", user_turn_schema()),
            ],
            &[
                "confirmation_request_id",
                "request_revision",
                "effect_fingerprint",
                "decision",
                "user_turn",
            ],
        ),
    ]
}

fn evidence_detail_schema(candidate: bool) -> Value {
    let mut properties = vec![
        ("project_id", identity_schema("Project identity")),
        (
            "revision",
            json!({"type":"integer","minimum":1,"description":"Exact observed record revision"}),
        ),
        (
            "field",
            text_schema("Exact retained field from inspection detail_fields", 1, 128),
        ),
        (
            "offset",
            json!({"type":"integer","minimum":0,"description":"Returned UTF-8 byte or manifest record offset"}),
        ),
        (
            "expected_fingerprint",
            text_schema("Returned exact-field fingerprint", 64, 64),
        ),
    ];
    let mut required = vec!["project_id", "revision", "field"];
    if candidate {
        properties.push(("candidate_id", identity_schema("Exact Candidate identity")));
        required.push("candidate_id");
    } else {
        properties.extend([
            (
                "record_kind",
                enum_schema(
                    "Canonical record kind",
                    &[
                        "context_item",
                        "checkpoint",
                        "decision",
                        "question",
                        "source",
                    ],
                ),
            ),
            (
                "record_id",
                identity_schema("Exact retained record identity"),
            ),
            (
                "work_item_id",
                identity_schema("Optional required Work association"),
            ),
        ]);
        required.extend(["record_kind", "record_id"]);
    }
    object_schema(properties, &required)
}

fn evidence_detail_request(
    args: &Value,
    candidate: Option<CandidateId>,
) -> Result<volicord_operations::EvidenceDetailRequest, HostError> {
    Ok(volicord_operations::EvidenceDetailRequest {
        record_kind: if candidate.is_some() {
            "candidate".into()
        } else {
            required_str(args, "record_kind")?.into()
        },
        record_id: candidate.map_or_else(
            || required_str(args, "record_id").map(str::to_owned),
            |id| Ok(id.to_string()),
        )?,
        revision: required_u64(args, "revision")?,
        field: required_str(args, "field")?.into(),
        offset: usize::try_from(args.get("offset").and_then(Value::as_u64).unwrap_or(0))
            .map_err(|_| HostError::new("offset exceeds platform bound"))?,
        expected_fingerprint: args
            .get("expected_fingerprint")
            .and_then(Value::as_str)
            .map(str::to_owned),
        work_item_id: args
            .get("work_item_id")
            .and_then(Value::as_str)
            .map(parse_context_item)
            .transpose()?,
    })
}

fn project_schema() -> Value {
    object_schema(
        vec![("project_id", identity_schema("Project identity"))],
        &["project_id"],
    )
}

fn object_schema(fields: Vec<(&str, Value)>, required: &[&str]) -> Value {
    let properties = fields
        .into_iter()
        .map(|(name, schema)| (name.to_owned(), schema))
        .collect::<serde_json::Map<_, _>>();
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn identity_schema(description: &str) -> Value {
    json!({
        "type": "string",
        "description": description,
        "pattern": "^[0-9a-fA-F]{32}$",
    })
}

fn digest_identity_schema(description: &str) -> Value {
    json!({
        "type": "string",
        "description": description,
        "pattern": "^[0-9a-fA-F]{64}$",
    })
}

fn fingerprint_schema() -> Value {
    json!({
        "type": "string",
        "description": "Exact Guarded effect fingerprint",
        "pattern": "^sha256:[0-9a-f]{64}$",
    })
}

fn text_schema(description: &str, minimum: usize, maximum: usize) -> Value {
    json!({
        "type": "string",
        "description": description,
        "minLength": minimum,
        "maxLength": maximum,
    })
}

fn async_reply_schema() -> Value {
    let mut schema = object_schema(
        vec![
            (
                "request_call_id",
                text_schema("Actual request_user_input_async call identity", 1, 1024),
            ),
            (
                "question_index",
                unsigned_schema("Exact questionItemId index in that request", 0),
            ),
        ],
        &["request_call_id", "question_index"],
    );
    schema["description"] = json!("Caller-supplied async request/index correlation; not host authentication. Keep raw envelope in the host rollout.");
    schema
}

fn response_origin_schema() -> Value {
    enum_schema(
        "For a response explicitly made by an authorized operator for the campaign or test only, set delegated_test_operator. Omit for other responses or unknown origin. This is caller-declared provenance, never additional authority. Keep the exact selected user_turn and any technical reason verbatim.",
        &["delegated_test_operator"],
    )
}

fn declared_response_origin(
    args: &Value,
) -> Result<volicord_context::CurrentHostResponseOrigin, HostError> {
    use volicord_context::CurrentHostResponseOrigin::*;
    match args.get("response_origin") {
        None => Ok(Unspecified),
        Some(value) if value.as_str() == Some(DelegatedTestOperator.as_str()) => {
            Ok(DelegatedTestOperator)
        }
        Some(_) => Err(HostError::new("unsupported response_origin")),
    }
}

fn user_turn_schema() -> Value {
    text_schema("Explicit current-host user turn", 1, 16_384)
}

fn unsigned_schema(description: &str, minimum: u64) -> Value {
    json!({
        "type": "integer",
        "description": description,
        "minimum": minimum,
    })
}

fn string_array_schema(description: &str) -> Value {
    json!({
        "type": "array",
        "description": description,
        "items": {"type": "string", "minLength": 1, "maxLength": 4096},
    })
}

fn nonempty_string_array_schema(description: &str) -> Value {
    let mut schema = string_array_schema(description);
    schema["minItems"] = json!(1);
    schema
}

fn identity_array_schema(description: &str, minimum: usize) -> Value {
    json!({
        "type": "array",
        "description": description,
        "minItems": minimum,
        "items": identity_schema(description),
    })
}

fn checkpoint_verification_basis_schema() -> Value {
    json!({"description":"Active-agent review of the change contract. For a behavior-preserving task/refactor or compatibility effect, identify repository-relevant direct callers, public return/error contracts, override hooks, default propagation, persistence/serialization or existing compatibility tests where evidence shows relevance. Do not claim preservation from generic tests that omit a known affected extension point.", "oneOf":[
        object_schema(vec![("state", enum_schema("Change contract", &["ordinary_change"]))], &["state"]),
        object_schema(vec![
            ("state", enum_schema("Change contract", &["behavior_preserving"])),
            ("preservation_rationale", text_schema("Why the inspected contracts and focused evidence support preservation", 1, 2048)),
            ("surfaces", json!({"description":"Repository-relevant compatibility and extension surfaces inspected by the active agent", "type":"array", "minItems":1, "maxItems":32, "items":object_schema(vec![
                ("surface_id", text_schema("Unique relevant compatibility surface identity", 1, 2048)),
                ("inspected_paths", nonempty_string_array_schema("Exact baseline/current Included repository files inspected for this contract")),
                ("preserved_contract", text_schema("Repository-grounded extension or compatibility behavior to preserve", 1, 2048)),
                ("verification_indices", json!({"type":"array","minItems":1,"maxItems":32,"items":{"type":"integer","minimum":0},"description":"Zero-based indices into this Checkpoint's verification array; each completion reference must be passed"})),
                ("coverage_rationale", text_schema("How the linked focused commands exercise this exact surface, including affected overrides/defaults", 1, 2048)),
            ], &["surface_id","inspected_paths","preserved_contract","verification_indices","coverage_rationale"])})),
        ], &["state","preservation_rationale","surfaces"]),
    ]})
}

fn checkpoint_verification_schema() -> Value {
    json!({
        "type": "array",
        "description": "Independent verification after the final meaningful mutation. Use standalone verifiers and forward each original execution result and its terminal poll separately. For typed work source run checks, attach work_source record_check or forward work check --json directly; use its exact child [program,arg1,...] JSON as command_invocation and the child's observed exit/termination. Outer CLI exit, scripts that repackage tool results, earlier checks and prose cannot establish the child outcome.",
        "minItems": 1,
        "items": {
            "oneOf": [
                object_schema(
                    vec![("state", enum_schema("Verification state", &["not_run"]))],
                    &["state"],
                ),
                object_schema(
                    vec![
                        ("state", enum_schema("Incomplete observed verification state", &["partial"])),
                        ("command_label", text_schema("Bounded human-readable command description; presentation only, never the machine correlation key", 1, 1024)),
                        ("command_invocation", text_schema("Exact transient host command invocation used only by Volicord to derive the persisted SHA-256 correlation fingerprint; raw invocation is not retained", 1, 16_384)),
                        ("captured_source_id", identity_schema("If recorded by work check, the exact scoped Command Source for this Work; submit JSON program/argv and the retained numeric outcome")),
                        ("exit_code", unsigned_schema("Actual process exit code when termination is exited", 0)),
                        ("termination", enum_schema("Actual command termination", &["exited", "signaled", "spawn_failed", "indeterminate"])),
                        ("outcome", text_schema("Observed verification outcome", 1, 16_384)),
                    ],
                    &["state", "command_label", "command_invocation", "termination", "outcome"],
                ),
                object_schema(
                    vec![
                        ("state", enum_schema("Executed verification state with a numeric observed exit status", &["passed", "failed"])),
                        ("command_label", text_schema("Bounded human-readable command description; presentation only, never the machine correlation key", 1, 1024)),
                        ("command_invocation", text_schema("Exact transient host command invocation used only by Volicord to derive the persisted SHA-256 correlation fingerprint; raw invocation is not retained", 1, 16_384)),
                        ("captured_source_id", identity_schema("If recorded by work check, the exact scoped Command Source for this Work; submit JSON program/argv and the retained numeric outcome")),
                        ("exit_code", unsigned_schema("Numeric exit status from this same observed command execution", 0)),
                        ("termination", enum_schema("Observed command termination", &["exited"])),
                        ("outcome", text_schema("Observed verification outcome; output text alone is insufficient", 1, 16_384)),
                    ],
                    &["state", "command_label", "command_invocation", "exit_code", "termination", "outcome"],
                ),
            ]
        }
    })
}

fn candidate_alternatives_schema() -> Value {
    json!({
        "type": "array",
        "description": "Displayed Question alternatives",
        "minItems": 1,
        "items": object_schema(
            vec![
                ("key", text_schema("Stable alternative key", 1, 1024)),
                ("label", text_schema("User-facing alternative label", 1, 4096)),
                ("consequence", text_schema("Consequence of choosing the alternative", 1, 4096)),
            ],
            &["key", "label", "consequence"],
        ),
    })
}

fn enum_schema(description: &str, values: &[&str]) -> Value {
    json!({
        "type": "string",
        "description": description,
        "enum": values,
    })
}

fn validate_schema(schema: &Value, value: &Value, path: &str) -> Result<(), Vec<String>> {
    if let Some(variants) = schema.get("oneOf").and_then(Value::as_array) {
        let outcomes = variants
            .iter()
            .map(|variant| validate_schema(variant, value, path))
            .collect::<Vec<_>>();
        let success_count = outcomes.iter().filter(|outcome| outcome.is_ok()).count();
        return match success_count {
            1 => Ok(()),
            0 => {
                let selected = ["action", "disposition", "state"]
                    .into_iter()
                    .find_map(|key| {
                        let discriminator = value.get(key).and_then(Value::as_str)?;
                        let matched = variants
                            .iter()
                            .zip(outcomes.iter())
                            .filter(|(variant, _)| {
                                variant_discriminator_matches(variant, key, discriminator)
                            })
                            .filter_map(|(_, outcome)| outcome.as_ref().err().cloned())
                            .flatten()
                            .collect::<Vec<_>>();
                        (!matched.is_empty()).then_some(matched)
                    });
                let mut problems = selected.unwrap_or_else(|| {
                    outcomes
                        .into_iter()
                        .filter_map(Result::err)
                        .flatten()
                        .collect()
                });
                problems.truncate(16);
                if problems.is_empty() {
                    problems.push(format!("{path} does not match any allowed shape"));
                }
                Err(problems)
            }
            _ => Err(vec![format!("{path} matches more than one allowed shape")]),
        };
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("null") if value.is_null() => Ok(()),
        Some("null") => Err(vec![format!("{path} must be null")]),
        Some("object") => validate_object(schema, value, path),
        Some("string") => validate_string(schema, value, path),
        Some("array") => validate_array(schema, value, path),
        Some("integer") => validate_integer(schema, value, path),
        Some("boolean") if value.is_boolean() => Ok(()),
        Some("boolean") => Err(vec![format!("{path} must be a boolean")]),
        Some(kind) => Err(vec![format!("{path} uses unsupported schema type {kind}")]),
        None => Err(vec![format!("{path} schema has no type")]),
    }
}

fn variant_discriminator_matches(schema: &Value, key: &str, value: &str) -> bool {
    schema
        .get("properties")
        .and_then(|properties| properties.get(key))
        .and_then(|discriminator_schema| discriminator_schema.get("enum"))
        .and_then(Value::as_array)
        .is_some_and(|values| {
            values
                .iter()
                .any(|candidate| candidate.as_str() == Some(value))
        })
}

fn validate_object(schema: &Value, value: &Value, path: &str) -> Result<(), Vec<String>> {
    let Some(object) = value.as_object() else {
        return Err(vec![format!("{path} must be an object")]);
    };
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return Err(vec![format!("{path} schema has no properties")]);
    };
    let mut problems = Vec::new();
    if schema.get("additionalProperties") == Some(&Value::Bool(false)) {
        for name in object.keys().filter(|name| !properties.contains_key(*name)) {
            problems.push(format!("{path}.{name} is not allowed"));
        }
    }
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for name in required.iter().filter_map(Value::as_str) {
            if !object.contains_key(name) {
                problems.push(format!("{path}.{name} is required"));
            }
        }
    }
    for (name, child) in object {
        if let Some(child_schema) = properties.get(name) {
            if let Err(mut child_problems) =
                validate_schema(child_schema, child, &format!("{path}.{name}"))
            {
                problems.append(&mut child_problems);
            }
        }
    }
    problems.truncate(16);
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

fn validate_string(schema: &Value, value: &Value, path: &str) -> Result<(), Vec<String>> {
    let Some(text) = value.as_str() else {
        return Err(vec![format!("{path} must be a string")]);
    };
    let length = text.chars().count() as u64;
    if let Some(minimum) = schema.get("minLength").and_then(Value::as_u64) {
        if length < minimum {
            return Err(vec![format!("{path} is shorter than {minimum} characters")]);
        }
    }
    if let Some(maximum) = schema.get("maxLength").and_then(Value::as_u64) {
        if length > maximum {
            return Err(vec![format!("{path} exceeds {maximum} characters")]);
        }
    }
    if let Some(values) = schema.get("enum").and_then(Value::as_array) {
        if !values
            .iter()
            .any(|candidate| candidate.as_str() == Some(text))
        {
            let allowed = values
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(vec![format!(
                "{path} value {text:?} is not an allowed value; allowed values: {allowed}"
            )]);
        }
    }
    match schema.get("pattern").and_then(Value::as_str) {
        Some("^[0-9a-fA-F]{32}$") if !is_hex(text, 32, true) => {
            Err(vec![format!("{path} must contain 32 hexadecimal digits")])
        }
        Some("^sha256:[0-9a-f]{64}$")
            if !text
                .strip_prefix("sha256:")
                .is_some_and(|value| is_hex(value, 64, false)) =>
        {
            Err(vec![format!("{path} must be a sha256 fingerprint")])
        }
        Some("^[0-9a-fA-F]{64}$") if !is_hex(text, 64, true) => {
            Err(vec![format!("{path} must contain 64 hexadecimal digits")])
        }
        Some("^[0-9a-fA-F]{32}$" | "^[0-9a-fA-F]{64}$" | "^sha256:[0-9a-f]{64}$") | None => Ok(()),
        Some(pattern) => Err(vec![format!(
            "{path} uses unsupported schema pattern {pattern}"
        )]),
    }
}

fn validate_array(schema: &Value, value: &Value, path: &str) -> Result<(), Vec<String>> {
    let Some(values) = value.as_array() else {
        return Err(vec![format!("{path} must be an array")]);
    };
    let mut problems = Vec::new();
    if let Some(minimum) = schema.get("minItems").and_then(Value::as_u64) {
        if values.len() < minimum as usize {
            problems.push(format!("{path} must contain at least {minimum} items"));
        }
    }
    if let Some(maximum) = schema.get("maxItems").and_then(Value::as_u64) {
        if values.len() > maximum as usize {
            problems.push(format!("{path} must contain at most {maximum} items"));
        }
    }
    let Some(item_schema) = schema.get("items") else {
        problems.push(format!("{path} schema has no item contract"));
        return Err(problems);
    };
    for (index, item) in values.iter().enumerate() {
        if let Err(mut child_problems) =
            validate_schema(item_schema, item, &format!("{path}[{index}]"))
        {
            problems.append(&mut child_problems);
        }
    }
    problems.truncate(16);
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

fn validate_integer(schema: &Value, value: &Value, path: &str) -> Result<(), Vec<String>> {
    let Some(number) = value.as_u64() else {
        return Err(vec![format!("{path} must be an unsigned integer")]);
    };
    if let Some(minimum) = schema.get("minimum").and_then(Value::as_u64) {
        if number < minimum {
            return Err(vec![format!("{path} must be at least {minimum}")]);
        }
    }
    if let Some(maximum) = schema.get("maximum").and_then(Value::as_u64) {
        if number > maximum {
            return Err(vec![format!("{path} must be at most {maximum}")]);
        }
    }
    Ok(())
}

fn is_hex(value: &str, length: usize, uppercase_allowed: bool) -> bool {
    value.len() == length
        && value.bytes().all(|byte| {
            byte.is_ascii_digit()
                || (b'a'..=b'f').contains(&byte)
                || (uppercase_allowed && (b'A'..=b'F').contains(&byte))
        })
}

fn compact_read_tool_result(value: Value) -> Value {
    let value = volicord_operations::bounded_read_section(
        value,
        volicord_operations::HOST_READ_STRUCTURED_BYTE_BUDGET,
    );
    tool_result(value, false)
}

fn tool_result(value: Value, is_error: bool) -> Value {
    // Structured content owns the complete result. Repeating it as escaped JSON
    // in display text can make a valid result overflow the host's envelope.
    let display = if is_error {
        match value.get("error").and_then(Value::as_str).filter(|error| error.len() <= 4096) {
            Some(error) => format!("Product operation failed: {error}\nFull result is in structuredContent."),
            None => "Product operation failed. Full error and recovery details are in structuredContent.".into(),
        }
    } else {
        "Exact Product result is in structuredContent.".into()
    };
    json!({"content":[{"type":"text","text":display}],"structuredContent":value,"isError":is_error})
}

fn guarded_candidate_json(candidate: &volicord_operations::GuardedEffectCandidate) -> Value {
    json!({
        "confirmation_request_id":candidate.confirmation_request_identity.to_string(),
        "request_revision":candidate.request_revision,
        "project_id":candidate.project_id.to_string(),
        "exact_action":candidate.exact_action,
        "target":candidate.target,
        "expected_effect":candidate.expected_effect,
        "risk_category":"personal_data_or_source_code_external_transmission",
        "risk_consequence":candidate.risk.concrete_consequence,
        "scope":candidate.scope,
        "expiration_unix_micros":candidate.expires_at.as_unix_micros(),
        "effect_fingerprint":candidate.effect_fingerprint,
        "requesting_actor":format!("{:?}:{}", candidate.requesting_provenance.actor.kind, candidate.requesting_provenance.actor.identity),
        "requesting_provenance":candidate.requesting_provenance.basis,
    })
}

fn provider_request_json(record: &ProviderRequestRecord) -> Value {
    json!({
        "provider_request_id":record.id.to_string(),
        "project_id":record.project_id.to_string(),
        "opt_in_revision":record.opt_in_revision,
        "repository_snapshot":record.repository_snapshot.to_string(),
        "analysis_snapshot":record.analysis_snapshot.to_string(),
        "provider":record.provider,
        "model":record.model,
        "purpose":record.purpose,
        "requested_capability":record.requested_capability,
        "requested_source_scopes":record.requested_source_scopes,
        "outcome":provider_outcome_name(record.outcome),
        "diagnostic":record.diagnostic,
        "requested_at_unix_micros":record.requested_at.as_unix_micros(),
        "completed_at_unix_micros":record.completed_at.map(TimestampMicros::as_unix_micros),
        "manifest":record.manifest.iter().map(|entry| json!({
            "source_id":entry.source.identity().to_string(),
            "locator":entry.locator,
            "class":source_class_name(entry.class),
            "scope_outcome":scope_outcome_name(entry.scope_outcome),
            "filter_outcome":filter_outcome_name(entry.filter_outcome),
            "transmission_outcome":if entry.transmission_outcome == TransmissionOutcome::Transmitted { "transmitted" } else { "not_transmitted" },
            "original_bytes":entry.original_bytes,
            "transmitted_bytes":entry.transmitted_bytes,
            "filtered_line_count":entry.filtered_line_count,
            "reason":entry.reason,
        })).collect::<Vec<_>>()
    })
}

fn guarded_provider_inspection_json(inspection: &GuardedProviderInspection) -> Value {
    let (outcome, next_safe_action) = match &inspection.operation.outcome {
        GuardedOperationOutcome::NotDispatched {
            rejection,
            confirmation_consumed,
            diagnostic,
        } => (
            json!({
                "kind":"not_dispatched",
                "rejection":rejection.map(confirmation_rejection_name),
                "confirmation_consumed":confirmation_consumed,
                "diagnostic":diagnostic,
            }),
            match rejection {
                Some(ConfirmationRejection::Missing) => "record an exact current-host confirmation, then explicitly dispatch again",
                Some(ConfirmationRejection::Reused) => "do not retry; the confirmation is single-use and already consumed",
                Some(_) => "prepare or revise the exact request and obtain a new explicit confirmation",
                None => "inspect the provider outcome; any new attempt requires a new preparation and confirmation",
            },
        ),
        GuardedOperationOutcome::DispatchedAndCompleted { diagnostic } => (
            json!({"kind":"dispatched_and_completed","diagnostic":diagnostic}),
            "no retry is required",
        ),
        GuardedOperationOutcome::DispatchedAndFailed { diagnostic } => (
            json!({"kind":"dispatched_and_failed","diagnostic":diagnostic}),
            "review the provider failure before preparing any explicit new operation",
        ),
        GuardedOperationOutcome::ExecutionOutcomeIndeterminate { diagnostic } => (
            json!({"kind":"execution_outcome_indeterminate","diagnostic":diagnostic}),
            "do not retry; reconcile external provider state before any new operation",
        ),
    };
    json!({
        "operation_id":inspection.operation.operation_identity.to_string(),
        "confirmation_request_id":inspection.operation.confirmation_request_identity.to_string(),
        "request_revision":inspection.operation.request_revision,
        "user_response_source_id":inspection.operation.user_response_source_id.map(|source| source.to_string()),
        "guarded_outcome":outcome,
        "provider_request":provider_request_json(&inspection.provider_request),
        "exact_request":guarded_candidate_json(&inspection.request),
        "next_safe_action":next_safe_action,
    })
}

const fn confirmation_rejection_name(rejection: ConfirmationRejection) -> &'static str {
    match rejection {
        ConfirmationRejection::Missing => "missing",
        ConfirmationRejection::Denied => "denied",
        ConfirmationRejection::Stale => "stale",
        ConfirmationRejection::Expired => "expired",
        ConfirmationRejection::Mismatched => "mismatched",
        ConfirmationRejection::Reused => "reused",
        ConfirmationRejection::InvalidUserSource => "invalid_user_source",
    }
}

const fn provider_outcome_name(outcome: ProviderRequestOutcome) -> &'static str {
    match outcome {
        ProviderRequestOutcome::Prepared => "prepared",
        ProviderRequestOutcome::NotAuthorized => "not_authorized",
        ProviderRequestOutcome::NotTransmitted => "not_transmitted",
        ProviderRequestOutcome::ProviderUnavailable => "provider_unavailable",
        ProviderRequestOutcome::ProviderFailed => "provider_failed",
        ProviderRequestOutcome::ProviderTimedOut => "provider_timed_out",
        ProviderRequestOutcome::ProviderCancelled => "provider_cancelled",
        ProviderRequestOutcome::Completed => "completed",
        ProviderRequestOutcome::Partial => "partial",
        ProviderRequestOutcome::Stale => "stale",
    }
}

const fn source_class_name(class: SourceClass) -> &'static str {
    match class {
        SourceClass::Source => "source",
        SourceClass::Generated => "generated",
        SourceClass::Vendor => "vendor",
        SourceClass::Binary => "binary",
        SourceClass::Configuration => "configuration",
        SourceClass::Document => "document",
    }
}

const fn scope_outcome_name(outcome: ScopeOutcome) -> &'static str {
    match outcome {
        ScopeOutcome::Included => "included",
        ScopeOutcome::Excluded => "excluded",
        ScopeOutcome::OutsideRequestedScope => "outside_requested_scope",
        ScopeOutcome::OutsideOptInScope => "outside_opt_in_scope",
    }
}

const fn filter_outcome_name(outcome: FilterOutcome) -> &'static str {
    match outcome {
        FilterOutcome::NotApplied => "not_applied",
        FilterOutcome::NoMatch => "no_match",
        FilterOutcome::Filtered => "filtered",
    }
}

fn candidate_inspection_json(candidate: volicord_projections::CandidateInspection) -> Value {
    let candidate_id = candidate.candidate_id;
    let candidate_revision = candidate.revision;
    let origin = candidate.origin.map(|origin| {
        json!({
            "actor_kind": format!("{:?}", origin.actor.kind).to_lowercase(),
            "actor_identity": origin.actor.identity,
            "subsystem": origin.subsystem,
            "session": origin.session,
            "provenance_summary": origin.provenance_summary,
        })
    });
    let collection_scope = candidate.collection_scope.map(|scope| {
        json!({
            "project_id": scope.project_id.to_string(),
            "session": scope.session,
            "source_operation": scope.source_operation,
            "candidate_kind": format!("{:?}", scope.candidate_kind).to_lowercase(),
        })
    });
    let observation_basis = candidate.observation_basis.map(|basis| {
        json!({
            "source_ids": basis.source_basis.into_iter().map(|source| source.to_string()).collect::<Vec<_>>(),
            "repository_snapshot": basis.repository_snapshot,
            "analysis_snapshot": basis.analysis_snapshot,
            "execution": basis.execution,
            "host_turn": basis.host_turn,
            "other": basis.other,
        })
    });
    let retention = candidate.retention.map(|retention| match retention {
        volicord_projections::RetentionInspection::RetainedIndefinitely { basis } => {
            json!({"state":"retained_indefinitely","basis":basis})
        }
        volicord_projections::RetentionInspection::RetainedUntil {
            retained_until,
            expired_at_observation,
            basis,
        } => json!({
            "state":"retained_until",
            "retained_until_unix_micros":retained_until.as_unix_micros(),
            "expired_at_observation":expired_at_observation,
            "basis":basis
        }),
    });
    let cleanup = candidate.cleanup.map(|cleanup| {
        json!({
            "kind": format!("{:?}", cleanup.kind).to_lowercase(),
            "basis": cleanup.basis,
            "cleaned_at_unix_micros": cleanup.cleaned_at.as_unix_micros(),
        })
    });
    let repository_research = candidate
        .repository_research_basis
        .into_iter()
        .map(repository_research_json)
        .collect::<Vec<_>>();
    let explicit_delegation_evidence = candidate
        .explicit_delegation_evidence
        .into_iter()
        .map(|inspection| {
            json!({
                "dimension_id":inspection.dimension_id,
                "goal_context_id":inspection.evidence.goal_context_id.to_string(),
                "user_turn_source_id":inspection.evidence.user_turn_source_id.to_string(),
                "verbatim_statement":inspection.evidence.verbatim_statement,
                "bound_dimension_id":inspection.evidence.dimension_id,
                "discovered_choice_ids":inspection.evidence.discovered_choice_ids,
                "affected_scope":inspection.evidence.affected_scope,
                "material_consequences":inspection.evidence.material_consequences,
                "effect_categories":inspection.evidence.effect_categories.into_iter().map(engineering_effect_category_name).collect::<Vec<_>>(),
                "semantic_rationale":inspection.evidence.semantic_rationale,
                "authority_kind":"explicit_current_task_delegation",
            })
        })
        .collect::<Vec<_>>();
    let engineering_choice_discovery = candidate.engineering_choice_discovery.map(|discovery| {
        json!({
            "goal_context_id":discovery.goal_context_id.to_string(),
            "baseline_analysis_snapshot_id":discovery.baseline_analysis_snapshot_id.to_string(),
            "choices":discovery.choices.iter().map(engineering_choice_json).collect::<Vec<_>>(),
            "interaction_review":interaction_review_json(&discovery.interaction_review),
            "material_boundary_review":discovery.material_boundary_review.iter().map(|review| json!({
                "effect_category":engineering_effect_category_name(review.effect_category),
                "reviewed_outcomes":review.reviewed_outcomes,
                "conclusion":match &review.conclusion {
                    MaterialBoundaryConclusion::RepresentedByChoices { choice_ids } => json!({"state":"represented_by_choices","choice_ids":choice_ids}),
                    MaterialBoundaryConclusion::NoIndependentFork { basis, rationale } => json!({"state":"no_independent_fork","basis":basis,"rationale":rationale}),
                },
                "source_ids":review.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        })
    });
    let materiality_review = candidate.materiality_review.map(|review| json!({
        "goal_context_id":review.goal_context_id.to_string(),
        "baseline_analysis_snapshot_id":review.baseline_analysis_snapshot_id.to_string(),
        "engineering_choice_discovery_candidate_id":review.engineering_choice_discovery_candidate_id.to_string(),
        "behavioral_context_basis":{
            "context_item_ids":review.behavioral_context_basis.context_item_ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "completeness_rationale":review.behavioral_context_basis.completeness_rationale,
        },
        "learning_participation":match review.learning_participation {
            LearningParticipation::Inactive => json!({"state":"inactive"}),
            LearningParticipation::Active { user_turn_source_id, verbatim_statement } => json!({"state":"active","user_turn_source_id":user_turn_source_id.to_string(),"verbatim_statement":verbatim_statement}),
        },
        "executable_work_scope":review.executable_work_scope.as_ref().map(executable_work_scope_json),
        "pending_pre_write_reassessment":review.pending_pre_write_reassessment.as_ref().map(executable_work_scope_json),
        "late_work_authority_revisions":review.late_work_authority_revisions.iter().map(|revision| json!({
            "dimension_id":revision.dimension_id,
            "detected_analysis_snapshot_id":revision.detected_analysis_snapshot_id.to_string(),
            "affected_changed_paths":revision.affected_changed_paths,
            "work_authority_effect":"the later authority/readiness meaning is prospective and cannot certify the earlier affected work",
        })).collect::<Vec<_>>(),
        "learning_value_revisions":review.learning_value_revisions.iter().map(|revision| json!({
            "dimension_id":revision.dimension_id,
            "previous":learning_value_json(&revision.previous),
            "current":learning_value_json(&revision.current),
            "basis":learning_value_revision_basis_json(&revision.basis),
            "revised_analysis_snapshot_id":revision.revised_analysis_snapshot_id.to_string(),
        })).collect::<Vec<_>>(),
        "dimensions":review.dimensions.iter().map(|dimension| json!({
            "dimension_id":dimension.dimension_id,
            "discovered_choice_ids":dimension.discovered_choice_ids,
            "summary":dimension.summary,
            "affected_scope":dimension.affected_scope,
            "learning_authority":learning_authority_json(&dimension.learning_authority),
            "ownership":{
                "materially_varying_outcomes":dimension.ownership.materially_varying_outcomes,
                "contains_user_owned_outcome":dimension.ownership.contains_user_owned_outcome,
                "user_owned_outcomes":dimension.ownership.user_owned_outcomes,
                "rationale":dimension.ownership.rationale,
                "bounded_implementation_discretion_rationale":dimension.ownership.bounded_implementation_discretion_rationale,
                "discretion_counterfactuals":dimension.ownership.discretion_counterfactuals.iter().map(|proof| json!({
                    "choice_id":proof.choice_id, "alternative_id":proof.alternative_id,
                    "externally_observable":proof.externally_observable,
                    "observation_rationale":proof.observation_rationale,
                    "source_id":proof.source_id.to_string(), "source_supported_boundary":proof.source_supported_boundary,
                })).collect::<Vec<_>>(),
                "source_ids":dimension.ownership.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            },
            "authority_disposition":materiality_disposition_json(&dimension.disposition),
            "authority_counterfactual":dimension.basis.authority_counterfactual,
            "exact_authority":dimension.basis.exact_authority.as_ref().map(|authority| json!({
                "source_evidence":authority.source_evidence.iter().map(authority_source_evidence_json).collect::<Vec<_>>(),
                "covered_outcome":authority.covered_outcome,
                "unique_outcome_rationale":authority.unique_outcome_rationale,
            })),
            "alternative_accounting":dimension.alternative_accounting.iter().map(alternative_accounting_json).collect::<Vec<_>>(),
            "learning_value":learning_value_json(&dimension.learning_value),
        })).collect::<Vec<_>>(),
    }));
    let learning_deliberation = candidate
        .learning_deliberation
        .as_ref()
        .zip(candidate_revision)
        .map(|(deliberation, revision)| {
            let fallback = build_learning_explanation_basis(deliberation, &[]);
            learning_deliberation_json(
                "inspect",
                candidate_id,
                revision,
                deliberation,
                candidate
                    .learning_explanation_basis
                    .as_ref()
                    .unwrap_or(&fallback),
            )
        });
    let learning_explanation_basis = candidate
        .learning_explanation_basis
        .as_ref()
        .map(learning_explanation_basis_json);
    json!({
        "identity":candidate_id.to_string(),
        "detail_fields":["summary","engineering_choice_discovery","materiality_review","learning_deliberation","repository_research_basis","source_status"],
        "exists":candidate.exists,
        "health":format!("{:?}",candidate.health).to_lowercase(),
        "revision":candidate.revision,
        "kind":candidate.kind.map(|value| format!("{:?}",value).to_lowercase()),
        "origin":origin,
        "collection_scope":collection_scope,
        "observation_basis":observation_basis,
        "created_at_unix_micros":candidate.created_at.map(|value| value.as_unix_micros()),
        "observed_at_unix_micros":candidate.observed_at.map(|value| value.as_unix_micros()),
        "retention":retention,
        "summary":candidate.bounded_summary,
        "research_state":candidate.question_research_state.map(question_research_state_name),
        "repository_research":repository_research,
        "explicit_delegation_evidence":explicit_delegation_evidence,
        "engineering_choice_discovery":engineering_choice_discovery,
        "materiality_review":materiality_review,
        "learning_deliberation":learning_deliberation,
        "learning_explanation_basis":learning_explanation_basis,
        "content_omission":candidate.content_omission.map(|value| format!("{:?}",value).to_lowercase()),
        "content_cleaned":candidate.content_cleaned,
        "cleanup":cleanup,
        "disposition":candidate.promotion_disposition.as_ref().map(candidate_disposition_json),
        "promotion_target":candidate.promotion_target.map(|value| value.to_string()),
        "applicable_opt_out":candidate.current_applicable_opt_out.into_iter().map(collection_opt_out_json).collect::<Vec<_>>(),
    })
}

fn candidate_research_lifecycle_json(
    action: &str,
    candidate: &volicord_inquiry::CandidateRecord,
) -> Result<Value, HostError> {
    let question = candidate
        .content
        .as_ref()
        .and_then(|content| content.question.as_ref())
        .ok_or_else(|| HostError::new("Question Candidate research content is unavailable"))?;
    Ok(json!({
        "action":action,
        "candidate_id":candidate.id.to_string(),
        "candidate_revision":candidate.revision,
        "research_state":question_research_state_name(question.research_state),
        "repository_research":question.repository_basis.iter().cloned().map(repository_research_json).collect::<Vec<_>>(),
        "disposition":candidate_disposition_json(&candidate.disposition),
        "canonical_mutation":false,
        "promoted":false,
    }))
}

fn repository_research_json(basis: volicord_inquiry::RepositoryResearchBasis) -> Value {
    json!({
        "repository_snapshot":basis.repository_snapshot,
        "analysis_snapshot":basis.analysis_snapshot,
        "capability":basis.capability,
        "coverage":basis.coverage,
        "freshness":candidate_freshness_name(basis.freshness),
        "source_ids":basis.source_basis.into_iter().map(|source| source.to_string()).collect::<Vec<_>>(),
        "evidence_assessment":if basis.sufficient { "sufficient" } else { "insufficient" },
        "limits":basis.limits,
    })
}

const fn question_research_state_name(state: QuestionResearchState) -> &'static str {
    match state {
        QuestionResearchState::ReadyToAsk => "ready_to_ask",
        QuestionResearchState::ResearchRequired => "research_required",
    }
}

fn question_research_state(value: &str) -> Result<QuestionResearchState, HostError> {
    match value {
        "ready_to_ask" => Ok(QuestionResearchState::ReadyToAsk),
        "research_required" => Ok(QuestionResearchState::ResearchRequired),
        _ => Err(HostError::new(
            "research_state must be ready_to_ask or research_required",
        )),
    }
}

const fn context_item_role_name(role: ContextItemRole) -> &'static str {
    match role {
        ContextItemRole::ProjectPurpose => "project_purpose",
        ContextItemRole::Goal => "goal",
        ContextItemRole::Fact => "fact",
        ContextItemRole::Assumption => "assumption",
        ContextItemRole::Constraint => "constraint",
        ContextItemRole::Preference => "preference",
        ContextItemRole::Risk => "risk",
        ContextItemRole::Learning => "learning",
        ContextItemRole::KnownLimit => "known_limit",
    }
}

fn context_item_role(value: &str) -> Result<ContextItemRole, HostError> {
    match value {
        "project_purpose" => Ok(ContextItemRole::ProjectPurpose),
        "goal" => Ok(ContextItemRole::Goal),
        "fact" => Ok(ContextItemRole::Fact),
        "assumption" => Ok(ContextItemRole::Assumption),
        "constraint" => Ok(ContextItemRole::Constraint),
        "preference" => Ok(ContextItemRole::Preference),
        "risk" => Ok(ContextItemRole::Risk),
        "learning" => Ok(ContextItemRole::Learning),
        "known_limit" => Ok(ContextItemRole::KnownLimit),
        _ => Err(HostError::new("unknown user Context role")),
    }
}

fn checkpoint_kind(value: &str) -> Result<CheckpointKind, HostError> {
    match value {
        "completion" => Ok(CheckpointKind::Completion),
        "pause" => Ok(CheckpointKind::Pause),
        "handoff" => Ok(CheckpointKind::Handoff),
        _ => Err(HostError::new("unknown Checkpoint kind")),
    }
}

fn work_state(value: &str) -> Result<WorkState, HostError> {
    match value {
        "in_progress" => Ok(WorkState::InProgress),
        "paused" => Ok(WorkState::Paused),
        "completed" => Ok(WorkState::Completed),
        "abandoned" => Ok(WorkState::Abandoned),
        "superseded" => Ok(WorkState::Superseded),
        _ => Err(HostError::new("unknown work state")),
    }
}

fn command_verification(value: &Value) -> Result<CommandVerificationDraft, HostError> {
    let state = match required_str(value, "state")? {
        "not_run" => VerificationState::NotRun,
        "partial" => VerificationState::Partial,
        "passed" => VerificationState::Passed,
        "failed" => VerificationState::Failed,
        _ => return Err(HostError::new("unknown verification state")),
    };
    let termination = value
        .get("termination")
        .and_then(Value::as_str)
        .map(|value| match value {
            "exited" => Ok(CommandTermination::Exited),
            "signaled" => Ok(CommandTermination::Signaled),
            "spawn_failed" => Ok(CommandTermination::SpawnFailed),
            "indeterminate" => Ok(CommandTermination::Indeterminate),
            _ => Err(HostError::new("unknown command termination")),
        })
        .transpose()?;
    let exit_code = value
        .get("exit_code")
        .and_then(Value::as_u64)
        .map(|code| i32::try_from(code).map_err(|_| HostError::new("exit_code exceeds i32 range")))
        .transpose()?;
    Ok(CommandVerificationDraft {
        captured_source_id: optional_string(value, "captured_source_id")?
            .as_deref()
            .map(|id| parse_identity(id).map(SourceId::from_bytes))
            .transpose()?,
        state,
        command_label: value
            .get("command_label")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        command_invocation: value
            .get("command_invocation")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
        exit_code,
        termination,
        outcome: value
            .get("outcome")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned),
    })
}

const fn candidate_freshness_name(state: CandidateFreshness) -> &'static str {
    match state {
        CandidateFreshness::Current => "current",
        CandidateFreshness::Stale => "stale",
        CandidateFreshness::Unknown => "unknown",
    }
}

fn candidate_freshness(value: &str) -> Result<CandidateFreshness, HostError> {
    match value {
        "current" => Ok(CandidateFreshness::Current),
        "stale" => Ok(CandidateFreshness::Stale),
        "unknown" => Ok(CandidateFreshness::Unknown),
        _ => Err(HostError::new(
            "freshness must be current, stale, or unknown",
        )),
    }
}

fn candidate_disposition_json(disposition: &CandidateDisposition) -> Value {
    match disposition {
        CandidateDisposition::PendingOrRetained => json!({"state":"pending_or_retained"}),
        CandidateDisposition::Promoted {
            canonical_question_id,
            promoted_at,
        } => json!({
            "state":"promoted",
            "question_id":canonical_question_id.to_string(),
            "at_unix_micros":promoted_at.as_unix_micros()
        }),
        CandidateDisposition::Dismissed {
            reason,
            dismissed_at,
        } => json!({
            "state":"dismissed",
            "reason":reason,
            "at_unix_micros":dismissed_at.as_unix_micros()
        }),
        CandidateDisposition::ExpiredOrRetentionCleaned => {
            json!({"state":"expired_or_retention_cleaned"})
        }
    }
}

fn collection_opt_out_json(policy: volicord_inquiry::CollectionOptOut) -> Value {
    json!({
        "project_id":policy.scope.project_id.to_string(),
        "session":policy.scope.session,
        "source_operation":policy.scope.source_operation,
        "candidate_kind":policy.scope.candidate_kind.map(|value| format!("{:?}",value).to_lowercase()),
        "opted_out":policy.opted_out,
        "effective_at_unix_micros":policy.effective_at.as_unix_micros(),
        "basis":policy.basis,
    })
}

fn string_array(value: &Value, key: &str) -> Result<Vec<String>, HostError> {
    value
        .get(key)
        .map(|items| {
            items
                .as_array()
                .ok_or_else(|| HostError::new(format!("{key} must be an array")))?
                .iter()
                .map(|item| {
                    item.as_str()
                        .map(ToOwned::to_owned)
                        .ok_or_else(|| HostError::new(format!("{key} items must be strings")))
                })
                .collect()
        })
        .transpose()
        .map(Option::unwrap_or_default)
}

fn optional_string(value: &Value, key: &str) -> Result<Option<String>, HostError> {
    value
        .get(key)
        .map(|item| {
            item.as_str()
                .map(ToOwned::to_owned)
                .ok_or_else(|| HostError::new(format!("{key} must be a string")))
        })
        .transpose()
}

fn decision_ids(value: &Value, key: &str) -> Result<Vec<DecisionId>, HostError> {
    string_array(value, key)?
        .into_iter()
        .map(|identity| Ok(DecisionId::from_bytes(parse_identity(&identity)?)))
        .collect()
}

fn source_ids(value: &Value, key: &str) -> Result<Vec<SourceId>, HostError> {
    string_array(value, key)?
        .into_iter()
        .map(|source| parse_source(&source))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn question_candidate_draft(
    args: &Value,
    project_id: ProjectId,
    host_session: &str,
    source_basis: Vec<SourceId>,
    source_operation: String,
    affected_scope: Vec<String>,
    materiality_rationale: String,
    research_state: QuestionResearchState,
    research_state_basis: &str,
) -> Result<CandidateDraft, HostError> {
    let now = SystemClock
        .now()
        .map_err(|error| HostError::new(error.to_string()))?;
    let alternatives = candidate_alternatives(args)?;
    let recommendation_key = required_str(args, "recommendation_key")?.to_owned();
    if !alternatives
        .iter()
        .any(|alternative| alternative.key == recommendation_key)
    {
        return Err(HostError::with_details(
            "recommendation_key must name one submitted alternative",
            json!({"field_path":"arguments.recommendation_key","invalid_value":recommendation_key,
                "allowed_values":alternatives.iter().map(|alternative| &alternative.key).collect::<Vec<_>>()}),
        ));
    }
    let established_facts = string_array(args, "established_facts")?
        .into_iter()
        .map(|statement| QuestionEstablishedFact {
            statement,
            source_basis: source_basis.clone(),
            capability: None,
            freshness: QuestionEvidenceFreshness::Current,
        })
        .collect();
    Ok(CandidateDraft {
        project_id,
        kind: CandidateKind::QuestionCandidate,
        collection_mode: CandidateCollectionMode::Automatic,
        origin: CandidateOrigin {
            actor: Principal {
                kind: PrincipalKind::Agent,
                identity: "codex".into(),
            },
            subsystem: "inquiry".into(),
            session: Some(host_session.to_owned()),
            provenance_summary: "explicit Codex Question Candidate submission".into(),
        },
        collection_scope: CandidateCollectionScope {
            project_id,
            session: Some(host_session.to_owned()),
            source_operation: Some(source_operation),
            candidate_kind: CandidateKind::QuestionCandidate,
        },
        observation_basis: CandidateObservationBasis {
            source_basis: source_basis.clone(),
            repository_snapshot: args
                .get("repository_snapshot")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned),
            analysis_snapshot: None,
            execution: None,
            host_turn: None,
            other: Some(format!(
                "explicit agent Candidate operation; research state basis: {research_state_basis}"
            )),
        },
        observed_at: now,
        retention: CandidateRetention {
            retained_until: None,
            basis: required_str(args, "retention_basis")?.to_owned(),
        },
        content: CandidateContent {
            bounded_summary: required_str(args, "bounded_summary")?.to_owned(),
            question: Some(QuestionCandidate {
                prompt_basis: required_str(args, "prompt")?.to_owned(),
                known_facts: established_facts,
                assumptions: string_array(args, "assumptions")?,
                uncertainty: string_array(args, "uncertainty")?,
                affected_scope,
                possible_prerequisites: Vec::new(),
                source_basis: source_basis.clone(),
                repository_basis: Vec::new(),
                freshness: CandidateFreshness::Current,
                duplicate_assessment: DuplicateAssessment::NoDuplicate {
                    basis: required_str(args, "duplicate_basis")?.to_owned(),
                },
                materiality: MaterialityAssessment {
                    status: MaterialityStatus::Material,
                    rationale: Some(materiality_rationale),
                    source_basis: source_basis.clone(),
                    assessed_by: Some(Principal {
                        kind: PrincipalKind::Agent,
                        identity: "codex".into(),
                    }),
                    assessed_at: Some(now),
                },
                presentation_order: Some(required_u64(args, "presentation_order")?),
                why_it_matters_now: required_str(args, "why_now")?.to_owned(),
                alternatives,
                recommendation: AgentRecommendation {
                    alternative_key: Some(recommendation_key),
                    rationale: required_str(args, "recommendation_rationale")?.to_owned(),
                    source_basis,
                },
                trade_offs: string_array(args, "trade_offs")?,
                known_limits: string_array(args, "known_limits")?,
                what_the_answer_unlocks: string_array(args, "what_unlocks")?,
                allowed_non_choice_dispositions: NonUserQuestionOutcome::ALL.to_vec(),
                research_state,
            }),
            engineering_choice_discovery: None,
            materiality_review: None,
            learning_deliberation: None,
        },
    })
}

fn candidate_alternatives(value: &Value) -> Result<Vec<QuestionAlternative>, HostError> {
    value
        .get("alternatives")
        .and_then(Value::as_array)
        .ok_or_else(|| HostError::new("alternatives are required"))?
        .iter()
        .map(|alternative| {
            Ok(QuestionAlternative {
                key: required_str(alternative, "key")?.to_owned(),
                label: required_str(alternative, "label")?.to_owned(),
                consequence: required_str(alternative, "consequence")?.to_owned(),
            })
        })
        .collect()
}

fn parse_context_item(value: &str) -> Result<ContextItemId, HostError> {
    Ok(ContextItemId::from_bytes(parse_identity(value)?))
}

fn parse_analysis_snapshot(value: &str) -> Result<AnalysisSnapshotId, HostError> {
    AnalysisSnapshotId::from_hex(value).map_err(HostError::new)
}

fn materiality_judgments(
    value: &Value,
    discovery: &volicord_inquiry::EngineeringChoiceDiscovery,
    canonical: &volicord_context::CanonicalReadBasis,
) -> Result<Vec<MaterialityDimension>, HostError> {
    let judgments = value
        .get("judgments")
        .and_then(Value::as_array)
        .ok_or_else(|| HostError::new("judgments are required"))?;
    let allowed_choice_ids = discovery
        .choices
        .iter()
        .map(|choice| choice.choice_id.clone())
        .collect::<Vec<_>>();
    let mut indexed = BTreeMap::new();
    for (index, judgment) in judgments.iter().enumerate() {
        let choice_id = required_str(judgment, "choice_id")?;
        if !allowed_choice_ids
            .iter()
            .any(|allowed| allowed == choice_id)
        {
            return Err(materiality_contract_error(
                format!("arguments.judgments[{index}].choice_id"),
                Some(choice_id),
                "judgment references a choice outside the bound Engineering Choice Discovery",
                &allowed_choice_ids,
                discovery,
            ));
        }
        if indexed.insert(choice_id.to_owned(), judgment).is_some() {
            return Err(materiality_contract_error(
                format!("arguments.judgments[{index}].choice_id"),
                Some(choice_id),
                "each discovered choice requires exactly one judgment",
                &allowed_choice_ids,
                discovery,
            ));
        }
    }
    let missing = allowed_choice_ids
        .iter()
        .filter(|choice_id| !indexed.contains_key(*choice_id))
        .cloned()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Err(HostError::with_details(
            "Materiality Review omitted discovery-owned choices",
            json!({
                "diagnostic":"materiality_contract_validation",
                "field_path":"arguments.judgments",
                "missing_choice_ids":missing,
                "allowed_choice_ids":allowed_choice_ids,
                "bound_identities":{
                    "goal_context_id":discovery.goal_context_id.to_string(),
                    "baseline_analysis_snapshot_id":discovery.baseline_analysis_snapshot_id.to_string(),
                },
                "next_supported_action":{"tool":"materiality_review","action":"draft"},
            }),
        ));
    }

    discovery
        .choices
        .iter()
        .map(|choice| {
            let judgment = indexed
                .get(&choice.choice_id)
                .copied()
                .ok_or_else(|| HostError::new("materiality judgment indexing failed"))?;
            materiality_dimension_from_judgment(judgment, choice, discovery, canonical)
        })
        .collect()
}

fn materiality_dimension_from_judgment(
    value: &Value,
    choice: &EngineeringChoice,
    discovery: &volicord_inquiry::EngineeringChoiceDiscovery,
    canonical: &volicord_context::CanonicalReadBasis,
) -> Result<MaterialityDimension, HostError> {
    let mut source_basis = choice.source_basis.clone();
    source_basis.extend(source_ids(value, "additional_source_ids")?);
    let mut contract_basis = string_array(value, "contract_basis")?;
    let mut decision_basis = decision_ids(value, "decision_ids")?;
    let mut research_basis = string_array(value, "research_basis")?;
    research_basis.extend(string_array(value, "evidence_completion_basis")?);
    let mut explicit_delegation = None;
    let disposition = match required_str(value, "disposition")? {
        "repository_or_environment_fact" => MaterialityDisposition::RepositoryOrEnvironmentFact,
        "settled_authority" => MaterialityDisposition::SettledAuthority,
        "agent_owned_implementation_choice" => {
            MaterialityDisposition::AgentOwnedImplementationChoice
        }
        "delegated_implementation_choice" => {
            if let Some(statement) = optional_string(value, "delegation_statement")? {
                let (goal, user_turn_source_id) = exact_current_goal_user_source(
                    canonical,
                    discovery.goal_context_id,
                    discovery,
                )?;
                source_basis.push(user_turn_source_id);
                explicit_delegation = Some(volicord_inquiry::ExplicitDelegationEvidence {
                    goal_context_id: goal.id,
                    user_turn_source_id,
                    verbatim_statement: statement,
                    dimension_id: choice.choice_id.clone(),
                    discovered_choice_ids: vec![choice.choice_id.clone()],
                    affected_scope: string_array(value, "delegated_scope")?,
                    material_consequences: choice.technical_consequences.clone(),
                    effect_categories: choice.effect_categories.clone(),
                    semantic_rationale: required_str(value, "authority_counterfactual")?.to_owned(),
                });
            }
            MaterialityDisposition::DelegatedImplementationChoice
        }
        "exploratory_uncertainty" => MaterialityDisposition::ExploratoryUncertainty {
            disposition: match required_str(value, "exploratory_disposition")? {
                "research_required" => ExploratoryDisposition::ResearchRequired,
                "prototype_required" => ExploratoryDisposition::PrototypeRequired,
                "deferred_with_revisit" => ExploratoryDisposition::DeferredWithRevisit,
                "resolved_by_research" => ExploratoryDisposition::ResolvedByResearch,
                _ => return Err(HostError::new("unknown exploratory disposition")),
            },
        },
        "unresolved_user_owned_outcome" => {
            let resolution_decision_id = value
                .get("resolution_decision_id")
                .and_then(Value::as_str)
                .map(|identity| parse_identity(identity).map(DecisionId::from_bytes))
                .transpose()?;
            if let Some(decision_id) = resolution_decision_id {
                decision_basis.push(decision_id);
            }
            MaterialityDisposition::UnresolvedUserOwnedOutcome {
                resolution_decision_id,
            }
        }
        _ => return Err(HostError::new("unknown Materiality Review disposition")),
    };
    let exact_authority = if matches!(
        disposition,
        MaterialityDisposition::RepositoryOrEnvironmentFact
            | MaterialityDisposition::SettledAuthority
    ) {
        Some(ExactAuthoritySufficiency {
            source_evidence: authority_source_evidence(value)?,
            covered_outcome: required_str(value, "authority_coverage")?.to_owned(),
            unique_outcome_rationale: required_str(value, "unique_outcome_rationale")?.to_owned(),
        })
    } else {
        None
    };
    let mut kinds = match &disposition {
        MaterialityDisposition::RepositoryOrEnvironmentFact => {
            vec![WorkAuthorityBasisKind::RepositoryOrEnvironmentFact]
        }
        MaterialityDisposition::SettledAuthority => {
            let mut kinds = Vec::new();
            if !contract_basis.is_empty() {
                kinds.push(WorkAuthorityBasisKind::AcceptedContract);
            }
            if !decision_basis.is_empty() {
                kinds.push(WorkAuthorityBasisKind::ApplicableDecision);
            }
            if exact_authority.as_ref().is_some_and(|authority| {
                authority.source_evidence.iter().any(|evidence| {
                    matches!(
                        evidence.role,
                        volicord_inquiry::AuthoritySourceRole::CurrentGoalUserSpecification { .. }
                    )
                })
            }) {
                kinds.push(WorkAuthorityBasisKind::CurrentGoalUserSpecification);
            }
            kinds
        }
        MaterialityDisposition::AgentOwnedImplementationChoice => {
            vec![WorkAuthorityBasisKind::ImplementationPreference]
        }
        MaterialityDisposition::DelegatedImplementationChoice => {
            vec![WorkAuthorityBasisKind::ExplicitDelegation]
        }
        MaterialityDisposition::ExploratoryUncertainty { disposition } => vec![match disposition {
            ExploratoryDisposition::ResearchRequired
            | ExploratoryDisposition::ResolvedByResearch => {
                WorkAuthorityBasisKind::ResearchEvidence
            }
            ExploratoryDisposition::PrototypeRequired => WorkAuthorityBasisKind::PrototypeEvidence,
            ExploratoryDisposition::DeferredWithRevisit => {
                WorkAuthorityBasisKind::DeferOrRevisitBasis
            }
        }],
        MaterialityDisposition::UnresolvedUserOwnedOutcome {
            resolution_decision_id,
        } => {
            if resolution_decision_id.is_some() {
                vec![WorkAuthorityBasisKind::ApplicableDecision]
            } else {
                vec![WorkAuthorityBasisKind::NoSettlingAuthority]
            }
        }
    };
    if value.get("evidence_completion_basis").is_some() {
        let completion_kind = match choice.evidence_state {
            EngineeringChoiceEvidenceState::Sufficient => {
                return Err(HostError::new(
                    "evidence_completion_basis is only valid for a discovery-owned research/prototype requirement",
                ));
            }
            EngineeringChoiceEvidenceState::ResearchRequired => {
                WorkAuthorityBasisKind::ResearchEvidence
            }
            EngineeringChoiceEvidenceState::PrototypeRequired => {
                WorkAuthorityBasisKind::PrototypeEvidence
            }
        };
        if !kinds.contains(&completion_kind) {
            kinds.push(completion_kind);
        }
    }
    if matches!(
        disposition,
        MaterialityDisposition::UnresolvedUserOwnedOutcome {
            resolution_decision_id: None
        }
    ) {
        contract_basis.clear();
        // Completing investigation does not settle the remaining user policy.
        // Preserve validated evidence_completion_basis so readiness can reach
        // the Question lifecycle while NoSettlingAuthority still blocks work.
    }
    source_basis.sort_unstable();
    source_basis.dedup();
    let contains_user_owned_outcome = value
        .get("contains_user_owned_outcome")
        .and_then(Value::as_bool)
        .ok_or_else(|| HostError::new("contains_user_owned_outcome must be boolean"))?;
    let mut ownership_source_basis = source_ids(value, "ownership_source_ids")?;
    ownership_source_basis.sort_unstable();
    ownership_source_basis.dedup();
    let alternative_accounting = discovered_alternative_accounting(value)?;
    source_basis.extend(
        alternative_accounting
            .iter()
            .flat_map(|account| account.source_basis.iter().copied()),
    );
    source_basis.sort_unstable();
    source_basis.dedup();
    let learning_authority = value
        .get("learning_authority")
        .ok_or_else(|| HostError::new("learning_authority is required"))?;
    let learning_authority = match required_str(learning_authority, "state")? {
        "inactive" => volicord_inquiry::LearningAuthorityAssessment::Inactive,
        "assessed" => volicord_inquiry::LearningAuthorityAssessment::Assessed {
            independent_user_authority: learning_authority["independent_user_authority"]
                .as_bool()
                .ok_or_else(|| HostError::new("independent_user_authority must be boolean"))?,
            choice_ids: vec![choice.choice_id.clone()],
            material_outcomes: string_array(value, "materially_varying_outcomes")?,
            rationale: required_str(learning_authority, "rationale")?.into(),
            source_basis: source_ids(learning_authority, "source_ids")?,
        },
        _ => return Err(HostError::new("invalid learning authority state")),
    };
    Ok(MaterialityDimension {
        learning_authority,
        dimension_id: choice.choice_id.clone(),
        discovered_choice_ids: vec![choice.choice_id.clone()],
        summary: choice.summary.clone(),
        affected_scope: choice.affected_scope.clone(),
        material_consequences: choice.technical_consequences.clone(),
        observable_signals: material_outcome_signals(&choice.effect_categories),
        ownership: MaterialOutcomeOwnershipAssessment {
            materially_varying_outcomes: string_array(value, "materially_varying_outcomes")?,
            contains_user_owned_outcome,
            user_owned_outcomes: string_array(value, "user_owned_outcomes")?,
            rationale: required_str(value, "ownership_rationale")?.to_owned(),
            bounded_implementation_discretion_rationale: optional_string(
                value,
                "bounded_implementation_discretion_rationale",
            )?,
            discretion_counterfactuals: value
                .get("discretion_counterfactuals")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|proof| {
                    Ok(volicord_inquiry::ImplementationDiscretionCounterfactual {
                        choice_id: required_str(proof, "choice_id")?.into(),
                        alternative_id: required_str(proof, "alternative_id")?.into(),
                        externally_observable: proof["externally_observable"]
                            .as_bool()
                            .ok_or_else(|| {
                                HostError::new("externally_observable must be boolean")
                            })?,
                        observation_rationale: required_str(proof, "observation_rationale")?.into(),
                        source_id: SourceId::from_bytes(parse_identity(required_str(
                            proof,
                            "source_id",
                        )?)?),
                        source_supported_boundary: required_str(
                            proof,
                            "source_supported_boundary",
                        )?
                        .into(),
                    })
                })
                .collect::<Result<Vec<_>, HostError>>()?,
            source_basis: ownership_source_basis,
        },
        alternative_accounting,
        disposition,
        basis: WorkAuthorityBasis {
            kinds,
            summary: required_str(value, "basis_summary")?.to_owned(),
            authority_counterfactual: required_str(value, "authority_counterfactual")?.to_owned(),
            exact_authority,
            source_basis,
            contract_basis,
            decision_basis,
            research_basis,
            explicit_delegation,
        },
        learning_value: learning_value_assessment(value)?,
    })
}

fn authority_source_evidence(
    value: &Value,
) -> Result<Vec<volicord_inquiry::AuthoritySourceEvidence>, HostError> {
    value["authority_source_evidence"]
        .as_array()
        .ok_or_else(|| {
            HostError::new(
                "authority_source_evidence must classify the sources used to claim exact authority",
            )
        })?
        .iter()
        .map(|evidence| {
            let mut role = evidence["role"].clone();
            if let Some(id) = role.get("decision_id").and_then(Value::as_str) {
                role["decision_id"] = json!(parse_identity(id)?);
            }
            Ok(volicord_inquiry::AuthoritySourceEvidence {
                source_id: SourceId::from_bytes(parse_identity(required_str(
                    evidence,
                    "source_id",
                )?)?),
                role: serde_json::from_value(role).map_err(|e| HostError::new(e.to_string()))?,
                rationale: required_str(evidence, "rationale")?.into(),
            })
        })
        .collect()
}

fn authority_source_evidence_json(evidence: &volicord_inquiry::AuthoritySourceEvidence) -> Value {
    let mut role = json!(evidence.role);
    if let volicord_inquiry::AuthoritySourceRole::ApplicableDecision { decision_id } = evidence.role
    {
        role["decision_id"] = json!(decision_id.to_string());
    }
    json!({"source_id":evidence.source_id.to_string(), "role":role, "rationale":evidence.rationale})
}

fn discovered_alternative_accounting(
    value: &Value,
) -> Result<Vec<DiscoveredAlternativeAccounting>, HostError> {
    value
        .get("alternative_accounting")
        .and_then(Value::as_array)
        .ok_or_else(|| HostError::new("alternative_accounting must be an array"))?
        .iter()
        .map(|account| {
            let resolution = match required_str(account, "status")? {
                "selected" => DiscoveredAlternativeResolution::Selected,
                "unresolved" => DiscoveredAlternativeResolution::Unresolved,
                "eliminated_by_repository_or_environment_fact" => {
                    DiscoveredAlternativeResolution::EliminatedByRepositoryOrEnvironmentFact
                }
                "eliminated_by_accepted_contract" => {
                    DiscoveredAlternativeResolution::EliminatedByAcceptedContract {
                        contract_reference: required_str(account, "contract_reference")?.to_owned(),
                    }
                }
                "eliminated_by_applicable_decision" => {
                    DiscoveredAlternativeResolution::EliminatedByApplicableDecision {
                        decision_id: DecisionId::from_bytes(parse_identity(required_str(
                            account,
                            "decision_id",
                        )?)?),
                    }
                }
                "eliminated_by_current_goal_user_specification" => {
                    DiscoveredAlternativeResolution::EliminatedByCurrentGoalUserSpecification
                }
                _ => return Err(HostError::new("unknown alternative-accounting status")),
            };
            Ok(DiscoveredAlternativeAccounting {
                choice_id: required_str(account, "choice_id")?.to_owned(),
                alternative_id: required_str(account, "alternative_id")?.to_owned(),
                resolution,
                rationale: required_str(account, "rationale")?.to_owned(),
                source_basis: source_ids(account, "source_ids")?,
            })
        })
        .collect()
}

fn exact_current_goal_user_source<'a>(
    canonical: &'a volicord_context::CanonicalReadBasis,
    goal_context_id: ContextItemId,
    discovery: &volicord_inquiry::EngineeringChoiceDiscovery,
) -> Result<(&'a volicord_context::ContextItem, SourceId), HostError> {
    let goal = canonical
        .context_items
        .iter()
        .find(|goal| goal.id == goal_context_id)
        .ok_or_else(|| HostError::new("bound current Goal Context is unavailable"))?;
    let sources = goal
        .source_basis
        .iter()
        .copied()
        .filter(|id| {
            current_user_turn(canonical, *id).is_some_and(|turn| turn.contains(&goal.statement))
        })
        .collect::<Vec<_>>();
    if sources.len() != 1 {
        return Err(HostError::with_details(
            "current-task delegation needs one exact current-host Goal Source",
            json!({
                "diagnostic":"materiality_contract_validation",
                "field_path":"arguments.judgments[].delegation_statement",
                "missing_prerequisite":"one exact current-host user-turn Source for the bound Goal",
                "bound_identities":{
                    "goal_context_id":goal_context_id.to_string(),
                    "baseline_analysis_snapshot_id":discovery.baseline_analysis_snapshot_id.to_string(),
                },
                "next_supported_action":{"tool":"materiality_review","action":"draft"},
            }),
        ));
    }
    Ok((goal, sources[0]))
}

fn current_user_turn(
    canonical: &volicord_context::CanonicalReadBasis,
    id: SourceId,
) -> Option<&str> {
    let basis = canonical.sources.iter().find(|basis| {
        basis.source.id == id
            && basis.freshness == volicord_context::SourceFreshness::Current
            && basis.source.project_id == canonical.project.id
            && basis.source.actor.kind == PrincipalKind::User
    })?;
    match &basis.source.payload {
        volicord_context::SourcePayload::CurrentHostUserTurn { turn, .. } => Some(turn),
        _ => None,
    }
}

fn material_outcome_signals(
    categories: &[EngineeringEffectCategory],
) -> Vec<MaterialOutcomeSignal> {
    let mut signals = categories
        .iter()
        .map(|category| match category {
            EngineeringEffectCategory::PublicApiShapeOrSemantics => {
                MaterialOutcomeSignal::PublicApiSemantics
            }
            EngineeringEffectCategory::FailureOrErrorSemantics => {
                MaterialOutcomeSignal::ObservableFailurePolicy
            }
            EngineeringEffectCategory::PrivacyOrDisclosure => {
                MaterialOutcomeSignal::PrivacyOrExternalDisclosure
            }
            EngineeringEffectCategory::Security => MaterialOutcomeSignal::SecurityPosture,
            EngineeringEffectCategory::UserVisibleBehaviorOrDefault => {
                MaterialOutcomeSignal::UserVisibleDefault
            }
            EngineeringEffectCategory::MaintenanceOrSupport => {
                MaterialOutcomeSignal::MaintenanceOrSupportPolicy
            }
            EngineeringEffectCategory::Compatibility
            | EngineeringEffectCategory::PersistenceOrLifetime
            | EngineeringEffectCategory::PerformanceOrResourceBehavior
            | EngineeringEffectCategory::ConcurrencyOrOperability
            | EngineeringEffectCategory::ImplementationInternal => {
                MaterialOutcomeSignal::OtherMaterialOutcome
            }
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    if signals.is_empty() {
        signals.push(MaterialOutcomeSignal::OtherMaterialOutcome);
    }
    signals
}

fn materiality_contract_error(
    field_path: String,
    invalid_value: Option<&str>,
    problem: &str,
    allowed_choice_ids: &[String],
    discovery: &volicord_inquiry::EngineeringChoiceDiscovery,
) -> HostError {
    HostError::with_details(
        problem,
        json!({
            "diagnostic":"materiality_contract_validation",
            "field_path":field_path,
            "invalid_value":invalid_value,
            "allowed_values":allowed_choice_ids,
            "bound_identities":{
                "goal_context_id":discovery.goal_context_id.to_string(),
                "baseline_analysis_snapshot_id":discovery.baseline_analysis_snapshot_id.to_string(),
            },
            "next_supported_action":{"tool":"materiality_review","action":"draft"},
        }),
    )
}

fn materiality_authoring_error(
    error: volicord_operations::Error,
    args: &Value,
    discovery_id: CandidateId,
) -> HostError {
    let location = error
        .inquiry_cause()
        .and_then(|cause| cause.authoring_location())
        .cloned();
    let mut host_error = operation_error(error);
    if let (Some(location), Some(details)) = (location, host_error.details.as_mut()) {
        let field = &location.field_path;
        let index = location.choice_id.as_ref().and_then(|choice_id| {
            args["judgments"]
                .as_array()?
                .iter()
                .position(|judgment| judgment["choice_id"].as_str() == Some(choice_id))
        });
        details["field_path"] = json!(index.map_or_else(
            || format!("arguments.{field}"),
            |index| format!("arguments.judgments[{index}].{field}"),
        ));
        details["next_supported_action"] = json!({"tool":"materiality_review","action":"draft",
            "project_id":args["project_id"],"engineering_choice_discovery_candidate_id":discovery_id.to_string()});
    }
    host_error
}

fn engineering_choices(value: &Value) -> Result<Vec<EngineeringChoice>, HostError> {
    value
        .get("choices")
        .and_then(Value::as_array)
        .ok_or_else(|| HostError::new("choices must be an array"))?
        .iter()
        .map(|choice| {
            let relationship = choice
                .get("relationship")
                .ok_or_else(|| HostError::new("choice relationship is required"))?;
            let relationship = match required_str(relationship, "state")? {
                "independent" => EngineeringChoiceRelationship::Independent,
                "coupled" => EngineeringChoiceRelationship::Coupled {
                    choice_ids: string_array(relationship, "choice_ids")?,
                    rationale: required_str(relationship, "rationale")?.to_owned(),
                },
                _ => return Err(HostError::new("unknown engineering choice relationship")),
            };
            let alternatives = choice
                .get("alternatives")
                .and_then(Value::as_array)
                .ok_or_else(|| HostError::new("choice alternatives must be an array"))?
                .iter()
                .map(|alternative| {
                    Ok(EngineeringAlternative {
                        material_decomposition: parse_material_decomposition(
                            alternative.get("material_decomposition").ok_or_else(|| {
                                HostError::new("alternative material_decomposition is required")
                            })?,
                        )?,
                        alternative_id: required_str(alternative, "alternative_id")?.to_owned(),
                        summary: required_str(alternative, "summary")?.to_owned(),
                        technical_consequences: string_array(
                            alternative,
                            "technical_consequences",
                        )?,
                    })
                })
                .collect::<Result<Vec<_>, HostError>>()?;
            Ok(EngineeringChoice {
                choice_id: required_str(choice, "choice_id")?.to_owned(),
                summary: required_str(choice, "summary")?.to_owned(),
                affected_scope: string_array(choice, "affected_scope")?,
                alternatives,
                technical_consequences: string_array(choice, "technical_consequences")?,
                source_basis: source_ids(choice, "source_ids")?,
                effect_categories: required_strings(choice, "effect_categories")?
                    .into_iter()
                    .map(|category| engineering_effect_category(&category))
                    .collect::<Result<Vec<_>, _>>()?,
                relationship,
                evidence_state: engineering_evidence_state(required_str(
                    choice,
                    "evidence_state",
                )?)?,
            })
        })
        .collect()
}

fn material_boundary_review(value: &Value) -> Result<Vec<MaterialBoundaryReview>, HostError> {
    value
        .get("material_boundary_review")
        .and_then(Value::as_array)
        .ok_or_else(|| HostError::new("material_boundary_review must be an array"))?
        .iter()
        .map(|review| {
            let conclusion = review
                .get("conclusion")
                .ok_or_else(|| HostError::new("material-boundary conclusion is required"))?;
            let conclusion = match required_str(conclusion, "state")? {
                "represented_by_choices" => MaterialBoundaryConclusion::RepresentedByChoices {
                    choice_ids: string_array(conclusion, "choice_ids")?,
                },
                "no_independent_fork" => MaterialBoundaryConclusion::NoIndependentFork {
                    basis: serde_json::from_value(
                        conclusion.get("basis").cloned().unwrap_or(Value::Null),
                    )
                    .map_err(|error| {
                        HostError::new(format!("invalid no-independent-fork basis: {error}"))
                    })?,
                    rationale: required_str(conclusion, "rationale")?.to_owned(),
                },
                _ => return Err(HostError::new("unknown material-boundary conclusion")),
            };
            Ok(MaterialBoundaryReview {
                reviewed_outcomes: string_array(review, "reviewed_outcomes")?,
                effect_category: engineering_effect_category(required_str(
                    review,
                    "effect_category",
                )?)?,
                conclusion,
                source_basis: source_ids(review, "source_ids")?,
            })
        })
        .collect()
}

fn engineering_effect_category(value: &str) -> Result<EngineeringEffectCategory, HostError> {
    match value {
        "public_api_shape_or_semantics" => Ok(EngineeringEffectCategory::PublicApiShapeOrSemantics),
        "compatibility" => Ok(EngineeringEffectCategory::Compatibility),
        "failure_or_error_semantics" => Ok(EngineeringEffectCategory::FailureOrErrorSemantics),
        "persistence_or_lifetime" => Ok(EngineeringEffectCategory::PersistenceOrLifetime),
        "privacy_or_disclosure" => Ok(EngineeringEffectCategory::PrivacyOrDisclosure),
        "security" => Ok(EngineeringEffectCategory::Security),
        "user_visible_behavior_or_default" => {
            Ok(EngineeringEffectCategory::UserVisibleBehaviorOrDefault)
        }
        "performance_or_resource_behavior" => {
            Ok(EngineeringEffectCategory::PerformanceOrResourceBehavior)
        }
        "concurrency_or_operability" => Ok(EngineeringEffectCategory::ConcurrencyOrOperability),
        "maintenance_or_support" => Ok(EngineeringEffectCategory::MaintenanceOrSupport),
        "implementation_internal" => Ok(EngineeringEffectCategory::ImplementationInternal),
        _ => Err(HostError::new("unknown engineering effect category")),
    }
}

fn engineering_evidence_state(value: &str) -> Result<EngineeringChoiceEvidenceState, HostError> {
    match value {
        "sufficient" => Ok(EngineeringChoiceEvidenceState::Sufficient),
        "research_required" => Ok(EngineeringChoiceEvidenceState::ResearchRequired),
        "prototype_required" => Ok(EngineeringChoiceEvidenceState::PrototypeRequired),
        _ => Err(HostError::new("unknown engineering choice evidence state")),
    }
}

fn learning_participation(value: &Value) -> Result<LearningParticipation, HostError> {
    let participation = value
        .get("learning_participation")
        .ok_or_else(|| HostError::new("learning_participation is required"))?;
    match required_str(participation, "state")? {
        "inactive" => Ok(LearningParticipation::Inactive),
        "active" => Ok(LearningParticipation::Active {
            user_turn_source_id: parse_source(required_str(participation, "user_turn_source_id")?)?,
            verbatim_statement: required_str(participation, "verbatim_statement")?.to_owned(),
        }),
        _ => Err(HostError::new("unknown learning participation state")),
    }
}

fn behavioral_context_basis(value: &Value) -> Result<BehavioralContextBasis, HostError> {
    let basis = value
        .get("behavioral_context_basis")
        .ok_or_else(|| HostError::new("behavioral_context_basis is required"))?;
    Ok(BehavioralContextBasis {
        context_item_ids: required_strings(basis, "context_item_ids")?
            .into_iter()
            .map(|identity| parse_context_item(&identity))
            .collect::<Result<Vec<_>, _>>()?,
        completeness_rationale: required_str(basis, "completeness_rationale")?.to_owned(),
    })
}

fn coupled_artifact_review(value: &Value) -> Result<CoupledArtifactReview, HostError> {
    let review = value
        .get("coupled_artifact_review")
        .ok_or_else(|| HostError::new("coupled_artifact_review is required"))?;
    let assessments = review
        .get("assessments")
        .and_then(Value::as_array)
        .ok_or_else(|| HostError::new("coupled-artifact assessments are required"))?
        .iter()
        .map(|assessment| {
            let category = match required_str(assessment, "category")? {
                "implementation" => CoupledArtifactCategory::Implementation,
                "focused_tests" => CoupledArtifactCategory::FocusedTests,
                "public_or_internal_documentation" => {
                    CoupledArtifactCategory::PublicOrInternalDocumentation
                }
                "changelog_or_release_notes" => CoupledArtifactCategory::ChangelogOrReleaseNotes,
                "schema_snapshot_or_generated_artifact" => {
                    CoupledArtifactCategory::SchemaSnapshotOrGeneratedArtifact
                }
                "other_repository_owned_artifact" => {
                    CoupledArtifactCategory::OtherRepositoryOwnedArtifact
                }
                _ => return Err(HostError::new("unknown coupled-artifact category")),
            };
            let disposition = assessment
                .get("disposition")
                .ok_or_else(|| HostError::new("coupled-artifact disposition is required"))?;
            let disposition = match required_str(disposition, "state")? {
                "included" => CoupledArtifactDisposition::Included {
                    repository_paths: required_strings(disposition, "repository_paths")?,
                },
                "no_coupled_artifact" => CoupledArtifactDisposition::NoCoupledArtifact,
                _ => return Err(HostError::new("unknown coupled-artifact disposition")),
            };
            Ok(CoupledArtifactAssessment {
                category,
                disposition,
                basis_summary: required_str(assessment, "basis_summary")?.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, HostError>>()?;
    Ok(CoupledArtifactReview {
        assessments,
        materiality_closure: serde_json::from_value(
            review
                .get("materiality_closure")
                .cloned()
                .unwrap_or(Value::Null),
        )
        .map_err(|error| {
            HostError::new(format!("invalid pre-write materiality closure: {error}"))
        })?,
    })
}

fn coupled_artifact_review_json(review: &CoupledArtifactReview) -> Value {
    json!({
        "assessments":review.assessments.iter().map(|assessment| json!({
            "category":coupled_artifact_category_name(assessment.category),
            "disposition":match &assessment.disposition {
                CoupledArtifactDisposition::Included { repository_paths } => json!({
                    "state":"included",
                    "repository_paths":repository_paths,
                }),
                CoupledArtifactDisposition::NoCoupledArtifact => json!({
                    "state":"no_coupled_artifact",
                }),
            },
            "basis_summary":assessment.basis_summary,
        })).collect::<Vec<_>>(),
        "materiality_closure":review.materiality_closure,
    })
}

fn coupled_artifact_category_name(category: CoupledArtifactCategory) -> &'static str {
    match category {
        CoupledArtifactCategory::Implementation => "implementation",
        CoupledArtifactCategory::FocusedTests => "focused_tests",
        CoupledArtifactCategory::PublicOrInternalDocumentation => {
            "public_or_internal_documentation"
        }
        CoupledArtifactCategory::ChangelogOrReleaseNotes => "changelog_or_release_notes",
        CoupledArtifactCategory::SchemaSnapshotOrGeneratedArtifact => {
            "schema_snapshot_or_generated_artifact"
        }
        CoupledArtifactCategory::OtherRepositoryOwnedArtifact => "other_repository_owned_artifact",
    }
}

fn learning_selections(
    value: &Value,
    key: &str,
) -> Result<Vec<LearningAlternativeSelection>, HostError> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| HostError::new(format!("{key} must be an array")))?
        .iter()
        .map(|selection| {
            Ok(LearningAlternativeSelection {
                choice_id: required_str(selection, "choice_id")?.to_owned(),
                alternative_id: required_str(selection, "alternative_id")?.to_owned(),
            })
        })
        .collect()
}

fn learning_value_assessment(value: &Value) -> Result<LearningValueAssessment, HostError> {
    let assessment = value
        .get("learning_value")
        .ok_or_else(|| HostError::new("dimension learning_value is required"))?;
    match required_str(assessment, "state")? {
        "routine" => Ok(LearningValueAssessment::Routine {
            rationale: required_str(assessment, "rationale")?.to_owned(),
        }),
        "deliberation_worthy" => Ok(LearningValueAssessment::DeliberationWorthy {
            rationale: required_str(assessment, "rationale")?.to_owned(),
            consequence_significance: string_array(assessment, "consequence_significance")?,
            transferable_principles: string_array(assessment, "transferable_principles")?,
            non_obvious_trade_offs: string_array(assessment, "non_obvious_trade_offs")?,
            interruption_counterfactual: required_str(assessment, "interruption_counterfactual")?
                .to_owned(),
            participation_scope_alignment: required_str(
                assessment,
                "participation_scope_alignment",
            )?
            .to_owned(),
        }),
        _ => Err(HostError::new("unknown learning-value assessment")),
    }
}

fn learning_value_revision_bases(
    value: &Value,
) -> Result<Vec<LearningValueRevisionRequest>, HostError> {
    value
        .get("learning_value_revision_bases")
        .and_then(Value::as_array)
        .map_or_else(
            || Ok(Vec::new()),
            |items| {
                items
                    .iter()
                    .map(|item| {
                        let dimension_id = required_str(item, "dimension_id")?.to_owned();
                        let basis = match required_str(item, "kind")? {
                            kind @ ("research_evidence" | "prototype_evidence") => {
                                let value = (
                                    source_ids(item, "source_ids")?,
                                    string_array(item, "evidence_basis")?,
                                    required_str(item, "rationale")?.to_owned(),
                                );
                                if kind == "research_evidence" {
                                    LearningValueRevisionBasis::ResearchEvidence {
                                        source_basis: value.0,
                                        evidence_basis: value.1,
                                        rationale: value.2,
                                    }
                                } else {
                                    LearningValueRevisionBasis::PrototypeEvidence {
                                        source_basis: value.0,
                                        evidence_basis: value.1,
                                        rationale: value.2,
                                    }
                                }
                            }
                            "current_user_withdrawal" => {
                                LearningValueRevisionBasis::CurrentUserWithdrawal {
                                    user_turn_source_id: parse_source(required_str(
                                        item,
                                        "user_turn_source_id",
                                    )?)?,
                                    verbatim_statement: required_str(item, "verbatim_statement")?
                                        .to_owned(),
                                    rationale: required_str(item, "rationale")?.to_owned(),
                                }
                            }
                            _ => {
                                return Err(HostError::new(
                                    "unknown learning-value revision basis kind",
                                ))
                            }
                        };
                        Ok(LearningValueRevisionRequest {
                            dimension_id,
                            basis,
                        })
                    })
                    .collect()
            },
        )
}

fn schema_required_fields(schema: &Value) -> Vec<String> {
    schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(ToOwned::to_owned)
        .collect()
}

fn schema_property_names(schema: &Value) -> Vec<String> {
    schema
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|properties| properties.keys().cloned())
        .collect()
}

fn singleton_enum_fields(schema: &Value) -> serde_json::Map<String, Value> {
    schema
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|properties| properties.iter())
        .filter_map(|(name, property)| {
            let values = property.get("enum")?.as_array()?;
            (values.len() == 1).then(|| (name.clone(), values[0].clone()))
        })
        .collect()
}

fn materiality_judgment_contract_json(
    contract: &MaterialityJudgmentContract,
    all_fields: &BTreeSet<String>,
) -> Value {
    let required_fields = schema_required_fields(&contract.schema);
    let allowed_fields = schema_property_names(&contract.schema);
    let fixed_fields = singleton_enum_fields(&contract.schema);
    let caller_must_semantically_provide = required_fields
        .iter()
        .filter(|field| field.as_str() != "choice_id" && !fixed_fields.contains_key(*field))
        .cloned()
        .collect::<Vec<_>>();
    let caller_may_provide = allowed_fields
        .iter()
        .filter(|field| !required_fields.contains(field))
        .cloned()
        .collect::<Vec<_>>();
    let forbidden_fields = all_fields
        .iter()
        .filter(|field| !allowed_fields.contains(field))
        .cloned()
        .collect::<Vec<_>>();
    json!({
        "variant_id":contract.variant_id,
        "required_fields":required_fields,
        "forbidden_fields":forbidden_fields,
        "allowed_fields":allowed_fields,
        "bounded_allowed_values":fixed_fields,
        "caller_must_semantically_provide":caller_must_semantically_provide,
        "caller_may_provide":caller_may_provide,
    })
}

fn authoring_skeleton(schema: &Value, prefilled: Value) -> Value {
    if !prefilled.is_null() {
        return prefilled;
    }
    if schema.get("oneOf").is_some() {
        return Value::Null;
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("object") => {
            let mut result = json!({});
            for field in schema_required_fields(schema) {
                result[&field] = authoring_skeleton(&schema["properties"][&field], Value::Null);
            }
            result
        }
        Some("array") if schema.get("maxItems").and_then(Value::as_u64) == Some(0) => json!([]),
        Some("array") => match schema.get("minItems").and_then(Value::as_u64) {
            Some(count) if count > 0 => Value::Array(
                (0..count)
                    .map(|_| authoring_skeleton(&schema["items"], Value::Null))
                    .collect(),
            ),
            _ => Value::Null,
        },
        Some("string") => schema
            .get("enum")
            .and_then(Value::as_array)
            .filter(|values| values.len() == 1)
            .map(|values| values[0].clone())
            .unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn authoring_variants(schema: &Value) -> Vec<Value> {
    let mut tables = schema_alternatives(schema.clone());
    for (table, variant) in tables
        .iter_mut()
        .zip(schema["oneOf"].as_array().into_iter().flatten())
    {
        table["skeleton"] = authoring_skeleton(variant, Value::Null);
    }
    tables
}

fn engineering_choice_authoring_json(
    basis: &volicord_operations::EngineeringChoiceAuthoringBasis,
) -> Value {
    let schema = engineering_choice_discovery_schema();
    let properties = &schema["properties"];
    let choice_schema = &properties["choices"]["items"];
    let alternative_schema = &choice_schema["properties"]["alternatives"]["items"];
    let boundary_schema = &properties["material_boundary_review"]["items"];
    let interaction_schema = &properties["interaction_review"]["items"];
    let outcome_schema = &interaction_schema["properties"]["outcomes"]["items"];
    let result_schema = &outcome_schema["properties"]["credible_outcomes"]["items"];
    let repository_source = basis.repository_source_id.to_string();
    let mut choice = authoring_skeleton(choice_schema, Value::Null);
    choice["choice_id"] = json!("choice-1");
    choice["source_ids"] = json!([repository_source]);
    choice["alternatives"] = Value::Array(
        (1..=2)
            .map(|index| {
                let mut alternative = authoring_skeleton(alternative_schema, Value::Null);
                alternative["alternative_id"] = json!(format!("alternative-{index}"));
                alternative
            })
            .collect(),
    );
    let categories = boundary_schema["properties"]["effect_category"]["enum"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let axes = interaction_schema["properties"]["axis"]["enum"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let boundary = categories
        .iter()
        .map(|category| {
            let mut item = authoring_skeleton(boundary_schema, Value::Null);
            item["effect_category"] = category.clone();
            item["source_ids"] = json!([repository_source]);
            item
        })
        .collect::<Vec<_>>();
    let interactions = axes
        .iter()
        .map(|axis| {
            let mut item = authoring_skeleton(interaction_schema, Value::Null);
            item["axis"] = axis.clone();
            let mut outcome = authoring_skeleton(outcome_schema, Value::Null);
            let mut result = authoring_skeleton(result_schema, Value::Null);
            result["result_id"] = json!(format!("{}-result-1", axis.as_str().unwrap_or_default()));
            outcome["outcome_id"] =
                json!(format!("{}-outcome-1", axis.as_str().unwrap_or_default()));
            outcome["source_basis"] = json!([repository_source]);
            outcome["credible_outcomes"] = json!([result]);
            item["outcomes"] = json!([outcome]);
            item
        })
        .collect::<Vec<_>>();
    let mut record = authoring_skeleton(&schema, Value::Null);
    record["action"] = json!("record");
    record["project_id"] = json!(basis.project_id.to_string());
    record["goal_context_id"] = json!(basis.goal.id.to_string());
    record["baseline_analysis_snapshot_id"] =
        json!(basis.baseline_analysis_snapshot_id.to_string());
    record["source_operation"] = json!("engineering_choice_discovery");
    record["choices"] = json!([choice]);
    record["material_boundary_review"] = json!(boundary);
    record["interaction_review"] = json!(interactions);
    let mut decompositions =
        authoring_variants(&alternative_schema["properties"]["material_decomposition"]);
    for variant in &mut decompositions {
        if variant["skeleton"]["residual_fork_closure"].is_object() {
            variant["skeleton"]["residual_fork_closure"]["source_basis"] =
                json!([repository_source]);
        }
    }
    json!({
        "action":"draft", "canonical_mutation":false, "candidate_mutation":false,
        "project_id":basis.project_id.to_string(), "goal_context_id":basis.goal.id.to_string(),
        "baseline_analysis_snapshot_id":basis.baseline_analysis_snapshot_id.to_string(),
        "repository_source_id":repository_source,
        "current_goal":{"statement":basis.goal.statement,"revision":basis.goal.revision,
            "current_host_sources":basis.goal_sources.iter().map(|source| match &source.payload {
                volicord_context::SourcePayload::CurrentHostUserTurn { host, session, turn } =>
                    json!({"source_id":source.id.to_string(),"host":host,"session":session,"user_turn":turn}),
                _ => Value::Null,
            }).collect::<Vec<_>>()},
        "behavioral_context":volicord_operations::bounded_read_section(json!(basis.behavioral_context.iter().map(|item| json!({
            "context_item_id":item.id.to_string(),"role":context_item_role_name(item.role),"statement":item.statement,
            "source_ids":item.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
        })).collect::<Vec<_>>()), 12*1024),
        "record_request":record,
        "variant_templates":{
            "choice.relationship":authoring_variants(&choice_schema["properties"]["relationship"]),
            "choice.alternative.material_decomposition":decompositions,
            "material_boundary_review.conclusion":authoring_variants(&boundary_schema["properties"]["conclusion"]),
            "interaction_review.outcome.conclusion":authoring_variants(&outcome_schema["properties"]["conclusion"]),
        },
        "enum_inventories":{
            "effect_categories":categories, "interaction_axes":axes,
            "evidence_state":choice_schema["properties"]["evidence_state"]["enum"],
        },
        "authoring_notice":"Nulls are required active-agent semantic judgments, never valid submission truth. IDs only name draft graph slots. Add/remove choices, alternatives and outcome/result slots as evidence requires; preserve prior stable IDs when continuing. Select one schema-derived variant and fill its semantic fields. Source IDs provide grounding candidates, not proof of settlement. Inspect source content and omitted Context before judging. tools/list owns the full nested schema; candidate_inspect owns retained details.",
    })
}

fn schema_alternatives(schema: Value) -> Vec<Value> {
    let alternatives = schema
        .get("oneOf")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let all_fields = alternatives
        .iter()
        .flat_map(schema_property_names)
        .collect::<BTreeSet<_>>();
    alternatives
        .into_iter()
        .map(|input_schema| {
            let required_fields = schema_required_fields(&input_schema);
            let allowed_fields = schema_property_names(&input_schema);
            let forbidden_fields = all_fields
                .iter()
                .filter(|field| !allowed_fields.contains(field))
                .cloned()
                .collect::<Vec<_>>();
            let bounded_allowed_values = singleton_enum_fields(&input_schema);
            let caller_must_semantically_provide = required_fields
                .iter()
                .filter(|field| !bounded_allowed_values.contains_key(*field))
                .cloned()
                .collect::<Vec<_>>();
            json!({
                "required_fields":required_fields,
                "forbidden_fields":forbidden_fields,
                "allowed_fields":allowed_fields,
                "bounded_allowed_values":bounded_allowed_values,
                "caller_must_semantically_provide":caller_must_semantically_provide,
            })
        })
        .collect()
}

fn materiality_draft_json(
    project_id: ProjectId,
    candidate_id: CandidateId,
    discovery: &volicord_inquiry::EngineeringChoiceDiscovery,
    canonical: &volicord_context::CanonicalReadBasis,
    current_review: Option<CandidateId>,
) -> Value {
    let goal = canonical
        .context_items
        .iter()
        .find(|goal| goal.id == discovery.goal_context_id);
    let user_sources = goal
        .into_iter()
        .flat_map(|goal| {
            goal.source_basis.iter().filter(|id| {
                current_user_turn(canonical, **id)
                    .is_some_and(|turn| turn.contains(&goal.statement))
            })
        })
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    let contracts = materiality_judgment_contracts();
    let all_fields = contracts
        .iter()
        .flat_map(|contract| schema_property_names(&contract.schema))
        .collect::<BTreeSet<_>>();
    let variants = contracts
        .iter()
        .map(|contract| contract.variant_id)
        .collect::<Vec<_>>();
    let (action, identity_field, identity, schema) = match current_review {
        Some(id) => (
            "revise",
            "review_candidate_id",
            id.to_string(),
            materiality_revise_schema(),
        ),
        None => (
            "record",
            "engineering_choice_discovery_candidate_id",
            candidate_id.to_string(),
            materiality_record_schema(),
        ),
    };
    let mut prefilled = json!({"action":action, "project_id":project_id.to_string()});
    prefilled[identity_field] = json!(identity);
    let mut skeleton = request_skeleton(&schema, prefilled.clone());
    skeleton["judgments"] = json!(discovery
        .choices
        .iter()
        .map(|choice| json!({"choice_id":choice.choice_id}))
        .collect::<Vec<_>>());
    let behavioral = canonical.context_items.iter().filter(|item| matches!(item.role,
        ContextItemRole::Learning | ContextItemRole::Preference | ContextItemRole::Constraint))
        .map(|item| {
            let mut row = json!({"context_item_id":item.id.to_string(),"role":context_item_role_name(item.role),
                "statement":item.statement,"source_ids":item.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>()});
            if matches!(item.role, ContextItemRole::Learning | ContextItemRole::Preference) {
                row["verbatim_user_turn_source_ids"] = json!(item.source_basis.iter().filter(|id| {
                    current_user_turn(canonical, **id).is_some_and(|turn| turn.contains(&item.statement))
                }).map(ToString::to_string).collect::<Vec<_>>());
            }
            row
        }).collect::<Vec<_>>();
    let routing = authority_learning_routing_json();
    json!({
        "action":"draft", "project_id":project_id.to_string(),
        "goal_context_id":discovery.goal_context_id.to_string(),
        "baseline_analysis_snapshot_id":discovery.baseline_analysis_snapshot_id.to_string(),
        "engineering_choice_discovery_candidate_id":candidate_id.to_string(),
        "current_goal":{
            "goal_context_id":discovery.goal_context_id.to_string(),"statement":goal.map(|goal| &goal.statement),
            "current_host_user_turn_source_ids":user_sources,
            "ownership_notice":"The Goal authorizes requested work, not every subordinate material product outcome. Do not downgrade a user-owned outcome without exact authority. Learning participation is not delegation evidence.",
        },
        "behavioral_context_binding":{
            "available_context_items":volicord_operations::bounded_read_section(json!(behavioral), 12 * 1024),
            "rule":"Bind all relevant Context IDs. Active learning requires the entire matching Learning/Preference statement and a verbatim user-turn Source. Revise retains the Context binding. Inspect omissions.",
        },
        "legal_judgment_variant_ids":variants,
        "judgment_contracts":contracts.iter().map(|contract| materiality_judgment_contract_json(contract, &all_fields)).collect::<Vec<_>>(),
        "judgment_templates":discovery.choices.iter().map(|choice| json!({
            "discovery_owned":{
                "choice_id":choice.choice_id,
                "alternative_ids":choice.alternatives.iter().map(|alternative| &alternative.alternative_id).collect::<Vec<_>>(),
                "evidence_state":engineering_evidence_state_name(choice.evidence_state),
                "affected_scope":choice.affected_scope,
                "source_ids":choice.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            },
            "caller_owned_judgment":{"prefilled_fields":{"choice_id":choice.choice_id}},
        })).collect::<Vec<_>>(),
        "learning_participation":{"description":learning_participation_schema()["description"],"input_alternatives":schema_alternatives(learning_participation_schema())},
        "learning_authority_input_alternatives":schema_alternatives(learning_authority_schema()),
        "learning_value_input_alternatives":schema_alternatives(learning_value_schema()),
        "learning_value_revision_bases":schema_alternatives(learning_value_revision_bases_schema()["items"].clone()),
        "authority_learning_routing":{
            "assessment_owner":routing["assessment_owner"],
            "learning_requests_not_user_ownership":routing["learning_requests_not_user_ownership"],
            "independence_rule":"Active learning requires learning_authority.assessed for each current choice/outcome: assess ownership without the learning request. False forbids canonical Decision authority; a separate user-owned policy keeps its Question/Decision lifecycle.",
            "ownership_test":routing["ownership_test"],
            "routes":routing["routes"],
        },
        "record_request":{
            "action":action,"prefilled_fields":prefilled,"skeleton":skeleton,
            "required_fields":schema_required_fields(&schema),
            "assembly":"Fill null semantic fields; for every choice merge its prefilled fields with one judgment_contract's bounded_allowed_values and supply its required semantic fields. Nested shapes and bounds are in tools/list inputSchema. Never submit null placeholders.",
        },
        "required_action":{"tool":"materiality_review","action":action},
        "blocking_reason":if current_review.is_some() { "Review exists; revise judgments for every choice, or inspect to bind the planned work after authority/learning resolution." } else { "No Materiality Review exists for this discovery; record authority and learning judgments before work." },
        "contract_source":{"method":"tools/list","tool":"materiality_review","field":"inputSchema", "static_owner":"rebuild/docs/design/inquiry-and-decision.md"},
        "detailed_inspection":{"tool":"candidate_inspect","project_id":project_id.to_string(),"candidate_id":candidate_id.to_string()},
        "canonical_mutation":false,"read_only":true,
        "transport_budget":{"mcp_result_bytes":volicord_operations::HOST_READ_RESULT_BYTE_BUDGET,"structured_bytes":volicord_operations::HOST_READ_STRUCTURED_BYTE_BUDGET},
    })
}

fn check_materiality_draft_budget(
    draft: &Value,
    project_id: ProjectId,
    discovery_id: CandidateId,
    review_id: Option<CandidateId>,
) -> Result<(), HostError> {
    let bytes = draft.to_string().len();
    if bytes <= volicord_operations::HOST_READ_STRUCTURED_BYTE_BUDGET {
        return Ok(());
    }
    Err(HostError::with_details(
        "Complete Materiality draft exceeds the structured byte budget; unchanged retries cannot reduce it",
        json!({"diagnostic":"materiality_draft_payload_budget", "exact_structured_bytes":bytes,
            "structured_byte_budget":volicord_operations::HOST_READ_STRUCTURED_BYTE_BUDGET,
            "bound_identities":{"project_id":project_id.to_string(),"engineering_choice_discovery_candidate_id":discovery_id.to_string(),
                "review_candidate_id":review_id.map(|id| id.to_string())},
            "next_supported_action":{"tool":"candidate_inspect","project_id":project_id.to_string(),"candidate_id":discovery_id.to_string()},
            "continuation":"Read the named discovery and current review separately; construct record/revise from tools/list materiality_review.inputSchema. Do not retry an unchanged oversized draft.",
        }),
    ))
}

fn request_skeleton(schema: &Value, mut prefilled: Value) -> Value {
    for field in schema_required_fields(schema) {
        if prefilled.get(&field).is_none() {
            prefilled[&field] = Value::Null;
        }
    }
    prefilled
}

fn authority_learning_routing_json() -> Value {
    json!({
        "assessment_owner":"active_agent",
        "independence_rule":"Learning participation and learning value are independent of authority ownership.",
        "participation_rule":learning_participation_schema()["description"],
        "interruption_counterfactual":"If the user does not participate, what requested, transferable understanding would be lost? Compare measured trade-offs and their consequences. Look for a distinct agent-owned fork even when a user-owned contract Question also exists.",
        "scope_rule":"Assess the user's full bounded learning and non-interruption scope from the current Goal/Source. Identify a meaningful agent-owned trade-off and use Learning Deliberation when warranted, or explain the evidence for routine treatment. A public contract Question and its Decision do not settle a separate learning-worthy implementation fork.",
        "learning_requests_not_user_ownership":[
            "ask_to_learn",
            "ask_to_compare_alternatives",
            "ask_to_reason_before_implementation",
            "ask_to_select_an_implementation_approach_for_learning"
        ],
        "ownership_test":{
            "kind":"material_consequence_and_exact_authority_counterfactual",
            "question":"Would credible alternatives change a material product outcome, and who retains authority over that exact dimension?",
            "assessment_steps":[
                "Hold the already specified product contract fixed. State the material difference in what each alternative commits the user or product to, including any supported performance or reliability constraint. An internal design difference or measurement alone does not establish a product constraint.",
                "Remove the request to learn, compare or reason together. Identify the exact remaining Source that would reserve that same material outcome to the user. A wish to select an internal approach within a fixed contract does not supply this evidence by itself.",
                "Keep the two conclusions separate in the judgment: the independent authority outcome and the value of deliberating. For a meaningful bounded implementation fork without independent user authority, retain the learner selection and reason through Learning Deliberation."
            ],
            "semantic_assessment_required":true
        },
        "routes":[
            {
                "when":{"authority":"user_owned_material_outcome","learning_value":"any","learning_participation":"any"},
                "required_path":"question_then_current_host_decision",
                "canonical_decision":true
            },
            {
                "when":{"authority":["agent_owned","explicitly_delegated"],"learning_value":"deliberation_worthy","learning_participation":"active"},
                "required_path":"learning_deliberation",
                "canonical_decision":false
            },
            {
                "when":{"authority":["agent_owned","explicitly_delegated"],"learning_value":"routine","learning_participation":"any"},
                "required_path":"no_learning_interruption",
                "canonical_decision":false
            },
            {
                "when":{"authority":"exploratory_uncertainty","learning_participation":"any"},
                "required_path":"declared_research_prototype_defer_or_resolution",
                "canonical_decision":false
            }
        ],
        "learning_selection_authority":{
            "kind":"bounded_learning_and_implementation_basis",
            "canonical_decision":false,
            "does_not_resolve_user_owned_authority":true
        },
        "production_boundary":{
            "deterministically_verified":["typed_provenance","identity","scope","freshness","lifecycle","allowed_state_transition"],
            "semantic_assessment":"provided_by_active_agent",
            "forbidden_automation":["keyword_matching","regular_expression_ownership_detection","prompt_classifier","provider_semantic_classifier"]
        }
    })
}

fn learning_deliberation_json(
    action: &str,
    candidate_id: CandidateId,
    revision: u64,
    deliberation: &LearningDeliberation,
    explanation_basis: &LearningExplanationBasis,
) -> Value {
    let rounds = deliberation
        .rounds
        .iter()
        .map(|round| {
            let mut value = json!({
                "initial_response_source_id":round.initial_response_source_id.to_string(),
                "response":learning_initial_response_json(&round.response),
                "user_rationale":round.user_rationale,
            });
            if let Some(object) = value.as_object_mut() {
                if let Some(feedback) = &round.agent_feedback {
                    object.insert("agent_feedback".into(), json!(feedback));
                }
                if let Some(recommendation) = &round.agent_recommendation {
                    object.insert(
                        "agent_recommendation".into(),
                        json!({
                            "selections":recommendation.selections.iter().map(learning_selection_json).collect::<Vec<_>>(),
                            "rationale":recommendation.rationale,
                        }),
                    );
                }
                if let Some(source_id) = round.reconsideration_source_id {
                    object.insert("reconsideration_source_id".into(), json!(source_id.to_string()));
                }
                if let Some(rationale) = &round.reconsideration_rationale {
                    object.insert("reconsideration_rationale".into(), json!(rationale));
                }
            }
            value
        })
        .collect::<Vec<_>>();
    json!({
        "action":action,
        "interaction_kind":"learning_participation",
        "canonical_decision":false,
        "authority_notice":"This Learning Deliberation is not a canonical Question or Decision. Route user-owned outcomes through inquiry_frontier and decision_record.",
        "deliberation_candidate_id":candidate_id.to_string(),
        "revision":revision,
        "goal_context_id":deliberation.goal_context_id.to_string(),
        "baseline_analysis_snapshot_id":deliberation.baseline_analysis_snapshot_id.to_string(),
        "engineering_choice_discovery_candidate_id":deliberation.engineering_choice_discovery_candidate_id.to_string(),
        "materiality_review_candidate_id":deliberation.materiality_review_candidate_id.to_string(),
        "dimension_id":deliberation.dimension_id,
        "discovered_choice_ids":deliberation.discovered_choice_ids,
        "affected_scope":deliberation.affected_scope,
        "problem":deliberation.problem,
        "established_facts":deliberation.established_facts,
        "choices":deliberation.choices.iter().map(engineering_choice_json).collect::<Vec<_>>(),
        "rounds":rounds,
        "state":learning_deliberation_state_json(&deliberation.state),
        "selection_authority":{
            "kind":"learning_only_non_decision",
            "canonical_decision":false,
            "product_authority":false,
        },
        "explanation_basis":learning_explanation_basis_json(explanation_basis),
    })
}

fn learning_explanation_basis_json(basis: &LearningExplanationBasis) -> Value {
    json!({
        "availability":match basis.availability {
            LearningExplanationAvailability::Available => "available",
            LearningExplanationAvailability::Degraded => "degraded",
            LearningExplanationAvailability::Unavailable => "unavailable",
        },
        "availability_reasons":basis.availability_reasons,
        "statement_role":"source_grounded_explanation_basis",
        "generated_interpretation":false,
        "problem":basis.problem,
        "established_facts":basis.established_facts,
        "alternatives":basis.alternatives.iter().map(|alternative| json!({
            "choice_id":alternative.choice_id,
            "choice_summary":alternative.choice_summary,
            "alternative_id":alternative.alternative_id,
            "alternative_summary":alternative.alternative_summary,
            "technical_consequences":alternative.technical_consequences,
            "affected_scope":alternative.affected_scope,
            "effect_categories":alternative.effect_categories.iter().copied().map(engineering_effect_category_name).collect::<Vec<_>>(),
            "evidence_state":engineering_evidence_state_name(alternative.evidence_state),
            "source_basis":alternative.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "affected_scope":basis.affected_scope,
        "source_basis":basis.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "analysis_snapshot_id":basis.analysis_snapshot_id.map(|id| id.to_string()),
        "selection_outcome":learning_selection_outcome_json(&basis.selection_outcome),
        "latest_user_rationale":basis.latest_user_rationale,
        "latest_agent_feedback":basis.latest_agent_feedback,
        "latest_agent_recommendation":basis.latest_agent_recommendation.as_ref().map(|recommendation| json!({
            "selections":recommendation.selections.iter().map(learning_selection_json).collect::<Vec<_>>(),
            "rationale":recommendation.rationale,
        })),
        "remaining_uncertainty":basis.remaining_uncertainty,
        "agent_responsibility":"Use this bounded source-grounded basis to produce appropriately deep prose; Volicord does not score or guarantee arbitrary natural-language pedagogy.",
    })
}

fn learning_selection_outcome_json(outcome: &LearningSelectionOutcome) -> Value {
    match outcome {
        LearningSelectionOutcome::NotRecorded => json!({"state":"not_recorded"}),
        LearningSelectionOutcome::Selected {
            selections,
            completed,
        } => json!({
            "state":"selected",
            "completed":completed,
            "selections":selections.iter().map(learning_selection_json).collect::<Vec<_>>(),
        }),
        LearningSelectionOutcome::Delegated => json!({"state":"delegated"}),
        LearningSelectionOutcome::Skipped => json!({"state":"skipped"}),
        LearningSelectionOutcome::ResearchOrPrototypeRequired { evidence_state } => json!({
            "state":"research_or_prototype_required",
            "evidence_state":engineering_evidence_state_name(*evidence_state),
        }),
        LearningSelectionOutcome::ReconsiderationRequested => {
            json!({"state":"reconsideration_requested"})
        }
    }
}

fn engineering_choice_json(choice: &EngineeringChoice) -> Value {
    let relationship = match &choice.relationship {
        EngineeringChoiceRelationship::Independent => json!({"state":"independent"}),
        EngineeringChoiceRelationship::Coupled {
            choice_ids,
            rationale,
        } => {
            json!({"state":"coupled","choice_ids":choice_ids,"rationale":rationale})
        }
    };
    json!({
        "choice_id":choice.choice_id,
        "summary":choice.summary,
        "affected_scope":choice.affected_scope,
        "alternatives":choice.alternatives.iter().map(|alternative| json!({
            "alternative_id":alternative.alternative_id,
            "summary":alternative.summary,
            "technical_consequences":alternative.technical_consequences,
            "material_decomposition":material_decomposition_json(&alternative.material_decomposition),
        })).collect::<Vec<_>>(),
        "technical_consequences":choice.technical_consequences,
        "source_ids":choice.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
        "effect_categories":choice.effect_categories.iter().copied().map(engineering_effect_category_name).collect::<Vec<_>>(),
        "relationship":relationship,
        "evidence_state":engineering_evidence_state_name(choice.evidence_state),
    })
}

fn learning_selection_json(selection: &LearningAlternativeSelection) -> Value {
    json!({"choice_id":selection.choice_id,"alternative_id":selection.alternative_id})
}

fn alternative_accounting_json(account: &DiscoveredAlternativeAccounting) -> Value {
    let source_ids = account
        .source_basis
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    match &account.resolution {
        DiscoveredAlternativeResolution::Selected => json!({
            "choice_id":account.choice_id,"alternative_id":account.alternative_id,
            "status":"selected","rationale":account.rationale,"source_ids":source_ids,
        }),
        DiscoveredAlternativeResolution::Unresolved => json!({
            "choice_id":account.choice_id,"alternative_id":account.alternative_id,
            "status":"unresolved","rationale":account.rationale,"source_ids":source_ids,
        }),
        DiscoveredAlternativeResolution::EliminatedByRepositoryOrEnvironmentFact => json!({
            "choice_id":account.choice_id,"alternative_id":account.alternative_id,
            "status":"eliminated_by_repository_or_environment_fact","rationale":account.rationale,"source_ids":source_ids,
        }),
        DiscoveredAlternativeResolution::EliminatedByAcceptedContract { contract_reference } => {
            json!({
                "choice_id":account.choice_id,"alternative_id":account.alternative_id,
                "status":"eliminated_by_accepted_contract","contract_reference":contract_reference,
                "rationale":account.rationale,"source_ids":source_ids,
            })
        }
        DiscoveredAlternativeResolution::EliminatedByApplicableDecision { decision_id } => json!({
            "choice_id":account.choice_id,"alternative_id":account.alternative_id,
            "status":"eliminated_by_applicable_decision","decision_id":decision_id.to_string(),
            "rationale":account.rationale,"source_ids":source_ids,
        }),
        DiscoveredAlternativeResolution::EliminatedByCurrentGoalUserSpecification => json!({
            "choice_id":account.choice_id,"alternative_id":account.alternative_id,
            "status":"eliminated_by_current_goal_user_specification",
            "rationale":account.rationale,"source_ids":source_ids,
        }),
    }
}

fn learning_initial_response_json(response: &LearningInitialResponse) -> Value {
    match response {
        LearningInitialResponse::Select { selections } => json!({
            "state":"selected",
            "selections":selections.iter().map(learning_selection_json).collect::<Vec<_>>(),
        }),
        LearningInitialResponse::DelegateToAgent => json!({"state":"delegated"}),
        LearningInitialResponse::Skip => json!({"state":"skipped"}),
        LearningInitialResponse::RequestResearchOrPrototype { evidence_state } => json!({
            "state":"research_or_prototype_requested",
            "evidence_state":engineering_evidence_state_name(*evidence_state),
        }),
    }
}

fn materiality_disposition_json(disposition: &MaterialityDisposition) -> Value {
    match disposition {
        MaterialityDisposition::RepositoryOrEnvironmentFact => {
            json!({"state":"repository_or_environment_fact"})
        }
        MaterialityDisposition::SettledAuthority => json!({"state":"settled_authority"}),
        MaterialityDisposition::AgentOwnedImplementationChoice => {
            json!({"state":"agent_owned_implementation_choice"})
        }
        MaterialityDisposition::DelegatedImplementationChoice => {
            json!({"state":"delegated_implementation_choice"})
        }
        MaterialityDisposition::ExploratoryUncertainty { disposition } => json!({
            "state":"exploratory_uncertainty",
            "exploratory_disposition":match disposition {
                ExploratoryDisposition::ResearchRequired => "research_required",
                ExploratoryDisposition::PrototypeRequired => "prototype_required",
                ExploratoryDisposition::DeferredWithRevisit => "deferred_with_revisit",
                ExploratoryDisposition::ResolvedByResearch => "resolved_by_research",
            },
        }),
        MaterialityDisposition::UnresolvedUserOwnedOutcome {
            resolution_decision_id,
        } => json!({
            "state":"unresolved_user_owned_outcome",
            "resolution_decision_id":resolution_decision_id.map(|identity| identity.to_string()),
        }),
    }
}

fn learning_authority_json(assessment: &volicord_inquiry::LearningAuthorityAssessment) -> Value {
    match assessment {
        volicord_inquiry::LearningAuthorityAssessment::Inactive => json!({"state":"inactive"}),
        volicord_inquiry::LearningAuthorityAssessment::Assessed {
            independent_user_authority,
            choice_ids,
            material_outcomes,
            rationale,
            source_basis,
        } => json!({
            "state":"assessed", "independent_user_authority":independent_user_authority,
            "choice_ids":choice_ids, "material_outcomes":material_outcomes, "rationale":rationale,
            "source_ids":source_basis.iter().map(ToString::to_string).collect::<Vec<_>>()
        }),
    }
}

fn learning_value_json(assessment: &LearningValueAssessment) -> Value {
    match assessment {
        LearningValueAssessment::Routine { rationale } => {
            json!({"state":"routine","rationale":rationale})
        }
        LearningValueAssessment::DeliberationWorthy {
            rationale,
            consequence_significance,
            transferable_principles,
            non_obvious_trade_offs,
            interruption_counterfactual,
            participation_scope_alignment,
        } => json!({
            "state":"deliberation_worthy",
            "rationale":rationale,
            "consequence_significance":consequence_significance,
            "transferable_principles":transferable_principles,
            "non_obvious_trade_offs":non_obvious_trade_offs,
            "interruption_counterfactual":interruption_counterfactual,
            "participation_scope_alignment":participation_scope_alignment,
        }),
    }
}

fn learning_value_revision_basis_json(basis: &LearningValueRevisionBasis) -> Value {
    match basis {
        LearningValueRevisionBasis::ResearchEvidence {
            source_basis,
            evidence_basis,
            rationale,
        } => json!({
            "kind":"research_evidence",
            "source_ids":source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "evidence_basis":evidence_basis,
            "rationale":rationale,
        }),
        LearningValueRevisionBasis::PrototypeEvidence {
            source_basis,
            evidence_basis,
            rationale,
        } => json!({
            "kind":"prototype_evidence",
            "source_ids":source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "evidence_basis":evidence_basis,
            "rationale":rationale,
        }),
        LearningValueRevisionBasis::CurrentUserWithdrawal {
            user_turn_source_id,
            verbatim_statement,
            rationale,
        } => json!({
            "kind":"current_user_withdrawal",
            "user_turn_source_id":user_turn_source_id.to_string(),
            "verbatim_statement":verbatim_statement,
            "rationale":rationale,
        }),
    }
}

fn learning_deliberation_state_json(state: &LearningDeliberationState) -> Value {
    match state {
        LearningDeliberationState::AwaitingInitialResponse => {
            json!({"state":"awaiting_initial_response","required_action":"respond"})
        }
        LearningDeliberationState::AwaitingAgentFeedback { round } => {
            json!({"state":"awaiting_agent_feedback","round":round,"required_action":"feedback"})
        }
        LearningDeliberationState::FeedbackProvided { round } => {
            json!({"state":"feedback_provided","round":round,"required_action":"complete_or_reconsider"})
        }
        LearningDeliberationState::Completed {
            round,
            selected_alternatives,
        } => {
            json!({"state":"completed","round":round,"selected_alternatives":selected_alternatives.iter().map(learning_selection_json).collect::<Vec<_>>() })
        }
        LearningDeliberationState::Delegated { round } => {
            json!({"state":"delegated","round":round})
        }
        LearningDeliberationState::Skipped { round } => json!({"state":"skipped","round":round}),
        LearningDeliberationState::ResearchOrPrototypeRequired {
            round,
            evidence_state,
        } => {
            json!({"state":"research_or_prototype_required","round":round,"evidence_state":engineering_evidence_state_name(*evidence_state)})
        }
        LearningDeliberationState::ReconsiderationRequested { round } => {
            json!({"state":"reconsideration_requested","round":round,"required_action":"respond"})
        }
    }
}

const fn engineering_evidence_state_name(state: EngineeringChoiceEvidenceState) -> &'static str {
    match state {
        EngineeringChoiceEvidenceState::Sufficient => "sufficient",
        EngineeringChoiceEvidenceState::ResearchRequired => "research_required",
        EngineeringChoiceEvidenceState::PrototypeRequired => "prototype_required",
    }
}

const fn engineering_effect_category_name(state: EngineeringEffectCategory) -> &'static str {
    match state {
        EngineeringEffectCategory::PublicApiShapeOrSemantics => "public_api_shape_or_semantics",
        EngineeringEffectCategory::Compatibility => "compatibility",
        EngineeringEffectCategory::FailureOrErrorSemantics => "failure_or_error_semantics",
        EngineeringEffectCategory::PersistenceOrLifetime => "persistence_or_lifetime",
        EngineeringEffectCategory::PrivacyOrDisclosure => "privacy_or_disclosure",
        EngineeringEffectCategory::Security => "security",
        EngineeringEffectCategory::UserVisibleBehaviorOrDefault => {
            "user_visible_behavior_or_default"
        }
        EngineeringEffectCategory::PerformanceOrResourceBehavior => {
            "performance_or_resource_behavior"
        }
        EngineeringEffectCategory::ConcurrencyOrOperability => "concurrency_or_operability",
        EngineeringEffectCategory::MaintenanceOrSupport => "maintenance_or_support",
        EngineeringEffectCategory::ImplementationInternal => "implementation_internal",
    }
}

fn materiality_review_outcome_json(
    action: &str,
    outcome: volicord_operations::MaterialityReviewOutcome,
) -> Value {
    json!({
        "action":action,
        "review_candidate_id":outcome.review_candidate_id.to_string(),
        "review_revision":outcome.review_revision,
        "goal_context_id":outcome.goal_context_id.to_string(),
        "baseline_analysis_snapshot_id":outcome.baseline_analysis_snapshot_id.to_string(),
        "review_analysis_snapshot_id":outcome.review_analysis_snapshot_id.to_string(),
        "canonical_mutation":false,
    })
}

fn with_workflow(mut value: Value, workflow: WorkflowDirective) -> Value {
    if let Some(object) = value.as_object_mut() {
        object.insert("workflow".into(), workflow_json(workflow));
    }
    value
}

fn workflow_json(workflow: WorkflowDirective) -> Value {
    let input_guidance = workflow_input_guidance(&workflow);
    let continued_goal = workflow
        .satisfied_basis_identities
        .iter()
        .find(|basis| basis.kind == "goal_context")
        .map(|basis| basis.identity.clone());
    json!({
        "stage":workflow_stage_name(workflow.stage),
        "disposition":workflow_disposition_name(workflow.disposition),
        "required_next_action":workflow.required_next_action.map(|action| json!({
            "tool":action.tool,
            "action":action.action,
        })),
        "blocks_ordinary_work":workflow.blocks_ordinary_work,
        "reason":workflow.reason,
        "satisfied_basis_identities":workflow.satisfied_basis_identities.into_iter().map(|basis| json!({
            "kind":basis.kind,
            "identity":basis.identity,
        })).collect::<Vec<_>>(),
        "unresolved_requirements":workflow.unresolved_requirements.into_iter().map(|requirement| json!({
            "dimension_id":requirement.dimension_id,
            "reason":requirement.reason,
            "basis_identities":requirement.basis_identities.into_iter().map(|basis| json!({
                "kind":basis.kind,
                "identity":basis.identity,
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "input_guidance":input_guidance,
        "work_transition":{
            "continue":{"tool":"context_record","role":"goal","work_transition":"continue","goal_context_id":continued_goal},
            "start_new":{"tool":"context_record","role":"goal","work_transition":"start_new","requires":["project_id","user_turn","statement"]},
        },
    })
}

fn workflow_input_guidance(workflow: &WorkflowDirective) -> Value {
    let identity = |kind: &str| {
        workflow
            .satisfied_basis_identities
            .iter()
            .find(|basis| basis.kind == kind)
            .map(|basis| basis.identity.clone())
    };
    match workflow.stage {
        WorkflowStage::EngineeringChoiceDiscovery => json!({
            "required_action":{"tool":"engineering_choice_discovery","action":"draft"},
            "available_identities":{
                "project_id":identity("project"),
                "goal_context_id":identity("goal_context"),
                "baseline_analysis_snapshot_id":identity("baseline_analysis_snapshot"),
            },
            "required_fields":["source_operation","summary","choices","material_boundary_review","interaction_review"],
            "interaction_review_schema":interaction_review_schema(),
            "interaction_instruction":"Challenge reference/scope/context basis, composition/precedence with existing sources/configuration/authority, ordering/partial success/atomic durable effects across multiple items, failure/retry/recovery observable results, and temporal/lifetime outcomes: preserve versus reset timestamps, retain versus renew or extend expiry, reissue/rotation/replacement age, and retry/recovery validity. For destructive or history-clearing work, separately identify canonical records, Candidate state, derived/local state, provider-retained state, Project identity, clone binding, reversibility, and recovery. Ambiguous wording leaves the outcome user-owned; a guarded execution confirmation cannot select product scope. Replacement triggers do not settle independent lifetime outcomes. For each axis retain concrete scenarios with stable outcome/result identities, affected choices and source-grounded closure. Independent outcomes need real representing choices; atomic alternatives must compare every applicable interaction against each credible implementation. Broad failure policy does not settle partial durability. These are completeness prompts, never ownership classifiers.",
            "choice_required_fields":["choice_id","summary","affected_scope","alternatives","technical_consequences","source_ids","effect_categories","relationship","evidence_state"],
            "allowable_values":{
                "evidence_state":["sufficient","research_required","prototype_required"],
                "relationship_state":["independent","coupled"],
            },
            "discovery_completion_counterfactual":"Can the Goal be satisfied through materially different subordinate product outcomes that are not yet represented by a discovered choice or settled authority?",
            "material_boundary_review":{
                "required_categories":["public_api_shape_or_semantics","compatibility","failure_or_error_semantics","persistence_or_lifetime","privacy_or_disclosure","security","user_visible_behavior_or_default","performance_or_resource_behavior","concurrency_or_operability","maintenance_or_support","implementation_internal"],
                "conclusions":["represented_by_choices with real choice_ids","no_independent_fork with a typed basis, concrete reviewed_outcomes and source-grounded rationale"],
                "material_decomposition_instruction":"For every alternative, inspect whether selecting it still leaves a materially distinct subordinate public/product outcome. Supply material_decomposition as materially_atomic with a Source-grounded rationale and residual_fork_closure (fixed_outcome, two credible_implementations compared, empty remaining_material_outcomes, current choice source_basis), or decomposed with subordinate choice_ids in this same graph. Recursively close subordinate alternatives; private equivalent details may terminate without Question. Broad control semantics or compatible existing results do not by themselves settle public status/error metadata representation.",
                "review_instruction":"Before declaring discovery complete, examine repository-relevant public API and observable semantics, compatibility/support, failure policy, persistence/lifetime, privacy/security, user-visible defaults, concurrency/resource/operability, and other material outcomes introduced by the requested change. Do not invent a choice for a category whose outcomes are repository-settled, mechanically equivalent, private naming/helper structure, or test-fixture detail.",
                "semantic_owner":"active_agent",
                "production_validation":"category coverage, real choice links, Source provenance, and closed shape only; production does not infer semantic truth",
            },
            "draft_note":"Use current repository/Goal Sources. Omit mechanically equivalent syntax, local naming, private helper splits, and test-fixture selection. If no meaningful fork remains, remove the placeholder choices and complete every Source-grounded material-boundary and interaction review; the exact bound Materiality draft then has zero judgments. A no-fork review cannot discard retained choices for the same Goal.",
            "when_no_new_material_choice":{
                "unreviewed_empty_submission":{"valid":false,"reason":"An empty payload without complete Source-grounded material-boundary and interaction reviews does not establish that discovery occurred."},
                "source_grounded_no_fork_path":{
                    "record_choices":[], "materiality_judgments":[],
                    "requires":"Complete every material-boundary category and interaction axis with concrete current Source-grounded no-independent-fork outcomes. Preserve behavioral Context, explicit participation, chronology and planned-artifact scope checks.",
                    "retained_choice_rule":"If this Goal already has retained non-empty discoveries, re-evaluate those stable choices rather than discarding them through a no-fork review.",
                },
                "inspect_previous":{"tool":"candidate_inspect","purpose":"Read the retained prior Engineering Choice Discovery and its exact choice identities before deciding whether bounded work continues."},
                "continued_work_path":[
                    "Re-evaluate the retained prior choices against the fresh Goal, baseline, repository Source, and current work scope.",
                    "If those non-empty choices remain applicable and no additional choice was found, record Engineering Choice Discovery once with the same stable choice identities, current evidence, and the fresh returned Goal/baseline identities.",
                    "Then call materiality_review draft with the returned discovery identity; do not probe validation with choices=[]."
                ],
                "verified_state_path":"If inspection confirms completed current state and no bounded repository work continues, do not fabricate discovery or a Checkpoint; perform the supported read-only inspection/verification continuation.",
            },
        }),
        WorkflowStage::MaterialityReview
            if workflow
                .required_next_action
                .as_ref()
                .is_some_and(|action| {
                    action.tool == "materiality_review"
                        && action.action.as_deref() == Some("inspect")
                }) =>
        {
            json!({
                "required_action":{"tool":"materiality_review","action":"inspect"},
                "available_identities":{
                    "project_id":identity("project"),
                    "goal_context_id":identity("goal_context"),
                    "baseline_analysis_snapshot_id":identity("baseline_analysis_snapshot"),
                    "materiality_review_candidate_id":identity("materiality_review_candidate"),
                },
                "required_scope_fields":["paths","components","work_contexts"],
                "required_coupled_artifact_review_field":"coupled_artifact_review",
                "pre_write_materiality_closure_schema":pre_write_materiality_closure_schema(),
                "closure_binding":"Current review/discovery identities, dimensions, current Sources and exact planned scope/artifact assessment are preserved together. New outcomes require rediscovery and Materiality before work; later closure is prospective.",
                "coupled_artifact_categories":["implementation","focused_tests","public_or_internal_documentation","changelog_or_release_notes","schema_snapshot_or_generated_artifact","other_repository_owned_artifact"],
                "scope_contract":"Before ordinary writes, assess every directly coupled artifact category exactly once and bind only included repository paths. A no-coupled-artifact conclusion needs a source-grounded basis. A later artifact may be added prospectively before its first write; an artifact with a new material product outcome requires Materiality reevaluation before scope binding. Descriptive affected_scope does not authorize repository paths, and repository root is not a convenience scope.",
            })
        }
        WorkflowStage::MaterialityReview => json!({
            "required_action":{"tool":"materiality_review","action":"draft_then_record_or_revise"},
            "available_identities":{
                "project_id":identity("project"),
                "goal_context_id":identity("goal_context"),
                "baseline_analysis_snapshot_id":identity("baseline_analysis_snapshot"),
                "engineering_choice_discovery_candidate_id":identity("engineering_choice_discovery_candidate"),
                "materiality_review_candidate_id":identity("materiality_review_candidate"),
            },
            "draft_call":{
                "tool":"materiality_review",
                "action":"draft",
                "project_id":identity("project"),
                "engineering_choice_discovery_candidate_id":identity("engineering_choice_discovery_candidate"),
            },
            "deterministic_path":["call_draft_with_returned_discovery_identity","copy_record_request_prefilled_fields","select_one_returned_schema_variant_per_choice","supply_only_that_variant_semantic_fields","submit_returned_record_or_revise_request_once"],
            "server_derived_discovery_fields":["Goal and baseline identities","dimension and discovered-choice identities","summary","affected scope","material consequences","observable signals","discovery Source basis"],
            "required_semantic_judgments":["authority disposition and allowed evidence for that disposition","independent learning value","explicit learning participation state"],
            "authority_learning_routing":authority_learning_routing_json(),
            "schema_source":"The draft projects the same closed variants used by Materiality record/revise validation.",
        }),
        WorkflowStage::LearningDeliberation => {
            let pending = workflow
                .satisfied_basis_identities
                .iter()
                .filter(|basis| basis.kind == "learning_deliberation_candidate")
                .map(|basis| basis.identity.clone())
                .collect::<Vec<_>>();
            json!({
                "interaction_kind":"learning_participation_not_canonical_decision",
                "required_action":if pending.is_empty() { json!({"tool":"learning_deliberation","action":"begin"}) } else { json!({"tool":"learning_deliberation","action":"inspect"}) },
                "available_identities":{
                    "project_id":identity("project"),
                    "goal_context_id":identity("goal_context"),
                    "baseline_analysis_snapshot_id":identity("baseline_analysis_snapshot"),
                    "engineering_choice_discovery_candidate_id":identity("engineering_choice_discovery_candidate"),
                    "materiality_review_candidate_id":identity("materiality_review_candidate"),
                    "learning_deliberation_candidate_ids":pending,
                },
                "ordering":["begin_or_inspect_without_agent_recommendation","record_current_user_initial_response","provide_agent_feedback_and_recommendation_after_selection","complete_or_reconsider"],
                "allowable_initial_responses":["select","delegate","skip","research_required","prototype_required"],
                "authority_learning_routing":authority_learning_routing_json(),
                "learning_selection_contract":{
                    "authority":"agent_owned_or_explicitly_delegated",
                    "selection_kind":"bounded_learning_and_implementation_basis",
                    "canonical_decision":false,
                    "forbidden_substitute_operations":["candidate_manage.submit_question_from_materiality","decision_record"],
                    "warning":"Do not create a Question Candidate or call decision_record merely to record this learning selection. A genuinely user-owned material outcome must have remained on the Question/current-host Decision path instead."
                },
            })
        }
        WorkflowStage::QuestionCandidate | WorkflowStage::Inquiry | WorkflowStage::Decision => {
            json!({
                "authority_state":"unresolved_until_canonical_decision",
                "required_action":workflow.required_next_action.as_ref().map(|action| json!({"tool":action.tool,"action":action.action})),
                "failure_contract":"A rejected, unavailable, or failed required transition leaves the current Question requirement blocking. Report the exact blocker and retry the supported canonical action.",
                "forbidden_substitutes":["ordinary prose or chat","agent recommendation","guarded execution confirmation","Context-only preference","silence or inferred consent"],
                "canonical_path":["Question Candidate","promoted canonical Question","current inquiry_frontier presentation receipt","current-host response","Decision","Materiality Review revision"],
            })
        }
        _ => Value::Null,
    }
}

fn workflow_stage_name(value: WorkflowStage) -> &'static str {
    match value {
        WorkflowStage::ProjectResolution => "project_resolution",
        WorkflowStage::ProjectInitialization => "project_initialization",
        WorkflowStage::Recall => "recall",
        WorkflowStage::Goal => "goal",
        WorkflowStage::RepositoryBaseline => "repository_baseline",
        WorkflowStage::EngineeringChoiceDiscovery => "engineering_choice_discovery",
        WorkflowStage::MaterialityReview => "materiality_review",
        WorkflowStage::LearningDeliberation => "learning_deliberation",
        WorkflowStage::ResearchOrPrototype => "research_or_prototype",
        WorkflowStage::QuestionCandidate => "question_candidate",
        WorkflowStage::Inquiry => "inquiry",
        WorkflowStage::Decision => "decision",
        WorkflowStage::ReadyForWork => "ready_for_work",
        WorkflowStage::Checkpoint => "checkpoint",
    }
}

fn workflow_disposition_name(value: WorkflowDisposition) -> &'static str {
    match value {
        WorkflowDisposition::ProjectNotFound => "project_not_found",
        WorkflowDisposition::RecallRequired => "recall_required",
        WorkflowDisposition::GoalRequired => "goal_required",
        WorkflowDisposition::BaselineRequired => "baseline_required",
        WorkflowDisposition::EngineeringChoiceDiscoveryRequired => {
            "engineering_choice_discovery_required"
        }
        WorkflowDisposition::ReviewMissing => "review_missing",
        WorkflowDisposition::ReviewInvalid => "review_invalid",
        WorkflowDisposition::ExecutableScopeRequired => "executable_scope_required",
        WorkflowDisposition::LearningDeliberationPending => "learning_deliberation_pending",
        WorkflowDisposition::ResearchRequired => "research_required",
        WorkflowDisposition::QuestionRequired => "question_required",
        WorkflowDisposition::CandidateResearchRequired => "candidate_research_required",
        WorkflowDisposition::CandidatePromotionRequired => "candidate_promotion_required",
        WorkflowDisposition::UserResponseRequired => "user_response_required",
        WorkflowDisposition::ReviewRevisionRequired => "review_revision_required",
        WorkflowDisposition::ReadyForWork => "ready_for_work",
        WorkflowDisposition::CheckpointRecorded => "checkpoint_recorded",
    }
}

fn rpc_host_error(id: Value, error: HostError) -> Value {
    let mut response = rpc_error(id, -32602, &error.to_string());
    if let Some(details) = error.details {
        response["error"]["data"] = details;
    }
    response
}

fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
fn question_outcome_name(outcome: volicord_context::QuestionTerminalOutcome) -> &'static str {
    use volicord_context::QuestionTerminalOutcome::*;
    match outcome {
        Answered => "answered",
        Delegated => "delegated",
        ResolvedByResearch => "resolved_by_research",
        RequiresPrototype => "requires_prototype",
        Deferred => "deferred",
        OutOfScope => "out_of_scope",
        Superseded => "superseded",
    }
}

fn question_presentation_json(
    question: volicord_inquiry::QuestionPresentation,
    receipt: String,
) -> Value {
    json!({
        "identity":question.question_id.to_string(), "revision":question.displayed_revision,
        "presentation_receipt_id":receipt, "prompt":question.prompt_basis,
        "why_now":question.why_it_matters_now, "material_scope":question.material_scope,
        "established_facts":question.established_facts.into_iter().map(|fact| json!({
            "statement":fact.statement, "source_basis":fact.source_basis.into_iter().map(|id| id.to_string()).collect::<Vec<_>>(),
            "capability":fact.capability, "freshness":match fact.freshness {
                QuestionEvidenceFreshness::Current => "current", QuestionEvidenceFreshness::Stale => "stale",
                QuestionEvidenceFreshness::Unavailable => "unavailable", QuestionEvidenceFreshness::Unknown => "unknown",
            },
        })).collect::<Vec<_>>(),
        "alternatives":question.alternatives.into_iter().map(|alternative| json!({
            "key":alternative.key,"label":alternative.label,"consequence":alternative.consequence,
        })).collect::<Vec<_>>(),
        "trade_offs":question.trade_offs, "uncertainty":question.uncertainty, "known_limits":question.known_limits,
        "prerequisites":question.prerequisites.into_iter().map(|prerequisite| json!({
            "question_id":prerequisite.question_id.to_string(),"required_revision":prerequisite.required_revision,
            "required_outcome":question_outcome_name(prerequisite.required_outcome),
            "required_source_basis":prerequisite.required_source_basis.into_iter().map(|id| id.to_string()).collect::<Vec<_>>(),
            "blocked_outcomes":prerequisite.blocked_outcomes.into_iter().map(question_outcome_name).collect::<Vec<_>>(),
            "superseding_outcomes":prerequisite.superseding_outcomes.into_iter().map(question_outcome_name).collect::<Vec<_>>(),
            "assessment_source_basis":prerequisite.assessment_source_basis.into_iter().map(|id| id.to_string()).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "allowed_non_choice_dispositions":question.allowed_non_choice_dispositions.into_iter()
            .map(|disposition| question_outcome_name(disposition.terminal_outcome())).collect::<Vec<_>>(),
        "what_unlocks":question.what_the_answer_unlocks,
        "recommendation_state":"withheld_until_initial_response",
    })
}

fn canonical_cause_json(error: &volicord_operations::Error) -> Value {
    error.canonical_cause().map(|cause| json!({
        "kind":format!("{:?}",cause.kind()),
        "message":cause.to_string(),
        "scoped_check_failure":cause.scoped_check_failure(),
        "checkpoint_decision_work_mismatch":cause.checkpoint_decision_work_mismatch().map(|mismatch| json!({
            "checkpoint_work_item_id":mismatch.checkpoint_work_item_id.map(|id| id.to_string()),
            "decision_id":mismatch.decision_id.to_string(),
            "decision_work_item_id":mismatch.decision_work_item_id.to_string(),
            "next_supported_action":{"tool":"canonical_inspect","reason":"inspect Decisions applicable to this exact Work; retain its Goal identity when continuing"},
        })),
    })).unwrap_or(Value::Null)
}

fn operation_error(error: volicord_operations::Error) -> HostError {
    if let Some(diagnostic) = error.analysis_receipt_failure() {
        return HostError::with_details(
            error.to_string(),
            json!({
                "diagnostic":"analysis_attempt_receipt_unavailable",
                "project_id":diagnostic.project_id.to_string(),"operation_id":diagnostic.operation_id.to_string(),
                "primary_failed":diagnostic.primary_failed,
                "published_analysis_snapshot":diagnostic.published_analysis_snapshot.map(|id|id.to_string()),
                "published_operation_state":diagnostic.published_operation_state.map(|state|format!("{state:?}").to_lowercase()),
                "next_supported_action":{"tool":"repository_understanding","reason":"inspect published analysis and its retained basis before retrying"},
            }),
        );
    }
    if error
        .canonical_cause()
        .is_some_and(|cause| cause.scoped_check_failure().is_some())
    {
        return HostError::with_details(
            error.to_string(),
            json!({
                "diagnostic":"scoped_check_basis_rejected", "cause":canonical_cause_json(&error),
                "checkpoint_recorded":false,
                "next_supported_action":"inspect the failed predicates and exact capture basis before a fresh explicit check",
            }),
        );
    }
    if let Some(reason) = error.reading_failure() {
        return HostError::with_details(
            error.to_string(),
            json!({"diagnostic":"explanation_read_unavailable","reason":reason,"publication_readable":error.publication_readable()}),
        );
    }
    if let Some(cause) = error.inquiry_cause() {
        if let Some(location) = cause.authoring_location() {
            return HostError::with_details(
                error.to_string(),
                json!({
                    "diagnostic":"authoring_semantic_validation", "kind":format!("{:?}",cause.kind()),
                    "problem":cause.to_string(), "authoring_location":{
                        "field_path":location.field_path,"choice_id":location.choice_id,
                    },
                }),
            );
        }
    }
    HostError::new(error.to_string())
}
fn required_str<'a>(value: &'a Value, key: &str) -> Result<&'a str, HostError> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| HostError::new(format!("{key} is required")))
}
fn required_u64(value: &Value, key: &str) -> Result<u64, HostError> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| HostError::new(format!("{key} must be an unsigned integer")))
}
fn required_strings(value: &Value, key: &str) -> Result<Vec<String>, HostError> {
    value
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| HostError::new(format!("{key} must be an array")))?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| HostError::new(format!("{key} must contain only strings")))
        })
        .collect()
}
fn project(value: &Value) -> Result<ProjectId, HostError> {
    parse_project(required_str(value, "project_id")?)
}
fn optional_project(value: &Value, key: &str) -> Result<Option<ProjectId>, HostError> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(parse_project)
        .transpose()
}
fn parse_project(value: &str) -> Result<ProjectId, HostError> {
    Ok(ProjectId::from_bytes(parse_identity(value)?))
}
fn parse_source(value: &str) -> Result<SourceId, HostError> {
    Ok(SourceId::from_bytes(parse_identity(value)?))
}
fn parse_question(value: &str) -> Result<volicord_context::QuestionId, HostError> {
    Ok(volicord_context::QuestionId::from_bytes(parse_identity(
        value,
    )?))
}
fn parse_candidate(value: &str) -> Result<CandidateId, HostError> {
    Ok(CandidateId::from_bytes(parse_identity(value)?))
}
fn parse_confirmation(value: &str) -> Result<ConfirmationRequestId, HostError> {
    Ok(ConfirmationRequestId::from_bytes(parse_identity(value)?))
}
fn parse_guarded_operation(value: &str) -> Result<GuardedOperationId, HostError> {
    Ok(GuardedOperationId::from_bytes(parse_identity(value)?))
}
fn parse_provider_request(value: &str) -> Result<ProviderRequestId, HostError> {
    Ok(ProviderRequestId::from_bytes(parse_identity(value)?))
}
fn parse_identity(value: &str) -> Result<[u8; 16], HostError> {
    if value.len() != 32 {
        return Err(HostError::new(
            "identity must contain 32 hexadecimal digits",
        ));
    }
    let mut bytes = [0; 16];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        let text = std::str::from_utf8(pair).map_err(|error| HostError::new(error.to_string()))?;
        bytes[index] = u8::from_str_radix(text, 16)
            .map_err(|_| HostError::new("identity contains a non-hexadecimal digit"))?;
    }
    Ok(bytes)
}
fn new_operation_id() -> Result<OperationId, HostError> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|error| HostError::new(format!("cannot create operation identity: {error}")))?;
    Ok(OperationId::from_bytes(bytes))
}
fn new_identity_text() -> Result<String, HostError> {
    Ok(new_operation_id()?.to_string())
}
fn document_kind(value: &str) -> Result<DocumentKind, HostError> {
    match value {
        "project-architecture-guide" => Ok(DocumentKind::ProjectArchitectureGuide),
        "decision-report" => Ok(DocumentKind::DecisionReport),
        "implementation-plan" => Ok(DocumentKind::ImplementationPlan),
        "handoff-resume" => Ok(DocumentKind::HandoffResume),
        _ => Err(HostError::new("unknown document kind")),
    }
}

fn narrative_plan_json(plan: &NarrativePlan) -> Value {
    json!({
        "document_kind":plan.document_kind.slug(),
        "requested_language":plan.requested_language,
        "plan_fingerprint":plan.plan_fingerprint,
        "source_title":plan.source_title,
        "generator":{
            "generator":plan.generator.generator,
            "agent":plan.generator.agent,
            "model":plan.generator.model,
        },
        "sections":plan.sections.iter().map(|section| json!({
            "key":section.key,
            "source_title":section.source_title,
            "claims":section.claims.iter().map(|claim| json!({
                "identity":claim.identity,
                "source_text":claim.source_text,
                "source_text_omission":claim.source_text_omission.as_ref().map(|omission| json!({
                    "exact_source_utf8_bytes":omission.exact_source_utf8_bytes,
                    "exact_source_character_count":omission.exact_source_character_count,
                    "source_sha256":omission.source_sha256,
                })),
                "protected_terms":claim.protected_terms,
                "omitted_protected_term_count":claim.omitted_protected_term_count,
                "class":format!("{:?}",claim.class).to_lowercase(),
                "source_basis":claim.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "decision_basis":claim.decision_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "analysis_basis":claim.analysis_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            })).collect::<Vec<_>>()
        })).collect::<Vec<_>>()
    })
}

fn narrative_realization(value: &Value) -> Result<NarrativeRealization, HostError> {
    let sections = value
        .get("sections")
        .and_then(Value::as_array)
        .ok_or_else(|| HostError::new("realization sections are required"))?
        .iter()
        .map(|section| {
            let claims = section
                .get("claims")
                .and_then(Value::as_array)
                .ok_or_else(|| HostError::new("realization claims are required"))?
                .iter()
                .map(|claim| {
                    Ok(RealizedNarrativeClaim {
                        identity: required_str(claim, "identity")?.to_owned(),
                        text: required_str(claim, "text")?.to_owned(),
                    })
                })
                .collect::<Result<Vec<_>, HostError>>()?;
            Ok(RealizedNarrativeSection {
                key: required_str(section, "key")?.to_owned(),
                title: required_str(section, "title")?.to_owned(),
                claims,
            })
        })
        .collect::<Result<Vec<_>, HostError>>()?;
    let generator = value
        .get("generator")
        .ok_or_else(|| HostError::new("realization generator is required"))?;
    Ok(NarrativeRealization {
        plan_fingerprint: required_str(value, "plan_fingerprint")?.to_owned(),
        requested_language: required_str(value, "requested_language")?.to_owned(),
        all_generated_prose_realized: value
            .get("all_generated_prose_realized")
            .and_then(Value::as_bool)
            .ok_or_else(|| {
                HostError::new("realization all_generated_prose_realized is required")
            })?,
        title: required_str(value, "title")?.to_owned(),
        sections,
        generator: GeneratorIdentity {
            generator: required_str(generator, "generator")?.to_owned(),
            agent: Some(required_str(generator, "agent")?.to_owned()),
            model: Some(required_str(generator, "model")?.to_owned()),
        },
    })
}

fn parse_material_decomposition(
    value: &Value,
) -> Result<volicord_inquiry::MaterialDecomposition, HostError> {
    let mut stored = value.clone();
    if required_str(value, "state")? == "materially_atomic" {
        let residual = value
            .get("residual_fork_closure")
            .ok_or_else(|| HostError::new("residual_fork_closure is required"))?;
        stored["residual_fork_closure"]["source_basis"] =
            json!(source_ids(residual, "source_basis")?);
    }
    serde_json::from_value(stored)
        .map_err(|error| HostError::new(format!("invalid material_decomposition: {error}")))
}

fn material_decomposition_json(value: &volicord_inquiry::MaterialDecomposition) -> Value {
    match value {
        volicord_inquiry::MaterialDecomposition::MateriallyAtomic {
            rationale,
            residual_fork_closure: residual,
        } => json!({
            "state":"materially_atomic", "rationale":rationale,
            "residual_fork_closure":{
                "fixed_outcome":residual.fixed_outcome,
                "credible_implementations":residual.credible_implementations,
                "remaining_material_outcomes":residual.remaining_material_outcomes,
                "interaction_comparisons":residual.interaction_comparisons,
                "source_basis":residual.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
            }
        }),
        volicord_inquiry::MaterialDecomposition::Decomposed { choice_ids } => {
            json!({"state":"decomposed", "choice_ids":choice_ids})
        }
    }
}

fn executable_work_scope_json(binding: &volicord_inquiry::ExecutableWorkScopeBinding) -> Value {
    json!({
        "paths":binding.scope.paths, "components":binding.scope.components, "work_contexts":binding.scope.work_contexts,
        "materiality_dimension_ids":binding.materiality_dimension_ids,
        "coupled_artifact_review":coupled_artifact_review_json(&binding.coupled_artifact_review),
        "bound_analysis_snapshot_id":binding.bound_analysis_snapshot_id.to_string(),
        "authority_basis":{
            "review_candidate_id":binding.authority_basis.review_candidate_id.to_string(),
            "review_revision":binding.authority_basis.review_revision,
            "engineering_choice_discovery_candidate_id":binding.authority_basis.engineering_choice_discovery_candidate_id.to_string(),
            "source_ids":binding.authority_basis.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>(),
        },
    })
}

fn parse_interaction_review(
    value: &Value,
) -> Result<Vec<volicord_inquiry::InteractionReview>, HostError> {
    let mut normalized = value.clone();
    if let Some(reviews) = normalized.as_array_mut() {
        for review in reviews {
            if let Some(outcomes) = review["outcomes"].as_array_mut() {
                for outcome in outcomes {
                    outcome["source_basis"] =
                        serde_json::to_value(source_ids(outcome, "source_basis")?)
                            .map_err(|e| HostError::new(e.to_string()))?;
                }
            }
        }
    }
    serde_json::from_value(normalized)
        .map_err(|e| HostError::new(format!("invalid interaction review: {e}")))
}

fn interaction_review_json(reviews: &[volicord_inquiry::InteractionReview]) -> Value {
    json!(reviews.iter().map(|review| json!({"axis":review.axis,"outcomes":review.outcomes.iter().map(|outcome| json!({
        "outcome_id":outcome.outcome_id,"scenario":outcome.scenario,"credible_outcomes":outcome.credible_outcomes,
        "affected_choice_ids":outcome.affected_choice_ids,"conclusion":outcome.conclusion,
        "source_basis":outcome.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>()
    })).collect::<Vec<_>>()})).collect::<Vec<_>>())
}

fn work_check_recording_schema() -> Value {
    let nullable = |v: Value| json!({"oneOf":[v,{"type":"null"}]});
    let mut schema = object_schema(
        vec![
            ("work_item_id", identity_schema("Exact Goal-backed Work")),
            (
                "source_id",
                identity_schema("Previously retained declared check Command Source"),
            ),
            (
                "assertion_state",
                enum_schema(
                    "Explicit operator assertion report, never inferred exit",
                    &["not_observed", "passed", "failed"],
                ),
            ),
            (
                "assertion_evidence",
                nullable(object_schema(
                    vec![
                        (
                            "stream",
                            enum_schema("Retained stream", &["stdout", "stderr"]),
                        ),
                        (
                            "start_byte",
                            json!({"type":"integer","minimum":0,"maximum":8191}),
                        ),
                        (
                            "end_byte",
                            json!({"type":"integer","minimum":1,"maximum":8192}),
                        ),
                        (
                            "sha256",
                            text_schema("Hash of exact retained UTF-8 interval", 64, 64),
                        ),
                    ],
                    &["stream", "start_byte", "end_byte", "sha256"],
                )),
            ),
            (
                "retest",
                nullable(object_schema(
                    vec![
                        (
                            "checkpoint_id",
                            identity_schema("Exact prior same-Work Checkpoint"),
                        ),
                        ("checkpoint_revision", json!({"type":"integer","minimum":1})),
                        ("verification_index", json!({"type":"integer","minimum":0})),
                        ("source_id", identity_schema("Prior exact Command Source")),
                        (
                            "target_relation",
                            enum_schema(
                                "Explicit compared artifact relation",
                                &["same_artifacts", "changed_artifacts"],
                            ),
                        ),
                        (
                            "rationale",
                            text_schema(
                                "What relates the retry to the earlier execution and what changed in its conditions",
                                1,
                                4096,
                            ),
                        ),
                    ],
                    &[
                        "checkpoint_id",
                        "checkpoint_revision",
                        "verification_index",
                        "source_id",
                        "target_relation",
                        "rationale",
                    ],
                )),
            ),
            (
                "outcome",
                text_schema("Original operator report quotation", 1, 16384),
            ),
            ("next_step", text_schema("Next meaningful step", 1, 16384)),
        ],
        &[
            "work_item_id",
            "source_id",
            "assertion_state",
            "outcome",
            "next_step",
        ],
    );
    schema["description"] = json!("Explicit operator check report bound to a retained Command Source; records no new execution");
    schema["properties"]["assertion_evidence"]["description"] = json!(
        "Exact retained output interval supporting the operator assertion, or null when unobserved"
    );
    let evidence = &mut schema["properties"]["assertion_evidence"]["oneOf"][0];
    evidence["properties"]["start_byte"]["description"] =
        json!("Inclusive UTF-8 byte offset in the retained stream");
    evidence["properties"]["end_byte"]["description"] =
        json!("Exclusive UTF-8 byte offset in the retained stream");
    schema["properties"]["retest"]["description"] = json!("Link an actual retry to one exact earlier same-Work check even when conditions differ. Use null when there is no identified prior execution. Declare sandbox and permission changes in the check environment. The reader determines comparability.");
    let retest = &mut schema["properties"]["retest"]["oneOf"][0];
    retest["properties"]["checkpoint_revision"]["description"] =
        json!("Exact recorded revision of the prior Checkpoint");
    retest["properties"]["verification_index"]["description"] =
        json!("Zero-based position of the prior check in that Checkpoint");
    schema
}

#[cfg(test)]
mod draft_budget_tests {
    use super::*;

    #[test]
    fn display_text_preserves_complete_structured_success_and_failure_results() {
        for error in [
            None,
            Some("receipt storage failed".to_owned()),
            Some("long error detail ".repeat(800)),
        ] {
            let is_error = error.is_some();
            let value = json!({"project_id":"project", "error":error,
                "publication":{"state":"published","analysis_snapshot":"snapshot"},
                "cleanup":{"completed":false,"remaining_count":null},
                "evidence":[{"text":"quoted \\\" 한글🙂".repeat(1024),"source_ids":["one","two"]}]});
            let result = tool_result(value.clone(), is_error);
            let decoded: Value =
                serde_json::from_slice(&serde_json::to_vec(&result).unwrap()).unwrap();
            assert_eq!(decoded["structuredContent"], value);
            assert_eq!(decoded["isError"], is_error);
            assert!(decoded["content"][0]["text"].as_str().unwrap().len() < 4200);
            let duplicated = json!({"content":[{"type":"text","text":value.to_string()}],"structuredContent":value,"isError":is_error});
            assert!(result.to_string().len() < duplicated.to_string().len());
        }
    }

    #[test]
    fn explanation_transport_boundary_and_repository_read_recovery_are_exact() {
        let limit = volicord_operations::HOST_READ_RESULT_BYTE_BUDGET;
        let empty_bytes = explanation_tool_result(json!({"text":""}))
            .unwrap()
            .to_string()
            .len();
        for size in [limit - 1, limit, limit + 1] {
            let value = json!({"text":"x".repeat(size - empty_bytes)});
            let result = explanation_tool_result(value);
            if size <= limit {
                assert_eq!(result.unwrap().to_string().len(), size);
            } else {
                let details = result.unwrap_err().details.unwrap();
                assert_eq!(details["measured_result_bytes"], size);
                assert_eq!(details["limit_bytes"], limit);
                assert_eq!(details["truncated"], false);
            }
        }
        let project = ProjectId::from_bytes([9; 16]).to_string();
        for focus in ["overview", "repository_explanation"] {
            let args = json!({"project_id":project,"requested_language":"ko-KR",
                "fixed_locale":"ko","reading_focus":focus});
            let error = repository_read_tool_result(
                json!({"text":"한글🙂".repeat(limit / 4)}),
                &args,
                |_, _, _| unreachable!("unbound output cannot begin a publication read"),
            )
            .unwrap_err();
            let wire = rpc_host_error(json!(7), error);
            assert_eq!(wire["id"], 7);
            assert!(wire.get("result").is_none());
            let details = &wire["error"]["data"];
            assert_eq!(
                details["diagnostic"],
                "explanation_transport_budget_exceeded"
            );
            assert!(details["measured_result_bytes"].as_u64().unwrap() > limit as u64);
            assert_eq!(
                details["read_only_recovery"]["cli_arguments"],
                json!([
                    "--project",
                    project,
                    "repository",
                    "explain",
                    "read",
                    "--language",
                    "ko-KR"
                ])
            );
            assert_eq!(
                details["read_only_recovery"]["viewer_arguments"],
                json!([
                    "--project",
                    project,
                    "viewer",
                    "open",
                    "--view",
                    "repository",
                    "--language",
                    "ko-KR",
                    "--locale",
                    "ko"
                ])
            );
            assert_eq!(details["read_only_recovery"]["generation_required"], false);
            assert_eq!(
                details.get("scoped_mcp_read").is_some(),
                focus == "overview"
            );
            let encoded = details.to_string();
            assert!(encoded.len() < 4096);
            assert!(!encoded.contains("한글🙂"));
        }
    }

    #[test]
    fn oversized_current_repository_result_starts_the_exact_publication() {
        let project = ProjectId::from_bytes([7; 16]);
        let analysis = "ab".repeat(32);
        let args = json!({"project_id":project.to_string(),"requested_language":"ko",
            "reading_focus":"repository_explanation"});
        let article = json!({"repository_explanation":{"explanation_state":"current",
            "provenance":{"subject":{"kind":"repository","identity":analysis},"publication_id":"pub"},
            "prose":"x".repeat(volicord_operations::HOST_READ_RESULT_BYTE_BUDGET)}});
        let result =
            repository_read_tool_result(article.clone(), &args, |id, snapshot, language| {
                assert_eq!(id, project);
                assert_eq!(snapshot.to_string(), analysis);
                assert_eq!(language, "ko");
                Ok(
                    json!({"publication_id":"pub","state":"partial","chunk":"{", "offset":0,
                "fingerprint":"fixture-fingerprint","next_offset":1}),
                )
            })
            .unwrap();
        let payload = &result["structuredContent"];
        assert_eq!(result["isError"], false);
        assert_eq!(payload["read_status"], "publication_page");
        assert!(payload.get("repository_explanation").is_none());
        assert_eq!(payload["publication_read"]["chunk"], "{");
        assert_eq!(payload["continuation"]["tool"], "explanation_read");
        assert_eq!(
            payload["continuation"]["arguments"],
            json!({"action":"page",
            "project_id":project.to_string(),"subject_kind":"repository","subject_id":analysis,
            "language":"ko","offset":1,"expected_fingerprint":"fixture-fingerprint"})
        );
        assert!(repository_read_tool_result(article, &args, |_, _, _| {
            Ok(json!({"publication_id":"replacement","state":"complete","chunk":"{}"}))
        })
        .is_err());
    }

    #[test]
    fn initial_presentation_preserves_exact_prerequisite_outcome_context() {
        use volicord_context::{QuestionDependency, QuestionTerminalOutcome as Outcome};
        let source = SourceId::from_bytes([1; 16]);
        let prerequisite = QuestionId::from_bytes([2; 16]);
        let output = question_presentation_json(
            volicord_inquiry::QuestionPresentation {
                question_id: QuestionId::from_bytes([3; 16]),
                displayed_revision: 7,
                prompt_basis: "Choose after research".into(),
                why_it_matters_now: "Research completed".into(),
                material_scope: vec!["storage".into()],
                established_facts: vec![],
                alternatives: vec![],
                trade_offs: vec![],
                uncertainty: vec![],
                known_limits: vec![],
                prerequisites: vec![QuestionDependency {
                    question_id: prerequisite,
                    required_revision: 4,
                    required_outcome: Outcome::ResolvedByResearch,
                    required_source_basis: vec![source],
                    blocked_outcomes: vec![Outcome::Deferred],
                    superseding_outcomes: vec![Outcome::OutOfScope],
                    assessment_source_basis: vec![source],
                }],
                what_the_answer_unlocks: vec!["implementation".into()],
                allowed_non_choice_dispositions: vec![NonUserQuestionOutcome::Deferred],
            },
            "exact-host-receipt".into(),
        );
        assert_eq!(output["revision"], 7);
        assert_eq!(output["presentation_receipt_id"], "exact-host-receipt");
        assert_eq!(
            output["prerequisites"][0],
            json!({
                "question_id":prerequisite.to_string(),"required_revision":4,"required_outcome":"resolved_by_research",
                "required_source_basis":[source.to_string()],"blocked_outcomes":["deferred"],
                "superseding_outcomes":["out_of_scope"],"assessment_source_basis":[source.to_string()],
            })
        );
        assert_eq!(
            output["allowed_non_choice_dispositions"],
            json!(["deferred"])
        );
        assert_eq!(
            output["recommendation_state"],
            "withheld_until_initial_response"
        );
        assert!(output.get("recommendation").is_none());
        assert!(output.get("recommendation_rationale").is_none());
    }

    #[test]
    fn oversized_complete_draft_returns_bounded_inspection_instead_of_a_retry_loop() {
        let project = ProjectId::from_bytes([1; 16]);
        let discovery = CandidateId::from_bytes([2; 16]);
        let review = CandidateId::from_bytes([3; 16]);
        let draft = json!({"judgment_templates":[{"choice_id":"long identity".repeat(10_000)}]});
        let error =
            check_materiality_draft_budget(&draft, project, discovery, Some(review)).unwrap_err();
        let details = error.details.unwrap();
        assert_eq!(
            details["next_supported_action"]["tool"],
            "candidate_inspect"
        );
        assert_eq!(
            details["next_supported_action"]["candidate_id"],
            discovery.to_string()
        );
        assert_eq!(
            details["bound_identities"]["review_candidate_id"],
            review.to_string()
        );
        let result = tool_result(json!({"details":details}), true);
        assert!(result.to_string().len() < volicord_operations::HOST_READ_RESULT_BYTE_BUDGET);
        assert_eq!(result["structuredContent"]["details"], details);
        assert!(result["content"][0]["text"].as_str().unwrap().len() < 128);
    }
}
