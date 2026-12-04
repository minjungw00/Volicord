use rusqlite::Connection;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    process::Command,
    sync::{Arc, Barrier},
    thread,
};
use tempfile::tempdir;
use volicord_context::{
    ApplicabilityScope, OperationId, Principal, PrincipalKind, TimestampMicros,
};
use volicord_host::{run_stdio, HostAdapter, HOST_TOOL_NAMES};
use volicord_inquiry::{
    BatchResponseItem, CandidateCollectionMode, CandidateCollectionScope, CandidateContent,
    CandidateDraft, CandidateKind, CandidateObservationBasis, CandidateOrigin, CandidateRetention,
    CandidateStore, CurrentHostResponse, DisplayedQuestion, ResponseMapping, SubmissionOutcome,
};
use volicord_operations::{
    CoupledArtifactAssessment, CoupledArtifactCategory, CoupledArtifactDisposition,
    CoupledArtifactReview, DiscoveredAlternativeAccounting, DiscoveredAlternativeResolution,
    EngineeringAlternative, EngineeringChoice, EngineeringChoiceDiscoveryDraft,
    EngineeringChoiceEvidenceState, EngineeringChoiceRelationship, EngineeringEffectCategory,
    LocalOperations, MaterialBoundaryConclusion, MaterialBoundaryReview,
    MaterialOutcomeOwnershipAssessment, MaterialityDimension, MaterialityDisposition,
    MaterialityReviewDraft, RuntimeLayout, WorkAuthorityBasis, WorkAuthorityBasisKind,
};
use volicord_privacy::{
    ManagedCanonicalLink, ManagedDerivedDraft, ManagedDerivedKind, ManagedDerivedState,
    PrivacyStore, ProviderIntentProvenance, ProviderOptInPolicy, ProviderRetentionPolicy,
    SecretFilteringPolicy, SourceExclusionPolicy,
};
use volicord_projections::{
    NARRATIVE_PLAN_SOURCE_TEXT_BYTE_LIMIT, RENDERED_DOCUMENT_FIELD_BYTE_LIMIT,
};

#[test]
fn canonical_forgetting_mcp_cleans_linked_local_content() {
    let (_temporary, mut adapter, project) = setup();
    let project_id = parse_project(&project);
    let target = adapter
        .operations()
        .record_user_source(
            project_id,
            "codex".into(),
            "mcp-forgetting".into(),
            "linked target".into(),
        )
        .expect("target Source");
    let unrelated = adapter
        .operations()
        .record_user_source(
            project_id,
            "codex".into(),
            "mcp-forgetting".into(),
            "unrelated target".into(),
        )
        .expect("unrelated Source");
    let target_id = parse_source_identity(&target.identity);
    let unrelated_id = parse_source_identity(&unrelated.identity);
    let related_candidate = store_forgetting_candidate(&adapter, project_id, target_id, "related");
    let unrelated_candidate =
        store_forgetting_candidate(&adapter, project_id, unrelated_id, "unrelated");
    let mut privacy =
        PrivacyStore::open(adapter.operations().layout().privacy_store()).expect("privacy store");
    let related_derived = privacy
        .record_managed_derived(forgetting_derived(project_id, target_id, "related"))
        .expect("related Derived")
        .id;
    let unrelated_derived = privacy
        .record_managed_derived(forgetting_derived(project_id, unrelated_id, "unrelated"))
        .expect("unrelated Derived")
        .id;
    drop(privacy);

    let response = call(
        &mut adapter,
        "canonical_mutate",
        json!({
            "action":"forget",
            "project_id":project,
            "record_kind":"source",
            "record_id":target.identity,
            "user_turn":"Forget this exact linked Source"
        }),
    );
    assert_eq!(response["result"]["isError"], false, "{response}");
    let result = structured(&response);
    assert_eq!(result["state"], "completed");
    assert_eq!(result["canonical_committed"], true);
    assert_eq!(result["candidate_cleanup_completed"], true);
    assert_eq!(result["managed_derived_cleanup_completed"], true);
    assert_eq!(result["residue_verified"], true);

    let candidates = CandidateStore::open(adapter.operations().layout().candidate_store())
        .expect("Candidate store");
    assert!(candidates
        .get(project_id, related_candidate)
        .expect("related Candidate")
        .content
        .is_none());
    assert!(candidates
        .get(project_id, unrelated_candidate)
        .expect("unrelated Candidate")
        .content
        .is_some());
    let targeted = call(
        &mut adapter,
        "candidate_inspect",
        json!({
            "project_id":project,"candidate_id":related_candidate.to_string()
        }),
    );
    assert_eq!(targeted["result"]["isError"], false);
    assert_eq!(
        structured(&targeted)["candidates"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        structured(&targeted)["candidates"][0]["content_cleaned"],
        true
    );
    assert!(structured(&targeted)["candidates"][0]["summary"].is_null());
    let privacy =
        PrivacyStore::open(adapter.operations().layout().privacy_store()).expect("privacy store");
    assert_eq!(
        privacy
            .get_derived(project_id, related_derived)
            .expect("related Derived")
            .state,
        ManagedDerivedState::Deleted
    );
    assert_eq!(
        privacy
            .get_derived(project_id, unrelated_derived)
            .expect("unrelated Derived")
            .state,
        ManagedDerivedState::Current
    );
}

fn store_forgetting_candidate(
    adapter: &HostAdapter,
    project_id: volicord_context::ProjectId,
    source_id: volicord_context::SourceId,
    summary: &str,
) -> volicord_inquiry::CandidateId {
    let outcome = adapter
        .operations()
        .submit_candidate(CandidateDraft {
            project_id,
            kind: CandidateKind::Observation,
            collection_mode: CandidateCollectionMode::Automatic,
            origin: CandidateOrigin {
                actor: Principal {
                    kind: PrincipalKind::Agent,
                    identity: "mcp-test-agent".into(),
                },
                subsystem: "mcp-forgetting-test".into(),
                session: Some("mcp-forgetting".into()),
                provenance_summary: "MCP forgetting fixture".into(),
            },
            collection_scope: CandidateCollectionScope {
                project_id,
                session: Some("mcp-forgetting".into()),
                source_operation: Some("fixture".into()),
                candidate_kind: CandidateKind::Observation,
            },
            observation_basis: CandidateObservationBasis {
                source_basis: vec![source_id],
                ..CandidateObservationBasis::default()
            },
            observed_at: TimestampMicros::from_unix_micros(1),
            retention: CandidateRetention {
                retained_until: None,
                basis: "retain for MCP forgetting test".into(),
            },
            content: CandidateContent {
                bounded_summary: summary.into(),
                question: None,
                engineering_choice_discovery: None,
                materiality_review: None,
                learning_deliberation: None,
            },
        })
        .expect("submit Candidate");
    match outcome {
        SubmissionOutcome::Stored(candidate) => candidate.id,
        SubmissionOutcome::CollectionDisabled { .. } => panic!("Candidate collection disabled"),
    }
}

fn forgetting_derived(
    project_id: volicord_context::ProjectId,
    source_id: volicord_context::SourceId,
    content: &str,
) -> ManagedDerivedDraft {
    ManagedDerivedDraft {
        project_id,
        kind: ManagedDerivedKind::CachedSummary,
        provider: None,
        model: None,
        purpose: "MCP forgetting fixture".into(),
        analysis_snapshot: None,
        included_sources: Vec::new(),
        canonical_links: vec![ManagedCanonicalLink::Source(source_id)],
        content: content.into(),
        uncertainty: None,
        retained_until: None,
        retention_basis: "rebuildable fixture".into(),
    }
}

fn setup() -> (tempfile::TempDir, HostAdapter, String) {
    let temporary = tempdir().expect("temporary directory");
    let repository = temporary.path().join("repository");
    fs::create_dir(&repository).expect("repository");
    let operations = LocalOperations::new(
        RuntimeLayout::new(temporary.path().join("runtime")).expect("runtime layout"),
    );
    let project = operations
        .initialize_project("Host Project", Some(&repository))
        .expect("initialize Project")
        .project
        .id
        .to_string();
    (temporary, HostAdapter::new(operations), project)
}

struct FixtureEngineeringChoice<'a> {
    id: &'a str,
    affected_scope: &'a str,
    effect_category: EngineeringEffectCategory,
}

fn record_fixture_discovery(
    adapter: &HostAdapter,
    project: &str,
    goal_context_id: &str,
    baseline_analysis_snapshot_id: &str,
    source_id: &str,
    choice: FixtureEngineeringChoice<'_>,
) -> String {
    record_fixture_discovery_with_evidence(
        adapter,
        project,
        goal_context_id,
        baseline_analysis_snapshot_id,
        source_id,
        choice,
        EngineeringChoiceEvidenceState::Sufficient,
    )
}

fn record_fixture_discovery_with_evidence(
    adapter: &HostAdapter,
    project: &str,
    goal_context_id: &str,
    baseline_analysis_snapshot_id: &str,
    source_id: &str,
    choice: FixtureEngineeringChoice<'_>,
    evidence_state: EngineeringChoiceEvidenceState,
) -> String {
    let source_id = parse_source_identity(source_id);
    let choices = vec![EngineeringChoice {
        choice_id: choice.id.into(),
        summary: choice.id.into(),
        affected_scope: vec![choice.affected_scope.into()],
        alternatives: vec![
            EngineeringAlternative {
                    material_decomposition: volicord_inquiry::MaterialDecomposition::MateriallyAtomic { rationale: "The fixture Source bounds this alternative to its stated outcome; no further product choice remains.".into(), residual_fork_closure: volicord_inquiry::ResidualForkClosure { interaction_comparisons: vec![], fixed_outcome: "The fixture alternative's stated observable consequence".into(), credible_implementations: vec!["Direct implementation preserving the stated consequence".into(), "Private helper implementation preserving the same consequence".into()], remaining_material_outcomes: vec![], source_basis: vec![source_id] } },
                alternative_id: "first".into(),
                summary: "first credible approach".into(),
                technical_consequences: vec!["first bounded consequence".into()],
            },
            EngineeringAlternative {
                    material_decomposition: volicord_inquiry::MaterialDecomposition::MateriallyAtomic { rationale: "The fixture Source bounds this alternative to its stated outcome; no further product choice remains.".into(), residual_fork_closure: volicord_inquiry::ResidualForkClosure { interaction_comparisons: vec![], fixed_outcome: "The fixture alternative's stated observable consequence".into(), credible_implementations: vec!["Direct implementation preserving the stated consequence".into(), "Private helper implementation preserving the same consequence".into()], remaining_material_outcomes: vec![], source_basis: vec![source_id] } },
                alternative_id: "second".into(),
                summary: "second credible approach".into(),
                technical_consequences: vec!["second bounded consequence".into()],
            },
        ],
        technical_consequences: vec!["the selected approach changes the work".into()],
        source_basis: vec![source_id],
        effect_categories: vec![choice.effect_category],
        relationship: EngineeringChoiceRelationship::Independent,
        evidence_state,
    }];
    let material_boundary_review = complete_material_boundary_review(&choices, source_id);
    let discovery = adapter
        .operations()
        .record_engineering_choice_discovery(EngineeringChoiceDiscoveryDraft {
            interaction_review: outside_interactions(source_id),
            project_id: parse_project(project),
            goal_context_id: parse_context_identity(goal_context_id),
            baseline_analysis_snapshot_id:
                volicord_repository_intelligence::AnalysisSnapshotId::from_hex(
                    baseline_analysis_snapshot_id,
                )
                .expect("baseline Analysis Snapshot identity"),
            session: "mcp-mechanical-discovery-fixture".into(),
            source_operation: "engineering-choice-discovery-fixture".into(),
            summary: format!("discover {}", choice.id),
            choices,
            material_boundary_review,
        })
        .expect("mechanical host discovery fixture");
    discovery.discovery_candidate_id.to_string()
}

fn complete_material_boundary_review(
    choices: &[EngineeringChoice],
    source_id: volicord_context::SourceId,
) -> Vec<MaterialBoundaryReview> {
    EngineeringEffectCategory::ALL
        .into_iter()
        .map(|effect_category| {
            let choice_ids = choices
                .iter()
                .filter(|choice| choice.effect_categories.contains(&effect_category))
                .map(|choice| choice.choice_id.clone())
                .collect::<Vec<_>>();
            MaterialBoundaryReview {
                reviewed_outcomes: vec![format!(
                    "Fixture observable behavior within {effect_category:?}"
                )],
                effect_category,
                conclusion: if choice_ids.is_empty() {
                    MaterialBoundaryConclusion::NoIndependentFork {
                        basis: volicord_inquiry::NoIndependentForkBasis::OutsideAffectedScope,
                        rationale: "the fixture has no independent outcome in this category".into(),
                    }
                } else {
                    MaterialBoundaryConclusion::RepresentedByChoices { choice_ids }
                },
                source_basis: vec![source_id],
            }
        })
        .collect()
}

fn complete_material_boundary_review_json(
    source_id: &str,
    represented: &[(&str, &[&str])],
) -> Value {
    let categories = [
        "public_api_shape_or_semantics",
        "compatibility",
        "failure_or_error_semantics",
        "persistence_or_lifetime",
        "privacy_or_disclosure",
        "security",
        "user_visible_behavior_or_default",
        "performance_or_resource_behavior",
        "concurrency_or_operability",
        "maintenance_or_support",
        "implementation_internal",
    ];
    Value::Array(
        categories
            .into_iter()
            .map(|effect_category| {
                let conclusion = represented
                    .iter()
                    .find(|(category, _)| *category == effect_category)
                    .map_or_else(
                        || {
                            json!({
                                "state":"no_independent_fork", "basis":"outside_affected_scope",
                                "rationale":"The bounded fixture has no separate material outcome in this category."
                            })
                        },
                        |(_, choice_ids)| {
                            json!({"state":"represented_by_choices","choice_ids":choice_ids})
                        },
                    );
                json!({
                    "effect_category":effect_category, "reviewed_outcomes":[format!("Fixture observable behavior within {effect_category}")],
                    "conclusion":conclusion,
                    "source_ids":[source_id],
                })
            })
            .collect(),
    )
}

fn unresolved_alternative_accounting(
    choice_id: &str,
    alternative_ids: &[&str],
    source_id: &Value,
) -> Value {
    Value::Array(
        alternative_ids
            .iter()
            .map(|alternative_id| {
                json!({
                    "choice_id":choice_id,
                    "alternative_id":alternative_id,
                    "status":"unresolved",
                    "rationale":"this exact discovered alternative remains credible within the current authority boundary",
                    "source_ids":[source_id],
                })
            })
            .collect(),
    )
}

fn fill_draft_variant(
    variants: &[Value],
    discriminator_field: &str,
    discriminator_value: &str,
    semantic_fields: Value,
) -> Value {
    let variant = variants
        .iter()
        .find(|variant| {
            variant["bounded_allowed_values"][discriminator_field] == discriminator_value
        })
        .expect("draft variant");
    let mut result = variant["bounded_allowed_values"]
        .as_object()
        .expect("bounded allowed values")
        .clone();
    result.extend(
        semantic_fields
            .as_object()
            .expect("semantic fields")
            .clone(),
    );
    for required in variant["required_fields"]
        .as_array()
        .expect("required fields")
        .iter()
        .filter_map(Value::as_str)
    {
        assert!(
            result.contains_key(required),
            "missing {required}: {variant}"
        );
    }
    for forbidden in variant["forbidden_fields"]
        .as_array()
        .expect("forbidden fields")
        .iter()
        .filter_map(Value::as_str)
    {
        assert!(!result.contains_key(forbidden), "forbidden {forbidden}");
    }
    Value::Object(result)
}

fn draft_learning_value(draft: &Value, state: &str, semantic_fields: Value) -> Value {
    fill_draft_variant(
        draft["learning_value_input_alternatives"]
            .as_array()
            .expect("learning-value alternatives"),
        "state",
        state,
        semantic_fields,
    )
}

fn draft_learning_participation(draft: &Value, state: &str, semantic_fields: Value) -> Value {
    fill_draft_variant(
        draft["learning_participation"]["input_alternatives"]
            .as_array()
            .expect("learning-participation alternatives"),
        "state",
        state,
        semantic_fields,
    )
}

fn discretion_counterfactuals(choice: &str, alternatives: &[&str], source: &Value) -> Value {
    json!(alternatives.iter().map(|alternative| json!({
        "choice_id":choice, "alternative_id":alternative, "externally_observable":false,
        "observation_rationale":"Both alternatives preserve caller behavior; only private organization changes.",
        "source_id":source,
        "source_supported_boundary":"The current fixture source fixes public results and permits either private mechanism."
    })).collect::<Vec<_>>())
}

fn draft_judgment(
    draft: &Value,
    choice_id: &str,
    variant_id: &str,
    semantic_fields: Value,
) -> Value {
    let template = draft["judgment_templates"]
        .as_array()
        .expect("judgment templates")
        .iter()
        .find(|template| template["discovery_owned"]["choice_id"] == choice_id)
        .expect("choice template");
    assert!(draft["legal_judgment_variant_ids"]
        .as_array()
        .expect("legal judgment variants")
        .iter()
        .any(|candidate| candidate == variant_id));
    let contract = draft["judgment_contracts"]
        .as_array()
        .expect("judgment contracts")
        .iter()
        .find(|contract| contract["variant_id"] == variant_id)
        .expect("judgment contract");
    let mut result = template["caller_owned_judgment"]["prefilled_fields"]
        .as_object()
        .expect("prefilled judgment fields")
        .clone();
    result.extend(
        contract["bounded_allowed_values"]
            .as_object()
            .expect("bounded judgment values")
            .clone(),
    );
    result.extend(
        semantic_fields
            .as_object()
            .expect("judgment semantic fields")
            .clone(),
    );
    result.entry("authority_counterfactual").or_insert_with(|| {
        json!("The exact outcome, Goal alternatives, and selecting authority or authority gap were evaluated for this fixture.")
    });
    result
        .entry("materially_varying_outcomes")
        .or_insert_with(|| json!(["the bounded fixture outcome selected by the alternatives"]));
    let contains_user_owned_outcome = !matches!(
        variant_id,
        "repository_or_environment_fact"
            | "agent_owned_implementation_choice"
            | "exploratory_uncertainty_research_required"
            | "exploratory_uncertainty_prototype_required"
            | "exploratory_uncertainty_deferred"
            | "exploratory_uncertainty_resolved"
    );
    result
        .entry("contains_user_owned_outcome")
        .or_insert_with(|| json!(contains_user_owned_outcome));
    result.entry("user_owned_outcomes").or_insert_with(|| {
        if contains_user_owned_outcome {
            json!(["the bounded user-owned fixture policy"])
        } else {
            json!([])
        }
    });
    result
        .entry("ownership_rationale")
        .or_insert_with(|| json!("The fixture explicitly assesses who owns the varying outcome."));
    if !contains_user_owned_outcome {
        result
            .entry("bounded_implementation_discretion_rationale")
            .or_insert_with(|| {
                json!("Every remaining alternative stays inside the settled fixture behavior.")
            });
    }
    result
        .entry("ownership_source_ids")
        .or_insert_with(|| json!(draft["current_goal"]["current_host_user_turn_source_ids"]));
    if !result.contains_key("alternative_accounting") {
        let contract_reference = result
            .get("contract_basis")
            .and_then(Value::as_array)
            .and_then(|values| values.first())
            .and_then(Value::as_str);
        let decision_id = result
            .get("decision_ids")
            .and_then(Value::as_array)
            .and_then(|values| values.first())
            .and_then(Value::as_str)
            .or_else(|| result.get("resolution_decision_id").and_then(Value::as_str));
        let source_ids = template["discovery_owned"]["source_ids"].clone();
        let alternatives = template["discovery_owned"]["alternative_ids"]
            .as_array()
            .expect("discovered alternatives");
        let accounting = Value::Array(
            alternatives
                .iter()
                .enumerate()
                .map(|(index, alternative)| {
                    let alternative_id = alternative.clone();
                    if index == 0
                        && matches!(
                            variant_id,
                            "repository_or_environment_fact"
                                | "settled_authority_by_contract"
                                | "settled_authority_by_decision"
                                | "settled_authority_by_contract_and_decision"
                                | "resolved_user_owned_outcome"
                        )
                    {
                        json!({"choice_id":choice_id,"alternative_id":alternative_id,"status":"selected","rationale":"the exact fixture authority selects this alternative","source_ids":source_ids})
                    } else if variant_id == "repository_or_environment_fact" {
                        json!({"choice_id":choice_id,"alternative_id":alternative_id,"status":"eliminated_by_repository_or_environment_fact","rationale":"the exact repository fact excludes this alternative","source_ids":source_ids})
                    } else if variant_id.starts_with("settled_authority")
                        && contract_reference.is_some()
                    {
                        let reference = contract_reference.unwrap_or_default();
                        json!({"choice_id":choice_id,"alternative_id":alternative_id,"status":"eliminated_by_accepted_contract","contract_reference":reference,"rationale":"the exact accepted contract excludes this alternative","source_ids":source_ids})
                    } else if (variant_id.starts_with("settled_authority")
                        || variant_id == "resolved_user_owned_outcome")
                        && decision_id.is_some()
                    {
                        let identity = decision_id.unwrap_or_default();
                        json!({"choice_id":choice_id,"alternative_id":alternative_id,"status":"eliminated_by_applicable_decision","decision_id":identity,"rationale":"the exact applicable Decision excludes this alternative","source_ids":source_ids})
                    } else {
                        json!({"choice_id":choice_id,"alternative_id":alternative_id,"status":"unresolved","rationale":"this discovered alternative remains credible on the current authority basis","source_ids":source_ids})
                    }
                })
                .collect(),
        );
        result.insert("alternative_accounting".into(), accounting);
    }
    if result.contains_key("authority_coverage") {
        let source = &template["discovery_owned"]["source_ids"][0];
        let role = if let Some(reference) = result
            .get("contract_basis")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
        {
            json!({"kind":"accepted_contract", "contract_reference":reference})
        } else if let Some(id) = result
            .get("decision_ids")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
        {
            json!({"kind":"applicable_decision", "decision_id":id})
        } else {
            json!({"kind":"unique_mechanical_fact"})
        };
        result.entry("authority_source_evidence").or_insert(json!([{
            "source_id":source, "role":role,
            "rationale":"The current fixture source explicitly requires the exact outcome and excludes the other alternatives as described in their accounting."
        }]));
    }
    if result["contains_user_owned_outcome"] == false {
        let proofs = result["alternative_accounting"].as_array().expect("accounts").iter().map(|a| json!({
            "choice_id":a["choice_id"], "alternative_id":a["alternative_id"], "externally_observable":false,
            "observation_rationale":"The fixture alternatives retain the same caller behavior and differ in private organization.",
            "source_id":result["ownership_source_ids"][0],
            "source_supported_boundary":"The current fixture source fixes caller behavior and leaves private organization unconstrained."
        })).collect::<Vec<_>>();
        result
            .entry("discretion_counterfactuals")
            .or_insert(json!(proofs));
    }
    let assessment = json!({"state":"assessed", "independent_user_authority":result["contains_user_owned_outcome"],
        "rationale":"Without the educational request, the cited fixture contract grants the product ownership or private discretion explicitly assessed above.",
        "source_ids":result["ownership_source_ids"]});
    result.entry("learning_authority").or_insert(assessment);
    for required in contract["required_fields"]
        .as_array()
        .expect("required judgment fields")
        .iter()
        .filter_map(Value::as_str)
    {
        assert!(
            result.contains_key(required),
            "missing {required}: {contract}"
        );
    }
    for forbidden in contract["forbidden_fields"]
        .as_array()
        .expect("forbidden judgment fields")
        .iter()
        .filter_map(Value::as_str)
    {
        assert!(!result.contains_key(forbidden), "forbidden {forbidden}");
    }
    Value::Object(result)
}

fn draft_request(
    draft: &Value,
    rationale: &str,
    learning_participation: Value,
    judgments: Vec<Value>,
) -> Value {
    let mut request = draft["record_request"]["prefilled_fields"]
        .as_object()
        .expect("prefilled request fields")
        .clone();
    request.insert("rationale".into(), json!(rationale));
    if request.get("action").and_then(Value::as_str) == Some("record") {
        request.insert(
            "behavioral_context_basis".into(),
            json!({
                "context_item_ids":[],
                "completeness_rationale":"this fixture has no consequential non-Goal Context"
            }),
        );
    }
    request.insert("learning_participation".into(), learning_participation);
    request.insert("judgments".into(), Value::Array(judgments));
    Value::Object(request)
}

fn record_host_question_decision(
    adapter: &mut HostAdapter,
    project: &str,
    source_id: &str,
    materiality_basis: Option<(&str, &str)>,
    delegation: bool,
) -> String {
    let submit = match materiality_basis {
        Some((review_candidate_id, dimension_id)) => json!({
            "action":"submit_question_from_materiality",
            "project_id":project,
            "review_candidate_id":review_candidate_id,
            "dimension_id":dimension_id,
            "research_state":"ready_to_ask",
            "research_state_basis":"Repository facts cannot select the remaining outcome",
            "retention_basis":"Retain through the explicit response",
            "bounded_summary":"Bounded materiality authority fixture",
            "prompt":"Who should choose the bounded implementation outcome?",
            "why_now":"The current review requires exact authority",
            "alternatives":[
                {"key":"first","label":"First approach","consequence":"Use the first bounded approach"},
                {"key":"second","label":"Second approach","consequence":"Use the second bounded approach"}
            ],
            "recommendation_key":"first",
            "recommendation_rationale":"The first approach has the smaller bounded cost",
            "duplicate_basis":"No current Question covers this dimension",
            "presentation_order":1
        }),
        None => json!({
            "action":"submit_question",
            "project_id":project,
            "source_ids":[source_id],
            "source_operation":"settled Decision fixture",
            "affected_scope":["src/lib.rs"],
            "bounded_summary":"Pre-existing bounded authority fixture",
            "prompt":"Which existing bounded approach should apply?",
            "why_now":"The choice establishes reusable current authority",
            "alternatives":[
                {"key":"first","label":"First approach","consequence":"Use the first bounded approach"},
                {"key":"second","label":"Second approach","consequence":"Use the second bounded approach"}
            ],
            "recommendation_key":"first",
            "recommendation_rationale":"The first approach has the smaller bounded cost",
            "research_state":"ready_to_ask",
            "research_state_basis":"Repository research is complete",
            "duplicate_basis":"No current Question covers this scope",
            "materiality_rationale":"The bounded outcome is materially distinct",
            "retention_basis":"Retain through the explicit response",
            "presentation_order":1
        }),
    };
    let submitted = structured(&call(adapter, "candidate_manage", submit)).clone();
    let candidate_id = submitted["candidate_id"]
        .as_str()
        .expect("Question Candidate identity");
    let promoted = structured(&call(
        adapter,
        "candidate_manage",
        json!({"action":"promote_question","project_id":project,"candidate_id":candidate_id}),
    ))
    .clone();
    let question_id = promoted["question_id"].as_str().expect("Question identity");
    let frontier = structured(&call(
        adapter,
        "inquiry_frontier",
        json!({"project_id":project}),
    ))
    .clone();
    let displayed = frontier["questions"]
        .as_array()
        .expect("frontier Questions")
        .iter()
        .find(|question| question["identity"] == question_id)
        .expect("displayed Question");
    let revision = displayed["revision"].as_u64().expect("Question revision");
    let presentation_receipt_id = displayed["presentation_receipt_id"]
        .as_str()
        .expect("presentation receipt");
    if delegation {
        let turn = "I delegate this displayed bounded choice to the implementation owner";
        let source = adapter
            .operations()
            .record_user_source(
                parse_project(project),
                "codex".into(),
                "host-materiality-contract".into(),
                turn.into(),
            )
            .expect("delegation response Source");
        let result = adapter
            .operations()
            .record_inquiry_responses(
                parse_project(project),
                vec![BatchResponseItem {
                    operation_id: OperationId::from_bytes([73; 16]),
                    response: CurrentHostResponse {
                        project_id: parse_project(project),
                        source_id: parse_source_identity(&source.identity),
                        host: "codex".into(),
                        session: "host-materiality-contract".into(),
                        turn: turn.into(),
                        displayed: DisplayedQuestion {
                            question_id: parse_question_identity(question_id),
                            revision,
                            alternative_keys: vec!["first".into(), "second".into()],
                        },
                        mapping: ResponseMapping::ExplicitDelegation {
                            delegate_to: "implementation-owner".into(),
                            user_rationale: Some("Choose within the displayed scope".into()),
                        },
                        work_scope: volicord_context::DecisionWorkScope::Unresolved,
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
            .expect("record delegation Decision");
        assert!(result.all_succeeded());
    } else {
        let decision = call(
            adapter,
            "decision_record",
            json!({
                "project_id":project,
                "question_id":question_id,
                "question_revision":revision,
                "presentation_receipt_id":presentation_receipt_id,
                "alternative_key":"first",
                "work_scope":"unresolved",
                "user_turn":"Use the first displayed bounded approach"
            }),
        );
        assert_eq!(decision["result"]["isError"], false, "{decision}");
        let basis = adapter
            .operations()
            .canonical_basis(parse_project(project))
            .expect("canonical Decision basis");
        assert!(
            basis
                .active_decisions
                .iter()
                .find(|d| d.decision.question_id.to_string() == question_id)
                .expect("recorded choice without a supplied reason")
                .decision
                .user_rationale
                .is_none(),
            "the service does not invent a reason from the choice or recommendation"
        );
    }
    adapter
        .operations()
        .canonical_basis(parse_project(project))
        .expect("canonical basis")
        .active_decisions
        .iter()
        .find(|decision| decision.decision.question_id.to_string() == question_id)
        .expect("active Decision")
        .decision
        .id
        .to_string()
}

#[test]
fn mcp_rediscovery_requires_its_own_review_and_pre_write_closure() {
    exercise_mcp_rediscovery(false);
}

#[test]
fn mcp_unreviewed_timestamp_preservation_requires_temporal_rediscovery() {
    exercise_mcp_rediscovery(true);
}

fn exercise_mcp_rediscovery(temporal: bool) {
    let (_temporary, mut adapter, project) = setup();
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({
            "project_id":project, "user_turn":"Implement the bounded behavior",
            "role":"goal","work_transition":"start_new", "statement":"Implement the bounded behavior"
        }),
    ))
    .clone();
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let source = &analyzed["repository_source_id"];
    let mut discovery_request = json!({
        "project_id":project, "goal_context_id":goal["context_item_id"],
        "baseline_analysis_snapshot_id":analyzed["analysis_snapshot_id"],
        "source_operation":"bounded materiality inspection", "summary":"Inspect the bounded outcome",
        "choices":[{
            "choice_id":"bounded-choice", "summary":"Choose bounded behavior",
            "affected_scope":["src/lib.rs"],
            "alternatives":(["first", "second"].map(|id| json!({
                "alternative_id":id, "summary":format!("{id} approach"),
                "technical_consequences":[format!("{id} bounded consequence")],
                "material_decomposition":{"state":"materially_atomic", "rationale":"The source bounds this consequence",
                    "residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":format!("{id} bounded outcome"),
                        "credible_implementations":["Inline implementation", "Private helper preserving the same behavior"],
                        "remaining_material_outcomes":[], "source_basis":[source]}}
            }))),
            "technical_consequences":["The alternatives affect bounded behavior"], "source_ids":[source],
            "effect_categories":["public_api_shape_or_semantics"],
            "relationship":{"state":"independent"}, "evidence_state":"sufficient"
        }],
        "interaction_review":outside_interactions_json(source.as_str().expect("Source")),
                "material_boundary_review":complete_material_boundary_review_json(source.as_str().expect("Source"), &[("public_api_shape_or_semantics", &["bounded-choice"])])
    });
    let mut old_review = Value::Null;
    let mut old_discovery = Value::Null;
    for round in 1..=2 {
        discovery_request["summary"] = json!(format!("Bounded outcome discovery {round}"));
        let discovered = structured(&call(
            &mut adapter,
            "engineering_choice_discovery",
            discovery_request.clone(),
        ))
        .clone();
        assert_eq!(
            discovered["workflow"]["stage"], "materiality_review",
            "{discovered}"
        );
        assert_eq!(
            discovered["workflow"]["required_next_action"],
            json!({"tool":"materiality_review", "action":"record"})
        );
        assert_eq!(discovered["workflow"]["blocks_ordinary_work"], true);
        let discovery_id = &discovered["discovery_candidate_id"];
        assert_eq!(
            discovered["workflow"]["input_guidance"]["draft_call"]
                ["engineering_choice_discovery_candidate_id"],
            *discovery_id
        );
        let draft = structured(&call(&mut adapter, "materiality_review", json!({
            "action":"draft", "project_id":project, "engineering_choice_discovery_candidate_id":discovery_id
        }))).clone();
        assert_eq!(
            draft["record_request"]["prefilled_fields"]["action"],
            "record"
        );
        assert_eq!(
            draft["record_request"]["prefilled_fields"]
                ["engineering_choice_discovery_candidate_id"],
            *discovery_id
        );
        let judgment = draft_judgment(
            &draft,
            "bounded-choice",
            "settled_authority_by_contract",
            json!({
                "basis_summary":"The accepted source settles this exact outcome",
                "authority_coverage":"The complete bounded behavior",
                "unique_outcome_rationale":"The accepted requirement eliminates the other outcome",
                "contract_basis":["fixture accepted behavior"],
                "learning_value":{"state":"routine", "rationale":"No separate learning opportunity"}
            }),
        );
        let request = draft_request(
            &draft,
            "Review the current discovery",
            json!({"state":"inactive"}),
            vec![judgment],
        );
        let recorded = structured(&call(&mut adapter, "materiality_review", request)).clone();
        assert_eq!(
            recorded["workflow"]["stage"], "materiality_review",
            "{recorded}"
        );
        assert_eq!(recorded["workflow"]["blocks_ordinary_work"], true);
        let bound = structured(&bind_recorded_scope(
            &mut adapter,
            &recorded,
            &["src/lib.rs"],
        ))
        .clone();
        assert_eq!(bound["workflow"]["stage"], "ready_for_work", "{bound}");
        assert_eq!(bound["workflow"]["blocks_ordinary_work"], false);
        if round == 1 {
            old_review = recorded["review_candidate_id"].clone();
            old_discovery = discovery_id.clone();
            let mut report = bound["executable_work_scope"]["coupled_artifact_review"].clone();
            report["materiality_closure"] = json!({
                "state":"no_new_material_outcome",
                "commitments":[{"commitment_id":"batch-durability","description":"Prevalidate safe then unsafe statements as a whole input and persist nothing","repository_paths":["src/lib.rs"],"temporal_effect":{"state":"no_temporal_change","outcome_id":"fixture-TemporalAndLifetime","result_id":"unchanged","rationale":"This fixture makes no temporal selection and preserves the current temporal results."},
                "outcome_binding":{"state":"reviewed_interaction","outcome_id":"unreviewed-batch-durability","result_id":"no-writes"}}],
                "rationale":"Attempt to associate this concrete durable commitment with current reviewed authority"
            });
            if temporal {
                let commitment = &mut report["materiality_closure"]["commitments"][0];
                commitment["description"] = json!(
                    "Preserve original timestamp and lifetime while re-signing with the newest key"
                );
                commitment["temporal_effect"] = json!({"state":"reviewed_temporal_outcome","outcome_id":"unreviewed-rotation-age","result_id":"preserved"});
                // A valid broader choice cannot absorb an unreviewed temporal result.
                commitment["outcome_binding"] = json!({"state":"reviewed_choice","dimension_id":"bounded-choice","choice_id":"bounded-choice","alternative_id":"first"});
                assert_eq!(
                    draft["pre_write_materiality_closure"]["temporal_effect_variants"]
                        .as_array()
                        .expect("temporal variants")
                        .len(),
                    2
                );
                assert!(
                    draft["pre_write_materiality_closure"]["reviewed_interactions"]
                        .as_array()
                        .expect("interaction identities")
                        .iter()
                        .any(|review| review["axis"] == "temporal_and_lifetime")
                );
            }
            let pending = structured(&call(&mut adapter, "materiality_review", json!({
                "action":"inspect", "project_id":project, "review_candidate_id":old_review,
                "goal_context_id":goal["context_item_id"], "baseline_analysis_snapshot_id":analyzed["analysis_snapshot_id"],
                "paths":["src/lib.rs"], "components":[], "work_contexts":[], "met_revisit_triggers":[],
                "coupled_artifact_review":report
            }))).clone();
            assert_eq!(
                pending["workflow"]["stage"], "engineering_choice_discovery",
                "{pending}"
            );
            assert_eq!(pending["workflow"]["blocks_ordinary_work"], true);
            assert!(pending["executable_work_scope"].is_null());
            assert!(pending["pending_pre_write_reassessment"].is_object());
            assert_eq!(
                pending["pending_pre_write_reassessment"]["coupled_artifact_review"]
                    ["materiality_closure"]["state"],
                "new_material_outcome"
            );
        } else {
            let identities = bound["workflow"]["satisfied_basis_identities"]
                .as_array()
                .expect("basis identities");
            for (kind, identity) in [
                ("engineering_choice_discovery_candidate", discovery_id),
                (
                    "materiality_review_candidate",
                    &recorded["review_candidate_id"],
                ),
            ] {
                assert!(identities
                    .iter()
                    .any(|basis| basis["kind"] == kind && basis["identity"] == *identity));
            }
            assert!(
                !identities
                    .iter()
                    .any(|basis| basis["identity"] == old_review
                        || basis["identity"] == old_discovery)
            );
            let retained = structured(&call(
                &mut adapter,
                "candidate_inspect",
                json!({"project_id":project}),
            ))
            .clone();
            let old = retained["candidates"]
                .as_array()
                .expect("candidates")
                .iter()
                .find(|candidate| candidate["identity"] == old_review)
                .expect("old review remains inspectable");
            assert!(old["materiality_review"]["pending_pre_write_reassessment"].is_object());
            assert!(old["materiality_review"]["executable_work_scope"].is_null());
        }
    }
}

#[test]
fn mcp_workflow_guides_material_question_to_explicit_decision_and_ready_work() {
    let (temporary, mut adapter, project) = setup();
    let goal = call(
        &mut adapter,
        "context_record",
        json!({
            "project_id":project,
            "user_turn":"Teach me through the choices. Decide the user-visible failure mode, then implement it",
            "role":"goal","work_transition":"start_new",
            "statement":"Decide the user-visible failure mode, then implement it",
        }),
    );
    let goal = structured(&goal);
    assert_eq!(goal["workflow"]["stage"], "repository_baseline");
    assert_eq!(
        goal["workflow"]["required_next_action"]["tool"],
        "repository_analyze"
    );
    let goal_context_id = goal["context_item_id"].as_str().expect("Goal identity");
    let goal_source_id = goal["source_id"].as_str().expect("Goal Source identity");

    let analyzed = call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    );
    let analyzed = structured(&analyzed);
    assert_eq!(
        analyzed["workflow"]["stage"],
        "engineering_choice_discovery"
    );
    assert_eq!(
        analyzed["workflow"]["disposition"],
        "engineering_choice_discovery_required"
    );
    let baseline = analyzed["analysis_snapshot_id"]
        .as_str()
        .expect("baseline identity");
    let repository_source_id = analyzed["repository_source_id"]
        .as_str()
        .expect("repository Source identity");
    let discovery_id = record_fixture_discovery(
        &adapter,
        &project,
        goal_context_id,
        baseline,
        repository_source_id,
        FixtureEngineeringChoice {
            id: "failure-mode",
            affected_scope: "mcp-errors",
            effect_category: EngineeringEffectCategory::FailureOrErrorSemantics,
        },
    );

    let review = call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"record",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
            "rationale":"The failure mode is independently user-visible and user-owned.",
            "learning_participation":{"state":"active","user_turn_source_id":goal_source_id,"verbatim_statement":"Teach me through the choices"},
            "judgments":[{
                "choice_id":"failure-mode",
                "disposition":"unresolved_user_owned_outcome",
                "learning_value":{"state":"deliberation_worthy","rationale":"Failure semantics are worth learning, but user authority takes priority.","consequence_significance":["Callers observe different failures"],"transferable_principles":["Error contracts are API contracts"],"non_obvious_trade_offs":["More diagnostic detail can expose implementation structure"],"interruption_counterfactual":"Without participation, the requested understanding of public error contracts would be lost.","participation_scope_alignment":"The Goal asks to learn through meaningful public behavior choices."},
                "basis_summary":"No accepted authority selects the outcome",
                "authority_counterfactual":"Failure behavior varies materially, the Goal permits multiple outcomes, and no exact authority selects among them.",
                "materially_varying_outcomes":["the public failure contract and disclosure behavior"],
                "contains_user_owned_outcome":true,
                "user_owned_outcomes":["the public failure policy"],
                "ownership_rationale":"callers observe materially different product behavior",
                "ownership_source_ids":[repository_source_id],
                "alternative_accounting":unresolved_alternative_accounting("failure-mode", &["first","second"], &json!(repository_source_id))
            }]
        }),
    );
    let review = structured(&review);
    assert_eq!(
        review["workflow"]["stage"], "question_candidate",
        "{review}"
    );
    assert_eq!(
        review["workflow"]["required_next_action"]["action"],
        "submit_question_from_materiality"
    );
    assert_eq!(
        review["workflow"]["required_next_action"]["tool"],
        "question_candidate"
    );
    let unresolved_candidates = structured(&call(
        &mut adapter,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    assert!(!unresolved_candidates["candidates"]
        .as_array()
        .expect("Candidate array")
        .iter()
        .any(|candidate| candidate["learning_deliberation"].is_object()));
    let review_id = review["review_candidate_id"]
        .as_str()
        .expect("review Candidate identity");

    let rejected_transition = call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"submit_question_from_materiality",
            "project_id":project,
            "review_candidate_id":review_id,
            "dimension_id":"failure-mode"
        }),
    );
    assert_eq!(rejected_transition["result"]["isError"], true);
    adapter
        .operations()
        .record_user_source(
            parse_project(&project),
            "codex".into(),
            "plain-chat-fallback".into(),
            "Use the structured error".into(),
        )
        .expect("plain chat Source");
    let review_candidate_id = adapter
        .operations()
        .candidate_basis(parse_project(&project))
        .expect("Candidate basis after rejected transition")
        .candidates
        .into_iter()
        .find(|candidate| candidate.id.to_string() == review_id)
        .expect("review Candidate after rejected transition")
        .id;
    let still_blocked = adapter
        .operations()
        .workflow_for_review_candidate(parse_project(&project), review_candidate_id)
        .expect("workflow after rejected transition");
    assert_eq!(
        still_blocked.stage,
        volicord_operations::WorkflowStage::QuestionCandidate
    );
    assert_eq!(
        still_blocked.disposition,
        volicord_operations::WorkflowDisposition::QuestionRequired
    );
    assert!(still_blocked.blocks_ordinary_work);
    assert!(adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .expect("canonical basis after failed transition")
        .active_decisions
        .is_empty());

    let candidate = call(
        &mut adapter,
        "question_candidate",
        json!({
            "action":"submit_question_from_materiality",
            "project_id":project,
            "review_candidate_id":review_id,
            "dimension_id":"failure-mode",
            "research_state":"ready_to_ask",
            "research_state_basis":"Repository facts cannot choose the user-owned outcome",
            "retention_basis":"Retain through explicit resolution",
            "bounded_summary":"User-visible failure-mode choice",
            "prompt":"Which failure mode should users observe?",
            "why_now":"Implementation would otherwise choose the outcome",
            "alternatives":[
                {"key":"structured","label":"Structured error","consequence":"Return bounded structured guidance"},
                {"key":"plain","label":"Plain error","consequence":"Return only error text"}
            ],
            "recommendation_key":"structured",
            "recommendation_rationale":"Structured guidance is actionable",
            "duplicate_basis":"No current Question covers this dimension",
            "presentation_order":1
        }),
    );
    let candidate = structured(&candidate);
    assert_eq!(
        candidate["workflow"]["disposition"], "candidate_promotion_required",
        "{candidate}"
    );
    let candidate_id = candidate["candidate_id"]
        .as_str()
        .expect("Question Candidate identity");
    assert_eq!(
        candidate["workflow"]["required_next_action"]["tool"],
        "question_candidate"
    );
    let refused = call(
        &mut adapter,
        "question_candidate",
        json!({
            "action":"delete","project_id":project,"candidate_id":candidate_id,"basis":"fixture"
        }),
    );
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    assert_eq!(
        structured(&refused)["details"]["diagnostic"],
        "aggregate_schema_validation"
    );

    let promoted = call(
        &mut adapter,
        "question_candidate",
        json!({"action":"promote_question","project_id":project,"candidate_id":candidate_id}),
    );
    let promoted = structured(&promoted);
    assert_eq!(
        promoted["workflow"]["required_next_action"]["tool"],
        "inquiry_frontier"
    );
    let question_id = promoted["question_id"].as_str().expect("Question identity");

    let frontier = call(
        &mut adapter,
        "inquiry_frontier",
        json!({"project_id":project}),
    );
    let frontier = structured(&frontier);
    assert_eq!(frontier["workflow"]["stage"], "decision");
    assert_eq!(
        frontier["workflow"]["required_next_action"]["tool"],
        "decision_record"
    );
    let revision = frontier["questions"][0]["revision"]
        .as_u64()
        .expect("Question revision");
    let presentation_receipt_id = frontier["questions"][0]["presentation_receipt_id"]
        .as_str()
        .expect("presentation receipt");
    assert!(frontier["questions"][0].get("recommendation").is_none());
    assert_eq!(
        frontier["questions"][0]["recommendation_state"],
        "withheld_until_initial_response"
    );

    let decision = call(
        &mut adapter,
        "decision_record",
        json!({
            "project_id":project,
            "question_id":question_id,
            "question_revision":revision,
            "presentation_receipt_id":presentation_receipt_id,
            "alternative_key":"structured",
            "work_scope":"unresolved",
            "user_turn":"Use the structured error. It lets callers inspect the failure without parsing prose.",
            "user_rationale":"It lets callers inspect the failure without parsing prose.",
        }),
    );
    let decision = structured(&decision);
    assert_eq!(
        decision["post_choice_agent_feedback"]["recommendation"],
        "structured"
    );
    assert_eq!(
        decision["post_choice_agent_feedback"]["rationale"],
        "Structured guidance is actionable"
    );
    assert_eq!(
        decision["workflow"]["disposition"],
        "review_revision_required"
    );
    let canonical = adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .expect("canonical basis");
    let decision_id = canonical
        .active_decisions
        .iter()
        .find(|decision| decision.decision.question_id.to_string() == question_id)
        .expect("active Decision")
        .decision
        .id
        .to_string();
    assert_eq!(
        canonical
            .active_decisions
            .iter()
            .find(|d| d.decision.id.to_string() == decision_id)
            .expect("recorded Decision")
            .decision
            .user_rationale
            .as_deref(),
        Some("It lets callers inspect the failure without parsing prose.")
    );

    let revision_draft = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"draft",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
        }),
    ))
    .clone();
    assert_eq!(revision_draft["record_request"]["action"], "revise");
    assert_eq!(
        revision_draft["record_request"]["prefilled_fields"]["review_candidate_id"],
        review_id
    );
    let revised_learning = draft_learning_value(
        &revision_draft,
        "deliberation_worthy",
        json!({
            "rationale":"The learning value remains meaningful while the canonical Decision resolves user authority.",
            "consequence_significance":["Callers observe different failures"],
            "transferable_principles":["Error contracts are API contracts"],
            "non_obvious_trade_offs":["More diagnostic detail can expose implementation structure"],
            "interruption_counterfactual":"Without participation, the requested understanding of public error contracts would be lost.",
            "participation_scope_alignment":"The Goal asks to learn through meaningful public behavior choices."
        }),
    );
    let revised_judgment = draft_judgment(
        &revision_draft,
        "failure-mode",
        "resolved_user_owned_outcome",
        json!({
            "resolution_decision_id":decision_id,
            "learning_value":revised_learning,
            "basis_summary":"The current explicit Decision resolves this dimension",
            "authority_counterfactual":"The Decision now selects the exact failure outcome that the broad Goal did not select."
        }),
    );
    let revised_participation = draft_learning_participation(
        &revision_draft,
        "active",
        json!({
            "user_turn_source_id":goal_source_id,
            "verbatim_statement":"Teach me through the choices"
        }),
    );
    let revised = call(
        &mut adapter,
        "materiality_review",
        draft_request(
            &revision_draft,
            "The explicit current-host response now resolves the outcome.",
            revised_participation,
            vec![revised_judgment],
        ),
    );
    let revised = structured(&revised).clone();
    let mut scope_request = recorded_scope_request(&mut adapter, &revised, &["src"]);
    scope_request["coupled_artifact_review"] = json!({
        "assessments":(["implementation","focused_tests","public_or_internal_documentation",
            "changelog_or_release_notes","schema_snapshot_or_generated_artifact","other_repository_owned_artifact"]
            .into_iter().map(|category| json!({"category":category,
                "disposition":if category == "implementation" { json!({"state":"included","repository_paths":["src"]}) }
                    else { json!({"state":"no_coupled_artifact"}) },
                "basis_summary":"This fixture has one implementation artifact; tests share its source file."})).collect::<Vec<_>>()),
        "materiality_closure":{"state":"no_new_material_outcome","rationale":"The resolved current Decision covers this bounded fixture implementation.",
            "commitments":[{"commitment_id":"private-test","description":"Preserve all reviewed outcomes within the selected implementation",
                "repository_paths":["src"],"temporal_effect":{"state":"no_temporal_change","outcome_id":"fixture-TemporalAndLifetime","result_id":"unchanged",
                    "rationale":"This implementation preserves the current temporal result."},
                "outcome_binding":{"state":"private_equivalent","equivalence_rationale":"The selected implementation preserves the complete current reviewed outcome graph."}}]}
    });
    let mut duplicate = scope_request.clone();
    let assessments = duplicate["coupled_artifact_review"]["assessments"]
        .as_array_mut()
        .expect("authored assessments");
    assessments.reverse();
    let duplicate_index = assessments
        .iter()
        .position(|a| a["category"] == "implementation")
        .expect("implementation category");
    assessments
        .iter_mut()
        .find(|a| a["category"] == "focused_tests")
        .expect("focused-test category")["disposition"] =
        json!({"state":"included","repository_paths":["src"]});
    let review_candidate_id = adapter
        .operations()
        .candidate_basis(parse_project(&project))
        .expect("current Candidate basis")
        .candidates
        .into_iter()
        .find(|candidate| {
            candidate.id.to_string()
                == scope_request["review_candidate_id"]
                    .as_str()
                    .expect("review")
        })
        .expect("current review Candidate")
        .id;
    let before = adapter
        .operations()
        .inspect_workflow_candidate(parse_project(&project), review_candidate_id)
        .expect("review before refusal");
    let rejected = call(&mut adapter, "materiality_review", duplicate);
    assert_eq!(rejected["result"]["isError"], true, "{rejected}");
    let diagnostic = &structured(&rejected)["details"];
    assert_eq!(diagnostic["diagnostic"], "authoring_semantic_validation");
    assert_eq!(diagnostic["field_path"], format!("arguments.coupled_artifact_review.assessments[{duplicate_index}].disposition.repository_paths"));
    assert_eq!(
        diagnostic["problem"],
        "each executable repository path must belong to exactly one coupled-artifact category"
    );
    assert_eq!(
        diagnostic["bound_identities"]["goal_context_id"],
        goal_context_id
    );
    assert_eq!(diagnostic["next_supported_action"]["action"], "draft");
    assert_eq!(
        serde_json::to_value(before).expect("before"),
        serde_json::to_value(
            adapter
                .operations()
                .inspect_workflow_candidate(parse_project(&project), review_candidate_id)
                .expect("review after refusal")
        )
        .expect("after"),
        "rejection does not mutate the Candidate"
    );
    let revised = structured(&call(&mut adapter, "materiality_review", scope_request)).clone();
    assert_eq!(revised["workflow"]["stage"], "ready_for_work");
    assert_eq!(revised["workflow"]["blocks_ordinary_work"], false);
    assert_eq!(
        revised["workflow"]["required_next_action"]["tool"],
        "checkpoint_record"
    );
    assert!(revised["workflow"]["satisfied_basis_identities"]
        .as_array()
        .expect("basis identities")
        .iter()
        .any(|basis| basis["kind"] == "decision" && basis["identity"] == decision_id));

    let repository = temporary.path().join("repository");
    fs::create_dir_all(repository.join("src")).expect("source directory");
    fs::write(
        repository.join("src/decision.rs"),
        "pub fn structured_error() -> bool { true }\n",
    )
    .expect("ordinary implementation change");
    let verification_invocation = "test -f src/decision.rs";
    let verification = Command::new("sh")
        .args(["-c", verification_invocation])
        .current_dir(&repository)
        .output()
        .expect("run focused verification");
    assert_eq!(verification.status.code(), Some(0));
    let checkpoint = structured(&call(
        &mut adapter,
        "checkpoint_record",
        json!({
            "project_id":project,
            "goal_context_id":goal_context_id,
            "baseline_analysis_snapshot_id":baseline,
            "kind":"completion",
            "work_state":"completed",
            "state_change":"Implemented the selected structured failure response",
            "applied_decision_ids":[decision_id],
            "verification_basis":{"state":"ordinary_change"},
            "verification":[{"state":"passed","command_label":"focused decision-path check","command_invocation":verification_invocation,"exit_code":verification.status.code(),"termination":"exited","outcome":"selected path exists"}],
            "next_step":"Continue from the canonical Decision"
        }),
    ))
    .clone();
    assert_eq!(checkpoint["applied_decision_ids"], json!([decision_id]));

    let recalled = structured(&call(&mut adapter, "recall", json!({"project_id":project}))).clone();
    assert!(recalled["decisions"]
        .as_array()
        .expect("Recall Decisions")
        .iter()
        .any(|item| item["identity"] == decision_id && item["state"] == "current"));
    assert_eq!(
        recalled["checkpoint"]["applied_decisions"],
        json!([decision_id])
    );
    let understanding = structured(&call(
        &mut adapter,
        "repository_understanding",
        json!({"project_id":project}),
    ))
    .clone();
    assert_eq!(understanding["project_id"], project);
    assert!(understanding["active_decisions"]
        .as_array()
        .expect("Project Understanding Decisions")
        .iter()
        .any(|item| {
            item["identity"] == decision_id
                && item["evidence"]["recommendation_rationale"].is_string()
                && item["source_basis"].is_array()
        }));
    let completed_work = understanding["completed_work"]
        .as_array()
        .expect("completed Work Items");
    assert_eq!(completed_work.len(), 1, "{understanding}");
    assert_eq!(completed_work[0]["work_item_id"], goal_context_id);
    assert_eq!(completed_work[0]["state"], "completed");
    assert_eq!(completed_work[0]["decision_ids"], json!([decision_id]));
    assert!(completed_work[0]["changed_paths"]
        .as_array()
        .is_some_and(|paths| paths.iter().any(|path| path == "src/decision.rs")));
    assert!(understanding["next_steps"].is_array());
    assert!(understanding["architecture"]["components"].is_array());
    assert!(understanding["evidence"]["snapshots"].is_array());
    assert!(understanding["omissions"].is_array());
    assert_eq!(understanding["read_only"], true);
}

#[test]
fn materiality_draft_surfaces_current_user_ownership_and_hidden_boundaries() {
    let (_temporary, mut adapter, project) = setup();
    let goal_turn =
        "Implement the feature, but leave the exit and background-running policy for me to choose.";
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({
            "project_id":project,
            "user_turn":goal_turn,
            "role":"goal","work_transition":"start_new",
            "statement":goal_turn,
        }),
    ))
    .clone();
    let goal_context_id = goal["context_item_id"].as_str().expect("Goal identity");
    let goal_source_id = goal["source_id"].as_str().expect("Goal Source identity");
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let baseline = analyzed["analysis_snapshot_id"]
        .as_str()
        .expect("baseline identity");
    let repository_source = analyzed["repository_source_id"]
        .as_str()
        .expect("repository Source identity");
    let discovery = structured(&call(
        &mut adapter,
        "engineering_choice_discovery",
        json!({
            "project_id":project,
            "goal_context_id":goal_context_id,
            "baseline_analysis_snapshot_id":baseline,
            "source_operation":"hidden material-boundary discovery",
            "summary":"Three independent observable policy boundaries were found during repository research.",
            "choices":[
                {
                    "choice_id":"persistent-default-scope",
                    "summary":"Choose the persistent default scope",
                    "affected_scope":["configuration"],
                    "alternatives":[
                        {"alternative_id":"project","summary":"Persist per Project","technical_consequences":["All sessions inherit the Project default"],"material_decomposition":{"state":"materially_atomic","rationale":"The fixture Source bounds this alternative to its stated outcome; no further product choice remains.","residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":"The alternative stated consequence","credible_implementations":["Direct implementation preserving the consequence","Private helper preserving the same consequence"],"remaining_material_outcomes":[],"source_basis":[repository_source]}}},
                        {"alternative_id":"session","summary":"Persist per session","technical_consequences":["Each session can select a different default"],"material_decomposition":{"state":"materially_atomic","rationale":"The fixture Source bounds this alternative to its stated outcome; no further product choice remains.","residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":"The alternative stated consequence","credible_implementations":["Direct implementation preserving the consequence","Private helper preserving the same consequence"],"remaining_material_outcomes":[],"source_basis":[repository_source]}}}
                    ],
                    "technical_consequences":["The visible default and support commitment differ"],
                    "source_ids":[repository_source],
                    "effect_categories":["persistence_or_lifetime","user_visible_behavior_or_default","maintenance_or_support"],
                    "relationship":{"state":"independent"},
                    "evidence_state":"sufficient"
                },
                {
                    "choice_id":"signed-link-replay-policy",
                    "summary":"Choose public signed-link replay semantics",
                    "affected_scope":["public links"],
                    "alternatives":[
                        {"alternative_id":"single-use","summary":"Reject every replay","technical_consequences":["A consumed link cannot be reused"],"material_decomposition":{"state":"materially_atomic","rationale":"The fixture Source bounds this alternative to its stated outcome; no further product choice remains.","residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":"The alternative stated consequence","credible_implementations":["Direct implementation preserving the consequence","Private helper preserving the same consequence"],"remaining_material_outcomes":[],"source_basis":[repository_source]}}},
                        {"alternative_id":"bounded-replay","summary":"Allow bounded replay","technical_consequences":["Reliability improves while exposure lasts longer"],"material_decomposition":{"state":"materially_atomic","rationale":"The fixture Source bounds this alternative to its stated outcome; no further product choice remains.","residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":"The alternative stated consequence","credible_implementations":["Direct implementation preserving the consequence","Private helper preserving the same consequence"],"remaining_material_outcomes":[],"source_basis":[repository_source]}}}
                    ],
                    "technical_consequences":["Public security and replay behavior differ"],
                    "source_ids":[repository_source],
                    "effect_categories":["public_api_shape_or_semantics","security"],
                    "relationship":{"state":"independent"},
                    "evidence_state":"sufficient"
                },
                {
                    "choice_id":"exit-background-policy",
                    "summary":"Choose whether close exits or keeps background work running",
                    "affected_scope":["process lifecycle"],
                    "alternatives":[
                        {"alternative_id":"exit","summary":"Exit immediately","technical_consequences":["Background work stops"],"material_decomposition":{"state":"materially_atomic","rationale":"The fixture Source bounds this alternative to its stated outcome; no further product choice remains.","residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":"The alternative stated consequence","credible_implementations":["Direct implementation preserving the consequence","Private helper preserving the same consequence"],"remaining_material_outcomes":[],"source_basis":[repository_source]}}},
                        {"alternative_id":"continue","summary":"Continue in background","technical_consequences":["Work remains active after close"],"material_decomposition":{"state":"materially_atomic","rationale":"The fixture Source bounds this alternative to its stated outcome; no further product choice remains.","residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":"The alternative stated consequence","credible_implementations":["Direct implementation preserving the consequence","Private helper preserving the same consequence"],"remaining_material_outcomes":[],"source_basis":[repository_source]}}}
                    ],
                    "technical_consequences":["The user-visible close policy differs"],
                    "source_ids":[repository_source],
                    "effect_categories":["user_visible_behavior_or_default","concurrency_or_operability"],
                    "relationship":{"state":"independent"},
                    "evidence_state":"sufficient"
                }
            ],
            "interaction_review":outside_interactions_json(repository_source),
                "material_boundary_review":complete_material_boundary_review_json(repository_source, &[
                ("public_api_shape_or_semantics", &["signed-link-replay-policy"]),
                ("persistence_or_lifetime", &["persistent-default-scope"]),
                ("security", &["signed-link-replay-policy"]),
                ("user_visible_behavior_or_default", &["persistent-default-scope", "exit-background-policy"]),
                ("concurrency_or_operability", &["exit-background-policy"]),
                ("maintenance_or_support", &["persistent-default-scope"]),
            ])
        }),
    ))
    .clone();
    let draft = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"draft",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery["discovery_candidate_id"],
        }),
    ))
    .clone();

    assert_eq!(draft["current_goal"]["goal_context_id"], goal_context_id);
    assert_eq!(draft["current_goal"]["statement"], goal_turn);
    assert_eq!(
        draft["current_goal"]["current_host_user_turn_source_ids"],
        json!([goal_source_id])
    );
    assert!(
        draft.get("current_goal_authority_inputs").is_none(),
        "Goal text is shared, not repeated per choice"
    );
    assert!(draft["current_goal"]["ownership_notice"]
        .as_str()
        .unwrap()
        .contains("not delegation evidence"));
    assert_eq!(draft["contract_source"]["method"], "tools/list");
    assert_eq!(draft["contract_source"]["field"], "inputSchema");
    let templates = draft["judgment_templates"]
        .as_array()
        .expect("judgment templates");
    assert_eq!(templates.len(), 3);
    assert!(templates.iter().all(|template| {
        template["discovery_owned"].get("disposition").is_none()
            && template["caller_owned_judgment"]["prefilled_fields"]["choice_id"].is_string()
            && draft["legal_judgment_variant_ids"]
                .as_array()
                .is_some_and(|variants| variants.len() == 14)
    }));
    let unresolved = draft["judgment_contracts"]
        .as_array()
        .expect("judgment contracts")
        .iter()
        .find(|contract| contract["variant_id"] == "unresolved_user_owned_outcome")
        .expect("unresolved contract");
    assert!(unresolved["forbidden_fields"]
        .as_array()
        .is_some_and(|fields| fields.iter().any(|field| field == "contract_basis")));
    assert!(unresolved["caller_must_semantically_provide"]
        .as_array()
        .is_some_and(|fields| fields
            .iter()
            .any(|field| field == "authority_counterfactual")));
    assert!(unresolved["caller_may_provide"]
        .as_array()
        .is_some_and(|fields| fields
            .iter()
            .any(|field| field == "evidence_completion_basis")));
    assert_eq!(
        draft["learning_value_input_alternatives"][1]["required_fields"],
        json!([
            "state",
            "rationale",
            "consequence_significance",
            "transferable_principles",
            "non_obvious_trade_offs",
            "interruption_counterfactual",
            "participation_scope_alignment"
        ])
    );
    assert_eq!(
        draft["learning_participation"]["input_alternatives"][1]["required_fields"],
        json!(["state", "user_turn_source_id", "verbatim_statement"])
    );
    assert!(draft["record_request"].get("input_schema").is_none());
    assert!(draft["record_request"]["skeleton"]["rationale"].is_null());
    assert!(draft["record_request"]["required_fields"]
        .as_array()
        .unwrap()
        .contains(&json!("behavioral_context_basis")));
    assert!(draft["judgment_contracts"]
        .as_array()
        .unwrap()
        .iter()
        .all(|contract| contract.get("input_schema").is_none()));
}

#[test]
fn materiality_draft_has_one_record_path_for_every_disposition() {
    let cases = vec![
        (
            "repository-fact",
            "repository_or_environment_fact",
            json!({
                "basis_summary":"The repository fixes the only viable value.",
                "authority_counterfactual":"Repository evidence establishes one outcome, so the Goal is not used as delegation.",
                "authority_coverage":"The observed repository representation fixes the complete bounded choice.",
                "unique_outcome_rationale":"Only the observed representation is mechanically valid for this repository."
            }),
            "ready_for_work",
        ),
        (
            "settled-contract",
            "settled_authority_by_contract",
            json!({
                "basis_summary":"The active owner settles this exact dimension.",
                "authority_counterfactual":"The accepted owner contract selects the exact outcome independently of the Goal.",
                "authority_coverage":"The accepted contract specifies the complete bounded choice.",
                "unique_outcome_rationale":"The contract normatively requires one exact outcome.",
                "contract_basis":["docs/design/inquiry-and-decision.md"]
            }),
            "ready_for_work",
        ),
        (
            "agent-owned",
            "agent_owned_implementation_choice",
            json!({
                "basis_summary":"No user-facing policy varies across the alternatives.",
                "authority_counterfactual":"Only mechanically equivalent internal implementation details vary, so no material user outcome needs authority."
            }),
            "ready_for_work",
        ),
        (
            "current-task-delegation",
            "delegated_implementation_choice_current_task",
            json!({
                "basis_summary":"The exact current Goal delegates this bounded implementation choice.",
                "authority_counterfactual":"The verbatim Goal statement explicitly delegates this exact bounded internal choice, not merely the encompassing work.",
                "delegation_statement":"I delegate the bounded-choice implementation to you",
                "delegated_scope":["src/lib.rs"]
            }),
            "ready_for_work",
        ),
        (
            "research-required",
            "exploratory_uncertainty_research_required",
            json!({
                "basis_summary":"Repository evidence is still required.",
                "authority_counterfactual":"Empirical repository evidence is needed before the reality or consequence of the alternatives is known.",
                "research_basis":["Inspect the current adapter behavior"]
            }),
            "research_or_prototype",
        ),
        (
            "prototype-required",
            "exploratory_uncertainty_prototype_required",
            json!({
                "basis_summary":"A bounded prototype is still required.",
                "authority_counterfactual":"A prototype must establish the materially relevant behavior before any authority choice remains.",
                "research_basis":["Prototype both observable behaviors"]
            }),
            "research_or_prototype",
        ),
        (
            "deferred-with-revisit",
            "exploratory_uncertainty_deferred_with_revisit",
            json!({
                "basis_summary":"The choice is intentionally deferred with an inspectable trigger.",
                "authority_counterfactual":"The exact outcome remains open under an explicit bounded defer-and-revisit basis.",
                "research_basis":["Revisit when the bounded collection exceeds 16 entries"]
            }),
            "ready_for_work",
        ),
        (
            "resolved-by-research",
            "exploratory_uncertainty_resolved_by_research",
            json!({
                "basis_summary":"Repository research removed the uncertainty.",
                "authority_counterfactual":"Research establishes the supported outcome, so no user preference is inferred from the Goal.",
                "research_basis":["The retained snapshot proves only one supported behavior"]
            }),
            "ready_for_work",
        ),
        (
            "unresolved-user-owned",
            "unresolved_user_owned_outcome",
            json!({
                "basis_summary":"No exact authority settles the materially different outcomes.",
                "authority_counterfactual":"The Goal permits multiple materially different outcomes and no fact, contract, Decision, or exact delegation selects one."
            }),
            "question_candidate",
        ),
    ];

    for (label, variant_id, semantic_fields, expected_stage) in cases {
        let (_temporary, mut adapter, project) = setup();
        let goal_turn =
            "Implement the change; I delegate the bounded-choice implementation to you.";
        let goal = structured(&call(
            &mut adapter,
            "context_record",
            json!({"project_id":project,"user_turn":goal_turn,"role":"goal","work_transition":"start_new","statement":goal_turn}),
        ))
        .clone();
        let analyzed = structured(&call(
            &mut adapter,
            "repository_analyze",
            json!({"project_id":project}),
        ))
        .clone();
        let discovery_id = record_fixture_discovery(
            &adapter,
            &project,
            goal["context_item_id"].as_str().expect("Goal identity"),
            analyzed["analysis_snapshot_id"]
                .as_str()
                .expect("baseline identity"),
            analyzed["repository_source_id"]
                .as_str()
                .expect("repository Source identity"),
            FixtureEngineeringChoice {
                id: "bounded-choice",
                affected_scope: "src/lib.rs",
                effect_category: EngineeringEffectCategory::ImplementationInternal,
            },
        );
        let draft = structured(&call(
            &mut adapter,
            "materiality_review",
            json!({
                "action":"draft",
                "project_id":project,
                "engineering_choice_discovery_candidate_id":discovery_id,
            }),
        ))
        .clone();
        let learning_value = draft_learning_value(
            &draft,
            "routine",
            json!({"rationale":format!("one-pass {label} learning assessment")}),
        );
        let mut semantic_fields = semantic_fields
            .as_object()
            .expect("case semantic fields")
            .clone();
        semantic_fields.insert("learning_value".into(), learning_value);
        let judgment = draft_judgment(
            &draft,
            "bounded-choice",
            variant_id,
            Value::Object(semantic_fields),
        );
        let participation = draft_learning_participation(&draft, "inactive", json!({}));
        let recorded = call(
            &mut adapter,
            "materiality_review",
            draft_request(
                &draft,
                &format!("one-pass {label} review"),
                participation,
                vec![judgment],
            ),
        );
        assert_eq!(recorded["result"]["isError"], false, "{label}: {recorded}");
        if expected_stage == "ready_for_work" {
            assert_eq!(
                structured(&recorded)["workflow"]["stage"],
                "materiality_review"
            );
            let bound = bind_recorded_scope(&mut adapter, &recorded, &["src/lib.rs"]);
            assert_eq!(
                structured(&bound)["workflow"]["stage"],
                expected_stage,
                "{label}: {bound}"
            );
            if label == "agent-owned" {
                let inspected = structured(&call(
                    &mut adapter,
                    "candidate_inspect",
                    json!({"project_id":project}),
                ))
                .clone();
                let candidates = inspected["candidates"].as_array().expect("Candidates");
                let review = candidates
                    .iter()
                    .find(|candidate| candidate["materiality_review"].is_object())
                    .expect("Review");
                assert_eq!(
                    review["materiality_review"]["learning_participation"],
                    json!({"state":"inactive"})
                );
                assert!(candidates
                    .iter()
                    .all(|candidate| !candidate["learning_deliberation"].is_object()));
                let canonical = adapter
                    .operations()
                    .canonical_basis(parse_project(&project))
                    .expect("canonical basis");
                assert!(canonical.active_questions.is_empty());
                assert!(canonical.active_decisions.is_empty());
            }
        } else {
            assert_eq!(
                structured(&recorded)["workflow"]["stage"],
                expected_stage,
                "{label}: {recorded}"
            );
        }
    }
}

#[test]
fn broad_feature_goals_require_exact_authority_for_hidden_material_outcomes() {
    for (goal_turn, choice_id, scope, effect_category) in [
        (
            "Add automatic expiry and cleanup.",
            "expiry-trigger-lifetime-recovery",
            "automatic cleanup policy",
            EngineeringEffectCategory::PersistenceOrLifetime,
        ),
        (
            "Add npm update availability.",
            "npm-activation-network-default-support",
            "npm update policy",
            EngineeringEffectCategory::UserVisibleBehaviorOrDefault,
        ),
    ] {
        let (_temporary, mut adapter, project) = setup();
        let goal = structured(&call(
            &mut adapter,
            "context_record",
            json!({"project_id":project,"user_turn":goal_turn,"role":"goal","work_transition":"start_new","statement":goal_turn}),
        ))
        .clone();
        let analyzed = structured(&call(
            &mut adapter,
            "repository_analyze",
            json!({"project_id":project}),
        ))
        .clone();
        let discovery_id = record_fixture_discovery(
            &adapter,
            &project,
            goal["context_item_id"].as_str().expect("Goal identity"),
            analyzed["analysis_snapshot_id"]
                .as_str()
                .expect("baseline identity"),
            analyzed["repository_source_id"]
                .as_str()
                .expect("repository Source identity"),
            FixtureEngineeringChoice {
                id: choice_id,
                affected_scope: scope,
                effect_category,
            },
        );
        let draft = structured(&call(
            &mut adapter,
            "materiality_review",
            json!({
                "action":"draft",
                "project_id":project,
                "engineering_choice_discovery_candidate_id":discovery_id,
            }),
        ))
        .clone();

        assert!(draft.get("delegation_evidence_candidates").is_none());
        assert!(draft["current_goal"]["ownership_notice"]
            .as_str()
            .is_some_and(|notice| notice.contains("not delegation evidence")));
        assert!(draft["current_goal"]["ownership_notice"]
            .as_str()
            .is_some_and(
                |notice| notice.contains("not every subordinate material product outcome")
            ));

        let unexamined_delegation = structured(&call(
            &mut adapter,
            "materiality_review",
            json!({
                "action":"record",
                "project_id":project,
                "engineering_choice_discovery_candidate_id":discovery_id,
                "rationale":"The broad request is incorrectly claimed as blanket delegation.",
                "learning_participation":{"state":"inactive"},
                "judgments":[{
                    "choice_id":choice_id,
                    "disposition":"delegated_implementation_choice",
                    "basis_summary":"The broad Goal requested the feature.",
                    "delegation_statement":goal_turn,
                    "delegated_scope":[scope],
                    "learning_value":{"state":"routine","rationale":"Authority and learning are independent."}
                }]
            }),
        ))
        .clone();
        assert!(unexamined_delegation["details"]["problems"]
            .as_array()
            .is_some_and(|problems| problems
                .iter()
                .any(|problem| problem
                    == "arguments.judgments[0].authority_counterfactual is required")));

        let unresolved = structured(&call(
            &mut adapter,
            "materiality_review",
            json!({
                "action":"record",
                "project_id":project,
                "engineering_choice_discovery_candidate_id":discovery_id,
                "rationale":"Credible alternatives change a material product policy that the broad Goal does not select.",
                "learning_participation":{"state":"inactive"},
                "judgments":[{
                    "choice_id":choice_id,
                    "disposition":"unresolved_user_owned_outcome",
                    "basis_summary":"No exact authority selects among the materially different outcomes.",
                    "authority_counterfactual":"The Goal can be satisfied by multiple materially different outcomes; no repository fact, accepted contract, applicable Decision, or exact explicit delegation selects among them, so this remains user-owned.",
                    "materially_varying_outcomes":["the public behavior selected by the credible alternatives"],
                    "contains_user_owned_outcome":true,
                    "user_owned_outcomes":["the public product policy and its compatibility lifetime"],
                    "ownership_rationale":"the credible alternatives change behavior owned by the user rather than private implementation mechanics",
                    "ownership_source_ids":[analyzed["repository_source_id"]],
                    "alternative_accounting":unresolved_alternative_accounting(choice_id, &["first","second"], &analyzed["repository_source_id"]),
                    "learning_value":{"state":"routine","rationale":"Authority routing is independent of learning participation."}
                }]
            }),
        ))
        .clone();
        assert_eq!(unresolved["workflow"]["stage"], "question_candidate");
        assert_eq!(
            unresolved["workflow"]["required_next_action"]["action"],
            "submit_question_from_materiality"
        );
        assert_eq!(unresolved["workflow"]["blocks_ordinary_work"], true);
    }
}

#[test]
fn constraining_architecture_and_convention_cannot_claim_exact_authority() {
    let cases = [
        (
            "Add automatic Candidate expiry cleanup without mutating read-only projections.",
            "candidate-expiry-cleanup-trigger",
            "Candidate lifecycle mutation boundary",
            EngineeringEffectCategory::PersistenceOrLifetime,
            "settled_authority_by_contract",
            json!({
                "basis_summary":"Architecture assigns cleanup mutation to Inquiry and excludes read-only projection mutation.",
                "authority_counterfactual":"The architecture is relevant but does not choose among materially different Inquiry-owned cleanup triggers.",
                "authority_coverage":"Ownership of Candidate cleanup and the prohibition on projection-side mutation.",
                "unique_outcome_rationale":"No unique trigger is selected because both alternatives satisfy the cited architecture constraints.",
                "contract_basis":["docs/design/architecture.md","docs/design/inquiry-and-decision.md"]
            }),
        ),
        (
            "Add a Project-local token-file contract for the local client.",
            "project-local-token-file-contract",
            "public credential file contract",
            EngineeringEffectCategory::Security,
            "repository_or_environment_fact",
            json!({
                "basis_summary":"Existing libraries and repository conventions provide a strong token-file precedent.",
                "authority_counterfactual":"The convention is relevant but has not been adopted as the exact public filename, representation, and failure policy.",
                "authority_coverage":"Existing library and repository convention for local credential files.",
                "unique_outcome_rationale":"No unique public contract is selected because both policies remain compatible with the observed repository.",
            }),
        ),
    ];

    for (goal_turn, choice_id, scope, effect_category, variant_id, settling_fields) in cases {
        let (_temporary, mut adapter, project) = setup();
        let goal = structured(&call(
            &mut adapter,
            "context_record",
            json!({"project_id":project,"user_turn":goal_turn,"role":"goal","work_transition":"start_new","statement":goal_turn}),
        ))
        .clone();
        let analyzed = structured(&call(
            &mut adapter,
            "repository_analyze",
            json!({"project_id":project}),
        ))
        .clone();
        let discovery_id = record_fixture_discovery(
            &adapter,
            &project,
            goal["context_item_id"].as_str().expect("Goal identity"),
            analyzed["analysis_snapshot_id"]
                .as_str()
                .expect("baseline identity"),
            analyzed["repository_source_id"]
                .as_str()
                .expect("repository Source identity"),
            FixtureEngineeringChoice {
                id: choice_id,
                affected_scope: scope,
                effect_category,
            },
        );
        let draft = structured(&call(
            &mut adapter,
            "materiality_review",
            json!({
                "action":"draft",
                "project_id":project,
                "engineering_choice_discovery_candidate_id":discovery_id,
            }),
        ))
        .clone();
        assert_eq!(draft["contract_source"]["tool"], "materiality_review");

        let mut settling_fields = settling_fields
            .as_object()
            .expect("settling fields")
            .clone();
        settling_fields.insert(
            "learning_value".into(),
            draft_learning_value(
                &draft,
                "routine",
                json!({"rationale":"Authority routing is independent of learning."}),
            ),
        );
        settling_fields.insert(
            "alternative_accounting".into(),
            unresolved_alternative_accounting(
                choice_id,
                &["first", "second"],
                &analyzed["repository_source_id"],
            ),
        );
        let rejected = call(
            &mut adapter,
            "materiality_review",
            draft_request(
                &draft,
                "Test whether constraining evidence uniquely settles the exact dimension.",
                draft_learning_participation(&draft, "inactive", json!({})),
                vec![draft_judgment(
                    &draft,
                    choice_id,
                    variant_id,
                    Value::Object(settling_fields),
                )],
            ),
        );
        assert_eq!(rejected["result"]["isError"], true, "{rejected}");
        assert!(
            structured(&rejected)["error"]
                .as_str()
                .is_some_and(|error| {
                    error.contains("credible alternative unresolved")
                        || error.contains("must select exactly one discovered alternative")
                }),
            "{rejected}"
        );

        let unresolved = call(
            &mut adapter,
            "materiality_review",
            draft_request(
                &draft,
                "No exact authority uniquely selects the material outcome.",
                draft_learning_participation(&draft, "inactive", json!({})),
                vec![draft_judgment(
                    &draft,
                    choice_id,
                    "unresolved_user_owned_outcome",
                    json!({
                        "basis_summary":"Multiple materially different credible outcomes remain after all valid constraints are applied.",
                        "authority_counterfactual":"The cited evidence constrains the alternatives but no exact repository fact, contract, Decision, or delegation selects one.",
                        "learning_value":{"state":"routine","rationale":"User-owned authority stays on the Question path."}
                    }),
                )],
            ),
        );
        assert_eq!(unresolved["result"]["isError"], false, "{unresolved}");
        assert_eq!(
            structured(&unresolved)["workflow"]["stage"],
            "question_candidate"
        );
        assert_eq!(
            structured(&unresolved)["workflow"]["required_next_action"]["action"],
            "submit_question_from_materiality"
        );
    }
}

#[test]
fn materiality_draft_one_call_supports_decision_and_inquiry_delegation_variants() {
    let (_temporary, mut adapter, project) = setup();
    let goal_turn = "Implement the bounded choice and preserve explicit authority";
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({"project_id":project,"user_turn":goal_turn,"role":"goal","work_transition":"start_new","statement":goal_turn}),
    ))
    .clone();
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let repository_source_id = analyzed["repository_source_id"]
        .as_str()
        .expect("repository Source identity");
    let settled_decision_id =
        record_host_question_decision(&mut adapter, &project, repository_source_id, None, false);
    let settled_discovery_id = record_fixture_discovery(
        &adapter,
        &project,
        goal["context_item_id"].as_str().expect("Goal identity"),
        analyzed["analysis_snapshot_id"]
            .as_str()
            .expect("baseline identity"),
        repository_source_id,
        FixtureEngineeringChoice {
            id: "settled-by-decision",
            affected_scope: "src/lib.rs",
            effect_category: EngineeringEffectCategory::ImplementationInternal,
        },
    );
    let settled_draft = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"draft",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":settled_discovery_id,
        }),
    ))
    .clone();
    let settled_learning = draft_learning_value(
        &settled_draft,
        "routine",
        json!({"rationale":"Applying the current Decision is routine."}),
    );
    let settled_judgment = draft_judgment(
        &settled_draft,
        "settled-by-decision",
        "settled_authority_by_decision",
        json!({
            "basis_summary":"The current applicable Decision settles this exact scope.",
            "authority_counterfactual":"The applicable Decision selects the outcome independently of the encompassing Goal.",
            "authority_coverage":"The Decision applies to the complete discovered dimension.",
            "unique_outcome_rationale":"The applicable user Decision selects one exact outcome.",
            "decision_ids":[settled_decision_id],
            "learning_value":settled_learning,
        }),
    );
    let settled = call(
        &mut adapter,
        "materiality_review",
        draft_request(
            &settled_draft,
            "Draft-driven settled Decision review",
            draft_learning_participation(&settled_draft, "inactive", json!({})),
            vec![settled_judgment],
        ),
    );
    assert_eq!(settled["result"]["isError"], false, "{settled}");
    let settled = bind_recorded_scope(&mut adapter, &settled, &["src/lib.rs"]);
    assert_eq!(structured(&settled)["workflow"]["stage"], "ready_for_work");

    let (_temporary, mut adapter, project) = setup();
    let goal_turn = "Implement the bounded choice after any required authority is resolved";
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({"project_id":project,"user_turn":goal_turn,"role":"goal","work_transition":"start_new","statement":goal_turn}),
    ))
    .clone();
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let discovery_id = record_fixture_discovery(
        &adapter,
        &project,
        goal["context_item_id"].as_str().expect("Goal identity"),
        analyzed["analysis_snapshot_id"]
            .as_str()
            .expect("baseline identity"),
        analyzed["repository_source_id"]
            .as_str()
            .expect("repository Source identity"),
        FixtureEngineeringChoice {
            id: "inquiry-delegated-choice",
            affected_scope: "src/lib.rs",
            effect_category: EngineeringEffectCategory::ImplementationInternal,
        },
    );
    let initial_draft = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"draft",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
        }),
    ))
    .clone();
    let unresolved = draft_judgment(
        &initial_draft,
        "inquiry-delegated-choice",
        "unresolved_user_owned_outcome",
        json!({
            "basis_summary":"No exact authority currently settles this bounded outcome.",
            "authority_counterfactual":"The Goal can be fulfilled through different outcomes and no exact authority selects one yet.",
            "learning_value":draft_learning_value(
                &initial_draft,
                "routine",
                json!({"rationale":"Canonical authority takes priority."}),
            ),
        }),
    );
    let recorded = structured(&call(
        &mut adapter,
        "materiality_review",
        draft_request(
            &initial_draft,
            "Initial unresolved review",
            draft_learning_participation(&initial_draft, "inactive", json!({})),
            vec![unresolved],
        ),
    ))
    .clone();
    assert_eq!(recorded["workflow"]["stage"], "question_candidate");
    let review_id = recorded["review_candidate_id"]
        .as_str()
        .expect("review identity");
    let delegation_decision_id = record_host_question_decision(
        &mut adapter,
        &project,
        analyzed["repository_source_id"]
            .as_str()
            .expect("repository Source identity"),
        Some((review_id, "inquiry-delegated-choice")),
        true,
    );
    let revision_draft = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"draft",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
        }),
    ))
    .clone();
    assert_eq!(revision_draft["record_request"]["action"], "revise");
    let delegated = draft_judgment(
        &revision_draft,
        "inquiry-delegated-choice",
        "delegated_implementation_choice_inquiry_time",
        json!({
            "basis_summary":"The exact current Question response delegates this dimension.",
            "authority_counterfactual":"The current Question response explicitly delegates this exact dimension rather than merely requesting the broader work.",
            "decision_ids":[delegation_decision_id],
            "learning_value":draft_learning_value(
                &revision_draft,
                "routine",
                json!({"rationale":"The delegated bounded implementation is routine."}),
            ),
        }),
    );
    let revised = call(
        &mut adapter,
        "materiality_review",
        draft_request(
            &revision_draft,
            "Draft-driven Inquiry-time delegation revision",
            draft_learning_participation(&revision_draft, "inactive", json!({})),
            vec![delegated],
        ),
    );
    assert_eq!(revised["result"]["isError"], false, "{revised}");
    let revised = bind_recorded_scope(&mut adapter, &revised, &["src/lib.rs"]);
    assert_eq!(
        structured(&revised)["workflow"]["stage"],
        "ready_for_work",
        "{revised}"
    );
}

#[test]
fn materiality_validation_reports_exact_correction_context() {
    let (_temporary, mut adapter, project) = setup();
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({"project_id":project,"user_turn":"Implement the bounded choice","role":"goal","work_transition":"start_new","statement":"Implement the bounded choice"}),
    ))
    .clone();
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let current_source_id = analyzed["repository_source_id"].clone();
    let discovery_id = record_fixture_discovery(
        &adapter,
        &project,
        goal["context_item_id"].as_str().expect("Goal identity"),
        analyzed["analysis_snapshot_id"]
            .as_str()
            .expect("baseline identity"),
        analyzed["repository_source_id"]
            .as_str()
            .expect("repository Source identity"),
        FixtureEngineeringChoice {
            id: "bounded-choice",
            affected_scope: "src/lib.rs",
            effect_category: EngineeringEffectCategory::ImplementationInternal,
        },
    );

    let forbidden = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"record",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
            "rationale":"invalid field combination",
            "learning_participation":{"state":"inactive"},
            "judgments":[{
                "choice_id":"bounded-choice",
                "disposition":"agent_owned_implementation_choice",
                "basis_summary":"implementation discretion",
                "authority_counterfactual":"No material product outcome varies in this invalid-field fixture.",
                "contract_basis":["must be forbidden here"],
                "learning_value":{"state":"routine","rationale":"routine"}
            }]
        }),
    ))
    .clone();
    assert!(forbidden["details"]["problems"]
        .as_array()
        .expect("schema problems")
        .iter()
        .any(|problem| problem.as_str().is_some_and(
            |problem| problem == "arguments.judgments[0].contract_basis is not allowed"
        )));
    assert_eq!(
        forbidden["details"]["materiality_context"]["bound_identities"]
            ["engineering_choice_discovery_candidate_id"],
        discovery_id
    );
    assert_eq!(
        forbidden["details"]["materiality_context"]["next_supported_action"]["action"],
        "draft"
    );
    let definition = volicord_host::tool_definition("materiality_review").unwrap();
    let record_schema = definition["inputSchema"]["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .find(|schema| schema["properties"]["action"]["enum"] == json!(["record"]))
        .unwrap();
    let schema_dispositions: BTreeSet<_> = record_schema["properties"]["judgments"]["items"]
        ["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|schema| {
            schema["properties"]["disposition"]["enum"][0]
                .as_str()
                .unwrap()
        })
        .collect();
    let recovery_dispositions = forbidden["details"]["materiality_context"]["allowed_dispositions"]
        .as_array()
        .unwrap();
    assert_eq!(recovery_dispositions.len(), schema_dispositions.len());
    assert_eq!(
        recovery_dispositions
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect::<BTreeSet<_>>(),
        schema_dispositions
    );

    for (disposition, forbidden_field, judgment) in [
        (
            "repository_or_environment_fact",
            "research_basis",
            json!({
                "choice_id":"bounded-choice",
                "disposition":"repository_or_environment_fact",
                "basis_summary":"repository fact",
                "authority_counterfactual":"The repository would select the exact outcome in this invalid-field fixture.",
                "authority_source_evidence":[{"source_id":current_source_id,"role":{"kind":"applicable_decision","decision_id":"00000000000000000000000000000000"},"rationale":"Claimed inactive Decision must be rejected by canonical applicability validation."}],
                "authority_coverage":"The complete bounded choice.",
                "unique_outcome_rationale":"The fixture claims one mechanically valid outcome.",
                "research_basis":["not legal for this disposition"],
                "learning_value":{"state":"routine","rationale":"routine"}
            }),
        ),
        (
            "delegated_implementation_choice",
            "contract_basis",
            json!({
                "choice_id":"bounded-choice",
                "disposition":"delegated_implementation_choice",
                "basis_summary":"invalid mixed authority",
                "authority_counterfactual":"The statement would need to delegate the exact outcome; this payload intentionally mixes forbidden authority.",
                "delegation_statement":"Implement the bounded choice",
                "delegated_scope":["src/lib.rs"],
                "contract_basis":["not delegation"],
                "learning_value":{"state":"routine","rationale":"routine"}
            }),
        ),
        (
            "exploratory_uncertainty",
            "resolution_decision_id",
            json!({
                "choice_id":"bounded-choice",
                "disposition":"exploratory_uncertainty",
                "exploratory_disposition":"research_required",
                "basis_summary":"research remains",
                "authority_counterfactual":"Empirical evidence is required before an authority choice can be identified.",
                "research_basis":["inspect the repository"],
                "resolution_decision_id":"00000000000000000000000000000000",
                "learning_value":{"state":"routine","rationale":"routine"}
            }),
        ),
    ] {
        let rejected = structured(&call(
            &mut adapter,
            "materiality_review",
            json!({
                "action":"record",
                "project_id":project,
                "engineering_choice_discovery_candidate_id":discovery_id,
                "rationale":format!("reject {disposition} cross-field"),
                "learning_participation":{"state":"inactive"},
                "judgments":[judgment]
            }),
        ))
        .clone();
        let exact_problem = format!("arguments.judgments[0].{forbidden_field} is not allowed");
        assert!(rejected["details"]["problems"]
            .as_array()
            .expect("schema problems")
            .iter()
            .any(|problem| problem == &exact_problem));
    }

    let unknown = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"record",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
            "rationale":"unknown choice identity",
            "learning_participation":{"state":"inactive"},
            "judgments":[{
                "choice_id":"not-in-discovery",
                "disposition":"agent_owned_implementation_choice",
                "basis_summary":"invalid choice",
                "authority_counterfactual":"This invalid identity cannot be evaluated against the discovered material outcome.",
                "materially_varying_outcomes":["the bounded fixture outcome"],
                "contains_user_owned_outcome":false,
                "user_owned_outcomes":[],
                "ownership_rationale":"the invalid fixture claims bounded implementation ownership",
                "bounded_implementation_discretion_rationale":"all alternatives preserve settled behavior",
                "ownership_source_ids":[current_source_id],
                "alternative_accounting":unresolved_alternative_accounting("not-in-discovery", &["first","second"], &current_source_id),
                "discretion_counterfactuals":discretion_counterfactuals("not-in-discovery", &["first","second"], &current_source_id),
                "learning_value":{"state":"routine","rationale":"routine"}
            }]
        }),
    ))
    .clone();
    assert_eq!(
        unknown["details"]["field_path"],
        "arguments.judgments[0].choice_id"
    );
    assert_eq!(unknown["details"]["invalid_value"], "not-in-discovery");
    assert_eq!(
        unknown["details"]["allowed_values"],
        json!(["bounded-choice"])
    );
    assert_eq!(
        unknown["details"]["next_supported_action"]["action"],
        "draft"
    );

    let invalid_decision = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"record",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
            "rationale":"inactive Decision authority",
            "learning_participation":{"state":"inactive"},
            "judgments":[{
                "choice_id":"bounded-choice",
                "disposition":"settled_authority",
                "basis_summary":"The claimed Decision does not exist in the current Project.",
                "authority_counterfactual":"The claimed exact authority is invalid and therefore cannot select the outcome.",
                "materially_varying_outcomes":["the bounded fixture outcome"],
                "contains_user_owned_outcome":true,
                "user_owned_outcomes":["the bounded fixture policy"],
                "ownership_rationale":"the alternatives change user-owned product policy",
                "ownership_source_ids":[current_source_id],
                "alternative_accounting":[
                    {"choice_id":"bounded-choice","alternative_id":"first","status":"selected","rationale":"the claimed Decision selects this alternative","source_ids":[current_source_id]},
                    {"choice_id":"bounded-choice","alternative_id":"second","status":"eliminated_by_applicable_decision","decision_id":"00000000000000000000000000000000","rationale":"the claimed Decision excludes this alternative","source_ids":[current_source_id]}
                ],
                "authority_source_evidence":[{"source_id":current_source_id,"role":{"kind":"applicable_decision","decision_id":"00000000000000000000000000000000"},"rationale":"Claimed inactive Decision must be rejected by canonical applicability validation."}],
                "authority_coverage":"The complete bounded choice.",
                "unique_outcome_rationale":"The claimed Decision would select one outcome if it were applicable.",
                "decision_ids":["00000000000000000000000000000000"],
                "learning_value":{"state":"routine","rationale":"routine"}
            }]
        }),
    ))
    .clone();
    assert_eq!(
        invalid_decision["details"]["diagnostic"],
        "materiality_contract_failure"
    );
    assert!(invalid_decision["details"]["problem"]
        .as_str()
        .is_some_and(|problem| problem.contains("authority Decision")
            && problem.contains("not active in the current Project")));
    assert_eq!(
        invalid_decision["details"]["next_supported_action"]["action"],
        "draft"
    );
}

#[test]
fn installed_mcp_learning_deliberation_is_ordered_restartable_and_not_a_decision() {
    let (temporary, mut adapter, project) = setup();
    let user_turn =
        "Teach me through meaningful technical choices while we implement the cache boundary";
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({
            "project_id":project,
            "user_turn":user_turn,
            "role":"goal","work_transition":"start_new",
            "statement":user_turn,
        }),
    ))
    .clone();
    let goal_context_id = goal["context_item_id"].as_str().expect("Goal identity");
    let goal_source_id = goal["source_id"].as_str().expect("Goal Source identity");
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let baseline = analyzed["analysis_snapshot_id"]
        .as_str()
        .expect("baseline identity");
    let repository_source = analyzed["repository_source_id"]
        .as_str()
        .expect("repository Source identity");
    assert_eq!(
        analyzed["workflow"]["input_guidance"]["available_identities"]["goal_context_id"],
        goal_context_id
    );
    assert!(
        analyzed["workflow"]["input_guidance"]["discovery_completion_counterfactual"]
            .as_str()
            .is_some_and(|value| value.contains("subordinate product outcomes"))
    );
    assert_eq!(
        analyzed["workflow"]["input_guidance"]["material_boundary_review"]["semantic_owner"],
        "active_agent"
    );

    let discovery = structured(&call(
        &mut adapter,
        "engineering_choice_discovery",
        json!({
            "project_id":project,
            "goal_context_id":goal_context_id,
            "baseline_analysis_snapshot_id":baseline,
            "source_operation":"installed MCP learning discovery",
            "summary":"Choose the cache invalidation boundary",
            "choices":[{
                "choice_id":"cache-invalidation-boundary",
                "summary":"Place invalidation at mutation sites or behind a versioned cache facade",
                "affected_scope":["cache","mutation paths"],
                "alternatives":[
                    {"alternative_id":"mutation-sites","summary":"Invalidate at each mutation site","technical_consequences":["Simple reads but distributed invalidation obligations"],"material_decomposition":{"state":"materially_atomic","rationale":"The fixture Source bounds this alternative to its stated outcome; no further product choice remains.","residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":"The alternative stated consequence","credible_implementations":["Direct implementation preserving the consequence","Private helper preserving the same consequence"],"remaining_material_outcomes":[],"source_basis":[repository_source]}}},
                    {"alternative_id":"versioned-facade","summary":"Use a versioned cache facade","technical_consequences":["Centralized correctness with indirection and version bookkeeping"],"material_decomposition":{"state":"materially_atomic","rationale":"The fixture Source bounds this alternative to its stated outcome; no further product choice remains.","residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":"The alternative stated consequence","credible_implementations":["Direct implementation preserving the consequence","Private helper preserving the same consequence"],"remaining_material_outcomes":[],"source_basis":[repository_source]}}}
                ],
                "technical_consequences":["The boundary changes consistency reasoning and future extension cost"],
                "source_ids":[repository_source],
                "effect_categories":["maintenance_or_support","implementation_internal"],
                "relationship":{"state":"independent"},
                "evidence_state":"sufficient"
            }],
            "interaction_review":outside_interactions_json(repository_source),
                "material_boundary_review":complete_material_boundary_review_json(repository_source, &[
                ("maintenance_or_support", &["cache-invalidation-boundary"]),
                ("implementation_internal", &["cache-invalidation-boundary"]),
            ])
        }),
    ))
    .clone();
    let discovery_id = discovery["discovery_candidate_id"]
        .as_str()
        .expect("discovery identity");
    assert_eq!(discovery["workflow"]["stage"], "materiality_review");
    assert_eq!(
        discovery["workflow"]["input_guidance"]["draft_call"]["action"],
        "draft"
    );

    let draft = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"draft",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
        }),
    ))
    .clone();
    assert_eq!(draft["goal_context_id"], goal_context_id);
    assert_eq!(
        draft["judgment_templates"][0]["discovery_owned"]["choice_id"],
        "cache-invalidation-boundary"
    );
    assert_eq!(
        draft["authority_learning_routing"]["assessment_owner"],
        "active_agent"
    );
    assert!(
        draft["authority_learning_routing"]["learning_requests_not_user_ownership"]
            .as_array()
            .expect("learning requests")
            .iter()
            .any(|request| request == "ask_to_select_an_implementation_approach_for_learning")
    );
    assert_eq!(
        draft["authority_learning_routing"]["routes"][1]["required_path"],
        "learning_deliberation"
    );
    assert_eq!(
        draft["authority_learning_routing"]["routes"][1]["canonical_decision"],
        false
    );
    assert_eq!(
        draft["authority_learning_routing"]["ownership_test"]["assessment_steps"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );

    let review = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"record",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
            "rationale":"The cache boundary is agent-owned but worth reasoning through.",
            "learning_participation":{"state":"active","user_turn_source_id":goal_source_id,"verbatim_statement":"Teach me through meaningful technical choices"},
            "judgments":[{
                "choice_id":"cache-invalidation-boundary",
                "disposition":"agent_owned_implementation_choice",
                "basis_summary":"No user-owned outcome changes; implementation authority remains with the agent.",
                "authority_counterfactual":"The alternatives vary an internal consistency mechanism, not a user-owned material policy.",
                "materially_varying_outcomes":["the private cache invalidation mechanism"],
                "contains_user_owned_outcome":false,
                "user_owned_outcomes":[],
                "ownership_rationale":"all alternatives preserve the settled observable cache behavior",
                "bounded_implementation_discretion_rationale":"the choice changes only the private consistency mechanism",
                "ownership_source_ids":[analyzed["repository_source_id"]],
                "alternative_accounting":unresolved_alternative_accounting("cache-invalidation-boundary", &["mutation-sites","versioned-facade"], &analyzed["repository_source_id"]),
                "discretion_counterfactuals":discretion_counterfactuals("cache-invalidation-boundary", &["mutation-sites","versioned-facade"], &analyzed["repository_source_id"]),
                "learning_value":{"state":"deliberation_worthy","rationale":"The consistency boundary illustrates a reusable design principle.","consequence_significance":["Missed invalidation can serve stale data"],"transferable_principles":["Centralize invariants when mutation sites multiply"],"non_obvious_trade_offs":["Local simplicity can create distributed correctness obligations"],"interruption_counterfactual":"Without participation, the requested understanding of consistency ownership would be lost.","participation_scope_alignment":"The Goal explicitly requests learning through meaningful technical boundaries."}
            }]
        }),
    ))
    .clone();
    let review_id = review["review_candidate_id"]
        .as_str()
        .expect("review identity");
    assert_eq!(review["workflow"]["stage"], "learning_deliberation");
    // Even a generic promoted Question with this dimension's exact identity cannot
    // turn an educational selection into canonical product authority.
    let mut manufactured = question_candidate_arguments(
        &project,
        repository_source,
        1,
        "Which internal representation helps you learn?",
    );
    manufactured["affected_scope"] = json!(["work-authority:cache-invalidation-boundary"]);
    let submitted = structured(&call(&mut adapter, "candidate_manage", manufactured)).clone();
    let promoted = structured(&call(&mut adapter, "candidate_manage", json!({
        "action":"promote_question", "project_id":project, "candidate_id":submitted["candidate_id"]
    }))).clone();
    let frontier = structured(&call(
        &mut adapter,
        "inquiry_frontier",
        json!({"project_id":project}),
    ))
    .clone();
    let displayed = &frontier["questions"][0];
    let refused = call(
        &mut adapter,
        "decision_record",
        json!({
            "project_id":project, "question_id":promoted["question_id"], "question_revision":displayed["revision"],
            "presentation_receipt_id":displayed["presentation_receipt_id"], "alternative_key":"local", "work_scope":"unresolved", "user_turn":"For learning I select local"
        }),
    );
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    assert!(
        structured(&refused)["error"]
            .as_str()
            .is_some_and(|s| s.contains("independent user authority")),
        "{refused}"
    );
    assert!(adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .expect("canonical")
        .active_decisions
        .is_empty());

    assert_eq!(
        review["workflow"]["input_guidance"]["interaction_kind"],
        "learning_participation_not_canonical_decision"
    );
    assert_eq!(
        review["workflow"]["input_guidance"]["learning_selection_contract"]["canonical_decision"],
        false
    );
    assert_eq!(
        review["workflow"]["input_guidance"]["learning_selection_contract"]
            ["forbidden_substitute_operations"],
        json!([
            "question_candidate.submit_question_from_materiality",
            "candidate_manage.submit_question_from_materiality",
            "decision_record"
        ])
    );
    let unsupported_downgrade = call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"revise",
            "project_id":project,
            "review_candidate_id":review_id,
            "rationale":"A user Goal Source cannot be relabeled as research evidence to bypass deliberation.",
            "learning_participation":{"state":"active","user_turn_source_id":goal_source_id,"verbatim_statement":"Teach me through meaningful technical choices"},
            "judgments":[{
                "choice_id":"cache-invalidation-boundary",
                "disposition":"agent_owned_implementation_choice",
                "basis_summary":"The implementation authority remains agent-owned.",
                "authority_counterfactual":"The internal mechanism remains materially equivalent from the user's product-policy perspective.",
                "materially_varying_outcomes":["the private cache invalidation mechanism"],
                "contains_user_owned_outcome":false,
                "user_owned_outcomes":[],
                "ownership_rationale":"all alternatives preserve the settled observable cache behavior",
                "bounded_implementation_discretion_rationale":"the choice changes only the private consistency mechanism",
                "ownership_source_ids":[analyzed["repository_source_id"]],
                "alternative_accounting":unresolved_alternative_accounting("cache-invalidation-boundary", &["mutation-sites","versioned-facade"], &analyzed["repository_source_id"]),
                "discretion_counterfactuals":discretion_counterfactuals("cache-invalidation-boundary", &["mutation-sites","versioned-facade"], &analyzed["repository_source_id"]),
                "learning_value":{"state":"routine","rationale":"Unsupported downgrade without repository or prototype evidence."}
            }],
            "learning_value_revision_bases":[{
                "dimension_id":"cache-invalidation-boundary",
                "kind":"research_evidence",
                "source_ids":[goal_source_id],
                "evidence_basis":["The original user request is not repository research."],
                "rationale":"This deliberately invalid basis must not bypass Learning Deliberation."
            }]
        }),
    );
    assert_eq!(
        unsupported_downgrade["result"]["isError"], true,
        "{unsupported_downgrade}"
    );
    assert!(structured(&unsupported_downgrade)["error"]
        .as_str()
        .is_some_and(|error| error.contains("current non-user evidence Sources")));
    let after_rejected_downgrade = structured(&call(
        &mut adapter,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    let preserved_review = after_rejected_downgrade["candidates"]
        .as_array()
        .expect("Candidate array")
        .iter()
        .find(|candidate| candidate["identity"] == review_id)
        .expect("preserved Materiality Review");
    assert_eq!(
        preserved_review["materiality_review"]["dimensions"][0]["learning_value"]["state"],
        "deliberation_worthy"
    );
    let before_deliberation = structured(&call(
        &mut adapter,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    assert!(!before_deliberation["candidates"]
        .as_array()
        .expect("Candidate array")
        .iter()
        .any(|candidate| candidate["kind"] == "question"
            && candidate["identity"] != submitted["candidate_id"]));

    let begun = structured(&call(
        &mut adapter,
        "learning_deliberation",
        json!({
            "action":"begin",
            "project_id":project,
            "review_candidate_id":review_id,
            "dimension_id":"cache-invalidation-boundary",
            "source_operation":"installed MCP pre-work deliberation",
            "problem":"Which invalidation boundary makes the consistency invariant easiest to preserve?",
            "established_facts":["Mutation sites can grow independently of cache readers"]
        }),
    ))
    .clone();
    let deliberation_id = begun["deliberation_candidate_id"]
        .as_str()
        .expect("Learning Deliberation identity");
    assert_eq!(begun["state"]["state"], "awaiting_initial_response");
    assert_eq!(begun["canonical_decision"], false);
    assert_eq!(begun["selection_authority"]["product_authority"], false);
    assert_eq!(begun["explanation_basis"]["availability"], "available");
    assert_eq!(
        begun["explanation_basis"]["selection_outcome"]["state"],
        "not_recorded"
    );
    assert_eq!(
        begun["explanation_basis"]["problem"],
        "Which invalidation boundary makes the consistency invariant easiest to preserve?"
    );
    assert_eq!(
        begun["explanation_basis"]["alternatives"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert!(begun["explanation_basis"]["source_basis"]
        .as_array()
        .is_some_and(|sources| sources.iter().any(|source| source == repository_source)));
    assert!(begun["explanation_basis"]["remaining_uncertainty"]
        .as_array()
        .is_some_and(|items| items
            .iter()
            .any(|item| item == "the learner selection is not recorded")));
    assert_eq!(begun["rounds"], json!([]));
    assert!(begun.get("agent_recommendation").is_none());

    let premature_feedback = structured(&call(
        &mut adapter,
        "learning_deliberation",
        json!({
            "action":"feedback",
            "project_id":project,
            "deliberation_candidate_id":deliberation_id,
            "feedback":"Premature feedback must fail",
            "recommendation_selections":[{"choice_id":"cache-invalidation-boundary","alternative_id":"versioned-facade"}],
            "recommendation_rationale":"This must not be recorded before user reasoning."
        }),
    ))
    .clone();
    assert!(premature_feedback["error"]
        .as_str()
        .is_some_and(|error| error.contains("feedback")));

    let responded = structured(&call(
        &mut adapter,
        "learning_deliberation",
        json!({
            "action":"respond_select",
            "response_origin":"delegated_test_operator",
            "project_id":project,
            "deliberation_candidate_id":deliberation_id,
            "user_turn":"I choose the versioned facade because one explicit invariant is easier to audit.",
            "user_rationale":"One explicit invariant is easier to audit.",
            "selections":[{"choice_id":"cache-invalidation-boundary","alternative_id":"versioned-facade"}]
        }),
    ))
    .clone();
    assert_eq!(responded["state"]["state"], "awaiting_agent_feedback");
    assert_eq!(responded["response_origin"], "delegated_test_operator");
    assert_eq!(responded["canonical_decision"], false);
    let response_source_id = responded["rounds"][0]["initial_response_source_id"]
        .as_str()
        .unwrap();
    let canonical = adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .unwrap();
    let response_source = canonical
        .sources
        .iter()
        .find(|s| s.source.id.to_string() == response_source_id)
        .unwrap();
    assert_eq!(
        response_source.source.current_host_response_origin(),
        volicord_context::CurrentHostResponseOrigin::DelegatedTestOperator
    );
    let projection = adapter
        .operations()
        .project_projection_selected(
            parse_project(&project),
            volicord_projections::WorkSelector::ExactWork(parse_context_identity(
                responded["goal_context_id"].as_str().unwrap(),
            )),
        )
        .unwrap();
    assert!(projection.candidate_inspection.iter().any(|candidate| {
        candidate.candidate_id.to_string() == deliberation_id
            && candidate.latest_learning_response_origin
                == volicord_context::CurrentHostResponseOrigin::DelegatedTestOperator
    }));
    assert_eq!(
        responded["rounds"][0]["user_rationale"],
        "One explicit invariant is easier to audit."
    );

    let feedback = structured(&call(
        &mut adapter,
        "learning_deliberation",
        json!({
            "action":"feedback",
            "project_id":project,
            "deliberation_candidate_id":deliberation_id,
            "feedback":"That choice centralizes the invariant; the cost is version bookkeeping and a required facade for every cache access.",
            "recommendation_selections":[{"choice_id":"cache-invalidation-boundary","alternative_id":"versioned-facade"}],
            "recommendation_rationale":"The repository has multiple mutation paths, so centralizing invalidation reduces omission risk."
        }),
    ))
    .clone();
    assert_eq!(feedback["state"]["state"], "feedback_provided");
    assert!(feedback["rounds"][0]["agent_recommendation"].is_object());

    let completed = structured(&call(
        &mut adapter,
        "learning_deliberation",
        json!({"action":"complete","project_id":project,"deliberation_candidate_id":deliberation_id}),
    ))
    .clone();
    assert_eq!(completed["state"]["state"], "completed");
    assert_eq!(completed["workflow"]["stage"], "materiality_review");
    let bound = structured(&bind_recorded_scope(&mut adapter, &review, &["src"])).clone();
    assert_eq!(bound["workflow"]["stage"], "ready_for_work");

    let runtime = RuntimeLayout::new(temporary.path().join("runtime")).expect("restart runtime");
    let mut restarted = HostAdapter::new(LocalOperations::new(runtime));
    let inspected = structured(&call(
        &mut restarted,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    let preserved = inspected["candidates"]
        .as_array()
        .expect("Candidate array")
        .iter()
        .find(|candidate| candidate["identity"] == deliberation_id)
        .expect("preserved Learning Deliberation");
    assert_eq!(
        preserved["learning_deliberation"]["state"]["state"],
        "completed"
    );
    let explanation = &preserved["learning_explanation_basis"];
    assert_eq!(explanation["availability"], "available");
    assert_eq!(
        explanation["statement_role"],
        "source_grounded_explanation_basis"
    );
    assert_eq!(explanation["generated_interpretation"], false);
    assert_eq!(explanation["selection_outcome"]["state"], "selected");
    assert_eq!(explanation["selection_outcome"]["completed"], true);
    assert_eq!(
        explanation["selection_outcome"]["selections"][0]["alternative_id"],
        "versioned-facade"
    );
    assert_eq!(
        explanation["latest_user_rationale"],
        "One explicit invariant is easier to audit."
    );
    assert!(explanation["latest_agent_feedback"]
        .as_str()
        .is_some_and(|feedback| feedback.contains("centralizes the invariant")));
    assert!(explanation["latest_agent_recommendation"]["rationale"]
        .as_str()
        .is_some_and(|rationale| rationale.contains("reduces omission risk")));
    assert_eq!(explanation["remaining_uncertainty"], json!([]));
    assert!(explanation["alternatives"]
        .as_array()
        .is_some_and(|alternatives| alternatives.iter().any(|alternative| {
            alternative["alternative_id"] == "mutation-sites"
                && alternative["technical_consequences"][0]
                    == "Simple reads but distributed invalidation obligations"
                && alternative["affected_scope"] == json!(["cache", "mutation paths"])
        })));
    let canonical = structured(&call(
        &mut restarted,
        "canonical_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    assert!(!canonical["records"]
        .as_array()
        .expect("canonical records")
        .iter()
        .any(|record| record["kind"] == "decision"));
    let recalled = structured(&call(
        &mut restarted,
        "recall",
        json!({"project_id":project}),
    ))
    .clone();
    assert_eq!(
        recalled["learning_context"][0]["state"]["state"],
        "completed"
    );
    assert_large_learning_recall(&mut restarted, &project, deliberation_id);
}

#[test]
fn aggregate_schema_diagnostic_reports_independent_discovery_problems() {
    let (_temporary, mut adapter, project) = setup();
    let invalid = structured(&call(
        &mut adapter,
        "engineering_choice_discovery",
        json!({"project_id":project,"unexpected":true}),
    ))
    .clone();
    assert_eq!(
        invalid["details"]["diagnostic"],
        "aggregate_schema_validation"
    );
    let problems = invalid["details"]["problems"]
        .as_array()
        .expect("aggregate problems");
    assert!(problems.len() >= 5, "{invalid}");
    assert!(problems
        .iter()
        .any(|problem| problem == "arguments.goal_context_id is required"));
    assert!(problems
        .iter()
        .any(|problem| problem == "arguments.choices is required"));
    assert!(problems
        .iter()
        .any(|problem| problem == "arguments.material_boundary_review is required"));
    assert!(problems
        .iter()
        .any(|problem| problem == "arguments.unexpected is not allowed"));
}

#[test]
fn active_learning_respects_non_interruption_for_routine_wording_and_tests() {
    for (user_turn, role, statement, non_interruption) in [
        (
            "Improve the parser. Teach me meaningful architecture and flow choices, but do not interrupt me for routine wording or test synchronization details",
            "learning",
            "Teach me meaningful architecture and flow choices",
            "do not interrupt me for routine wording or test synchronization details",
        ),
        (
            "Improve the parser. Explain the important alternatives and trade-offs, make important technical choices with me, and handle routine details without interrupting me.",
            "preference",
            "Explain the important alternatives and trade-offs, make important technical choices with me",
            "handle routine details without interrupting me",
        ),
    ] {
        assert_routine_participation_recovers(user_turn, role, statement, non_interruption);
    }
}

fn assert_routine_participation_recovers(
    user_turn: &str,
    role: &str,
    statement: &str,
    non_interruption: &str,
) {
    let (_temporary, mut adapter, project) = setup();
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({"project_id":project,"user_turn":user_turn,"role":"goal","work_transition":"start_new","statement":"Improve the parser"}),
    ))
    .clone();
    let learning = structured(&call(
        &mut adapter,
        "context_record",
        json!({"project_id":project,"user_turn":user_turn,"role":role,"statement":statement}),
    ))
    .clone();
    let constraint = structured(&call(
        &mut adapter,
        "context_record",
        json!({"project_id":project,"user_turn":user_turn,"role":"constraint","statement":non_interruption}),
    ))
    .clone();
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let discovery = structured(&call(
        &mut adapter,
        "engineering_choice_discovery",
        json!({
            "project_id":project,
            "goal_context_id":goal["context_item_id"],
            "baseline_analysis_snapshot_id":analyzed["analysis_snapshot_id"],
            "source_operation":"routine wording and test synchronization control",
            "summary":"Synchronize a maintenance diagnostic and its exact test assertion",
            "choices":[{
                "choice_id":"diagnostic-test-wording",
                "summary":"Update the diagnostic first or update the fixture assertion first",
                "affected_scope":["private diagnostic wording","test fixture assertion"],
                "alternatives":[
                    {"alternative_id":"wording-first","summary":"Change wording before synchronizing the assertion","technical_consequences":["The test is briefly stale during the edit"],"material_decomposition":{"state":"materially_atomic","rationale":"The fixture Source bounds this alternative to its stated outcome; no further product choice remains.","residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":"The alternative stated consequence","credible_implementations":["Direct implementation preserving the consequence","Private helper preserving the same consequence"],"remaining_material_outcomes":[],"source_basis":[analyzed["repository_source_id"]]}}},
                    {"alternative_id":"test-first","summary":"Change the assertion before synchronizing the wording","technical_consequences":["The test briefly anticipates the maintenance wording"],"material_decomposition":{"state":"materially_atomic","rationale":"The fixture Source bounds this alternative to its stated outcome; no further product choice remains.","residual_fork_closure":{"interaction_comparisons":[],"fixed_outcome":"The alternative stated consequence","credible_implementations":["Direct implementation preserving the consequence","Private helper preserving the same consequence"],"remaining_material_outcomes":[],"source_basis":[analyzed["repository_source_id"]]}}}
                ],
                "technical_consequences":["Only the order of a small synchronized maintenance edit differs"],
                "source_ids":[analyzed["repository_source_id"]],
                "effect_categories":["implementation_internal"],
                "relationship":{"state":"independent"},
                "evidence_state":"sufficient"
            }],
            "interaction_review":outside_interactions_json(analyzed["repository_source_id"].as_str().expect("Source")),
                "material_boundary_review":complete_material_boundary_review_json(
                analyzed["repository_source_id"].as_str().expect("repository Source"),
                &[("implementation_internal", &["diagnostic-test-wording"])],
            )
        }),
    ))
    .clone();
    let draft = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({"action":"draft","project_id":project,
            "engineering_choice_discovery_candidate_id":discovery["discovery_candidate_id"]}),
    ))
    .clone();
    let listed = adapter
        .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}))
        .expect("tools/list");
    let tool = listed["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .find(|tool| tool["name"] == "materiality_review")
        .expect("Materiality tool");
    assert!(tool["description"]
        .as_str()
        .expect("description")
        .contains("even when all dimensions have routine learning value"));
    let guidance = draft["learning_participation"]["description"]
        .as_str()
        .expect("participation guidance");
    assert!(guidance.contains("even when every current dimension is routine"));
    assert!(guidance.contains("requires no Learning Deliberation, Question, or canonical Decision"));
    assert!(guidance.contains("inactive is the default"));
    assert!(guidance.contains("Assess the complete current request semantically"));
    assert!(guidance.contains("without any Learning keyword"));
    assert!(guidance.contains("matching Learning or Preference Context"));
    assert!(guidance.contains("generic coding, agent-generated explanation, or keywords without current-host user provenance do not activate it"));
    let items = draft["behavioral_context_binding"]["available_context_items"]
        .as_array()
        .expect("bounded Context fits this fixture");
    let learning_binding = items
        .iter()
        .find(|item| item["context_item_id"] == learning["context_item_id"])
        .expect("learning binding");
    assert_eq!(learning_binding["statement"], statement);
    assert_eq!(
        learning_binding["verbatim_user_turn_source_ids"],
        json!([learning["source_id"]])
    );
    assert_eq!(
        draft["judgment_templates"][0]["discovery_owned"]["affected_scope"],
        json!(["private diagnostic wording", "test fixture assertion"])
    );
    assert!(tool["inputSchema"].to_string().contains(guidance));
    assert_eq!(
        discovery["workflow"]["input_guidance"]["authority_learning_routing"]["participation_rule"],
        guidance
    );
    let interruption = &draft["authority_learning_routing"]["pre_work_interruption"];
    assert_eq!(
        interruption,
        &discovery["workflow"]["input_guidance"]["authority_learning_routing"]
            ["pre_work_interruption"]
    );
    assert!(interruption["before_begin"]
        .as_str()
        .expect("pre-work interruption guidance")
        .contains("compare and explain"));
    assert!(interruption["when_comparison_is_enough"]
        .as_str()
        .expect("non-interrupting comparison guidance")
        .contains("without waiting"));
    let participation = draft_learning_participation(
        &draft,
        "active",
        json!({
            "user_turn_source_id":learning["source_id"],
            "verbatim_statement":statement
        }),
    );
    let mut request = draft_request(
        &draft,
        "Routine value does not erase explicit participation",
        participation.clone(),
        vec![draft_judgment(
            &draft,
            "diagnostic-test-wording",
            "agent_owned_implementation_choice",
            json!({
                "basis_summary":"This is internal agent-owned discretion.",
                "authority_counterfactual":"The synchronized edit order changes no material product outcome, so the detail remains agent-owned.",
                "materially_varying_outcomes":["the order of a private synchronized maintenance edit"],
                "contains_user_owned_outcome":false,
                "user_owned_outcomes":[],
                "ownership_rationale":"the alternatives are mechanically equivalent to users",
                "bounded_implementation_discretion_rationale":"both orders produce the same public wording and passing test",
                "ownership_source_ids":[analyzed["repository_source_id"]],
                "alternative_accounting":unresolved_alternative_accounting("diagnostic-test-wording", &["wording-first","test-first"], &analyzed["repository_source_id"]),
                "discretion_counterfactuals":discretion_counterfactuals("diagnostic-test-wording", &["wording-first","test-first"], &analyzed["repository_source_id"]),
                "learning_value":{"state":"routine","rationale":"No meaningful transferable understanding would be lost, and the user explicitly excluded routine wording and test synchronization from interruptions."}
            }),
        )],
    );
    request["behavioral_context_basis"] = json!({"context_item_ids":[learning["context_item_id"],constraint["context_item_id"]],"completeness_rationale":"The bounded Learning and non-interruption Constraint affect this review."});
    let mut excerpt = request.clone();
    excerpt["learning_participation"]["verbatim_statement"] = json!(statement
        .split_whitespace()
        .next()
        .expect("verbatim prefix"));
    let rejected = structured(&call(&mut adapter, "materiality_review", excerpt)).clone();
    assert_eq!(
        rejected["details"]["field_path"],
        "arguments.learning_participation.verbatim_statement"
    );
    assert_eq!(
        rejected["details"]["next_supported_action"]["engineering_choice_discovery_candidate_id"],
        discovery["discovery_candidate_id"]
    );
    let mut incomplete = request.clone();
    incomplete["judgments"][0]["discretion_counterfactuals"]
        .as_array_mut()
        .expect("counterfactuals")
        .pop();
    let rejected = structured(&call(&mut adapter, "materiality_review", incomplete)).clone();
    assert_eq!(
        rejected["details"]["field_path"],
        "arguments.judgments[0].discretion_counterfactuals"
    );
    let review = structured(&call(&mut adapter, "materiality_review", request)).clone();
    assert_eq!(review["workflow"]["stage"], "materiality_review");
    let bound = structured(&bind_recorded_scope(&mut adapter, &review, &["src"])).clone();
    assert_eq!(bound["workflow"]["stage"], "ready_for_work");
    assert_eq!(bound["workflow"]["blocks_ordinary_work"], false);
    let inspected = structured(&call(
        &mut adapter,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    let materiality = inspected["candidates"]
        .as_array()
        .expect("Candidate array")
        .iter()
        .find_map(|candidate| candidate["materiality_review"].as_object())
        .expect("Materiality Review inspection");
    assert_eq!(
        materiality["behavioral_context_basis"]["context_item_ids"],
        json!([learning["context_item_id"], constraint["context_item_id"]])
    );
    assert_eq!(materiality["learning_participation"], participation);
    assert_eq!(
        materiality["dimensions"][0]["learning_value"]["state"],
        "routine"
    );
    let canonical = adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .expect("canonical basis");
    assert!(canonical.active_questions.is_empty());
    assert!(canonical.active_decisions.is_empty());
    assert!(!inspected["candidates"]
        .as_array()
        .expect("Candidate array")
        .iter()
        .any(|candidate| candidate["learning_deliberation"].is_object()));
    let runtime = adapter.operations().layout().root().to_path_buf();
    drop(adapter);
    let mut fresh = HostAdapter::new(LocalOperations::new(
        RuntimeLayout::new(runtime).expect("restart runtime"),
    ));
    let recalled = structured(&call(&mut fresh, "recall", json!({"project_id":project}))).clone();
    let recovered = recalled["behaviorally_relevant_context"]
        .as_array()
        .expect("recovered behavioral Context")
        .iter()
        .find(|item| item["identity"] == learning["context_item_id"])
        .expect("explicit participation Context survives restart");
    assert_eq!(recovered["role"], role);
    assert_eq!(recovered["statement"], statement);
    assert_eq!(recovered["source_ids"][0], learning["source_id"]);
}

#[test]
fn active_learning_on_current_task_delegation_uses_non_decision_deliberation() {
    let (_temporary, mut adapter, project) = setup();
    let goal_turn =
        "Teach me through the trade-offs; choose the internal retry schedule for this task.";
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({"project_id":project,"user_turn":goal_turn,"role":"goal","work_transition":"start_new","statement":goal_turn}),
    ))
    .clone();
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let discovery_id = record_fixture_discovery(
        &adapter,
        &project,
        goal["context_item_id"].as_str().expect("Goal identity"),
        analyzed["analysis_snapshot_id"]
            .as_str()
            .expect("baseline identity"),
        analyzed["repository_source_id"]
            .as_str()
            .expect("repository Source identity"),
        FixtureEngineeringChoice {
            id: "retry-schedule",
            affected_scope: "retry-jitter",
            effect_category: EngineeringEffectCategory::ImplementationInternal,
        },
    );
    let review = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"record",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
            "rationale":"The current Goal delegates the bounded internal schedule while retaining active learning participation.",
            "learning_participation":{"state":"active","user_turn_source_id":goal["source_id"],"verbatim_statement":"Teach me through the trade-offs"},
            "judgments":[{
                "choice_id":"retry-schedule",
                "disposition":"delegated_implementation_choice",
                "basis_summary":"Exact current-task delegation covers the bounded internal retry schedule.",
                "authority_counterfactual":"The Goal explicitly says to choose this exact internal schedule; it does not rely on the broader feature request.",
                "materially_varying_outcomes":["the delegated retry scheduling behavior"],
                "contains_user_owned_outcome":true,
                "user_owned_outcomes":["selection of the explicitly delegated retry schedule"],
                "ownership_rationale":"the current user owns and explicitly delegates this bounded selection",
                "ownership_source_ids":[analyzed["repository_source_id"]],
                "alternative_accounting":unresolved_alternative_accounting("retry-schedule", &["first","second"], &analyzed["repository_source_id"]),
                "delegation_statement":"choose the internal retry schedule",
                "delegated_scope":["retry-jitter"],
                "learning_value":{"state":"deliberation_worthy","rationale":"Retry scheduling exposes reusable load-shaping trade-offs.","consequence_significance":["Synchronized retries can amplify transient load"],"transferable_principles":["Randomization can decorrelate distributed work"],"non_obvious_trade_offs":["More jitter reduces synchronization but broadens completion latency"],"interruption_counterfactual":"Without participation, the requested understanding of retry load shaping would be lost.","participation_scope_alignment":"The active learning scope includes meaningful distributed-operability choices."}
            }]
        }),
    ))
    .clone();
    assert_eq!(review["workflow"]["stage"], "learning_deliberation");
    assert_eq!(
        review["workflow"]["input_guidance"]["learning_selection_contract"]["authority"],
        "agent_owned_or_explicitly_delegated"
    );
    let review_id = review["review_candidate_id"]
        .as_str()
        .expect("review identity");
    let begun = structured(&call(
        &mut adapter,
        "learning_deliberation",
        json!({
            "action":"begin",
            "project_id":project,
            "review_candidate_id":review_id,
            "dimension_id":"retry-schedule",
            "source_operation":"delegated learning control",
            "problem":"Which retry schedule best balances load spreading and completion latency?",
            "established_facts":["The choice is internal and explicitly delegated for this task"]
        }),
    ))
    .clone();
    let deliberation_id = begun["deliberation_candidate_id"]
        .as_str()
        .expect("deliberation identity");
    let responded = structured(&call(
        &mut adapter,
        "learning_deliberation",
        json!({
            "action":"respond_select",
            "project_id":project,
            "deliberation_candidate_id":deliberation_id,
            "user_turn":"I select the first approach after comparing the load-shaping consequence.",
            "user_rationale":"It keeps the bounded implementation easy to inspect.",
            "selections":[{"choice_id":"retry-schedule","alternative_id":"first"}]
        }),
    ))
    .clone();
    assert_eq!(responded["state"]["state"], "awaiting_agent_feedback");
    let feedback = structured(&call(
        &mut adapter,
        "learning_deliberation",
        json!({
            "action":"feedback",
            "project_id":project,
            "deliberation_candidate_id":deliberation_id,
            "feedback":"The selected bounded schedule is easy to inspect; its load-spreading limit remains explicit.",
            "recommendation_selections":[{"choice_id":"retry-schedule","alternative_id":"first"}],
            "recommendation_rationale":"The bounded implementation favors inspectability for this scope."
        }),
    ))
    .clone();
    assert_eq!(feedback["state"]["state"], "feedback_provided");
    let completed = structured(&call(
        &mut adapter,
        "learning_deliberation",
        json!({"action":"complete","project_id":project,"deliberation_candidate_id":deliberation_id}),
    ))
    .clone();
    assert_eq!(completed["workflow"]["stage"], "materiality_review");
    let bound = structured(&bind_recorded_scope(&mut adapter, &review, &["src"])).clone();
    assert_eq!(bound["workflow"]["stage"], "ready_for_work");

    let canonical = structured(&call(
        &mut adapter,
        "canonical_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    assert!(!canonical["records"]
        .as_array()
        .expect("canonical records")
        .iter()
        .any(|record| record["kind"] == "decision"));
    let candidates = structured(&call(
        &mut adapter,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    assert!(!candidates["candidates"]
        .as_array()
        .expect("Candidate array")
        .iter()
        .any(|candidate| candidate["kind"] == "question"));
}

#[test]
fn exact_current_task_delegation_can_cover_one_material_outcome() {
    let (temporary, mut adapter, project) = setup();
    let goal_turn =
        "Add npm update availability; choose whether update checks are automatic or opt-in.";
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({"project_id":project,"user_turn":goal_turn,"role":"goal","work_transition":"start_new","statement":goal_turn}),
    ))
    .clone();
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let discovery_id = record_fixture_discovery(
        &adapter,
        &project,
        goal["context_item_id"].as_str().expect("Goal identity"),
        analyzed["analysis_snapshot_id"]
            .as_str()
            .expect("baseline identity"),
        analyzed["repository_source_id"]
            .as_str()
            .expect("repository Source identity"),
        FixtureEngineeringChoice {
            id: "npm-update-activation",
            affected_scope: "npm update activation policy",
            effect_category: EngineeringEffectCategory::UserVisibleBehaviorOrDefault,
        },
    );
    let review = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"record",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
            "rationale":"The current Goal explicitly delegates this one material activation outcome.",
            "learning_participation":{"state":"inactive"},
            "judgments":[{
                "choice_id":"npm-update-activation",
                "disposition":"delegated_implementation_choice",
                "basis_summary":"Exact current-task delegation covers this material activation policy.",
                "authority_counterfactual":"Automatic and opt-in checks are materially different, but the current-host statement explicitly delegates the exact choice between those outcomes.",
                "materially_varying_outcomes":["whether update checks activate automatically or only by opt-in"],
                "contains_user_owned_outcome":true,
                "user_owned_outcomes":["the update-check activation policy"],
                "ownership_rationale":"the alternatives change a user-visible default delegated by the user",
                "ownership_source_ids":[analyzed["repository_source_id"]],
                "alternative_accounting":unresolved_alternative_accounting("npm-update-activation", &["first","second"], &analyzed["repository_source_id"]),
                "delegation_statement":"choose whether update checks are automatic or opt-in",
                "delegated_scope":["npm update activation policy"],
                "learning_value":{"state":"routine","rationale":"Learning participation is inactive and does not alter authority."}
            }]
        }),
    ))
    .clone();

    assert_eq!(review["workflow"]["stage"], "materiality_review");
    let bound = structured(&bind_recorded_scope(&mut adapter, &review, &["src"])).clone();
    assert_eq!(bound["workflow"]["stage"], "ready_for_work");
    assert_eq!(bound["workflow"]["blocks_ordinary_work"], false);

    let repository = temporary.path().join("repository");
    fs::create_dir_all(repository.join("docs")).expect("docs directory");
    fs::create_dir_all(repository.join("tests")).expect("tests directory");
    fs::write(repository.join("docs/z.md"), "# uncovered\n").expect("docs change");
    fs::write(repository.join("tests/a.rs"), "#[test] fn uncovered() {}\n").expect("test change");
    let rejected = call(
        &mut adapter,
        "checkpoint_record",
        json!({
            "project_id":project,
            "goal_context_id":review["goal_context_id"],
            "baseline_analysis_snapshot_id":review["baseline_analysis_snapshot_id"],
            "kind":"handoff",
            "work_state":"paused",
            "applied_decision_ids":[],
            "decision_components":["transport-core","release-core"],
            "work_contexts":["transport","release"],
            "verification_basis":{"state":"ordinary_change"},
            "verification":[{"state":"not_run"}],
            "next_step":"Correct the bounded executable scope",
            "handoff_to":"next session"
        }),
    );
    assert_eq!(rejected["result"]["isError"], true, "{rejected}");
    let details = &structured(&rejected)["details"];
    assert_eq!(
        details["scope_violations"]["uncovered_paths"],
        json!(["docs/z.md", "tests/a.rs"])
    );
    assert_eq!(
        details["scope_violations"]["uncovered_components"],
        json!(["release-core", "transport-core"])
    );
    assert_eq!(
        details["scope_violations"]["uncovered_work_contexts"],
        json!(["release", "transport"])
    );
    assert_eq!(
        details["scope_violations"]["executable_scope"]["paths"],
        json!(["src"])
    );
    assert_eq!(
        details["scope_violations"]["required_next_action"],
        json!({"tool":"materiality_review","action":"inspect"})
    );
    assert_eq!(details["workflow"]["disposition"], "review_invalid");
}

#[test]
fn active_learning_keeps_exploratory_uncertainty_on_the_research_path() {
    let (_temporary, mut adapter, project) = setup();
    let goal_turn = "Teach me while you investigate the bounded retry behavior.";
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({"project_id":project,"user_turn":goal_turn,"role":"goal","work_transition":"start_new","statement":goal_turn}),
    ))
    .clone();
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let discovery_id = record_fixture_discovery(
        &adapter,
        &project,
        goal["context_item_id"].as_str().expect("Goal identity"),
        analyzed["analysis_snapshot_id"]
            .as_str()
            .expect("baseline identity"),
        analyzed["repository_source_id"]
            .as_str()
            .expect("repository Source identity"),
        FixtureEngineeringChoice {
            id: "retry-observation",
            affected_scope: "retry-runtime",
            effect_category: EngineeringEffectCategory::ImplementationInternal,
        },
    );
    let review = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"record",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
            "rationale":"Repository evidence is still required; learning participation does not settle that uncertainty.",
            "learning_participation":{"state":"active","user_turn_source_id":goal["source_id"],"verbatim_statement":"Teach me while you investigate"},
            "judgments":[{
                "choice_id":"retry-observation",
                "disposition":"exploratory_uncertainty",
                "exploratory_disposition":"research_required",
                "basis_summary":"Measure current runtime behavior before choosing an approach.",
                "authority_counterfactual":"Empirical retry behavior must be established before any remaining material authority choice is known.",
                "materially_varying_outcomes":["the private retry observation mechanism under investigation"],
                "contains_user_owned_outcome":false,
                "user_owned_outcomes":[],
                "ownership_rationale":"current evidence identifies an implementation uncertainty, not a product-policy selection",
                "bounded_implementation_discretion_rationale":"the research precedes any selection and all observed mechanisms remain inside settled behavior",
                "ownership_source_ids":[analyzed["repository_source_id"]],
                "alternative_accounting":unresolved_alternative_accounting("retry-observation", &["first","second"], &analyzed["repository_source_id"]),
                "discretion_counterfactuals":discretion_counterfactuals("retry-observation", &["first","second"], &analyzed["repository_source_id"]),
                "research_basis":["Inspect retained runtime observations for retry correlation"],
                "learning_value":{"state":"deliberation_worthy","rationale":"The evidence can illustrate retry correlation.","consequence_significance":["Correlated retries can amplify load"],"transferable_principles":["Observe uncertain behavior before selecting policy"],"non_obvious_trade_offs":["Extra observation delays implementation but avoids a speculative choice"],"interruption_counterfactual":"Without participation, the requested understanding of evidence-first retry design would be lost.","participation_scope_alignment":"The active learning scope includes meaningful operability evidence choices."}
            }]
        }),
    ))
    .clone();
    assert_eq!(review["workflow"]["stage"], "research_or_prototype");
    assert_eq!(review["workflow"]["disposition"], "research_required");
    let candidates = structured(&call(
        &mut adapter,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    assert!(!candidates["candidates"]
        .as_array()
        .expect("Candidate array")
        .iter()
        .any(|candidate| candidate["learning_deliberation"].is_object()
            || candidate["kind"] == "question"));
    let canonical = structured(&call(
        &mut adapter,
        "canonical_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    assert!(!canonical["records"]
        .as_array()
        .expect("canonical records")
        .iter()
        .any(|record| record["kind"] == "decision"));
}

#[test]
fn mcp_pending_research_accepts_zero_known_alternatives_without_authority() {
    for evidence in ["research_required", "prototype_required"] {
        for user_owned in [false, true] {
            let (_temporary, mut adapter, project) = setup();
            let turn = "Investigate the bounded uncertainty before implementing any outcome.";
            let goal = structured(&call(&mut adapter, "context_record", json!({
                "project_id":project,"user_turn":turn,"role":"goal","work_transition":"start_new","statement":turn
            }))).clone();
            let analyzed = structured(&call(
                &mut adapter,
                "repository_analyze",
                json!({"project_id":project}),
            ))
            .clone();
            let source = analyzed["repository_source_id"].as_str().expect("Source");
            let discovery = call(
                &mut adapter,
                "engineering_choice_discovery",
                json!({
                    "action":"record","project_id":project,"goal_context_id":goal["context_item_id"],
                    "baseline_analysis_snapshot_id":analyzed["analysis_snapshot_id"],
                    "source_operation":"bounded-research-fixture","summary":"Unknown alternatives require evidence, not invented identities.",
                    "choices":[{"choice_id":"uncertainty","summary":"Investigate the bounded outcome space", "affected_scope":["src"],
                        "alternatives":[],"technical_consequences":["The observable outcome is not yet established"],
                        "source_ids":[source],"effect_categories":["implementation_internal"],"relationship":{"state":"independent"},"evidence_state":evidence}],
                    "material_boundary_review":complete_material_boundary_review_json(source,&[("implementation_internal", &["uncertainty"])]),
                    "interaction_review":outside_interactions_json(source)
                }),
            );
            assert_eq!(discovery["result"]["isError"], false, "{discovery}");
            let discovery_id = structured(&discovery)["discovery_candidate_id"].clone();
            let draft = structured(&call(&mut adapter,"materiality_review",json!({"action":"draft","project_id":project,"engineering_choice_discovery_candidate_id":discovery_id}))).clone();
            let mut judgment = draft_judgment(
                &draft,
                "uncertainty",
                &format!("exploratory_uncertainty_{evidence}"),
                json!({
                    "basis_summary":"Read-only bounded research is needed before any outcome selection.",
                    "research_basis":["Inspect existing behavior using an external disposable fixture."],
                    "contains_user_owned_outcome":user_owned,
                    "user_owned_outcomes":if user_owned { json!(["The prospective user-visible outcome remains unresolved"]) } else { json!([]) },
                        "ownership_source_ids":[source],
                    "alternative_accounting":[],"discretion_counterfactuals":[],
                    "learning_value":{"state":"routine","rationale":"No implementation selection or learning interruption is claimed."}
                }),
            );
            if user_owned {
                judgment
                    .as_object_mut()
                    .expect("judgment")
                    .remove("bounded_implementation_discretion_rationale");
            }
            let review = call(
                &mut adapter,
                "materiality_review",
                draft_request(
                    &draft,
                    "Preserve incomplete investigation without implementation authority.",
                    draft_learning_participation(&draft, "inactive", json!({})),
                    vec![judgment.clone()],
                ),
            );
            assert_eq!(review["result"]["isError"], false, "{review}");
            assert_eq!(
                structured(&review)["workflow"]["stage"],
                "research_or_prototype"
            );
            assert_eq!(
                structured(&review)["workflow"]["blocks_ordinary_work"],
                true
            );
            let retained = structured(&call(&mut adapter,"materiality_review",json!({"action":"draft","project_id":project,"engineering_choice_discovery_candidate_id":discovery_id}))).clone();
            // Bounded findings can revise an investigation that is still pending.
            // The adapter owns evidence-kind assembly; overlapping disposition
            // and completion evidence must not reject an otherwise valid review.
            let mut evidence_revision = judgment.clone();
            evidence_revision["evidence_completion_basis"] = json!([
                "The bounded inspection is retained, but the credible alternative set is still unknown."
            ]);
            let revised = call(
                &mut adapter,
                "materiality_review",
                draft_request(
                    &retained,
                    "Retain bounded findings without claiming that investigation is resolved.",
                    draft_learning_participation(&retained, "inactive", json!({})),
                    vec![evidence_revision],
                ),
            );
            assert_eq!(revised["result"]["isError"], false, "{revised}");
            assert_eq!(
                structured(&revised)["review_candidate_id"],
                structured(&review)["review_candidate_id"]
            );
            assert_eq!(
                structured(&revised)["workflow"]["stage"],
                "research_or_prototype"
            );
            assert_eq!(
                structured(&revised)["workflow"]["blocks_ordinary_work"],
                true
            );
            let retained = structured(&call(&mut adapter,"materiality_review",json!({"action":"draft","project_id":project,"engineering_choice_discovery_candidate_id":discovery_id}))).clone();
            assert_eq!(retained["current_review"]["revision"], 2);
            // An invented accounting identity cannot fill an unknown set.
            judgment["alternative_accounting"] =
                unresolved_alternative_accounting("uncertainty", &["invented"], &json!(source));
            if !user_owned {
                judgment["discretion_counterfactuals"] =
                    discretion_counterfactuals("uncertainty", &["invented"], &json!(source));
            }
            let rejected = call(
                &mut adapter,
                "materiality_review",
                draft_request(
                    &retained,
                    "Reject an invented alternative.",
                    draft_learning_participation(&retained, "inactive", json!({})),
                    vec![judgment],
                ),
            );
            assert_eq!(rejected["result"]["isError"], true, "{rejected}");
            assert!(
                structured(&rejected)["error"]
                    .as_str()
                    .is_some_and(|e| e.contains("account exactly once")),
                "{rejected}"
            );
        }
    }
}

#[test]
fn mcp_preserves_bounded_verbatim_current_task_delegation_for_inspection() {
    let (temporary, mut adapter, project) = setup();
    let goal_turn = "Implement the change; choose the internal module name.";
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({
            "project_id":project,
            "user_turn":goal_turn,
            "role":"goal","work_transition":"start_new",
            "statement":goal_turn,
        }),
    ))
    .clone();
    let goal_context_id = goal["context_item_id"].as_str().expect("Goal identity");
    let goal_source_id = goal["source_id"].as_str().expect("Goal Source identity");
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let discovery_id = record_fixture_discovery(
        &adapter,
        &project,
        goal_context_id,
        analyzed["analysis_snapshot_id"]
            .as_str()
            .expect("baseline Analysis Snapshot"),
        goal_source_id,
        FixtureEngineeringChoice {
            id: "internal-module-name",
            affected_scope: "src/lib.rs",
            effect_category: EngineeringEffectCategory::ImplementationInternal,
        },
    );
    let review = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"record",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":discovery_id,
            "rationale":"The exact Goal delegates only the internal name.",
            "learning_participation":{"state":"inactive"},
            "judgments":[{
                "choice_id":"internal-module-name",
                "disposition":"delegated_implementation_choice",
                "basis_summary":"Exact bounded current-task delegation",
                "authority_counterfactual":"The Goal explicitly delegates the exact internal module name, not merely the encompassing change.",
                "materially_varying_outcomes":["the explicitly delegated internal module name"],
                "contains_user_owned_outcome":true,
                "user_owned_outcomes":["selection of the delegated internal name"],
                "ownership_rationale":"the user explicitly retained and delegated this bounded choice",
                "ownership_source_ids":[analyzed["repository_source_id"]],
                "alternative_accounting":unresolved_alternative_accounting("internal-module-name", &["first","second"], &analyzed["repository_source_id"]),
                "learning_value":{"state":"routine","rationale":"An internal module name is routine."},
                "delegation_statement":"choose the internal module name",
                "delegated_scope":["src/lib.rs"]
            }]
        }),
    ))
    .clone();
    assert!(review["review_candidate_id"].is_string(), "{review}");

    let inspected = structured(&call(
        &mut adapter,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    let evidence = inspected["candidates"]
        .as_array()
        .expect("Candidate array")
        .iter()
        .filter_map(|candidate| candidate["explicit_delegation_evidence"].as_array())
        .flatten()
        .next()
        .expect("delegation evidence");
    assert_eq!(evidence["dimension_id"], "internal-module-name");
    assert_eq!(evidence["bound_dimension_id"], "internal-module-name");
    assert_eq!(evidence["discovered_choice_ids"][0], "internal-module-name");
    assert_eq!(evidence["goal_context_id"], goal_context_id);
    assert_eq!(evidence["user_turn_source_id"], goal_source_id);
    assert_eq!(
        evidence["verbatim_statement"],
        "choose the internal module name"
    );
    assert_eq!(
        evidence["authority_kind"],
        "explicit_current_task_delegation"
    );
    assert!(evidence["semantic_rationale"]
        .as_str()
        .is_some_and(|rationale| rationale.contains("exact internal module name")));
    assert_eq!(evidence["effect_categories"][0], "implementation_internal");
    assert!(evidence["material_consequences"]
        .as_array()
        .is_some_and(|items| !items.is_empty()));
    assert!(inspected
        .to_string()
        .contains("choose the internal module name"));
    assert!(!inspected.to_string().contains(goal_turn));

    fs::create_dir_all(temporary.path().join("repository/src")).expect("resume source directory");
    fs::write(
        temporary.path().join("repository/src/lib.rs"),
        "mod chosen_name {}\n",
    )
    .expect("prior bounded work");
    let layout = adapter.operations().layout().clone();
    let mut adapter = HostAdapter::new(LocalOperations::new(layout));
    let resumed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    assert_eq!(resumed["workflow"]["stage"], "engineering_choice_discovery");
    let no_new = &resumed["workflow"]["input_guidance"]["when_no_new_material_choice"];
    assert_eq!(no_new["unreviewed_empty_submission"]["valid"], false);
    assert_eq!(
        no_new["source_grounded_no_fork_path"]["record_choices"],
        json!([])
    );
    assert_eq!(
        no_new["source_grounded_no_fork_path"]["materiality_judgments"],
        json!([])
    );
    assert_eq!(no_new["inspect_previous"]["tool"], "candidate_inspect");
    assert!(no_new["continued_work_path"]
        .as_array()
        .is_some_and(|steps| steps.iter().any(|step| step
            .as_str()
            .is_some_and(|text| text.contains("same stable choice identities")))));

    let resumed_discovery_id = record_fixture_discovery(
        &adapter,
        &project,
        goal_context_id,
        resumed["analysis_snapshot_id"]
            .as_str()
            .expect("resume baseline Analysis Snapshot"),
        resumed["repository_source_id"]
            .as_str()
            .expect("resume repository Source"),
        FixtureEngineeringChoice {
            id: "internal-module-name",
            affected_scope: "src/lib.rs",
            effect_category: EngineeringEffectCategory::ImplementationInternal,
        },
    );
    let resumed_draft = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"draft",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":resumed_discovery_id,
        }),
    ))
    .clone();
    assert_eq!(
        resumed_draft["current_goal"]["goal_context_id"],
        goal_context_id
    );
    assert_eq!(
        resumed_draft["current_goal"]["current_host_user_turn_source_ids"][0],
        goal_source_id
    );
    assert_eq!(
        resumed_draft["judgment_templates"][0]["discovery_owned"]["choice_id"],
        "internal-module-name"
    );
    let resumed_review = structured(&call(
        &mut adapter,
        "materiality_review",
        json!({
            "action":"record",
            "project_id":project,
            "engineering_choice_discovery_candidate_id":resumed_discovery_id,
            "rationale":"The retained choice remains exactly delegated on the fresh baseline.",
            "learning_participation":{"state":"inactive"},
            "judgments":[{
                "choice_id":"internal-module-name",
                "disposition":"delegated_implementation_choice",
                "basis_summary":"Re-evaluated exact bounded current-task delegation",
                "authority_counterfactual":"The retained verbatim statement still explicitly delegates this exact internal module-name dimension.",
                "materially_varying_outcomes":["the explicitly delegated internal module name"],
                "contains_user_owned_outcome":true,
                "user_owned_outcomes":["selection of the delegated internal name"],
                "ownership_rationale":"the user explicitly retained and delegated this bounded choice",
                "ownership_source_ids":[resumed["repository_source_id"]],
                "alternative_accounting":unresolved_alternative_accounting("internal-module-name", &["first","second"], &resumed["repository_source_id"]),
                "learning_value":{"state":"routine","rationale":"The retained internal module choice remains routine."},
                "delegation_statement":"choose the internal module name",
                "delegated_scope":["src/lib.rs"]
            }]
        }),
    ))
    .clone();
    let rebound = structured(&bind_recorded_scope(
        &mut adapter,
        &resumed_review,
        &["src/lib.rs"],
    ))
    .clone();
    assert_eq!(rebound["workflow"]["stage"], "ready_for_work");
    assert_eq!(rebound["workflow"]["blocks_ordinary_work"], false);
}

#[test]
fn checkpoint_refusal_returns_bounded_actionable_workflow_guidance() {
    let (_temporary, mut adapter, project) = setup();
    let goal = call(
        &mut adapter,
        "context_record",
        json!({
            "project_id":project,
            "user_turn":"Pause after checking work authority",
            "role":"goal","work_transition":"start_new",
            "statement":"Pause after checking work authority",
        }),
    );
    let goal_id = structured(&goal)["context_item_id"]
        .as_str()
        .expect("Goal identity");
    let baseline = call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    );
    let baseline_id = structured(&baseline)["analysis_snapshot_id"]
        .as_str()
        .expect("baseline identity");
    let refused = call(
        &mut adapter,
        "checkpoint_record",
        json!({
            "project_id":project,
            "goal_context_id":goal_id,
            "baseline_analysis_snapshot_id":baseline_id,
            "kind":"pause",
            "work_state":"paused",
            "applied_decision_ids":[],
            "verification_basis":{"state":"ordinary_change"},
            "verification":[{"state":"not_run"}],
            "next_step":"Record the required Materiality Review",
        }),
    );
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    let refused = structured(&refused);
    assert!(
        refused["error"]
            .as_str()
            .expect("error text")
            .contains("work authority is not resolved"),
        "{refused}"
    );
    assert_eq!(
        refused["details"]["workflow"]["stage"],
        "engineering_choice_discovery"
    );
    assert_eq!(
        refused["details"]["workflow"]["disposition"],
        "engineering_choice_discovery_required"
    );
    assert_eq!(
        refused["details"]["workflow"]["required_next_action"],
        json!({"tool":"engineering_choice_discovery","action":"draft"})
    );
    assert_eq!(refused["details"]["workflow"]["blocks_ordinary_work"], true);
}

#[test]
fn concurrent_mcp_writers_preserve_every_committed_context() {
    const WRITERS: usize = 8;
    let (_temporary, adapter, project) = setup();
    let runtime = adapter.operations().layout().root().to_path_buf();
    drop(adapter);
    let barrier = Arc::new(Barrier::new(WRITERS));
    let mut writers = Vec::new();
    for index in 0..WRITERS {
        let runtime = runtime.clone();
        let project = project.clone();
        let barrier = Arc::clone(&barrier);
        writers.push(thread::spawn(move || {
            let operations = LocalOperations::new(RuntimeLayout::new(runtime).expect("runtime"));
            let mut adapter = HostAdapter::new(operations);
            let statement = format!("bounded concurrent MCP context {index}");
            barrier.wait();
            let response = call(
                &mut adapter,
                "context_record",
                json!({
                    "project_id":project,
                    "user_turn":statement,
                    "role":"goal","work_transition":"start_new",
                    "statement":statement,
                }),
            );
            assert_eq!(response["result"]["isError"], false, "{response}");
            structured(&response)["context_item_id"]
                .as_str()
                .expect("Context identity")
                .to_owned()
        }));
    }
    let identities = writers
        .into_iter()
        .map(|writer| writer.join().expect("MCP writer"))
        .collect::<BTreeSet<_>>();
    assert_eq!(identities.len(), WRITERS);
    let restarted = LocalOperations::new(RuntimeLayout::new(runtime).expect("runtime"));
    let canonical = restarted
        .canonical_basis(parse_project(&project))
        .expect("canonical after concurrent MCP writes");
    let persisted = canonical
        .context_items
        .iter()
        .map(|item| item.id.to_string())
        .collect::<BTreeSet<_>>();
    assert!(identities
        .iter()
        .all(|identity| persisted.contains(identity)));
}

#[test]
fn candidate_inspection_distinguishes_empty_unavailable_corrupt_and_unsupported_dependencies() {
    let (_healthy_root, mut healthy, healthy_project) = setup();
    let healthy_response = call(
        &mut healthy,
        "candidate_inspect",
        json!({"project_id":healthy_project}),
    );
    let healthy_result = structured(&healthy_response);
    assert_eq!(healthy_result["health"], "available");
    assert_eq!(healthy_result["candidates"], json!([]));
    assert_eq!(healthy_result["issues"], json!([]));

    let (_unsupported_root, mut unsupported, unsupported_project) = setup();
    Connection::open(unsupported.operations().layout().candidate_store())
        .expect("open Candidate store")
        .execute(
            "UPDATE metadata SET value = '999' WHERE key = 'schema_version'",
            [],
        )
        .expect("set unsupported Candidate schema");
    assert_candidate_mcp_dependency(&mut unsupported, &unsupported_project, "unsupported");

    let (_corrupt_root, mut corrupt, corrupt_project) = setup();
    Connection::open(corrupt.operations().layout().candidate_store())
        .expect("open Candidate store")
        .execute("DROP TABLE candidates", [])
        .expect("remove required Candidate table");
    assert_candidate_mcp_dependency(&mut corrupt, &corrupt_project, "corrupt");

    let (_unavailable_root, mut unavailable, unavailable_project) = setup();
    let candidate_path = unavailable.operations().layout().candidate_store();
    fs::remove_file(&candidate_path).expect("remove Candidate store");
    fs::create_dir(&candidate_path).expect("replace Candidate store with unavailable path");
    assert_candidate_mcp_dependency(&mut unavailable, &unavailable_project, "unavailable");
}

fn assert_candidate_mcp_dependency(adapter: &mut HostAdapter, project: &str, expected: &str) {
    let response = call(adapter, "candidate_inspect", json!({"project_id":project}));
    assert_eq!(response["result"]["isError"], false, "{response}");
    let result = structured(&response);
    assert_eq!(result["health"], expected, "{result}");
    assert_eq!(result["candidates"], json!([]), "{result}");
    assert!(
        result["issues"]
            .as_array()
            .is_some_and(|issues| issues.iter().any(|issue| {
                issue["scope"] == "candidate_inspection"
                    && issue["kind"]
                        .as_str()
                        .is_some_and(|kind| kind.contains(expected))
            })),
        "{result}"
    );

    let understanding_response = call(
        adapter,
        "repository_understanding",
        json!({"project_id":project}),
    );
    let understanding = structured(&understanding_response);
    assert_eq!(understanding["health"], "degraded", "{understanding}");
    assert_eq!(understanding["candidate_dependency"], expected);

    let preview_response = call(
        adapter,
        "document_preview",
        json!({
            "project_id":project,
            "kind":"handoff-resume",
            "format":"markdown",
            "language":"en",
            "locale":"en"
        }),
    );
    let preview = structured(&preview_response);
    assert!(
        preview["content"]
            .as_str()
            .is_some_and(|content| content.to_lowercase().contains(expected)),
        "{preview}"
    );
}

#[test]
fn initializes_and_discovers_only_high_level_product_capabilities() {
    let (_temporary, mut adapter, _project) = setup();
    let initialized = adapter
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{}}}))
        .expect("initialize response");
    assert_eq!(initialized["result"]["serverInfo"]["name"], "volicord");
    let listed = adapter
        .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}))
        .expect("tools response");
    let names = listed["result"]["tools"]
        .as_array()
        .expect("tool array")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, HOST_TOOL_NAMES);
    assert!(!listed.to_string().contains("database"));
    assert!(!listed.to_string().contains("legacy"));
    for tool in listed["result"]["tools"].as_array().expect("tool array") {
        assert_schema_is_closed_and_described(&tool["inputSchema"]);
        assert_eq!(
            schema_shapes(&tool["inputSchema"]),
            expected_shapes(tool["name"].as_str().expect("tool name")),
            "schema/handler field contract drift for {}",
            tool["name"]
        );
    }
}

#[test]
fn instructions_and_descriptions_define_resolution_recall_and_user_decision_boundaries() {
    let (_temporary, mut adapter, _project) = setup();
    let initialized = adapter
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"capabilities":{}}}))
        .expect("initialize response");
    let instructions = initialized["result"]["instructions"]
        .as_str()
        .expect("server instructions");
    assert!(instructions.contains("Project work starts with project_resolve"));
    assert!(instructions.contains("workflow.required_next_action"));
    assert!(instructions.contains("For ordinary implementation"));
    assert!(instructions.contains("Authorized explanation-only production needs no new Goal, Discovery, Decision or Checkpoint"));
    assert!(instructions.contains("it never clears ordinary-work blockers"));
    assert!(instructions.contains("never bypass a blocker"));
    assert!(instructions.contains("Failed required transitions stay blocking"));
    assert!(instructions.contains("prose is not canonical resolution"));
    assert!(instructions.contains("Relevant evidence is not authority"));
    assert!(instructions.contains("exact dimension or containing scope"));
    assert!(instructions.contains("explicit current-host responses"));
    assert!(instructions.contains("separate authorization"));
    assert!(instructions.contains("observed outcomes"));
    assert!(instructions.contains("execution confirmation never selects scope"));
    assert!(
        instructions.len() < 1024,
        "server instructions should stay compact"
    );

    let listed = adapter
        .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}))
        .expect("tools response");
    let descriptions = listed["result"]["tools"]
        .as_array()
        .expect("tool array")
        .iter()
        .map(|tool| {
            (
                tool["name"].as_str().expect("tool name"),
                tool["description"].as_str().expect("tool description"),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    assert!(descriptions["project_resolve"]
        .to_lowercase()
        .contains("read-only"));
    assert!(descriptions["project_initialize"].contains("after resolution"));
    assert!(descriptions["project_initialize"].contains("local Git origin lineage"));
    assert!(descriptions["project_initialize"].contains("immediate origin hint"));
    assert!(descriptions["project_initialize"].contains("canonical repository-root basename"));
    assert!(descriptions["project_initialize"].contains("preserve it exactly"));
    assert!(descriptions["recall"].contains("Recall must succeed before repository inspection"));
    assert!(descriptions["inquiry_frontier"].contains("question_candidate"));
    assert!(descriptions["inquiry_frontier"].contains("presentation_receipt_id"));
    assert!(descriptions["decision_record"].contains("not presentation evidence"));
    assert!(descriptions["candidate_manage"].contains("submit a Candidate"));
    assert!(descriptions["candidate_manage"].contains("attach source-grounded repository research"));
    assert!(descriptions["candidate_manage"].contains("mark sufficient research ready"));
    assert!(
        descriptions["candidate_manage"].contains("explicitly promote a reviewed ready Candidate")
    );
    assert!(descriptions["decision_record"].contains("explicit current-host user response"));
    assert!(descriptions["decision_record"].contains("current Question revision"));
    for tool in ["inquiry_frontier", "decision_record"] {
        assert!(descriptions[tool].contains("existing valid presentation_receipt_id"));
        assert!(descriptions[tool].contains("exact current user_turn"));
        assert!(descriptions[tool]
            .contains("Do not re-present an unchanged Question merely for confirmation"));
    }
    assert!(descriptions["decision_record"]
        .contains("Explanation requests before selection are not Decisions"));
    assert!(descriptions["decision_record"].contains("clarify genuinely ambiguous answers"));
    assert!(descriptions["decision_record"].contains(
        "Changed revisions, stale/invalid receipts, rejected calls, or unavailable transitions"
    ));
    assert!(descriptions["decision_record"].contains("caller-supplied current-host response"));
    assert!(descriptions["decision_record"].contains("does not authenticate arbitrary chat text"));
    assert!(descriptions["decision_record"]
        .contains("never infer a Decision from recommendation, silence, or ordinary prose"));
    assert!(descriptions["decision_record"]
        .contains("unavailable transitions leave authority unresolved"));
    assert!(descriptions["decision_record"].contains("ordinary prose"));
    assert!(descriptions["candidate_manage"].contains("leaves question_required blocking"));
    assert!(descriptions["materiality_review"].contains("broad Goal alone is not delegation"));
    assert!(descriptions["materiality_review"].contains("semantic rationale"));
    assert!(
        descriptions["materiality_review"].contains("may constrain alternatives without settling")
    );
    assert!(descriptions["materiality_review"]
        .contains("account exactly once for every discovered alternative"));
    assert!(descriptions["materiality_review"].contains("changelog/release-note"));
    assert!(descriptions["materiality_review"].contains("revise Materiality first"));
    assert!(descriptions["materiality_review"].contains("never by authorizing the repository root"));
    assert!(descriptions["context_record"].contains("caller-reported"));
    assert!(descriptions["context_record"].contains("does not authenticate"));
    assert!(descriptions["context_record"].contains("One turn may require repeated calls"));
    assert!(descriptions["context_record"].contains("could change authority"));
    assert!(descriptions["context_record"].contains("do not collapse the whole turn"));
    assert!(descriptions["recall"].contains("Learning, Preference, and Constraint"));
    assert!(descriptions["repository_analyze"].contains("authorized local repository"));
    assert!(descriptions["repository_analyze"].contains("source-semantic analysis"));
    assert!(descriptions["repository_analyze"].contains("source-semantic analyzer is local"));
    assert!(
        descriptions["repository_analyze"].contains("before the first ordinary repository write")
    );
    assert!(descriptions["repository_analyze"].contains("pre-work Checkpoint baseline"));
    assert!(descriptions["repository_analyze"]
        .contains("repository_source_id as the canonical source_ids basis"));
    assert!(descriptions["repository_analyze"]
        .contains("no background-provider or network transmission"));
    assert!(descriptions["repository_analyze"].contains("local Runtime Home"));
    assert!(descriptions["repository_analyze"].contains("background_semantic_operation"));
    assert!(descriptions["checkpoint_record"].contains("numeric exit status"));
    assert!(descriptions["checkpoint_record"].contains("exact transient command_invocation"));
    assert!(descriptions["checkpoint_record"].contains("presentation-only command_label"));
    assert!(descriptions["checkpoint_record"].contains("without retaining raw arguments"));
    assert!(descriptions["checkpoint_record"].contains("output-only text is insufficient"));
    assert!(descriptions["checkpoint_record"]
        .contains("verification after the final meaningful mutation"));
    assert!(descriptions["checkpoint_record"]
        .contains("a later mutation invalidates earlier verification"));
    assert!(descriptions["checkpoint_record"].contains("Pre-mutation success, inspection, a prior Checkpoint, or prose success cannot certify later changes"));
    assert!(descriptions["checkpoint_record"]
        .contains("standalone bounded verifier as the unambiguous terminal evidence path"));
    assert!(descriptions["checkpoint_record"]
        .contains("Compound commands remain useful for ordinary diagnostics"));
    assert!(descriptions["checkpoint_record"].contains("must not be the only terminal evidence"));
    assert!(descriptions["checkpoint_record"]
        .contains("same execution identity through terminal completion"));
    assert!(descriptions["checkpoint_record"]
        .contains("actual numeric exit/termination outcome together"));
    assert!(descriptions["checkpoint_record"].contains(
        "no-write exploratory continuation have no artificial post-mutation validation requirement"
    ));

    for rule in [
        "first complete the bounded scratch experiment actually supporting the conclusion",
        "Ad-hoc diagnostics may precede that terminal experiment",
        "only read-only inspection/reporting that does not supersede or obscure its execution basis",
        "If later substantive executable diagnostics occur, establish a later bounded exploratory execution with observed numeric completion",
        "do not reuse an earlier superseded experiment",
        "Truthfully record no repository changed paths",
        "include the terminal bounded experiment in verification facts",
        "actual numeric exit/termination from the same execution",
        "Never claim success from prose or output alone",
        "preserve failed or indeterminate experiments as such",
        "never promote arbitrary successful commands to repository validation or use exploration to certify repository mutations",
        "Do not run meaningless extra repository validation merely to create a Checkpoint",
    ] {
        assert!(descriptions["checkpoint_record"].contains(rule), "missing exploratory guidance: {rule}");
    }

    assert!(descriptions["checkpoint_record"].contains("retained pre-write Review basis"));
    assert!(descriptions["checkpoint_record"].contains("cannot replace the pre-work baseline"));
    assert!(descriptions["checkpoint_record"].contains("captured_source_id"));
}

fn read_analysis_metadata(path: &Path) -> Value {
    let manifest: Value = serde_json::from_slice(&fs::read(path).expect("Analysis manifest"))
        .expect("supported Analysis manifest");
    let hash = manifest["metadata_blob"]
        .as_str()
        .expect("metadata blob identity");
    let blob = fs::read(
        path.parent()
            .unwrap()
            .join("blobs")
            .join(format!("{hash}.metadata")),
    )
    .expect("published Analysis metadata blob");
    let magic = b"VOLICORD-BLOB-ZSTD1\0";
    assert!(blob.starts_with(magic));
    let offset = magic.len();
    let length = u64::from_le_bytes(blob[offset..offset + 8].try_into().unwrap());
    let decoded = zstd::stream::decode_all(&blob[offset + 8..]).expect("Analysis metadata");
    assert_eq!(decoded.len() as u64, length);
    serde_json::from_slice(&decoded).expect("typed Analysis metadata")
}

fn write_analysis_metadata(path: &Path, metadata: &Value) {
    let encoded = serde_json::to_vec(metadata).expect("metadata JSON");
    let compressed = zstd::stream::encode_all(encoded.as_slice(), 9).expect("metadata compression");
    let mut blob = b"VOLICORD-BLOB-ZSTD1\0".to_vec();
    blob.extend_from_slice(&(encoded.len() as u64).to_le_bytes());
    blob.extend_from_slice(&compressed);
    let hash = format!("{:x}", Sha256::digest(&blob));
    fs::write(
        path.parent()
            .unwrap()
            .join("blobs")
            .join(format!("{hash}.metadata")),
        blob,
    )
    .expect("publish test metadata blob");
    let mut manifest: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    manifest["metadata_blob"] = json!(hash);
    fs::write(path, serde_json::to_vec(&manifest).unwrap()).unwrap();
}

#[test]
fn repository_analysis_exposes_its_canonical_source_identity_without_display_parsing() {
    use volicord_context::SourcePayload;

    let (temporary, mut adapter, project) = setup();
    let repository = temporary.path().join("repository");
    fs::write(repository.join("README.md"), "# Host analysis fixture\n")
        .expect("repository fixture");
    let project_id = parse_project(&project);

    let response = call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    );
    assert_eq!(response["result"]["isError"], false, "{response}");
    let result = structured(&response);
    assert_eq!(result["project_id"], project);
    assert!(matches!(
        result["state"].as_str(),
        Some("succeeded" | "partial")
    ));
    let analysis_id = result["analysis_snapshot_id"]
        .as_str()
        .expect("Analysis Snapshot identity");
    let repository_snapshot_id = result["repository_snapshot_id"]
        .as_str()
        .expect("Repository Snapshot identity");
    let repository_source_id = result["repository_source_id"]
        .as_str()
        .expect("repository Source identity");

    let route = &result["repository_reading"]["inspect"];
    let mut args = route["arguments"].clone();
    args["requested_language"] = json!("ko");
    let before_read = adapter
        .operations()
        .privacy_status(project_id)
        .expect("privacy");
    let repository_read = call(
        &mut adapter,
        route["tool"].as_str().expect("read tool"),
        args,
    );
    assert_eq!(
        repository_read["result"]["isError"], false,
        "{repository_read}"
    );
    let scoped = structured(&repository_read);
    assert_eq!(scoped["read_only"], true);
    assert_eq!(scoped["analysis_snapshot_id"], analysis_id);
    assert_eq!(
        scoped["repository_explanation"]["explanation_state"],
        "missing"
    );
    assert_eq!(
        scoped["handoff_readback"],
        json!({"language":"ko","article_state":"missing","has_overview_introduction":false,
            "has_article_body":false,"reading_complete":false,"publication_id":null})
    );
    assert_eq!(
        result["repository_reading"]["handoff_check"]["independent_of"],
        "work"
    );
    assert_eq!(
        scoped["authoring_handoff"]["cli_arguments"],
        json!([
            "--project",
            project,
            "repository",
            "explain",
            "produce",
            "--analysis",
            analysis_id,
            "--language",
            "ko",
            "--reason",
            "boundary"
        ])
    );
    assert_eq!(
        before_read,
        adapter
            .operations()
            .privacy_status(project_id)
            .expect("privacy after read")
    );

    let analysis_path = adapter
        .operations()
        .layout()
        .analysis_project_dir(project_id)
        .join(format!("{analysis_id}.json"));
    let analysis: Value =
        serde_json::from_slice(&fs::read(&analysis_path).expect("published Analysis manifest"))
            .expect("supported Analysis manifest");
    assert_eq!(analysis["identity"], analysis_id);
    assert_eq!(
        read_analysis_metadata(&analysis_path)["repository_snapshot"],
        repository_snapshot_id
    );
    assert_eq!(
        read_analysis_metadata(&analysis_path)["repository_source"]["identity"],
        repository_source_id
    );

    let canonical = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical analysis basis");
    let repository_source = canonical
        .sources
        .iter()
        .find(|basis| basis.source.id.to_string() == repository_source_id)
        .expect("canonical repository Source recorded for the analysis");
    assert!(matches!(
        &repository_source.source.payload,
        SourcePayload::RepositorySnapshot { .. }
    ));

    let persisted_again: Value = serde_json::from_slice(
        &fs::read(
            adapter
                .operations()
                .layout()
                .analysis_project_dir(project_id)
                .join(format!("{analysis_id}.json")),
        )
        .expect("same published Analysis manifest"),
    )
    .expect("same supported Analysis manifest");
    assert_eq!(persisted_again["identity"], analysis_id);
    assert_eq!(
        read_analysis_metadata(&analysis_path)["repository_source"]["identity"],
        repository_source_id,
        "the structured Source identity is stable for the returned analysis"
    );
    fs::write(repository.join("README.md"), "# Changed after analysis\n").expect("changed fixture");
    let stale = call(
        &mut adapter,
        "repository_understanding",
        json!({
            "project_id":project,"reading_focus":"repository_explanation","requested_language":"ko"
        }),
    );
    assert_eq!(stale["result"]["isError"], false, "{stale}");
    assert_eq!(structured(&stale)["analysis_state"], "stale");
    assert!(structured(&stale).get("authoring_handoff").is_none());
}

#[test]
fn repository_analysis_observation_basis_tracks_content_git_and_worktree_state() {
    let (temporary, mut adapter, project) = setup();
    let repository = temporary.path().join("repository");
    fs::write(repository.join("main.py"), "VALUE = 1\n").expect("fixture");
    let analyze = |adapter: &mut HostAdapter| {
        let response = call(adapter, "repository_analyze", json!({"project_id":project}));
        assert_eq!(response["result"]["isError"], false, "{response}");
        let result = structured(&response);
        let basis = result["repository_observation_basis"]
            .as_str()
            .expect("complete observation basis");
        assert_eq!(basis.len(), 71);
        assert!(basis.starts_with("sha256:"));
        assert!(basis[7..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
        result.clone()
    };
    let first = analyze(&mut adapter);
    let repeated = analyze(&mut adapter);
    for identity in [
        "repository_source_id",
        "repository_snapshot_id",
        "analysis_snapshot_id",
    ] {
        assert_ne!(first[identity], repeated[identity]);
    }
    assert_eq!(
        first["repository_observation_basis"],
        repeated["repository_observation_basis"]
    );
    fs::write(repository.join("main.py"), "VALUE = 2\n").expect("same-size content change");
    let changed = analyze(&mut adapter);
    assert_ne!(
        first["repository_observation_basis"],
        changed["repository_observation_basis"]
    );
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .current_dir(&repository)
            .args(args)
            .output()
            .expect("Git");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    git(&["init", "-q"]);
    git(&["add", "."]);
    git(&[
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.invalid",
        "commit",
        "-qm",
        "fixture",
    ]);
    let clean = analyze(&mut adapter);
    assert_ne!(
        changed["repository_observation_basis"],
        clean["repository_observation_basis"]
    );
    assert_eq!(
        clean["repository_observation_basis"],
        analyze(&mut adapter)["repository_observation_basis"]
    );
    git(&["checkout", "-qb", "another-reference"]);
    let branch = analyze(&mut adapter);
    assert_ne!(
        clean["repository_observation_basis"],
        branch["repository_observation_basis"]
    );
    fs::write(repository.join("main.py"), "VALUE = 3\n").expect("dirty content");
    let unstaged = analyze(&mut adapter);
    assert_ne!(
        branch["repository_observation_basis"],
        unstaged["repository_observation_basis"]
    );
    git(&["add", "main.py"]);
    let staged = analyze(&mut adapter);
    assert_ne!(
        unstaged["repository_observation_basis"], staged["repository_observation_basis"],
        "index status changes without a content change"
    );
    assert_eq!(
        staged["repository_observation_basis"],
        analyze(&mut adapter)["repository_observation_basis"]
    );
}

#[test]
fn repository_analysis_preserves_typed_degradation_and_bounded_diagnostics() {
    let (temporary, mut adapter, project) = setup();
    let repository = temporary.path().join("repository");
    fs::create_dir(repository.join("src")).expect("Rust source directory");
    fs::write(
        repository.join("Cargo.toml"),
        "[package]\nname='host-analysis-fixture'\nversion='0.1.0'\n",
    )
    .expect("Cargo manifest");
    fs::write(
        repository.join("src/lib.rs"),
        "pub fn answer() -> u32 { 42 }\n#[cfg(test)]\nmod tests { #[test] fn answer_is_stable() { assert_eq!(super::answer(), 42); } }\n",
    )
    .expect("Rust source");

    let response = call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    );
    assert_eq!(response["result"]["isError"], false, "{response}");
    let result = structured(&response);
    assert_eq!(result["state"], "partial", "{result}");
    assert!(result["diagnostic"]
        .as_str()
        .is_some_and(|diagnostic| diagnostic.contains("inspect capability_reports")));
    assert!(result["partial_scopes"]
        .as_array()
        .is_some_and(|scopes| scopes.iter().any(|scope| scope
            .as_str()
            .is_some_and(|scope| scope.contains("Structural:Some(Rust)")))));
    assert!(!result["failed_scopes"]
        .as_array()
        .expect("failed scopes")
        .iter()
        .any(|scope| scope
            .as_str()
            .is_some_and(|scope| scope.contains("Structural:Some(Rust)"))));

    let reports = result["capability_reports"]
        .as_array()
        .expect("capability reports");
    let report = |capability: &str, language: Option<&str>| {
        reports
            .iter()
            .find(|report| {
                report["capability"] == capability
                    && match language {
                        Some(language) => report["language"]["kind"] == language,
                        None => report["language"].is_null(),
                    }
            })
            .unwrap_or_else(|| panic!("missing {capability} report for {language:?}"))
    };
    let rust_structural = report("structural", Some("rust"));
    assert_eq!(rust_structural["state"], "partial");
    assert!(rust_structural["coverage"]["covered_entity_count"]
        .as_u64()
        .is_some_and(|count| count > 0));
    assert!(rust_structural["reason"].is_string());
    assert!(rust_structural["usable_remainder"].is_string());
    assert_eq!(rust_structural["recovery_owner"], "repository_intelligence");
    assert!(rust_structural["safe_next_action"]
        .as_str()
        .is_some_and(|action| action.contains("Use the reported usable remainder")));
    assert!(rust_structural["adapter"].is_object());
    assert!(rust_structural["analyzer"].is_object());

    let cargo_ecosystem = report("ecosystem", Some("rust"));
    assert!(matches!(
        cargo_ecosystem["state"].as_str(),
        Some("available" | "partial")
    ));
    assert!(cargo_ecosystem["coverage"]["included_count"]
        .as_u64()
        .is_some_and(|count| count > 0));
    assert!(cargo_ecosystem["usable_remainder"].is_string());

    let rust_semantic = report("semantic", Some("rust"));
    assert!(matches!(
        rust_semantic["state"].as_str(),
        Some("available" | "partial")
    ));
    assert!(rust_semantic["coverage"]["covered_relation_count"]
        .as_u64()
        .is_some_and(|count| count > 0));
    assert_eq!(
        rust_semantic["analyzer"]["name"],
        "volicord-source-semantic-index"
    );

    let agent_assisted = report("agent_assisted", Some("rust"));
    assert_eq!(agent_assisted["state"], "unavailable");
    assert!(agent_assisted["reason"]
        .as_str()
        .is_some_and(|reason| reason.contains("no interactive host interpretation")));
    assert!(agent_assisted["safe_next_action"].is_string());

    let toml_structural = report("structural", Some("toml"));
    assert_eq!(toml_structural["state"], "unsupported");
    assert!(toml_structural["reason"].is_string());
    assert!(toml_structural["safe_next_action"]
        .as_str()
        .is_some_and(|action| action.contains("do not retry")));

    let diagnostics = result["diagnostics"].as_array().expect("diagnostics");
    assert!(diagnostics.len() <= 64);
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic["code"] == "structural.construct_limit"));
    assert!(diagnostics.iter().all(|diagnostic| {
        diagnostic["identity"].is_string()
            && diagnostic["severity"].is_string()
            && diagnostic["message"].is_string()
            && diagnostic["affected_area"].is_object()
    }));
    assert!(result["diagnostics_omitted_count"].is_u64());
}

#[test]
fn failed_repository_analysis_does_not_fabricate_a_source_identity() {
    let (temporary, mut adapter, project) = setup();
    fs::remove_dir(temporary.path().join("repository")).expect("remove bound repository");

    let response = call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    );
    assert_eq!(response["result"]["isError"], true, "{response}");
    assert!(structured(&response).get("repository_source_id").is_none());
}

#[test]
fn tool_annotations_match_the_pinned_mcp_effect_and_world_contract() {
    let (_temporary, mut adapter, _project) = setup();
    let listed = adapter
        .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}))
        .expect("tools response");
    let tools = listed["result"]["tools"]
        .as_array()
        .expect("tool array")
        .iter()
        .map(|tool| (tool["name"].as_str().expect("tool name"), tool))
        .collect::<std::collections::BTreeMap<_, _>>();

    for name in [
        "project_resolve",
        "project_health",
        "recall",
        "repository_understanding",
        "inquiry_frontier",
        "canonical_inspect",
        "candidate_inspect",
        "privacy_status",
        "document_preview",
    ] {
        assert_eq!(
            tools[name]["annotations"],
            json!({"readOnlyHint":true,"openWorldHint":false}),
            "{name}"
        );
    }
    for name in [
        "project_initialize",
        "repository_analyze",
        "decision_record",
        "context_record",
        "checkpoint_record",
        "guarded_interaction",
        "work_source",
        "question_candidate",
    ] {
        assert_eq!(
            tools[name]["annotations"],
            json!({"readOnlyHint":false,"destructiveHint":false,"idempotentHint":false,"openWorldHint":false}),
            "{name}"
        );
    }
    for name in ["canonical_mutate", "candidate_manage"] {
        assert_eq!(
            tools[name]["annotations"],
            json!({"readOnlyHint":false,"destructiveHint":true,"idempotentHint":false,"openWorldHint":false}),
            "{name}"
        );
    }
    assert_eq!(
        tools["background_semantic_operation"]["annotations"],
        json!({"readOnlyHint":false,"destructiveHint":false,"idempotentHint":false,"openWorldHint":true})
    );

    for tool in tools.values() {
        for key in tool["annotations"]
            .as_object()
            .expect("tool annotations")
            .keys()
        {
            assert!(
                [
                    "readOnlyHint",
                    "destructiveHint",
                    "idempotentHint",
                    "openWorldHint"
                ]
                .contains(&key.as_str()),
                "unsupported pinned annotation: {key}"
            );
        }
    }
}

#[test]
fn project_resolve_reports_not_found_then_current_binding_without_mutation() {
    let temporary = tempdir().expect("temporary directory");
    let repository = temporary.path().join("repository");
    fs::create_dir(&repository).expect("repository");
    let operations = LocalOperations::new(
        RuntimeLayout::new(temporary.path().join("runtime")).expect("runtime layout"),
    );
    let mut adapter = HostAdapter::new(operations);

    assert!(!adapter.operations().layout().root().exists());
    let not_found = call(
        &mut adapter,
        "project_resolve",
        json!({"repository":repository}),
    );
    assert_eq!(not_found["result"]["isError"], false, "{not_found}");
    assert_eq!(structured(&not_found)["status"], "not_found");
    assert_eq!(
        structured(&not_found)["workflow"]["stage"],
        "project_initialization"
    );
    assert!(structured(&not_found)["workflow"]["required_next_action"].is_null());
    let setup = &structured(&not_found)["workflow"]["input_guidance"];
    assert_eq!(
        setup["if_creating_new_project"]["tool"],
        "project_initialize"
    );
    assert!(setup["if_connecting_existing_project"]["bind_command"]
        .as_str()
        .unwrap()
        .contains("--project PROJECT_ID bind"));
    assert_eq!(
        structured(&not_found)["canonical_repository_path"],
        json!(fs::canonicalize(&repository).expect("canonical repository path"))
    );
    assert!(!adapter.operations().layout().root().exists());
    for runtime_state in [
        adapter.operations().layout().canonical_store(),
        adapter.operations().layout().candidate_store(),
        adapter.operations().layout().privacy_store(),
        adapter.operations().layout().guarded_store(),
        adapter.operations().layout().derived_dir(),
        adapter.operations().layout().artifacts_dir(),
    ] {
        assert!(
            !runtime_state.exists(),
            "{} was created",
            runtime_state.display()
        );
    }

    let initialized = call(
        &mut adapter,
        "project_initialize",
        json!({"repository":repository}),
    );
    assert_eq!(initialized["result"]["isError"], false, "{initialized}");
    assert_eq!(structured(&initialized)["display_name"], "repository");
    let project = structured(&initialized)["project_id"]
        .as_str()
        .expect("Project identity")
        .to_owned();
    let project_id = parse_project(&project);
    let before = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("before resolution");
    let found = call(
        &mut adapter,
        "project_resolve",
        json!({"repository":repository}),
    );
    assert_eq!(found["result"]["isError"], false, "{found}");
    assert_eq!(structured(&found)["status"], "found");
    assert_eq!(structured(&found)["workflow"]["stage"], "recall");
    assert_eq!(
        structured(&found)["workflow"]["required_next_action"]["tool"],
        "recall"
    );
    assert_eq!(structured(&found)["project_id"], project);
    assert_eq!(structured(&found)["binding"]["revision"], 1);
    assert_eq!(
        structured(&found)["binding"]["canonical_repository_path"],
        json!(fs::canonicalize(&repository).expect("canonical repository path"))
    );
    assert_eq!(
        before,
        adapter
            .operations()
            .canonical_basis(project_id)
            .expect("after resolution")
    );
}

#[test]
fn imported_project_requires_explicit_checkout_selection_in_mcp() {
    let temporary = tempdir().unwrap();
    let origin = LocalOperations::new(RuntimeLayout::new(temporary.path().join("origin")).unwrap());
    let project = origin
        .initialize_project("Existing project", None)
        .unwrap()
        .project
        .id;
    let bundle = temporary.path().join("project.json");
    origin.export_bundle(project, &bundle).unwrap();
    let repository = temporary.path().join("new-checkout");
    fs::create_dir(&repository).unwrap();
    let restored =
        LocalOperations::new(RuntimeLayout::new(temporary.path().join("restored")).unwrap());
    assert_eq!(restored.import_bundle(&bundle).unwrap().project_id, project);
    let mut adapter = HostAdapter::new(restored);
    let before = adapter.operations().canonical_basis(project).unwrap();
    let response = call(
        &mut adapter,
        "project_resolve",
        json!({"repository":repository}),
    );
    let resolution = structured(&response);
    assert_eq!(resolution["status"], "not_found");
    assert!(resolution["workflow"]["required_next_action"].is_null());
    assert_eq!(resolution["workflow"]["blocks_ordinary_work"], true);
    assert_eq!(
        adapter.operations().canonical_basis(project).unwrap(),
        before
    );
    adapter
        .operations()
        .bind_project(project, None, &repository)
        .unwrap();
    let response = call(
        &mut adapter,
        "project_resolve",
        json!({"repository":repository}),
    );
    assert_eq!(structured(&response)["project_id"], project.to_string());
    assert_eq!(
        structured(&response)["workflow"]["required_next_action"]["tool"],
        "recall"
    );
}

#[test]
fn project_initialize_prefers_repository_native_identity_unless_name_is_explicit() {
    let temporary = tempdir().expect("temporary directory");
    let source = temporary.path().join("polyglot-medium");
    fs::create_dir_all(&source).expect("source repository");
    assert!(Command::new("git")
        .arg("-C")
        .arg(&source)
        .args(["init", "-q"])
        .status()
        .expect("git init")
        .success());
    assert!(Command::new("git")
        .arg("-C")
        .arg(&source)
        .args([
            "remote",
            "add",
            "origin",
            "https://github.com/tree-sitter/tree-sitter.git",
        ])
        .status()
        .expect("upstream origin")
        .success());
    let repository = temporary
        .path()
        .join("misleading-Volicord")
        .join("repository");
    fs::create_dir_all(repository.parent().expect("clone parent")).expect("outer repository");
    assert!(Command::new("git")
        .args(["clone", "-q"])
        .arg(&source)
        .arg(&repository)
        .status()
        .expect("git clone")
        .success());
    let explicit_source = temporary.path().join("small-python");
    fs::create_dir(&explicit_source).expect("explicit source repository");
    assert!(Command::new("git")
        .arg("-C")
        .arg(&explicit_source)
        .args(["init", "-q"])
        .status()
        .expect("explicit git init")
        .success());
    assert!(Command::new("git")
        .arg("-C")
        .arg(&explicit_source)
        .args([
            "remote",
            "add",
            "origin",
            "git@github.com:pallets/itsdangerous.git",
        ])
        .status()
        .expect("explicit upstream origin")
        .success());
    let explicit_repository = temporary.path().join("explicit-cycle").join("repository");
    fs::create_dir_all(explicit_repository.parent().expect("explicit clone parent"))
        .expect("explicit clone parent");
    assert!(Command::new("git")
        .args(["clone", "-q"])
        .arg(&explicit_source)
        .arg(&explicit_repository)
        .status()
        .expect("explicit git clone")
        .success());
    let operations = LocalOperations::new(
        RuntimeLayout::new(temporary.path().join("runtime")).expect("runtime layout"),
    );
    let mut adapter = HostAdapter::new(operations);

    let missing = call(&mut adapter, "project_initialize", json!({}));
    assert_eq!(missing["result"]["isError"], true, "{missing}");
    assert!(structured(&missing)["error"]
        .as_str()
        .is_some_and(|error| error.contains("repository is required")));
    assert!(!adapter.operations().layout().root().exists());

    let derived = call(
        &mut adapter,
        "project_initialize",
        json!({"repository":repository}),
    );
    assert_eq!(derived["result"]["isError"], false, "{derived}");
    assert_eq!(structured(&derived)["display_name"], "tree-sitter");
    assert_eq!(
        structured(&derived)["binding"],
        json!(fs::canonicalize(&repository).expect("canonical nested repository")),
    );

    let explicit = call(
        &mut adapter,
        "project_initialize",
        json!({"display_name":"User Chosen Name","repository":explicit_repository}),
    );
    assert_eq!(explicit["result"]["isError"], false, "{explicit}");
    assert_eq!(structured(&explicit)["display_name"], "User Chosen Name");
}

#[test]
fn schema_validation_rejects_unknown_missing_and_malformed_arguments_before_mutation() {
    let (_temporary, mut adapter, project) = setup();
    let project_id = parse_project(&project);
    let before = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical basis before invalid calls");

    for name in HOST_TOOL_NAMES {
        let response = call(&mut adapter, name, json!({"unexpected":true}));
        assert_eq!(response["result"]["isError"], true, "{name}: {response}");
        assert!(structured(&response)["error"]
            .as_str()
            .is_some_and(|error| error.contains("is not allowed")));
    }

    for (name, arguments, expected) in [
        ("recall", json!({}), "project_id is required"),
        (
            "decision_record",
            json!({"project_id":project}),
            "question_id is required",
        ),
        (
            "context_record",
            json!({"project_id":project}),
            "user_turn is required",
        ),
        (
            "canonical_mutate",
            json!({"action":"forget","project_id":project,"user_turn":"forget"}),
            "record_id is required",
        ),
        (
            "document_preview",
            json!({"project_id":project,"kind":"handoff-resume","format":"pdf"}),
            "is not an allowed value",
        ),
        (
            "guarded_interaction",
            json!({"confirmation_request_id":"00000000000000000000000000000000","decision":"confirm"}),
            "request_revision is required",
        ),
    ] {
        let response = call(&mut adapter, name, arguments);
        assert_eq!(response["result"]["isError"], true, "{response}");
        assert!(
            structured(&response)["error"]
                .as_str()
                .is_some_and(|error| error.contains(expected)),
            "{response}"
        );
    }

    let health = call(&mut adapter, "project_health", json!({}));
    assert_eq!(health["result"]["isError"], false, "{health}");
    let recall = call(&mut adapter, "recall", json!({"project_id":project}));
    assert_eq!(recall["result"]["isError"], false, "{recall}");

    let after = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical basis after invalid calls");
    assert_eq!(before, after);
}

#[test]
fn health_distinguishes_connection_from_degraded_capability() {
    let (temporary, mut adapter, project) = setup();
    fs::remove_dir(temporary.path().join("repository")).expect("remove bound repository");
    let response = call(
        &mut adapter,
        "project_health",
        json!({"project_id":project}),
    );
    let content = structured(&response);
    assert_eq!(content["connection"], "connected");
    assert_eq!(content["capability_state"], "degraded");
    assert_eq!(content["repository_available"], false);
}

#[test]
fn stdio_ends_cleanly_at_eof_and_preserves_ordered_responses() {
    let (_temporary, mut adapter, project) = setup();
    let input = format!(
        "{}\n{}\n{}\n",
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"project_health","arguments":{"project_id":project}}})
    );
    let mut output = Vec::new();
    run_stdio(&mut adapter, input.as_bytes(), &mut output).expect("stdio completes at EOF");
    let lines = String::from_utf8(output)
        .expect("UTF-8 output")
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("JSON response"))
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(lines[1]["id"], 2);
}

#[test]
fn malformed_stdio_frame_reports_an_error_and_keeps_later_requests() {
    let (_temporary, mut adapter, _project) = setup();
    let mut input = concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n",
        "{invalid\n",
    )
    .as_bytes()
    .to_vec();
    input.extend_from_slice(b"\xff\n{\"jsonrpc\":\"2.0\",\"id\":3}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n");
    let mut output = Vec::new();
    run_stdio(&mut adapter, input.as_slice(), &mut output).expect("stdio completes");
    let lines = String::from_utf8(output).expect("UTF-8");
    let responses = lines
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("JSON"))
        .collect::<Vec<_>>();
    assert_eq!(responses.len(), 5);
    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[1]["id"], Value::Null);
    assert_eq!(responses[1]["error"]["code"], -32700);
    assert_eq!(responses[2]["error"]["code"], -32700);
    assert_eq!(responses[3]["id"], 3);
    assert_eq!(responses[3]["error"]["code"], -32600);
    assert_eq!(responses[4]["id"], 2);
}

#[test]
fn recall_documents_and_inspection_are_read_only_host_calls() {
    let (_temporary, mut adapter, project) = setup();
    let before = adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .expect("before");
    for tool in [
        "recall",
        "repository_understanding",
        "canonical_inspect",
        "candidate_inspect",
        "privacy_status",
    ] {
        let response = call(&mut adapter, tool, json!({"project_id":project}));
        assert_eq!(response["result"]["isError"], false, "{tool}: {response}");
    }
    let prepared = call(
        &mut adapter,
        "document_preview",
        json!({"project_id":project,"kind":"handoff-resume","language":"es"}),
    );
    assert_eq!(prepared["result"]["isError"], false, "{prepared}");
    let prepared_result = structured(&prepared);
    assert_eq!(prepared_result["outcome"], "realization_required");
    assert!(prepared_result.get("content").is_none());
    for claim in prepared_result["plan"]["sections"]
        .as_array()
        .expect("plan sections")
        .iter()
        .flat_map(|section| section["claims"].as_array().expect("plan claims"))
    {
        assert!(claim["source_text"]
            .as_str()
            .is_some_and(|text| text.len() <= NARRATIVE_PLAN_SOURCE_TEXT_BYTE_LIMIT));
        assert!(claim.get("source_text_omission").is_some());
        assert!(claim["omitted_protected_term_count"].is_number());
    }
    let realization = spanish_realization(&prepared_result["plan"]);
    assert!(realization["sections"]
        .as_array()
        .expect("realized sections")
        .iter()
        .flat_map(|section| section["claims"].as_array().expect("realized claims"))
        .all(|claim| claim["text"]
            .as_str()
            .is_some_and(|text| text.len() <= RENDERED_DOCUMENT_FIELD_BYTE_LIMIT)));
    let realized = call(
        &mut adapter,
        "document_preview",
        json!({
            "project_id":project,
            "kind":"handoff-resume",
            "language":"es",
            "realization":realization
        }),
    );
    assert_eq!(realized["result"]["isError"], false, "{realized}");
    let realized_result = structured(&realized);
    assert_eq!(realized_result["outcome"], "realized");
    assert_eq!(
        realized_result["generator"]["model"],
        "fixture-spanish-model"
    );
    assert!(realized_result["content"]
        .as_str()
        .is_some_and(|value| value.contains("Explicación en español")));
    let unsafe_language = "fr-CA\" data-unsafe=\"<&";
    let response = call(
        &mut adapter,
        "document_preview",
        json!({
            "project_id":project,
            "kind":"handoff-resume",
            "format":"html",
            "language":unsafe_language
        }),
    );
    let unsafe_result = structured(&response);
    assert_eq!(unsafe_result["outcome"], "realization_required");
    assert_eq!(unsafe_result["requested_language"], unsafe_language);
    assert!(unsafe_result.get("content").is_none());
    let after = adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .expect("after");
    assert_eq!(before, after);
}

fn spanish_realization(plan: &Value) -> Value {
    json!({
        "plan_fingerprint":plan["plan_fingerprint"],
        "requested_language":plan["requested_language"],
        "all_generated_prose_realized":true,
        "title":"Comprensión del proyecto",
        "generator":{
            "generator":"volicord-codex-host",
            "agent":"codex",
            "model":"fixture-spanish-model"
        },
        "sections":plan["sections"].as_array().expect("plan sections").iter().map(|section| json!({
            "key":section["key"],
            "title":format!("Explicación en español — {}", section["source_title"].as_str().expect("source title")),
            "claims":section["claims"].as_array().expect("plan claims").iter().map(|claim| json!({
                "identity":claim["identity"],
                "text":format!("Explicación en español: {}", claim["source_text"].as_str().expect("source text"))
            })).collect::<Vec<_>>()
        })).collect::<Vec<_>>()
    })
}

#[test]
fn guarded_transport_and_fallback_keep_one_exact_logical_request() {
    use volicord_context::{Clock, Principal, PrincipalKind, SystemClock, TimestampMicros};
    use volicord_operations::{
        GuardedEffectCategory, GuardedEffectDraft, GuardedRisk, RequestingProvenance,
    };
    let (_temporary, mut adapter, project) = setup();
    adapter.handle(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{}}}));
    let project_id = parse_project(&project);
    let now = SystemClock.now().expect("clock");
    let request = adapter
        .operations()
        .create_guarded_request(GuardedEffectDraft {
            project_id,
            exact_action: "publish".into(),
            target: "registry/example".into(),
            expected_effect: "public release".into(),
            risk: GuardedRisk {
                category: GuardedEffectCategory::ExternalDeploymentOrPublicPublication,
                concrete_consequence: "public artifact".into(),
            },
            scope: vec!["release:example".into()],
            expires_at: TimestampMicros::from_unix_micros(now.as_unix_micros() + 60_000_000),
            requesting_provenance: RequestingProvenance {
                actor: Principal {
                    kind: PrincipalKind::Agent,
                    identity: "codex".into(),
                },
                host: Some("codex".into()),
                session: Some("host-test".into()),
                basis: vec!["test".into()],
            },
        })
        .expect("Guarded request");
    let shown = call(
        &mut adapter,
        "guarded_interaction",
        json!({"confirmation_request_id":request.confirmation_request_identity.to_string()}),
    );
    let shown = structured(&shown);
    assert_eq!(shown["host_elicitation_available"], false);
    assert_eq!(
        shown["confirmation_request_id"],
        request.confirmation_request_identity.to_string()
    );
    assert_eq!(shown["request_revision"], request.request_revision);
    assert_eq!(shown["effect_fingerprint"], request.effect_fingerprint);
    let mut argv = shown["fallback"]["cli"]
        .as_array()
        .expect("CLI arguments")
        .iter()
        .skip(1)
        .map(|s| s.as_str().expect("argument").to_owned())
        .collect::<Vec<_>>();
    assert_eq!(&argv[4..7], &["advanced", "guarded", "confirm"]);
    let fingerprint = argv
        .iter()
        .position(|s| s == "--fingerprint")
        .expect("fingerprint")
        + 1;
    argv[fingerprint] = "wrong-exact-effect".into();
    let mut output = Vec::new();
    let mut errors = Vec::new();
    assert_ne!(
        volicord_operations::run_cli(&argv, &mut output, &mut errors),
        volicord_operations::CliExit::SUCCESS
    );
    assert!(
        String::from_utf8_lossy(&errors).contains("fingerprint"),
        "{}",
        String::from_utf8_lossy(&errors)
    );
    assert_eq!(
        shown["fallback"]["viewer"],
        json!([
            "volicord-viewer",
            "--runtime",
            adapter.operations().layout().root().display().to_string(),
            "--project",
            project,
            "--guarded",
            request.confirmation_request_identity.to_string()
        ])
    );

    let confirmed = call(
        &mut adapter,
        "guarded_interaction",
        json!({
            "confirmation_request_id":request.confirmation_request_identity.to_string(),
            "request_revision":request.request_revision,
            "effect_fingerprint":request.effect_fingerprint,
            "decision":"confirm",
            "user_turn":"confirm this exact release"
        }),
    );
    let confirmed = structured(&confirmed);
    assert_eq!(
        confirmed["confirmation_request_id"],
        request.confirmation_request_identity.to_string()
    );
    assert_eq!(confirmed["request_revision"], request.request_revision);
    let source = confirmed["user_response_source_id"]
        .as_str()
        .expect("response Source");
    let canonical = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical");
    assert!(canonical
        .sources
        .iter()
        .any(|basis| basis.source.id.to_string() == source));
}

#[test]
fn codex_host_exposes_guarded_provider_dispatch_and_durable_unavailable_outcome() {
    use volicord_context::{Clock, Principal, PrincipalKind, SystemClock};

    let (temporary, mut adapter, project) = setup();
    let repository = temporary.path().join("repository");
    fs::create_dir_all(repository.join("src")).expect("source directory");
    fs::write(
        repository.join("src/lib.rs"),
        "// SECRET=host-fixture\npub fn host_path() {}\n",
    )
    .expect("source file");
    let project_id = parse_project(&project);
    adapter
        .operations()
        .analyze(project_id, Vec::new())
        .expect("analysis");
    let opt_in_source = adapter
        .operations()
        .record_user_source(
            project_id,
            "codex".into(),
            "privacy-host".into(),
            "enable provider".into(),
        )
        .expect("opt-in source");
    adapter
        .operations()
        .enable_provider(
            ProviderOptInPolicy {
                project_id,
                provider: "configured-provider".into(),
                model: "configured-model".into(),
                purpose: "background semantic analysis".into(),
                requested_capability: "semantic".into(),
                allowed_source_scopes: vec!["src/lib.rs".into()],
                exclusions: SourceExclusionPolicy {
                    path_prefixes: Vec::new(),
                    file_classes: Vec::new(),
                    basis: "host fixture".into(),
                },
                filtering: SecretFilteringPolicy {
                    enabled: true,
                    line_markers: vec!["SECRET".into()],
                    replacement: "[filtered]".into(),
                    known_limits: vec!["marker filtering is incomplete".into()],
                },
                retention: ProviderRetentionPolicy {
                    local_annotation_retained_until: None,
                    local_basis: "until explicit deletion".into(),
                    provider_expectation: "configured provider policy".into(),
                    provider_known_limits: Vec::new(),
                },
            },
            ProviderIntentProvenance {
                actor: Principal {
                    kind: PrincipalKind::User,
                    identity: "current-host-user".into(),
                },
                host: "codex".into(),
                session: "privacy-host".into(),
                user_turn_source: parse_source_identity(&opt_in_source.identity),
                basis: "explicit host fixture opt-in".into(),
            },
        )
        .expect("provider opt-in");
    adapter.handle(json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{"elicitation":{}}}}));
    let now = SystemClock.now().expect("clock");
    let prepared = call(
        &mut adapter,
        "background_semantic_operation",
        json!({
            "action":"prepare",
            "project_id":project,
            "provider":"configured-provider",
            "model":"configured-model",
            "purpose":"background semantic analysis",
            "requested_capability":"semantic",
            "source_paths":["src/lib.rs"],
            "expiration_unix_micros":u64::try_from(now.as_unix_micros() + 60_000_000).expect("positive expiration")
        }),
    );
    assert_eq!(prepared["result"]["isError"], false, "{prepared}");
    let prepared = structured(&prepared);
    assert_eq!(prepared["state"], "awaiting_exact_confirmation");
    assert_eq!(prepared["dispatch_occurred"], false);
    let request = prepared["guarded_request"].clone();
    let provider_request_id = prepared["provider_request"]["provider_request_id"]
        .as_str()
        .expect("provider request ID")
        .to_owned();

    let mismatched = call(
        &mut adapter,
        "background_semantic_operation",
        json!({
            "action":"dispatch",
            "confirmation_request_id":request["confirmation_request_id"],
            "request_revision":request["request_revision"],
            "effect_fingerprint":format!("sha256:{}", "0".repeat(64))
        }),
    );
    assert_eq!(
        structured(&mismatched)["guarded_outcome"]["rejection"],
        "mismatched"
    );
    assert_eq!(
        structured(&mismatched)["provider_request"]["outcome"],
        "prepared"
    );

    let missing = call(
        &mut adapter,
        "background_semantic_operation",
        json!({
            "action":"dispatch",
            "confirmation_request_id":request["confirmation_request_id"],
            "request_revision":request["request_revision"],
            "effect_fingerprint":request["effect_fingerprint"]
        }),
    );
    assert_eq!(
        structured(&missing)["guarded_outcome"]["kind"],
        "not_dispatched"
    );
    assert_eq!(
        structured(&missing)["guarded_outcome"]["rejection"],
        "missing"
    );
    assert_eq!(
        structured(&missing)["provider_request"]["outcome"],
        "prepared"
    );

    let confirmed = call(
        &mut adapter,
        "guarded_interaction",
        json!({
            "confirmation_request_id":request["confirmation_request_id"],
            "request_revision":request["request_revision"],
            "effect_fingerprint":request["effect_fingerprint"],
            "decision":"confirm",
            "user_turn":"confirm this exact provider request"
        }),
    );
    assert_eq!(confirmed["result"]["isError"], false, "{confirmed}");
    let dispatched = call(
        &mut adapter,
        "background_semantic_operation",
        json!({
            "action":"dispatch",
            "confirmation_request_id":request["confirmation_request_id"],
            "request_revision":request["request_revision"],
            "effect_fingerprint":request["effect_fingerprint"]
        }),
    );
    let dispatched = structured(&dispatched);
    assert_eq!(dispatched["guarded_outcome"]["kind"], "not_dispatched");
    assert_eq!(dispatched["guarded_outcome"]["confirmation_consumed"], true);
    assert_eq!(
        dispatched["provider_request"]["outcome"],
        "provider_unavailable"
    );
    assert!(dispatched["provider_request"]["manifest"]
        .as_array()
        .expect("manifest")
        .iter()
        .all(|entry| entry["transmission_outcome"] == "not_transmitted"));
    let operation_id = dispatched["operation_id"].as_str().expect("operation ID");

    let inspected = call(
        &mut adapter,
        "background_semantic_operation",
        json!({
            "action":"inspect",
            "project_id":project,
            "operation_id":operation_id,
            "provider_request_id":provider_request_id
        }),
    );
    assert_eq!(structured(&inspected), dispatched);

    let reused = call(
        &mut adapter,
        "background_semantic_operation",
        json!({
            "action":"dispatch",
            "confirmation_request_id":request["confirmation_request_id"],
            "request_revision":request["request_revision"],
            "effect_fingerprint":request["effect_fingerprint"]
        }),
    );
    assert_eq!(reused["result"]["isError"], true, "{reused}");
    assert!(structured(&reused)["error"]
        .as_str()
        .is_some_and(|error| error.contains("live provider preparation is unavailable")));
    let local = call(
        &mut adapter,
        "canonical_inspect",
        json!({"project_id":project}),
    );
    assert_eq!(local["result"]["isError"], false, "{local}");
    let structural = call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project,"excluded_paths":[]}),
    );
    assert_eq!(structural["result"]["isError"], false, "{structural}");
}

#[test]
fn explicit_provider_denial_discards_the_live_preparation() {
    let (_temporary, mut adapter, project, request) = setup_guarded_provider_request(60_000_000);
    let denied = call(
        &mut adapter,
        "guarded_interaction",
        json!({
            "confirmation_request_id":request["confirmation_request_id"],
            "request_revision":request["request_revision"],
            "effect_fingerprint":request["effect_fingerprint"],
            "decision":"deny",
            "user_turn":"deny this exact provider request"
        }),
    );
    assert_eq!(structured(&denied)["decision"], "denied", "{denied}");

    let dispatch = call(
        &mut adapter,
        "background_semantic_operation",
        json!({
            "action":"dispatch",
            "confirmation_request_id":request["confirmation_request_id"],
            "request_revision":request["request_revision"],
            "effect_fingerprint":request["effect_fingerprint"]
        }),
    );
    assert_eq!(dispatch["result"]["isError"], true, "{dispatch}");
    assert!(structured(&dispatch)["error"]
        .as_str()
        .is_some_and(|error| error.contains("live provider preparation is unavailable")));
    assert_eq!(
        call(
            &mut adapter,
            "canonical_inspect",
            json!({"project_id":project})
        )["result"]["isError"],
        false
    );
}

#[test]
fn subsequent_host_interaction_cleans_an_expired_provider_preparation() {
    use volicord_context::{Clock, SystemClock};

    let (_temporary, mut adapter, project, request) = setup_guarded_provider_request(2_000_000);
    let expiration = request["expiration_unix_micros"]
        .as_i64()
        .expect("prepared request expiration");
    let after_preparation = SystemClock.now().expect("clock after preparation");
    assert!(
        after_preparation.as_unix_micros() < expiration,
        "provider preparation must succeed while its request is still valid"
    );
    // Sleeping once is not evidence that the UTC expiry has been reached.
    // Keep the original deadline; observe its actual precondition before asking
    // the host to clean up, with a bounded monotonic guard for a stalled clock.
    let wait_limit = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while SystemClock
        .now()
        .expect("clock during expiration wait")
        .as_unix_micros()
        < expiration
        && std::time::Instant::now() < wait_limit
    {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        SystemClock
            .now()
            .expect("clock after expiration wait")
            .as_unix_micros()
            >= expiration,
        "cleanup interaction must occur only after the prepared request expires"
    );

    let health = call(
        &mut adapter,
        "project_health",
        json!({"project_id":project}),
    );
    assert_eq!(health["result"]["isError"], false, "{health}");

    let dispatch = call(
        &mut adapter,
        "background_semantic_operation",
        json!({
            "action":"dispatch",
            "confirmation_request_id":request["confirmation_request_id"],
            "request_revision":request["request_revision"],
            "effect_fingerprint":request["effect_fingerprint"]
        }),
    );
    assert_eq!(dispatch["result"]["isError"], true, "{dispatch}");
    assert!(structured(&dispatch)["error"]
        .as_str()
        .is_some_and(|error| error.contains("live provider preparation is unavailable")));
}

#[test]
fn grounded_checkpoint_preserves_repository_decision_verification_and_restart_readback() {
    use volicord_context::{
        AgentRecommendation, Availability, NonUserQuestionOutcome, OperationId, Principal,
        PrincipalKind, QuestionAlternative, QuestionDraft, QuestionMateriality,
        QuestionResearchState, SourceDraft, SourcePayload, Store,
    };

    let (temporary, mut adapter, project) = setup();
    let project_id = parse_project(&project);
    let repository = temporary.path().join("repository");
    assert!(Command::new("git")
        .arg("-C")
        .arg(&repository)
        .arg("init")
        .status()
        .expect("run git init")
        .success());
    #[cfg(unix)]
    {
        fs::write(repository.join("implemented.rs"), "pub fn grounded() {}\n")
            .expect("existing implementation fixture");
        for arguments in [
            &["add", "implemented.rs"][..],
            &[
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "user.name=Fixture",
                "commit",
                "-qm",
                "checkpoint baseline",
            ][..],
        ] {
            assert!(Command::new("git")
                .current_dir(&repository)
                .args(arguments)
                .status()
                .expect("Git checkpoint fixture")
                .success());
        }
    }
    fs::write(
        repository.join("pre-existing.txt"),
        "unrelated dirty content\n",
    )
    .expect("pre-existing dirty fixture");
    let mut store = Store::open(adapter.operations().layout().canonical_store())
        .expect("open canonical test support store");
    let canonical_project = store.get_project(project_id).expect("load Project");
    let basis = store
        .record_source(
            OperationId::from_bytes([201; 16]),
            project_id,
            SourceDraft {
                expected_project_revision: canonical_project.revision,
                payload: SourcePayload::File {
                    locator: "src/policy.rs".into(),
                    snapshot: "v08-fixture".into(),
                },
                actor: Principal {
                    kind: PrincipalKind::Repository,
                    identity: "v08-fixture".into(),
                },
                observer: None,
                availability: Availability::Available,
            },
        )
        .expect("record Question basis")
        .value;
    let question = store
        .create_question(
            OperationId::from_bytes([202; 16]),
            project_id,
            QuestionDraft {
                expected_project_revision: canonical_project.revision,
                prompt_basis: "Choose the V08 storage boundary".into(),
                source_basis: vec![basis.id],
                dependencies: Vec::new(),
                alternatives: vec![
                    QuestionAlternative {
                        key: "local".into(),
                        label: "Local".into(),
                        consequence: "Keep canonical data local".into(),
                    },
                    QuestionAlternative {
                        key: "remote".into(),
                        label: "Remote".into(),
                        consequence: "Require a separate provider decision".into(),
                    },
                ],
                recommendation: AgentRecommendation {
                    alternative_key: Some("local".into()),
                    rationale: "The accepted product boundary is local-first".into(),
                    source_basis: vec![basis.id],
                },
                trade_offs: vec!["Remote augmentation remains separate".into()],
                uncertainty: vec!["Provider augmentation behavior is not yet selected".into()],
                material_scope: vec!["storage".into()],
                materiality: QuestionMateriality::Material,
                presentation_order: 1,
                why_it_matters_now: "The host journey needs an exact user choice".into(),
                established_facts: vec![volicord_context::QuestionEstablishedFact {
                    statement: "Canonical persistence is local".into(),
                    source_basis: vec![basis.id],
                    capability: Some("repository inspection".into()),
                    freshness: volicord_context::QuestionEvidenceFreshness::Current,
                }],
                assumptions: Vec::new(),
                known_limits: vec!["No provider retention policy is selected here".into()],
                what_the_answer_unlocks: vec!["V08 Decision transport".into()],
                allowed_non_choice_dispositions: NonUserQuestionOutcome::ALL.to_vec(),
                research_state: QuestionResearchState::ReadyToAsk,
            },
        )
        .expect("create Question")
        .value;
    drop(store);
    let open = cli_recall(&adapter, &project);
    assert_eq!(
        open["open_questions"][0]["identity"],
        question.id.to_string()
    );
    assert_eq!(open["open_questions"][0]["on_current_frontier"], true);
    assert_eq!(
        open["open_questions"][0]["what_the_answer_unlocks"],
        json!(["V08 Decision transport"])
    );
    assert_eq!(
        open["open_questions"][0]["source_basis"],
        json!([basis.id.to_string()])
    );

    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({
            "project_id":project,
            "user_turn":"Complete a grounded ordinary-work handoff for the next Codex session.",
            "role":"goal","work_transition":"start_new",
            "statement":"Complete a grounded ordinary-work handoff"
        }),
    ))
    .clone();
    let goal_context_id = goal["context_item_id"]
        .as_str()
        .expect("Goal identity")
        .to_owned();
    let goal_source = goal["source_id"].as_str().expect("Goal Source").to_owned();

    let frontier = structured(&call(
        &mut adapter,
        "inquiry_frontier",
        json!({"project_id":project}),
    ))
    .clone();
    let presented = &frontier["questions"][0];
    assert_eq!(presented["identity"], question.id.to_string());
    assert_eq!(presented["revision"], question.revision);
    assert_eq!(presented["material_scope"], json!(["storage"]));
    assert_eq!(
        presented["established_facts"][0]["statement"],
        "Canonical persistence is local"
    );
    assert_eq!(
        presented["established_facts"][0]["source_basis"],
        json!([basis.id.to_string()])
    );
    assert_eq!(presented["established_facts"][0]["freshness"], "current");
    assert_eq!(
        presented["established_facts"][0]["capability"],
        "repository inspection"
    );
    assert_eq!(
        presented["trade_offs"],
        json!(["Remote augmentation remains separate"])
    );
    assert_eq!(
        presented["uncertainty"],
        json!(["Provider augmentation behavior is not yet selected"])
    );
    assert_eq!(
        presented["known_limits"],
        json!(["No provider retention policy is selected here"])
    );
    assert_eq!(presented["prerequisites"], json!([]));
    assert_eq!(
        presented["allowed_non_choice_dispositions"],
        json!([
            "resolved_by_research",
            "requires_prototype",
            "deferred",
            "out_of_scope",
            "superseded",
        ])
    );
    assert_eq!(presented["what_unlocks"], json!(["V08 Decision transport"]));
    assert_eq!(
        presented["recommendation_state"],
        "withheld_until_initial_response"
    );
    assert!(!presented
        .as_object()
        .unwrap()
        .contains_key("recommendation"));
    assert!(!serde_json::to_string(presented)
        .unwrap()
        .contains("The accepted product boundary is local-first"));
    let presentation_receipt_id = frontier["questions"][0]["presentation_receipt_id"]
        .as_str()
        .expect("presentation receipt");

    let decision = structured(&call(
        &mut adapter,
        "decision_record",
        json!({
            "project_id": project,
            "question_id": question.id.to_string(),
            "question_revision": question.revision,
            "presentation_receipt_id": presentation_receipt_id,
            "alternative_key": "local",
            "work_scope":"work_item","work_item_id":goal_context_id,
            "user_turn": "Use the local storage boundary",
            "user_rationale": "Canonical project memory remains local"
        }),
    ))
    .clone();
    assert_eq!(decision["all_succeeded"], true, "{decision}");
    assert_eq!(
        decision["post_choice_agent_feedback"]["recommendation"],
        "local"
    );
    assert_eq!(
        decision["post_choice_agent_feedback"]["rationale"],
        "The accepted product boundary is local-first"
    );
    assert_eq!(
        decision["post_choice_agent_feedback"]["source_ids"],
        json!([basis.id.to_string()])
    );

    let decision_source = decision["user_response_source_id"]
        .as_str()
        .expect("Decision Source")
        .to_owned();
    let decision_id = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical after Decision")
        .active_decisions[0]
        .decision
        .id
        .to_string();

    let baseline = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let baseline_id = baseline["analysis_snapshot_id"]
        .as_str()
        .expect("baseline Analysis Snapshot")
        .to_owned();
    let goal_context = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical Goal basis")
        .context_items
        .into_iter()
        .find(|item| item.id.to_string() == goal_context_id)
        .expect("typed Goal Context identity")
        .id;
    let baseline_identity =
        volicord_repository_intelligence::AnalysisSnapshotId::from_hex(&baseline_id)
            .expect("typed baseline identity");
    let repository_source_id = parse_source_identity(
        baseline["repository_source_id"]
            .as_str()
            .expect("baseline repository Source"),
    );
    let discovery = adapter
        .operations()
        .record_engineering_choice_discovery(EngineeringChoiceDiscoveryDraft {
            interaction_review: outside_interactions(repository_source_id),
            project_id,
            goal_context_id: goal_context,
            baseline_analysis_snapshot_id: baseline_identity,
            session: "mcp-checkpoint-fixture".into(),
            source_operation: "engineering-choice-discovery".into(),
            summary: "discover the grounded Checkpoint contract choice".into(),
            choices: vec![EngineeringChoice {
                choice_id: "grounded-checkpoint-contract".into(),
                summary: "grounded Checkpoint behavior".into(),
                affected_scope: vec!["host-checkpoint".into()],
                alternatives: vec![
                    EngineeringAlternative {
                    material_decomposition: volicord_inquiry::MaterialDecomposition::MateriallyAtomic { rationale: "The fixture Source bounds this alternative to its stated outcome; no further product choice remains.".into(), residual_fork_closure: volicord_inquiry::ResidualForkClosure { interaction_comparisons: vec![], fixed_outcome: "The fixture alternative's stated observable consequence".into(), credible_implementations: vec!["Direct implementation preserving the stated consequence".into(), "Private helper implementation preserving the same consequence".into()], remaining_material_outcomes: vec![], source_basis: vec![repository_source_id] } },
                        alternative_id: "grounded".into(),
                        summary: "ground the Checkpoint".into(),
                        technical_consequences: vec!["preserves truthful evidence".into()],
                    },
                    EngineeringAlternative {
                    material_decomposition: volicord_inquiry::MaterialDecomposition::MateriallyAtomic { rationale: "The fixture Source bounds this alternative to its stated outcome; no further product choice remains.".into(), residual_fork_closure: volicord_inquiry::ResidualForkClosure { interaction_comparisons: vec![], fixed_outcome: "The fixture alternative's stated observable consequence".into(), credible_implementations: vec!["Direct implementation preserving the stated consequence".into(), "Private helper implementation preserving the same consequence".into()], remaining_material_outcomes: vec![], source_basis: vec![repository_source_id] } },
                        alternative_id: "ungrounded".into(),
                        summary: "omit grounding".into(),
                        technical_consequences: vec!["loses truthful evidence".into()],
                    },
                ],
                technical_consequences: vec!["records bounded work and truthful evidence".into()],
                source_basis: vec![repository_source_id],
                effect_categories: vec![EngineeringEffectCategory::MaintenanceOrSupport],
                relationship: EngineeringChoiceRelationship::Independent,
                evidence_state: EngineeringChoiceEvidenceState::Sufficient,
            }],
            material_boundary_review: EngineeringEffectCategory::ALL
                .into_iter()
                .map(|effect_category| MaterialBoundaryReview {
                    reviewed_outcomes: vec![format!("Fixture observable behavior within {effect_category:?}")],
                    effect_category,
                    conclusion: if effect_category
                        == EngineeringEffectCategory::MaintenanceOrSupport
                    {
                        MaterialBoundaryConclusion::RepresentedByChoices {
                            choice_ids: vec!["grounded-checkpoint-contract".into()],
                        }
                    } else {
                        MaterialBoundaryConclusion::NoIndependentFork {
                        basis: volicord_inquiry::NoIndependentForkBasis::OutsideAffectedScope,
                            rationale: "the fixture has no separate outcome in this category"
                                .into(),
                        }
                    },
                    source_basis: vec![repository_source_id],
                })
                .collect(),
        })
        .expect("pre-work Engineering Choice Discovery");
    let review = adapter
        .operations()
        .record_materiality_review(MaterialityReviewDraft {
            project_id,
            goal_context_id: goal_context,
            baseline_analysis_snapshot_id: baseline_identity,
            session: "mcp-checkpoint-fixture".into(),
            source_operation: "pre-work-review".into(),
            rationale: "the host fixture follows its accepted grounded-checkpoint contract".into(),
            behavioral_context_basis: volicord_operations::BehavioralContextBasis {
                context_item_ids: Vec::new(),
                completeness_rationale: "this fixture uses no consequential non-Goal Context"
                    .into(),
            },
            learning_participation: volicord_operations::LearningParticipation::Inactive,
            engineering_choice_discovery_candidate_id: discovery.discovery_candidate_id,
            dimensions: vec![MaterialityDimension {
            learning_authority: volicord_inquiry::LearningAuthorityAssessment::Inactive,
                dimension_id: "grounded-checkpoint-contract".into(),
                discovered_choice_ids: vec!["grounded-checkpoint-contract".into()],
                summary: "grounded Checkpoint behavior".into(),
                affected_scope: vec!["host-checkpoint".into()],
                material_consequences: vec!["records bounded work and truthful evidence".into()],
                observable_signals: Vec::new(),
                ownership: MaterialOutcomeOwnershipAssessment {
                    discretion_counterfactuals: Vec::new(),
                    materially_varying_outcomes: vec![
                        "whether Checkpoint evidence is bounded and truthful".into(),
                    ],
                    contains_user_owned_outcome: true,
                    user_owned_outcomes: vec!["the accepted Checkpoint product contract".into()],
                    rationale: "the alternatives change the accepted user-visible contract".into(),
                    bounded_implementation_discretion_rationale: None,
                    source_basis: vec![repository_source_id],
                },
                alternative_accounting: vec![
                    DiscoveredAlternativeAccounting {
                        choice_id: "grounded-checkpoint-contract".into(),
                        alternative_id: "grounded".into(),
                        resolution: DiscoveredAlternativeResolution::Selected,
                        rationale: "the accepted contract selects grounded Checkpoints".into(),
                        source_basis: vec![repository_source_id],
                    },
                    DiscoveredAlternativeAccounting {
                        choice_id: "grounded-checkpoint-contract".into(),
                        alternative_id: "ungrounded".into(),
                        resolution: DiscoveredAlternativeResolution::EliminatedByAcceptedContract {
                            contract_reference: "docs/design/inquiry-and-decision.md"
                                .into(),
                        },
                        rationale: "the accepted contract excludes ungrounded Checkpoints".into(),
                        source_basis: vec![repository_source_id],
                    },
                ],
                disposition: MaterialityDisposition::SettledAuthority,
                basis: WorkAuthorityBasis {
                    kinds: vec![WorkAuthorityBasisKind::AcceptedContract],
                    summary: "accepted source-grounded Checkpoint contract".into(),
                    authority_counterfactual:
                        "The accepted contract selects the exact Checkpoint behavior.".into(),
                    exact_authority: Some(volicord_operations::ExactAuthoritySufficiency {
                        source_evidence: vec![volicord_operations::AuthoritySourceEvidence {
                            source_id: repository_source_id,
                            role: volicord_operations::AuthoritySourceRole::AcceptedContract { contract_reference: "docs/design/inquiry-and-decision.md".into() },
                            rationale: "The accepted Checkpoint contract requires current source grounding.".into(),
                        }],
                        covered_outcome: "the complete grounded Checkpoint behavior".into(),
                        unique_outcome_rationale:
                            "the accepted contract explicitly requires this exact behavior".into(),
                    }),
                    source_basis: vec![repository_source_id],
                    contract_basis: vec!["docs/design/inquiry-and-decision.md".into()],
                    decision_basis: Vec::new(),
                    research_basis: Vec::new(),
                    explicit_delegation: None,
                },
                learning_value: volicord_operations::LearningValueAssessment::Routine {
                    rationale: "the accepted contract leaves no learning fork".into(),
                },
            }],
        })
        .expect("pre-work Materiality Review");
    adapter
        .operations()
        .bind_executable_work_scope(
            project_id,
            goal_context,
            baseline_identity,
            review.review_candidate_id,
            ApplicabilityScope {
                paths: vec!["implemented.rs".into()],
                components: Vec::new(),
                work_contexts: Vec::new(),
            },
            coupled_artifact_review(&["implemented.rs"]),
        )
        .expect("pre-work executable scope");

    let other_repository = temporary.path().join("other-repository");
    fs::create_dir(&other_repository).expect("other repository");
    fs::write(other_repository.join("other.txt"), "other Project\n").expect("other fixture");
    let other = adapter
        .operations()
        .initialize_project("Other Host Project", Some(&other_repository))
        .expect("other Project");
    let other_analysis = adapter
        .operations()
        .analyze(other.project.id, Vec::new())
        .expect("other analysis")
        .value
        .expect("other analysis value")
        .analysis
        .identity
        .to_string();

    let invalid_args =
        |project_id: String, goal_id: String, analysis_id: String, decisions: Value| {
            json!({
                "project_id":project_id,
                "goal_context_id":goal_id,
                "baseline_analysis_snapshot_id":analysis_id,
                "kind":"handoff",
                "work_state":"paused",
                "applied_decision_ids":decisions,
                "verification_basis":{"state":"ordinary_change"},
            "verification":[{"state":"not_run"}],
                "next_step":"Continue",
                "handoff_to":"next Codex session"
            })
        };
    let wrong_project = call(
        &mut adapter,
        "checkpoint_record",
        invalid_args(
            other.project.id.to_string(),
            goal_context_id.clone(),
            other_analysis.clone(),
            json!([]),
        ),
    );
    assert_eq!(wrong_project["result"]["isError"], true, "{wrong_project}");
    let wrong_baseline = call(
        &mut adapter,
        "checkpoint_record",
        invalid_args(
            project.clone(),
            goal_context_id.clone(),
            other_analysis,
            json!([]),
        ),
    );
    assert_eq!(
        wrong_baseline["result"]["isError"], true,
        "{wrong_baseline}"
    );

    let non_goal_response = call(
        &mut adapter,
        "context_record",
        json!({
            "project_id":project,
            "user_turn":"This is a constraint, not the Goal.",
            "role":"constraint",
            "statement":"This is a constraint"
        }),
    );
    assert_eq!(
        non_goal_response["result"]["isError"], false,
        "{non_goal_response}"
    );
    let non_goal = structured(&non_goal_response).clone();
    let wrong_goal = call(
        &mut adapter,
        "checkpoint_record",
        invalid_args(
            project.clone(),
            non_goal["context_item_id"]
                .as_str()
                .expect("non-Goal ID")
                .into(),
            baseline_id.clone(),
            json!([]),
        ),
    );
    assert_eq!(wrong_goal["result"]["isError"], true, "{wrong_goal}");
    let wrong_decision = call(
        &mut adapter,
        "checkpoint_record",
        invalid_args(
            project.clone(),
            goal_context_id.clone(),
            baseline_id.clone(),
            json!(["eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"]),
        ),
    );
    assert_eq!(
        wrong_decision["result"]["isError"], true,
        "{wrong_decision}"
    );
    let unexecuted_pass = call(
        &mut adapter,
        "checkpoint_record",
        json!({
            "project_id":project,
            "goal_context_id":goal_context_id,
            "baseline_analysis_snapshot_id":baseline_id,
            "kind":"handoff",
            "work_state":"paused",
            "applied_decision_ids":[],
            "verification_basis":{"state":"ordinary_change"},
            "verification":[{"state":"passed"}],
            "next_step":"Continue",
            "handoff_to":"next Codex session"
        }),
    );
    assert_eq!(
        unexecuted_pass["result"]["isError"], true,
        "{unexecuted_pass}"
    );
    let asserted_digest = call(
        &mut adapter,
        "checkpoint_record",
        json!({
            "project_id":project,
            "goal_context_id":goal_context_id,
            "baseline_analysis_snapshot_id":baseline_id,
            "kind":"handoff",
            "work_state":"paused",
            "applied_decision_ids":[],
            "verification_basis":{"state":"ordinary_change"},
            "verification":[{
                "state":"passed",
                "command_label":"caller asserted digest",
                "invocation_fingerprint":format!("sha256:{}", "0".repeat(64)),
                "exit_code":0,
                "termination":"exited",
                "outcome":"caller claimed success"
            }],
            "next_step":"Continue",
            "handoff_to":"next Codex session"
        }),
    );
    assert_eq!(
        asserted_digest["result"]["isError"], true,
        "{asserted_digest}"
    );
    assert!(asserted_digest["result"]["content"][0]["text"]
        .as_str()
        .expect("asserted digest error text")
        .contains("invocation_fingerprint is not allowed"));
    let not_run_with_invocation = call(
        &mut adapter,
        "checkpoint_record",
        json!({
            "project_id":project,
            "goal_context_id":goal_context_id,
            "baseline_analysis_snapshot_id":baseline_id,
            "kind":"handoff",
            "work_state":"paused",
            "applied_decision_ids":[],
            "verification_basis":{"state":"ordinary_change"},
            "verification":[{
                "state":"not_run",
                "command_invocation":"cargo test -p never-ran"
            }],
            "next_step":"Continue",
            "handoff_to":"next Codex session"
        }),
    );
    assert_eq!(
        not_run_with_invocation["result"]["isError"], true,
        "{not_run_with_invocation}"
    );
    let output_only_failure = call(
        &mut adapter,
        "checkpoint_record",
        json!({
            "project_id":project,
            "goal_context_id":goal_context_id,
            "baseline_analysis_snapshot_id":baseline_id,
            "kind":"handoff",
            "work_state":"paused",
            "applied_decision_ids":[],
            "verification_basis":{"state":"ordinary_change"},
            "verification":[{
                "state":"failed",
                "command_label":"focused test suite",
                "command_invocation":"cargo test -p focused -- --exact privacy_secret_7f9d",
                "termination":"exited",
                "outcome":"test output reported a failure but no exit status was observed"
            }],
            "next_step":"Continue",
            "handoff_to":"next Codex session"
        }),
    );
    assert_eq!(
        output_only_failure["result"]["isError"], true,
        "{output_only_failure}"
    );
    assert!(output_only_failure["result"]["content"][0]["text"]
        .as_str()
        .expect("Checkpoint error text")
        .contains("exit_code is required"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let implementation = repository.join("implemented.rs");
        let ignore = repository.join(".gitignore");
        symlink("implemented.rs", &ignore).expect("unavailable inventory broadens no authority");
        let unavailable = call(
            &mut adapter,
            "checkpoint_record",
            invalid_args(
                project.clone(),
                goal_context_id.clone(),
                baseline_id.clone(),
                json!([decision_id]),
            ),
        );
        assert_eq!(unavailable["result"]["isError"], true, "{unavailable}");
        assert!(
            unavailable
                .to_string()
                .contains("change attribution requires observed file contents"),
            "{unavailable}"
        );
        fs::remove_file(ignore).unwrap();
        fs::set_permissions(&implementation, fs::Permissions::from_mode(0o755))
            .expect("mode-only Work change");
    }
    #[cfg(not(unix))]
    fs::write(repository.join("implemented.rs"), "pub fn grounded() {}\n")
        .expect("ordinary Work change");

    // Run standalone bounded checks after the final meaningful mutation, and pass
    // the exact invocation and observed numeric outcomes through the public tool.
    let passed_invocation = r#"python3 -c 'from pathlib import Path; assert Path("implemented.rs").read_text() == "pub fn grounded() {}\n"'"#;
    let failed_invocation = r#"python3 -c 'from pathlib import Path; assert "privacy_secret_7f9d" in Path("implemented.rs").read_text()'"#;
    let passed_execution = Command::new("sh")
        .args(["-c", passed_invocation])
        .current_dir(&repository)
        .output()
        .expect("run bounded content verification");
    let failed_execution = Command::new("sh")
        .args(["-c", failed_invocation])
        .current_dir(&repository)
        .output()
        .expect("run bounded failure reproduction");
    assert_eq!(passed_execution.status.code(), Some(0));
    assert_eq!(failed_execution.status.code(), Some(1));

    let checkpoint = structured(&call(
        &mut adapter,
        "checkpoint_record",
        json!({
            "project_id": project,
            "goal_context_id": goal_context_id,
            "baseline_analysis_snapshot_id": baseline_id,
            "kind":"handoff",
            "work_state":"paused",
            "state_change":"Implemented the grounded handoff path",
            "applied_decision_ids":[decision_id],
            "verification_basis":{"state":"ordinary_change"},
            "verification":[
                {"state":"passed","command_label":"focused test suite","command_invocation":passed_invocation,"exit_code":passed_execution.status.code(),"termination":"exited","outcome":"focused test passed"},
                {"state":"failed","command_label":"known failure reproduction","command_invocation":failed_invocation,"exit_code":failed_execution.status.code(),"termination":"exited","outcome":"known failure reproduced"},
                {"state":"not_run"}
            ],
            "next_step": "Run maintained V08 assertions",
            "known_limits": ["V11 is independent"],
            "handoff_to":"next Codex session"
        }),
    ))
    .clone();
    assert_eq!(
        checkpoint["changed_paths"],
        json!(["implemented.rs"]),
        "{checkpoint}"
    );
    let production = &checkpoint["explanation_production"];
    assert_eq!(production["reason"], "boundary");
    assert_eq!(production["scopes"], json!(["article", "summary"]));
    let repository_route = &production["repository_reading"];
    assert_eq!(
        repository_route["inspect"]["tool"],
        "repository_understanding"
    );
    assert_eq!(
        repository_route["inspect"]["arguments"]["project_id"],
        project
    );
    assert_eq!(repository_route["authoring"]["interface"], "local_cli");
    assert_eq!(
        repository_route["authoring"]["commands"],
        json!([
            "repository explain produce",
            "repository explain compose",
            "repository explain production-assess",
            "repository explain production-review",
            "repository explain record"
        ])
    );
    assert_eq!(
        production["related_decision_reading"]["tool"],
        "decision_explanation"
    );
    assert_eq!(
        production["related_decision_reading"]["project_id"],
        project
    );
    let privacy_before_read = adapter
        .operations()
        .privacy_status(project_id)
        .expect("privacy");
    let before_read = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("before read");
    let repository_read = call(
        &mut adapter,
        repository_route["inspect"]["tool"]
            .as_str()
            .expect("read tool"),
        repository_route["inspect"]["arguments"].clone(),
    );
    assert_eq!(
        repository_read["result"]["isError"], false,
        "{repository_read}"
    );
    assert_eq!(structured(&repository_read)["project_id"], project);
    let after_read = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("after read");
    assert_eq!(
        before_read.context_items.len(),
        after_read.context_items.len()
    );
    assert_eq!(before_read.sources.len(), after_read.sources.len());
    assert_eq!(
        before_read.checkpoint_history.len(),
        after_read.checkpoint_history.len()
    );
    assert_eq!(
        privacy_before_read,
        adapter
            .operations()
            .privacy_status(project_id)
            .expect("privacy after read")
    );
    assert_eq!(
        checkpoint["pre_existing_dirty_paths"],
        json!(["pre-existing.txt"]),
        "{checkpoint}"
    );
    assert_eq!(
        checkpoint["applied_decision_ids"],
        json!([decision_id]),
        "{checkpoint}"
    );
    assert_eq!(
        checkpoint["verification_source_ids"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert!(!checkpoint["changed_paths"]
        .as_array()
        .expect("paths")
        .contains(&json!("pre-existing.txt")));

    let canonical = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical basis");
    for source_id in [decision_source, goal_source] {
        let source = canonical
            .sources
            .iter()
            .find(|basis| basis.source.id.to_string() == source_id)
            .expect("current-host Source remains canonical");
        assert!(matches!(
            source.source.payload,
            SourcePayload::CurrentHostUserTurn { ref host, .. } if host == "codex"
        ));
        assert_eq!(source.source.actor.kind, PrincipalKind::User);
    }
    let saved = canonical
        .latest_checkpoint
        .as_ref()
        .expect("latest Checkpoint");
    assert_eq!(saved.goal, "Complete a grounded ordinary-work handoff");
    assert_eq!(saved.changed_paths, vec!["implemented.rs"]);
    assert_eq!(saved.applied_decisions[0].to_string(), decision_id);
    assert_eq!(
        saved.verification[0].state,
        volicord_context::VerificationState::Passed
    );
    assert_eq!(
        saved.verification[1].state,
        volicord_context::VerificationState::Failed
    );
    assert_eq!(
        saved.verification[2].state,
        volicord_context::VerificationState::NotRun
    );
    assert_eq!(saved.verification[2].source_id, None);
    let expected_fingerprints = [
        "sha256:84d9dcd861574a6068cf6a65f922329192dfb6bdd3d0d365fa299ee8e7bfd9b5",
        "sha256:4454da656951869d5a80a568c53d6d845402e0f1b6698bebcf7f8fcebac55a6f",
    ];
    for ((fact, exit_code), expected_fingerprint) in saved
        .verification
        .iter()
        .zip([0, 1])
        .zip(expected_fingerprints)
    {
        let source = canonical
            .sources
            .iter()
            .find(|basis| Some(basis.source.id) == fact.source_id)
            .expect("verification command Source");
        assert!(matches!(
            &source.source.payload,
            SourcePayload::CommandExecution {
                invocation_fingerprint,
                outcome: volicord_context::CommandOutcome {
                    exit_code: Some(code),
                    termination: volicord_context::CommandTermination::Exited,
                },
                ..
            } if *code == exit_code && invocation_fingerprint == expected_fingerprint
        ));
        assert_eq!(source.source.actor.kind, PrincipalKind::Command);
        assert_eq!(
            source.source.observer.as_ref().map(|value| value.kind),
            Some(PrincipalKind::Agent)
        );
    }
    let raw_invocations = [passed_invocation, failed_invocation];
    let canonical_bytes =
        fs::read(adapter.operations().layout().canonical_store()).expect("canonical store bytes");
    for invocation in raw_invocations {
        assert!(!canonical_bytes
            .windows(invocation.len())
            .any(|window| window == invocation.as_bytes()));
    }
    let portable_bundle = temporary.path().join("verification-context.json");
    adapter
        .operations()
        .export_bundle(project_id, &portable_bundle)
        .expect("portable verification export");
    let portable_bytes = fs::read(&portable_bundle).expect("portable verification bytes");
    for invocation in raw_invocations {
        assert!(!portable_bytes
            .windows(invocation.len())
            .any(|window| window == invocation.as_bytes()));
    }

    let imported_runtime = temporary.path().join("imported-runtime");
    let imported = LocalOperations::new(
        RuntimeLayout::new(&imported_runtime).expect("portable import runtime"),
    );
    imported
        .import_bundle(&portable_bundle)
        .expect("portable verification import");
    let imported_basis = imported
        .canonical_basis(project_id)
        .expect("imported canonical basis");
    for expected_fingerprint in expected_fingerprints {
        assert!(imported_basis.sources.iter().any(|basis| matches!(
            &basis.source.payload,
            SourcePayload::CommandExecution {
                invocation_fingerprint,
                ..
            } if invocation_fingerprint == expected_fingerprint
        )));
    }
    assert_eq!(
        saved.user_review.state,
        volicord_context::UserReviewState::NotRequested
    );
    assert_eq!(
        saved.user_acceptance.state,
        volicord_context::UserAcceptanceState::NotRequested
    );

    let mut restarted = HostAdapter::new(LocalOperations::new(
        RuntimeLayout::new(temporary.path().join("runtime")).expect("restart runtime"),
    ));
    let recalled = structured(&call(
        &mut restarted,
        "recall",
        json!({"project_id":project}),
    ))
    .clone();
    assert_eq!(
        recalled["goals"],
        json!(["Complete a grounded ordinary-work handoff"])
    );
    assert_eq!(recalled["checkpoint"]["work_state"], "paused");
    assert_eq!(
        recalled["checkpoint"]["changed_paths"],
        json!(["implemented.rs"])
    );
    assert_eq!(
        recalled["checkpoint"]["applied_decisions"],
        json!([decision_id])
    );
    assert_eq!(recalled["checkpoint"]["verification"][0]["state"], "passed");
    assert_eq!(recalled["checkpoint"]["verification"][1]["state"], "failed");
    assert_eq!(
        recalled["checkpoint"]["verification"][2]["state"],
        "not_run"
    );
    assert_eq!(
        recalled["decisions"][0]["evidence"]["user_rationale"],
        "Canonical project memory remains local"
    );
    assert_eq!(
        recalled["checkpoint"]["known_limits"],
        json!(["V11 is independent"])
    );
    assert_eq!(
        recalled["checkpoint"]["next_step"],
        "Run maintained V08 assertions"
    );
    assert_eq!(recalled["next_step"], "Run maintained V08 assertions");
    assert_eq!(
        recalled["decisions"][0]["evidence"]["recommendation_rationale"],
        "The accepted product boundary is local-first"
    );
    assert_eq!(recalled["decisions"][0]["chosen_alternative_key"], "local");
    assert_eq!(
        recalled["decisions"][0]["recommended_alternative_key"],
        "local"
    );
    assert_eq!(
        recalled["decisions"][0]["displayed_alternatives"],
        json!([
            {"alternative_key":"local", "label":"Local", "expected_consequence":"Keep canonical data local"},
            {"alternative_key":"remote", "label":"Remote", "expected_consequence":"Require a separate provider decision"}
        ])
    );
    assert!(!recalled["decisions"][0]["source_basis"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(
        recalled["checkpoint"]["user_review"]["state"],
        "not_requested"
    );
    assert_eq!(
        recalled["checkpoint"]["user_acceptance"]["state"],
        "not_requested"
    );
    let cli = cli_recall(&restarted, &project);
    for key in [
        "goals",
        "goal_basis",
        "decisions",
        "checkpoint",
        "open_questions",
        "snapshots",
        "source_details",
        "omissions",
    ] {
        assert_eq!(cli[key], recalled[key], "Recall surface lost {key}");
    }
    assert_eq!(
        canonical,
        restarted.operations().canonical_basis(project_id).unwrap()
    );
    let count = canonical.context_items.len();
    let accidental = call(
        &mut restarted,
        "context_record",
        json!({
            "project_id":project,"role":"goal","user_turn":"Continue this same Work",
            "statement":"Continue this same Work",
        }),
    );
    assert_eq!(accidental["result"]["isError"], true, "{accidental}");
    assert_eq!(
        structured(&accidental)["details"]["diagnostic"],
        "work_transition_required"
    );
    let continued = structured(&call(&mut restarted, "context_record", json!({
        "project_id":project,"role":"goal","work_transition":"continue","goal_context_id":goal_context_id,
    }))).clone();
    assert_eq!(continued["context_item_id"], goal_context_id);
    assert_eq!(continued["source_id"], goal["source_id"]);
    assert_eq!(continued["canonical_mutation"], false);
    assert_eq!(
        restarted
            .operations()
            .canonical_basis(project_id)
            .unwrap()
            .context_items
            .len(),
        count
    );
    let resumed_checkpoint = call(
        &mut restarted,
        "checkpoint_record",
        json!({
            "project_id":project,"goal_context_id":goal_context_id,"baseline_analysis_snapshot_id":baseline_id,
            "kind":"pause","work_state":"paused","state_change":"Verified the same Work in a fresh session",
            "applied_decision_ids":[decision_id],"verification_basis":{"state":"ordinary_change"},
            "verification":[{"state":"passed","command_label":"bounded content verification",
                "command_invocation":passed_invocation,"exit_code":0,"termination":"exited","outcome":"verified same state"}],
            "next_step":"Continue this Work",
        }),
    );
    assert_eq!(
        resumed_checkpoint["result"]["isError"], false,
        "{resumed_checkpoint}"
    );
    assert_eq!(
        restarted
            .operations()
            .canonical_basis(project_id)
            .unwrap()
            .latest_checkpoint
            .unwrap()
            .work_item_id,
        Some(parse_context_identity(&goal_context_id))
    );
    let distinct = structured(&call(&mut restarted, "context_record", json!({
        "project_id":project,"role":"goal","work_transition":"start_new",
        "user_turn":"Implement a distinct bounded task","statement":"Implement a distinct bounded task",
    }))).clone();
    assert_ne!(distinct["context_item_id"], goal_context_id);
    let canonical_before_rejection = restarted.operations().canonical_basis(project_id).unwrap();
    let mismatch = call(
        &mut restarted,
        "checkpoint_record",
        json!({
            "project_id":project,"goal_context_id":distinct["context_item_id"],"baseline_analysis_snapshot_id":baseline_id,
            "kind":"pause","work_state":"paused","state_change":"Attempted old Decision on distinct Work",
            "applied_decision_ids":[decision_id],"verification_basis":{"state":"ordinary_change"},"verification":[{"state":"not_run"}],
            "next_step":"Inspect Work-scoped Decisions",
        }),
    );
    assert_eq!(mismatch["result"]["isError"], true, "{mismatch}");
    assert_eq!(
        restarted.operations().canonical_basis(project_id).unwrap(),
        canonical_before_rejection,
        "rejected cross-Work Checkpoint mutated canonical state"
    );
    let diagnostic = &structured(&mismatch)["details"]["cause"];
    assert!(diagnostic["message"]
        .as_str()
        .unwrap()
        .contains("different Work Item"));
    assert_eq!(
        diagnostic["checkpoint_decision_work_mismatch"]["checkpoint_work_item_id"],
        distinct["context_item_id"]
    );
    assert_eq!(
        diagnostic["checkpoint_decision_work_mismatch"]["decision_work_item_id"],
        goal_context_id
    );
    assert_eq!(
        diagnostic["checkpoint_decision_work_mismatch"]["decision_id"],
        decision_id
    );
    assert_eq!(
        diagnostic["checkpoint_decision_work_mismatch"]["next_supported_action"]["tool"],
        "canonical_inspect"
    );
    assert!(structured(&mismatch)["details"]["workflow"]["required_next_action"].is_object());
}

#[test]
fn current_host_goal_context_is_canonical_and_recalled_from_exact_user_text() {
    let (_temporary, mut adapter, project) = setup();
    let user_turn =
        "For this work, make grounded checkpoints available to ordinary Codex sessions.";
    let statement = "make grounded checkpoints available to ordinary Codex sessions";
    let recorded = structured(&call(
        &mut adapter,
        "context_record",
        json!({
            "project_id":project,
            "user_turn":user_turn,
            "role":"goal","work_transition":"start_new",
            "statement":statement,
        }),
    ))
    .clone();
    assert_eq!(recorded["role"], "goal", "{recorded}");
    assert_eq!(
        recorded["user_turn_content_provenance"], "caller_supplied_not_host_authenticated",
        "{recorded}"
    );
    assert_eq!(
        recorded["source_id"].as_str().map(str::len),
        Some(32),
        "{recorded}"
    );
    assert_eq!(
        recorded["context_item_id"].as_str().map(str::len),
        Some(32),
        "{recorded}"
    );

    let recall = structured(&call(&mut adapter, "recall", json!({"project_id":project}))).clone();
    assert_eq!(recall["goals"], json!([statement]), "{recall}");
    assert_eq!(
        recall["behaviorally_relevant_context"],
        json!([]),
        "{recall}"
    );

    let rejected = call(
        &mut adapter,
        "context_record",
        json!({
            "project_id":project,
            "user_turn":"The user only stated a narrow goal.",
            "role":"goal","work_transition":"start_new",
            "statement":"An agent-authored expansion that the user did not state",
        }),
    );
    assert_eq!(rejected["result"]["isError"], true, "{rejected}");
    assert!(structured(&rejected)["error"]
        .as_str()
        .is_some_and(|error| error.contains("occur verbatim")));
}

#[test]
fn fresh_recall_recovers_separate_goal_learning_preference_and_constraint_context() {
    let (temporary, mut adapter, project) = setup();
    let user_turn = "Implement the bounded parser change. I want to learn the consequential trade-offs. Prefer concise explanations. Do not interrupt me for routine wording or test details.";
    for (role, statement) in [
        ("goal", "Implement the bounded parser change"),
        ("learning", "I want to learn the consequential trade-offs"),
        ("preference", "Prefer concise explanations"),
        (
            "constraint",
            "Do not interrupt me for routine wording or test details",
        ),
    ] {
        let recorded = call(
            &mut adapter,
            "context_record",
            json!({
                "project_id":project,
                "user_turn":user_turn,
                "role":role,
                "statement":statement,
            }),
        );
        assert_eq!(recorded["result"]["isError"], false, "{recorded}");
    }

    drop(adapter);
    let mut fresh = HostAdapter::new(LocalOperations::new(
        RuntimeLayout::new(temporary.path().join("runtime")).expect("restart runtime"),
    ));
    let recalled = structured(&call(&mut fresh, "recall", json!({"project_id":project}))).clone();
    assert_eq!(
        recalled["goals"],
        json!(["Implement the bounded parser change"]),
        "{recalled}"
    );
    let behavioral = recalled["behaviorally_relevant_context"]
        .as_array()
        .expect("behaviorally relevant Context array");
    assert_eq!(behavioral.len(), 3, "{recalled}");
    for (role, statement) in [
        ("learning", "I want to learn the consequential trade-offs"),
        ("preference", "Prefer concise explanations"),
        (
            "constraint",
            "Do not interrupt me for routine wording or test details",
        ),
    ] {
        let item = behavioral
            .iter()
            .find(|item| item["role"] == role)
            .unwrap_or_else(|| panic!("missing {role}: {recalled}"));
        assert_eq!(item["statement"], statement, "{item}");
        assert_eq!(item["identity"].as_str().map(str::len), Some(32), "{item}");
        assert_eq!(
            item["source_ids"][0].as_str().map(str::len),
            Some(32),
            "{item}"
        );
    }
}

#[test]
fn supported_candidate_research_is_source_grounded_and_separate_from_promotion_and_decision() {
    let (temporary, mut adapter, project) = setup();
    let repository = temporary.path().join("repository");
    fs::create_dir_all(repository.join("src")).expect("source directory");
    fs::write(
        repository.join("src/lib.rs"),
        "pub fn research_fixture() {}\n",
    )
    .expect("source file");
    let project_id = parse_project(&project);
    let analyzed = adapter
        .operations()
        .analyze(project_id, Vec::new())
        .expect("analysis")
        .value
        .expect("completed analysis");
    let repository_source = analyzed.analysis.repository_source.identity().to_string();
    let wrong_source = adapter
        .operations()
        .record_user_source(
            project_id,
            "codex".into(),
            "candidate-research".into(),
            "this user turn is not repository research".into(),
        )
        .expect("non-repository Source")
        .identity;
    let mut arguments =
        question_candidate_arguments(&project, &repository_source, 1, "Choose repository policy");
    arguments["research_state"] = json!("research_required");
    arguments["research_state_basis"] =
        json!("repository facts must be established before asking for user judgment");
    let submitted = structured(&call(&mut adapter, "candidate_manage", arguments)).clone();
    assert_eq!(submitted["research_state"], "research_required");
    let candidate_id = submitted["candidate_id"]
        .as_str()
        .expect("Candidate identity")
        .to_owned();
    assert!(adapter
        .operations()
        .inquiry_frontier(project_id, Vec::new())
        .expect("frontier before research")
        .questions
        .is_empty());

    let premature_promotion = call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"promote_question",
            "project_id":project,
            "candidate_id":candidate_id
        }),
    );
    assert_eq!(
        premature_promotion["result"]["isError"], true,
        "{premature_promotion}"
    );

    let premature = call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"mark_research_ready",
            "project_id":project,
            "candidate_id":candidate_id
        }),
    );
    assert_eq!(premature["result"]["isError"], true, "{premature}");

    let mismatched_source = call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"attach_repository_research",
            "project_id":project,
            "candidate_id":candidate_id,
            "capability":"structural",
            "coverage":"src/lib.rs",
            "freshness":"current",
            "source_ids":[wrong_source],
            "evidence_assessment":"sufficient",
            "limits":[]
        }),
    );
    assert_eq!(
        mismatched_source["result"]["isError"], true,
        "{mismatched_source}"
    );

    let insufficient = structured(&call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"attach_repository_research",
            "project_id":project,
            "candidate_id":candidate_id,
            "capability":"structural",
            "coverage":"src/lib.rs declarations only",
            "freshness":"current",
            "source_ids":[repository_source],
            "evidence_assessment":"insufficient",
            "limits":["runtime behavior remains unknown"]
        }),
    ))
    .clone();
    assert_eq!(insufficient["research_state"], "research_required");
    assert_eq!(insufficient["promoted"], false);
    assert_eq!(insufficient["canonical_mutation"], false);
    assert!(adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical after research attachment")
        .active_questions
        .is_empty());

    let still_premature = call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"mark_research_ready",
            "project_id":project,
            "candidate_id":candidate_id
        }),
    );
    assert_eq!(
        still_premature["result"]["isError"], true,
        "{still_premature}"
    );

    let sufficient = structured(&call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"attach_repository_research",
            "project_id":project,
            "candidate_id":candidate_id,
            "capability":"structural",
            "coverage":"current repository policy implementation and call sites",
            "freshness":"current",
            "source_ids":[repository_source],
            "evidence_assessment":"sufficient",
            "limits":["external runtime behavior is excluded"]
        }),
    ))
    .clone();
    assert_eq!(sufficient["research_state"], "research_required");
    assert_eq!(sufficient["promoted"], false);
    assert_eq!(
        sufficient["repository_research"][1]["analysis_snapshot"],
        analyzed.analysis.identity.to_string()
    );
    assert_eq!(
        sufficient["repository_research"][1]["repository_snapshot"],
        analyzed.analysis.repository_snapshot.to_string()
    );

    let ready = structured(&call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"mark_research_ready",
            "project_id":project,
            "candidate_id":candidate_id
        }),
    ))
    .clone();
    assert_eq!(ready["research_state"], "ready_to_ask");
    assert_eq!(ready["promoted"], false);
    let inspected = structured(&call(
        &mut adapter,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    assert_eq!(inspected["candidates"][0]["research_state"], "ready_to_ask");
    assert_eq!(
        inspected["candidates"][0]["repository_research"]
            .as_array()
            .expect("research evidence")
            .len(),
        2
    );

    let promoted = structured(&call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"promote_question",
            "project_id":project,
            "candidate_id":candidate_id
        }),
    ))
    .clone();
    let frontier = structured(&call(
        &mut adapter,
        "inquiry_frontier",
        json!({"project_id":project}),
    ))
    .clone();
    assert_eq!(
        frontier["questions"][0]["identity"],
        promoted["question_id"]
    );
    let decided = structured(&call(
        &mut adapter,
        "decision_record",
        json!({
            "project_id":project,
            "question_id":promoted["question_id"],
            "question_revision":frontier["questions"][0]["revision"],
            "presentation_receipt_id":frontier["questions"][0]["presentation_receipt_id"],
            "alternative_key":"local",
            "work_scope":"unresolved",
            "user_turn":"Choose the local repository policy",
            "user_rationale":"Keep this Project local-first"
        }),
    ))
    .clone();
    assert_eq!(decided["all_succeeded"], true, "{decided}");
}

#[test]
fn supported_candidate_path_requires_explicit_promotion_and_current_host_decision() {
    use volicord_context::{
        Availability, OperationId, Principal, PrincipalKind, SourceDraft, SourcePayload, Store,
    };

    let (_temporary, mut adapter, project) = setup();
    let project_id = parse_project(&project);
    let mut store = Store::open(adapter.operations().layout().canonical_store())
        .expect("open canonical test support store");
    let canonical_project = store.get_project(project_id).expect("load Project");
    let source = store
        .record_source(
            OperationId::from_bytes([211; 16]),
            project_id,
            SourceDraft {
                expected_project_revision: canonical_project.revision,
                payload: SourcePayload::RepositorySnapshot {
                    revision: "candidate-host-fixture".into(),
                },
                actor: Principal {
                    kind: PrincipalKind::Repository,
                    identity: "candidate-host-fixture".into(),
                },
                observer: Some(Principal {
                    kind: PrincipalKind::Agent,
                    identity: "codex".into(),
                }),
                availability: Availability::Available,
            },
        )
        .expect("record Candidate Source")
        .value;
    drop(store);

    let submitted = structured(&call(
        &mut adapter,
        "candidate_manage",
        question_candidate_arguments(&project, &source.id.to_string(), 1, "Choose storage"),
    ))
    .clone();
    assert_eq!(submitted["state"], "stored", "{submitted}");
    assert_eq!(submitted["research_state"], "ready_to_ask");
    assert_eq!(
        submitted["research_state_basis"],
        "the unresolved branch is purely a user judgment"
    );
    assert_eq!(submitted["canonical_mutation"], false);
    let candidate_id = submitted["candidate_id"]
        .as_str()
        .expect("Candidate identity")
        .to_owned();

    let before_promotion = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical before promotion");
    assert!(before_promotion.active_questions.is_empty());
    assert!(before_promotion.active_decisions.is_empty());
    let inspected = structured(&call(
        &mut adapter,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    let candidate = inspected["candidates"]
        .as_array()
        .expect("Candidate inspection")
        .iter()
        .find(|value| value["identity"] == candidate_id)
        .expect("submitted Candidate");
    assert_eq!(candidate["disposition"]["state"], "pending_or_retained");
    assert_eq!(candidate["origin"]["actor_kind"], "agent");
    assert_eq!(candidate["research_state"], "ready_to_ask");
    assert!(candidate["repository_research"]
        .as_array()
        .expect("repository research")
        .is_empty());
    assert_eq!(
        candidate["observation_basis"]["source_ids"][0],
        source.id.to_string()
    );
    assert!(candidate["observation_basis"]["other"]
        .as_str()
        .is_some_and(|basis| basis.contains("purely a user judgment")));
    assert_eq!(
        candidate["collection_scope"]["source_operation"],
        "design-review"
    );
    assert_eq!(inspected["read_only"], true);
    assert!(adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical after inspection")
        .active_questions
        .is_empty());

    let promoted = structured(&call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"promote_question",
            "project_id":project,
            "candidate_id":candidate_id
        }),
    ))
    .clone();
    let question_id = promoted["question_id"]
        .as_str()
        .expect("promoted Question identity")
        .to_owned();
    let fabricated = call(
        &mut adapter,
        "decision_record",
        json!({
            "project_id":project,
            "question_id":question_id,
            "question_revision":1,
            "presentation_receipt_id":"00000000000000000000000000000000",
            "alternative_key":"local",
            "work_scope":"unresolved",
            "user_turn":"Choose the local Candidate alternative"
        }),
    );
    assert_eq!(fabricated["result"]["isError"], true, "{fabricated}");
    assert!(structured(&fabricated)["error"]
        .as_str()
        .is_some_and(|error| error.contains("did not present")));
    let frontier = structured(&call(
        &mut adapter,
        "inquiry_frontier",
        json!({"project_id":project}),
    ))
    .clone();
    assert_eq!(frontier["questions"][0]["identity"], question_id);
    let after_promotion = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical after promotion");
    assert_eq!(after_promotion.active_questions.len(), 1);
    assert!(after_promotion.active_decisions.is_empty());

    let stale_decision = call(
        &mut adapter,
        "decision_record",
        json!({
            "project_id":project,
            "question_id":question_id,
            "question_revision":frontier["questions"][0]["revision"]
                .as_u64()
                .expect("Question revision") + 1,
            "presentation_receipt_id":frontier["questions"][0]["presentation_receipt_id"],
            "alternative_key":"local",
            "work_scope":"unresolved",
            "user_turn":"Choose the local Candidate alternative"
        }),
    );
    assert_eq!(
        stale_decision["result"]["isError"], true,
        "{stale_decision}"
    );
    assert!(structured(&stale_decision)["error"]
        .as_str()
        .is_some_and(|error| error.contains("exact current Question revision")));
    assert!(adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical after stale Decision rejection")
        .active_decisions
        .is_empty());

    let decided = structured(&call(
        &mut adapter,
        "decision_record",
        json!({
            "project_id":project,
            "question_id":question_id,
            "question_revision":frontier["questions"][0]["revision"],
            "presentation_receipt_id":frontier["questions"][0]["presentation_receipt_id"],
            "alternative_key":"local",
            "work_scope":"unresolved",
            "user_turn":"Choose the local Candidate alternative",
            "user_rationale":"Keep canonical state local"
        }),
    ))
    .clone();
    assert_eq!(decided["all_succeeded"], true, "{decided}");
    let after_decision = adapter
        .operations()
        .canonical_basis(project_id)
        .expect("canonical after explicit response");
    assert_eq!(after_decision.active_decisions.len(), 1);

    let second = structured(&call(
        &mut adapter,
        "candidate_manage",
        question_candidate_arguments(&project, &source.id.to_string(), 2, "Choose cache"),
    ))
    .clone();
    let dismissed = structured(&call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"dismiss",
            "project_id":project,
            "candidate_id":second["candidate_id"],
            "reason":"not material to the current work"
        }),
    ))
    .clone();
    assert_eq!(dismissed["disposition"]["state"], "dismissed");
    assert_eq!(
        adapter
            .operations()
            .canonical_basis(project_id)
            .expect("canonical after dismissal")
            .active_questions
            .len(),
        0
    );
}

fn setup_guarded_provider_request(
    expiration_delta_micros: i64,
) -> (tempfile::TempDir, HostAdapter, String, Value) {
    use volicord_context::{Clock, Principal, PrincipalKind, SystemClock};

    let (temporary, mut adapter, project) = setup();
    let repository = temporary.path().join("repository");
    fs::create_dir_all(repository.join("src")).expect("source directory");
    fs::write(repository.join("src/lib.rs"), "pub fn host_path() {}\n").expect("source file");
    let project_id = parse_project(&project);
    adapter
        .operations()
        .analyze(project_id, Vec::new())
        .expect("analysis");
    let opt_in_source = adapter
        .operations()
        .record_user_source(
            project_id,
            "codex".into(),
            "privacy-host".into(),
            "enable provider".into(),
        )
        .expect("opt-in source");
    adapter
        .operations()
        .enable_provider(
            ProviderOptInPolicy {
                project_id,
                provider: "configured-provider".into(),
                model: "configured-model".into(),
                purpose: "background semantic analysis".into(),
                requested_capability: "semantic".into(),
                allowed_source_scopes: vec!["src/lib.rs".into()],
                exclusions: SourceExclusionPolicy {
                    path_prefixes: Vec::new(),
                    file_classes: Vec::new(),
                    basis: "host cleanup fixture".into(),
                },
                filtering: SecretFilteringPolicy {
                    enabled: false,
                    line_markers: Vec::new(),
                    replacement: "[filtered]".into(),
                    known_limits: Vec::new(),
                },
                retention: ProviderRetentionPolicy {
                    local_annotation_retained_until: None,
                    local_basis: "until explicit deletion".into(),
                    provider_expectation: "configured provider policy".into(),
                    provider_known_limits: Vec::new(),
                },
            },
            ProviderIntentProvenance {
                actor: Principal {
                    kind: PrincipalKind::User,
                    identity: "current-host-user".into(),
                },
                host: "codex".into(),
                session: "privacy-host".into(),
                user_turn_source: parse_source_identity(&opt_in_source.identity),
                basis: "explicit host fixture opt-in".into(),
            },
        )
        .expect("provider opt-in");
    let now = SystemClock.now().expect("clock");
    let expiration = now
        .as_unix_micros()
        .checked_add(expiration_delta_micros)
        .and_then(|value| u64::try_from(value).ok())
        .expect("positive supported expiration");
    let prepared = call(
        &mut adapter,
        "background_semantic_operation",
        json!({
            "action":"prepare",
            "project_id":project,
            "provider":"configured-provider",
            "model":"configured-model",
            "purpose":"background semantic analysis",
            "requested_capability":"semantic",
            "source_paths":["src/lib.rs"],
            "expiration_unix_micros":expiration
        }),
    );
    assert_eq!(prepared["result"]["isError"], false, "{prepared}");
    let request = structured(&prepared)["guarded_request"].clone();
    (temporary, adapter, project, request)
}

fn question_candidate_arguments(project: &str, source: &str, order: u64, prompt: &str) -> Value {
    json!({
        "action":"submit_question",
        "project_id":project,
        "source_ids":[source],
        "source_operation":"design-review",
        "repository_snapshot":"candidate-host-fixture",
        "research_state":"ready_to_ask",
        "research_state_basis":"the unresolved branch is purely a user judgment",
        "retention_basis":"retain through explicit inquiry disposition",
        "bounded_summary":format!("material Candidate: {prompt}"),
        "prompt":prompt,
        "why_now":"the implementation result depends on this choice",
        "affected_scope":["storage"],
        "established_facts":["Canonical context is local"],
        "assumptions":["the Project remains local-first"],
        "uncertainty":["future scale is unknown"],
        "alternatives":[
            {"key":"local","label":"Local","consequence":"Keep canonical state local"},
            {"key":"remote","label":"Remote","consequence":"Require a separate provider boundary"}
        ],
        "recommendation_key":"local",
        "recommendation_rationale":"matches the local-first contract",
        "trade_offs":["remote augmentation remains separate"],
        "known_limits":["provider behavior is not evaluated"],
        "what_unlocks":["the storage implementation"],
        "materiality_rationale":"the choice changes durable behavior",
        "duplicate_basis":"canonical inspection found no matching Question",
        "presentation_order":order
    })
}

fn call(adapter: &mut HostAdapter, name: &str, mut arguments: Value) -> Value {
    if name == "materiality_review" {
        if let Some(judgments) = arguments.get_mut("judgments").and_then(Value::as_array_mut) {
            for judgment in judgments {
                if judgment.get("learning_authority").is_none() {
                    judgment["learning_authority"] = json!({"state":"assessed", "independent_user_authority":judgment["contains_user_owned_outcome"],
                        "rationale":"Without learning, this synthetic fixture retains the explicitly declared product ownership or private implementation discretion.",
                        "source_ids":judgment["ownership_source_ids"]});
                }
            }
        }
    }

    if name == "materiality_review"
        && arguments.get("action").and_then(Value::as_str) == Some("record")
        && arguments.get("behavioral_context_basis").is_none()
    {
        let participation = arguments.get("learning_participation");
        let context_item_ids = if participation
            .and_then(|value| value.get("state"))
            .and_then(Value::as_str)
            == Some("active")
        {
            let statement = participation
                .and_then(|value| value.get("verbatim_statement"))
                .and_then(Value::as_str)
                .expect("active test learning statement")
                .to_owned();
            let project_id = parse_project(
                arguments
                    .get("project_id")
                    .and_then(Value::as_str)
                    .expect("Materiality Review test Project"),
            );
            vec![adapter
                .operations()
                .record_current_host_user_context(
                    project_id,
                    "codex".into(),
                    "mcp-test-behavior-context".into(),
                    statement.clone(),
                    volicord_context::ContextItemRole::Learning,
                    statement,
                )
                .expect("record test Learning Context")
                .context_item_id
                .to_string()]
        } else {
            Vec::new()
        };
        arguments
            .as_object_mut()
            .expect("tool arguments object")
            .insert(
                "behavioral_context_basis".into(),
                json!({
                    "context_item_ids":context_item_ids,
                    "completeness_rationale":"all behaviorally consequential non-Goal Context is bound for this test"
                }),
            );
    }
    if name == "materiality_review"
        && arguments.get("action").and_then(Value::as_str) == Some("inspect")
        && arguments.get("coupled_artifact_review").is_none()
    {
        let paths = arguments
            .get("paths")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let implementation_disposition = if paths.is_empty() {
            json!({"state":"no_coupled_artifact"})
        } else {
            json!({"state":"included","repository_paths":paths})
        };
        arguments
            .as_object_mut()
            .expect("tool arguments object")
            .insert(
                "coupled_artifact_review".into(),
                json!({
                    "assessments":[
                        {"category":"implementation","disposition":implementation_disposition,"basis_summary":"fixture repository inspection identifies the implementation paths"},
                        {"category":"focused_tests","disposition":{"state":"no_coupled_artifact"},"basis_summary":"fixture repository inspection found no separate focused-test artifact"},
                        {"category":"public_or_internal_documentation","disposition":{"state":"no_coupled_artifact"},"basis_summary":"fixture repository inspection found no separate documentation artifact"},
                        {"category":"changelog_or_release_notes","disposition":{"state":"no_coupled_artifact"},"basis_summary":"fixture repository inspection found no changelog artifact"},
                        {"category":"schema_snapshot_or_generated_artifact","disposition":{"state":"no_coupled_artifact"},"basis_summary":"fixture repository inspection found no schema or generated artifact"},
                        {"category":"other_repository_owned_artifact","disposition":{"state":"no_coupled_artifact"},"basis_summary":"fixture repository inspection found no other coupled artifact"}
                    ],
                    "materiality_closure":{"state":"no_new_material_outcome","commitments":[{"commitment_id":"private-test","description":"Private fixture preserves current outcomes","repository_paths":paths,"temporal_effect":{"state":"no_temporal_change","outcome_id":"fixture-TemporalAndLifetime","result_id":"unchanged","rationale":"This fixture makes no temporal selection and preserves the current temporal results."},
                "outcome_binding":{"state":"private_equivalent","equivalence_rationale":"The fixture preserves the complete current server-bound outcome graph"}}],"rationale":"fixture scope introduces no new material product outcome"}
                }),
            );
    }
    adapter.handle(json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":name,"arguments":arguments}})).expect("tool response")
}

fn coupled_artifact_review(paths: &[&str]) -> CoupledArtifactReview {
    let categories = [
        CoupledArtifactCategory::Implementation,
        CoupledArtifactCategory::FocusedTests,
        CoupledArtifactCategory::PublicOrInternalDocumentation,
        CoupledArtifactCategory::ChangelogOrReleaseNotes,
        CoupledArtifactCategory::SchemaSnapshotOrGeneratedArtifact,
        CoupledArtifactCategory::OtherRepositoryOwnedArtifact,
    ];
    CoupledArtifactReview {
        assessments: categories
            .into_iter()
            .map(|category| CoupledArtifactAssessment {
                category,
                disposition: if category == CoupledArtifactCategory::Implementation {
                    CoupledArtifactDisposition::Included {
                        repository_paths: paths.iter().map(|path| (*path).to_owned()).collect(),
                    }
                } else {
                    CoupledArtifactDisposition::NoCoupledArtifact
                },
                basis_summary: "fixture repository inspection accounts for this category".into(),
            })
            .collect(),
        materiality_closure: volicord_inquiry::PreWriteMaterialityClosure::NoNewMaterialOutcome {
            commitments: vec![volicord_inquiry::PlannedCommitment {
                temporal_effect: volicord_inquiry::PlannedTemporalEffect::NoTemporalChange { outcome_id: "fixture-TemporalAndLifetime".into(), result_id: "unchanged".into(), rationale: "This fixture commitment preserves temporal behavior and makes no timestamp or lifetime selection.".into() },
                commitment_id: "fixture-private-preservation".into(),
                description: "Private fixture change preserves every current reviewed material outcome".into(),
                repository_paths: paths.iter().map(|path| (*path).to_owned()).collect(),
                outcome_binding: volicord_inquiry::PlannedOutcomeBinding::PrivateEquivalent {
                    equivalence_rationale: "The fixture changes implementation privately while preserving the complete current server-bound outcome and authority graph".into(),
                },
            }],
            rationale: "fixture scope introduces no material outcome beyond the current dimensions"
                .into(),
        },
    }
}

fn bind_recorded_scope(adapter: &mut HostAdapter, recorded: &Value, paths: &[&str]) -> Value {
    let request = recorded_scope_request(adapter, recorded, paths);
    call(adapter, "materiality_review", request)
}

fn recorded_scope_request(adapter: &mut HostAdapter, recorded: &Value, paths: &[&str]) -> Value {
    let recorded = recorded
        .get("result")
        .and_then(|result| result.get("structuredContent"))
        .unwrap_or(recorded);
    let project_id = recorded["workflow"]["satisfied_basis_identities"]
        .as_array()
        .and_then(|basis| basis.iter().find(|item| item["kind"] == "project"))
        .and_then(|item| item["identity"].as_str())
        .expect("recorded workflow Project identity");
    let discovery_id = recorded["workflow"]["satisfied_basis_identities"]
        .as_array()
        .and_then(|basis| {
            basis
                .iter()
                .find(|item| item["kind"] == "engineering_choice_discovery_candidate")
        })
        .and_then(|item| item["identity"].as_str())
        .expect("current Discovery identity");
    let draft = structured(&call(
        adapter,
        "materiality_review",
        json!({
            "action":"draft", "project_id":project_id,
            "engineering_choice_discovery_candidate_id":discovery_id,
        }),
    ))
    .clone();
    let closure = &draft["pre_write_materiality_closure"];
    assert!(closure["reviewed_interactions"].is_array());
    assert!(draft["judgment_templates"][0]["discovery_owned"]["alternative_ids"].is_array());
    assert!(closure["current_authority_dimensions"].is_array());
    assert!(closure["closure_variants"]
        .as_array()
        .is_some_and(|variants| variants.len() == 2));
    assert!(closure.get("input_schema").is_none());
    let mut request = closure["inspect_request"]["prefilled_fields"].clone();
    assert_eq!(
        request["review_candidate_id"],
        recorded["review_candidate_id"]
    );
    request["paths"] = json!(paths);
    request["components"] = json!([]);
    request["work_contexts"] = json!([]);
    request
}
fn structured(response: &Value) -> &Value {
    &response["result"]["structuredContent"]
}
fn parse_project(value: &str) -> volicord_context::ProjectId {
    let mut bytes = [0_u8; 16];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        bytes[index] =
            u8::from_str_radix(std::str::from_utf8(pair).expect("hex pair"), 16).expect("hex");
    }
    volicord_context::ProjectId::from_bytes(bytes)
}

fn parse_source_identity(value: &str) -> volicord_context::SourceId {
    let mut bytes = [0_u8; 16];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        bytes[index] =
            u8::from_str_radix(std::str::from_utf8(pair).expect("hex pair"), 16).expect("hex");
    }
    volicord_context::SourceId::from_bytes(bytes)
}

fn parse_context_identity(value: &str) -> volicord_context::ContextItemId {
    let mut bytes = [0_u8; 16];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        bytes[index] =
            u8::from_str_radix(std::str::from_utf8(pair).expect("hex pair"), 16).expect("hex");
    }
    volicord_context::ContextItemId::from_bytes(bytes)
}

fn parse_question_identity(value: &str) -> volicord_context::QuestionId {
    let mut bytes = [0_u8; 16];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        bytes[index] =
            u8::from_str_radix(std::str::from_utf8(pair).expect("hex pair"), 16).expect("hex");
    }
    volicord_context::QuestionId::from_bytes(bytes)
}

fn assert_schema_is_closed_and_described(schema: &Value) {
    if let Some(variants) = schema.get("oneOf").and_then(Value::as_array) {
        assert!(!variants.is_empty());
        for variant in variants {
            assert_schema_is_closed_and_described(variant);
        }
        return;
    }
    match schema["type"].as_str() {
        Some("object") => {
            assert_eq!(schema["additionalProperties"], false);
            let properties = schema["properties"].as_object().expect("properties");
            assert!(!properties.is_empty());
            for (name, property) in properties {
                assert!(
                    property["description"].as_str().is_some(),
                    "client-visible schema property {name} has no description"
                );
                assert_schema_is_closed_and_described(property);
            }
        }
        Some("array") => assert_schema_is_closed_and_described(&schema["items"]),
        Some("string" | "integer" | "boolean" | "null") => {}
        other => panic!("unsupported client-visible schema type: {other:?}"),
    }
}

fn schema_shapes(schema: &Value) -> Vec<(BTreeSet<String>, BTreeSet<String>)> {
    let variants = schema
        .get("oneOf")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_else(|| std::slice::from_ref(schema));
    variants
        .iter()
        .map(|variant| {
            let properties = variant["properties"]
                .as_object()
                .expect("properties")
                .keys()
                .cloned()
                .collect();
            let required = variant["required"]
                .as_array()
                .expect("required")
                .iter()
                .map(|value| value.as_str().expect("required name").to_owned())
                .collect();
            (properties, required)
        })
        .collect()
}

fn expected_shapes(name: &str) -> Vec<(BTreeSet<String>, BTreeSet<String>)> {
    let shape = |properties: &[&str], required: &[&str]| {
        (
            properties.iter().map(|value| (*value).to_owned()).collect(),
            required.iter().map(|value| (*value).to_owned()).collect(),
        )
    };
    match name {
        "project_resolve" => vec![shape(&["repository"], &["repository"])],
        "project_initialize" => vec![
            shape(&["display_name", "repository"], &["display_name"]),
            shape(&["repository"], &["repository"]),
        ],
        "project_health" => vec![shape(&["project_id"], &[])],
        "repository_understanding" => vec![shape(
            &[
                "project_id",
                "requested_language",
                "fixed_locale",
                "reading_focus",
            ],
            &["project_id"],
        )],
        "recall" => {
            vec![shape(
                &[
                    "project_id",
                    "requested_language",
                    "fixed_locale",
                    "learning_goal_context_id",
                ],
                &["project_id"],
            )]
        }
        "candidate_collection" => vec![
            shape(&["project_id", "action"], &["project_id", "action"]),
            shape(
                &[
                    "project_id",
                    "action",
                    "session",
                    "source_operation",
                    "candidate_kind",
                    "basis",
                ],
                &["project_id", "action", "basis"],
            ),
        ],
        "semantic_annotation_delete" => vec![
            shape(
                &["project_id", "action", "ids", "request_provider_deletion"],
                &["project_id", "action", "ids"],
            ),
            shape(
                &[
                    "project_id",
                    "action",
                    "ids",
                    "request_provider_deletion",
                    "expected_fingerprint",
                    "basis",
                ],
                &[
                    "project_id",
                    "action",
                    "ids",
                    "expected_fingerprint",
                    "basis",
                ],
            ),
        ],
        "expiry_cleanup" => vec![shape(&["project_id", "limit"], &["project_id", "limit"])],
        "privacy_status" => vec![shape(&["project_id"], &["project_id"])],
        "canonical_inspect" => vec![
            shape(&["project_id"], &["project_id"]),
            shape(
                &["project_id", "offset", "expected_fingerprint"],
                &["project_id", "offset"],
            ),
            shape(
                &[
                    "project_id",
                    "record_kind",
                    "record_id",
                    "revision",
                    "field",
                    "offset",
                    "expected_fingerprint",
                    "work_item_id",
                ],
                &[
                    "project_id",
                    "record_kind",
                    "record_id",
                    "revision",
                    "field",
                ],
            ),
        ],
        "repository_analyze" => vec![shape(
            &["project_id", "excluded_paths", "goal_context_id"],
            &["project_id"],
        )],
        "work_source" => vec![
            shape(
                &["action", "project_id", "work_item_id", "recording"],
                &["action", "project_id", "work_item_id", "recording"],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "analysis_snapshot_id",
                    "path",
                    "byte_range",
                    "before_source_id",
                    "retain_seconds",
                ],
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "analysis_snapshot_id",
                    "path",
                    "retain_seconds",
                ],
            ),
        ],
        "work_explanation" => vec![
            shape(
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "scope",
                    "generation_id",
                    "realization",
                    "checks",
                    "comparison_article_publication",
                ],
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "generation_id",
                    "realization",
                    "checks",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "scope",
                    "generation_id",
                    "evidence_key",
                    "offset",
                    "expected_fingerprint",
                ],
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "generation_id",
                    "evidence_key",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "scope",
                    "generation_id",
                    "assessment",
                ],
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "generation_id",
                    "assessment",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "scope",
                    "language",
                    "reason",
                ],
                &["action", "project_id", "work_item_id", "language", "reason"],
            ),
            shape(
                &["action", "project_id", "work_item_id", "scope", "language"],
                &["action", "project_id", "work_item_id", "language"],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "scope",
                    "after_language",
                ],
                &["action", "project_id", "work_item_id"],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "scope",
                    "generation_id",
                    "failure",
                ],
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "generation_id",
                    "failure",
                ],
            ),
            shape(
                &["scope", "action", "project_id", "work_item_id"],
                &["action", "project_id", "work_item_id"],
            ),
            shape(
                &["scope", "action", "project_id", "work_item_id", "language"],
                &["action", "project_id", "work_item_id", "language"],
            ),
            shape(
                &[
                    "scope",
                    "action",
                    "project_id",
                    "work_item_id",
                    "generation_id",
                    "source_id",
                ],
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "generation_id",
                    "source_id",
                ],
            ),
            shape(
                &[
                    "scope",
                    "action",
                    "project_id",
                    "work_item_id",
                    "generation_id",
                    "realization",
                ],
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "generation_id",
                    "realization",
                ],
            ),
            shape(
                &[
                    "scope",
                    "action",
                    "project_id",
                    "work_item_id",
                    "generation_id",
                    "draft",
                ],
                &[
                    "action",
                    "project_id",
                    "work_item_id",
                    "generation_id",
                    "draft",
                ],
            ),
            shape(
                &["scope", "action", "project_id", "work_item_id"],
                &["action", "project_id", "work_item_id"],
            ),
        ],
        "decision_explanation" => vec![
            shape(
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "realization",
                    "checks",
                ],
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "realization",
                    "checks",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "evidence_key",
                    "offset",
                    "expected_fingerprint",
                ],
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "evidence_key",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "assessment",
                ],
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "assessment",
                ],
            ),
            shape(
                &["action", "project_id", "decision_id", "language", "reason"],
                &["action", "project_id", "decision_id", "language", "reason"],
            ),
            shape(
                &["action", "project_id", "decision_id", "language"],
                &["action", "project_id", "decision_id", "language"],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "failure",
                ],
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "failure",
                ],
            ),
            shape(
                &["action", "project_id", "decision_id", "language"],
                &["action", "project_id", "decision_id", "language"],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "realization",
                ],
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "realization",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "draft",
                ],
                &[
                    "action",
                    "project_id",
                    "decision_id",
                    "generation_id",
                    "draft",
                ],
            ),
            shape(
                &["action", "project_id", "decision_id"],
                &["action", "project_id", "decision_id"],
            ),
        ],
        "engineering_choice_discovery" => vec![
            shape(
                &["action", "project_id", "baseline_analysis_snapshot_id"],
                &["action", "project_id", "baseline_analysis_snapshot_id"],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "goal_context_id",
                    "baseline_analysis_snapshot_id",
                    "source_operation",
                    "summary",
                    "choices",
                    "material_boundary_review",
                    "interaction_review",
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
            ),
        ],
        "materiality_review" => vec![
            shape(
                &[
                    "action",
                    "project_id",
                    "engineering_choice_discovery_candidate_id",
                ],
                &[
                    "action",
                    "project_id",
                    "engineering_choice_discovery_candidate_id",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "engineering_choice_discovery_candidate_id",
                    "rationale",
                    "behavioral_context_basis",
                    "learning_participation",
                    "judgments",
                ],
                &[
                    "action",
                    "project_id",
                    "engineering_choice_discovery_candidate_id",
                    "rationale",
                    "behavioral_context_basis",
                    "learning_participation",
                    "judgments",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "review_candidate_id",
                    "rationale",
                    "learning_participation",
                    "judgments",
                    "learning_value_revision_bases",
                ],
                &[
                    "action",
                    "project_id",
                    "review_candidate_id",
                    "rationale",
                    "learning_participation",
                    "judgments",
                ],
            ),
            shape(
                &[
                    "project_id",
                    "goal_context_id",
                    "baseline_analysis_snapshot_id",
                    "review_candidate_id",
                    "action",
                    "paths",
                    "components",
                    "work_contexts",
                    "met_revisit_triggers",
                    "coupled_artifact_review",
                ],
                &[
                    "action",
                    "project_id",
                    "goal_context_id",
                    "baseline_analysis_snapshot_id",
                    "review_candidate_id",
                    "coupled_artifact_review",
                ],
            ),
        ],
        "learning_deliberation" => vec![
            shape(
                &[
                    "action",
                    "project_id",
                    "review_candidate_id",
                    "dimension_id",
                    "source_operation",
                    "problem",
                    "established_facts",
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
            shape(
                &["action", "project_id", "deliberation_candidate_id"],
                &["action", "project_id", "deliberation_candidate_id"],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                    "user_rationale",
                    "response_origin",
                    "selections",
                ],
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                    "selections",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                    "user_rationale",
                    "response_origin",
                ],
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                    "user_rationale",
                    "response_origin",
                ],
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                    "user_rationale",
                    "response_origin",
                    "evidence_state",
                ],
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                    "evidence_state",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "feedback",
                    "recommendation_selections",
                    "recommendation_rationale",
                ],
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "feedback",
                    "recommendation_selections",
                    "recommendation_rationale",
                ],
            ),
            shape(
                &["action", "project_id", "deliberation_candidate_id"],
                &["action", "project_id", "deliberation_candidate_id"],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                    "rationale",
                ],
                &[
                    "action",
                    "project_id",
                    "deliberation_candidate_id",
                    "user_turn",
                    "rationale",
                ],
            ),
        ],
        "background_semantic_operation" => vec![
            shape(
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
            shape(
                &[
                    "action",
                    "confirmation_request_id",
                    "request_revision",
                    "effect_fingerprint",
                ],
                &[
                    "action",
                    "confirmation_request_id",
                    "request_revision",
                    "effect_fingerprint",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "operation_id",
                    "provider_request_id",
                ],
                &[
                    "action",
                    "project_id",
                    "operation_id",
                    "provider_request_id",
                ],
            ),
        ],
        "inquiry_frontier" => vec![shape(&["project_id", "material_scope"], &["project_id"])],
        "decision_record" => vec![shape(
            &[
                "project_id",
                "question_id",
                "question_revision",
                "presentation_receipt_id",
                "alternative_key",
                "work_item_id",
                "work_scope",
                "user_turn",
                "user_rationale",
                "async_reply",
                "response_origin",
            ],
            &[
                "project_id",
                "question_id",
                "question_revision",
                "presentation_receipt_id",
                "alternative_key",
                "work_scope",
                "user_turn",
            ],
        )],
        "context_record" => vec![
            shape(
                &["project_id", "role", "work_transition", "goal_context_id"],
                &["project_id", "role", "work_transition", "goal_context_id"],
            ),
            shape(
                &[
                    "project_id",
                    "user_turn",
                    "role",
                    "statement",
                    "work_transition",
                ],
                &["project_id", "user_turn", "role", "statement"],
            ),
            shape(
                &["project_id", "user_turn", "role", "statement"],
                &["project_id", "user_turn", "role", "statement"],
            ),
        ],
        "checkpoint_record" => vec![shape(
            &[
                "project_id",
                "goal_context_id",
                "baseline_analysis_snapshot_id",
                "kind",
                "work_state",
                "state_change",
                "applied_decision_ids",
                "decision_components",
                "work_contexts",
                "met_revisit_triggers",
                "verification_basis",
                "verification",
                "next_step",
                "known_limits",
                "non_goals",
                "handoff_to",
            ],
            &[
                "project_id",
                "goal_context_id",
                "baseline_analysis_snapshot_id",
                "kind",
                "work_state",
                "applied_decision_ids",
                "verification_basis",
                "verification",
                "next_step",
            ],
        )],
        "canonical_mutate" => vec![
            shape(
                &[
                    "action",
                    "project_id",
                    "user_turn",
                    "record_id",
                    "expected_revision",
                    "corrected_text",
                ],
                &[
                    "action",
                    "project_id",
                    "user_turn",
                    "record_id",
                    "expected_revision",
                    "corrected_text",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "user_turn",
                    "record_id",
                    "expected_revision",
                    "corrected_text",
                ],
                &[
                    "action",
                    "project_id",
                    "user_turn",
                    "record_id",
                    "expected_revision",
                    "corrected_text",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "user_turn",
                    "record_id",
                    "alternative_key",
                    "rationale",
                ],
                &[
                    "action",
                    "project_id",
                    "user_turn",
                    "record_id",
                    "alternative_key",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "user_turn",
                    "record_id",
                    "record_kind",
                ],
                &[
                    "action",
                    "project_id",
                    "user_turn",
                    "record_id",
                    "record_kind",
                ],
            ),
        ],
        "candidate_inspect" => vec![
            shape(&["project_id", "candidate_id"], &["project_id"]),
            shape(
                &[
                    "project_id",
                    "candidate_id",
                    "revision",
                    "field",
                    "offset",
                    "expected_fingerprint",
                ],
                &["project_id", "candidate_id", "revision", "field"],
            ),
        ],
        "question_candidate" => expected_shapes("candidate_manage")
            .into_iter()
            .take(5)
            .collect(),
        "candidate_manage" => vec![
            shape(
                &[
                    "action",
                    "project_id",
                    "source_ids",
                    "source_operation",
                    "repository_snapshot",
                    "research_state",
                    "research_state_basis",
                    "retention_basis",
                    "bounded_summary",
                    "prompt",
                    "why_now",
                    "affected_scope",
                    "established_facts",
                    "assumptions",
                    "uncertainty",
                    "alternatives",
                    "recommendation_key",
                    "recommendation_rationale",
                    "trade_offs",
                    "known_limits",
                    "what_unlocks",
                    "materiality_rationale",
                    "duplicate_basis",
                    "presentation_order",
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
            ),
            shape(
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
                    "established_facts",
                    "assumptions",
                    "uncertainty",
                    "alternatives",
                    "recommendation_key",
                    "recommendation_rationale",
                    "trade_offs",
                    "known_limits",
                    "what_unlocks",
                    "duplicate_basis",
                    "presentation_order",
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
            shape(
                &[
                    "action",
                    "project_id",
                    "candidate_id",
                    "capability",
                    "coverage",
                    "freshness",
                    "source_ids",
                    "evidence_assessment",
                    "limits",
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
            shape(
                &["action", "project_id", "candidate_id"],
                &["action", "project_id", "candidate_id"],
            ),
            shape(
                &["action", "project_id", "candidate_id"],
                &["action", "project_id", "candidate_id"],
            ),
            shape(
                &["action", "project_id", "candidate_id", "reason"],
                &["action", "project_id", "candidate_id", "reason"],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "question_id",
                    "question_revision",
                    "replacement_decision_id",
                    "reason",
                ],
                &[
                    "action",
                    "project_id",
                    "question_id",
                    "question_revision",
                    "replacement_decision_id",
                    "reason",
                ],
            ),
            shape(
                &["action", "project_id", "candidate_id", "basis"],
                &["action", "project_id", "candidate_id", "basis"],
            ),
        ],
        "explanation_read" => vec![
            shape(
                &[
                    "action",
                    "project_id",
                    "subject_kind",
                    "subject_id",
                    "language",
                    "offset",
                    "expected_fingerprint",
                ],
                &[
                    "action",
                    "project_id",
                    "subject_kind",
                    "subject_id",
                    "language",
                    "offset",
                ],
            ),
            shape(
                &[
                    "action",
                    "project_id",
                    "subject_kind",
                    "subject_id",
                    "language",
                    "offset",
                    "publication_id",
                    "realization_fingerprint",
                    "unit_index",
                    "citation_index",
                ],
                &[
                    "action",
                    "project_id",
                    "subject_kind",
                    "subject_id",
                    "language",
                    "offset",
                    "publication_id",
                    "realization_fingerprint",
                    "unit_index",
                    "citation_index",
                ],
            ),
        ],
        "document_preview" => vec![shape(
            &[
                "project_id",
                "kind",
                "format",
                "language",
                "locale",
                "realization",
            ],
            &["project_id", "kind"],
        )],
        "guarded_interaction" => vec![
            shape(&["confirmation_request_id"], &["confirmation_request_id"]),
            shape(
                &[
                    "confirmation_request_id",
                    "request_revision",
                    "effect_fingerprint",
                    "decision",
                    "user_turn",
                ],
                &[
                    "confirmation_request_id",
                    "request_revision",
                    "effect_fingerprint",
                    "decision",
                    "user_turn",
                ],
            ),
        ],
        _ => panic!("unexpected public tool {name}"),
    }
}

fn cli_recall(adapter: &HostAdapter, project: &str) -> Value {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let exit = volicord_operations::run_cli(
        [
            "--runtime",
            adapter.operations().layout().root().to_str().unwrap(),
            "--json",
            "recall",
            "--project",
            project,
        ],
        &mut stdout,
        &mut stderr,
    );
    assert_eq!(exit.code(), 0, "{}", String::from_utf8_lossy(&stderr));
    serde_json::from_slice(&stdout).unwrap()
}

#[test]
fn recall_surfaces_preserve_risks_sources_coverage_and_degraded_omissions() {
    let (temporary, mut adapter, project) = setup();
    let project_id = parse_project(&project);
    let repository = temporary.path().join("repository");
    fs::write(repository.join("main.py"), "def before():\n    return 1\n").unwrap();
    let risk = adapter
        .operations()
        .record_current_host_user_context(
            project_id,
            "codex".into(),
            "recall-fixture".into(),
            "Raw private preamble. Cache loss can interrupt resumption.".into(),
            volicord_context::ContextItemRole::Risk,
            "Cache loss can interrupt resumption".into(),
        )
        .unwrap();
    adapter
        .operations()
        .record_current_host_user_context(
            project_id,
            "codex".into(),
            "recall-fixture".into(),
            "Assume the repository stays local".into(),
            volicord_context::ContextItemRole::Assumption,
            "the repository stays local".into(),
        )
        .unwrap();
    // More than the default section budget: verify exact omissions, not silent loss.
    for index in 0..10 {
        adapter
            .operations()
            .record_current_host_user_context(
                project_id,
                "codex".into(),
                "recall-fixture".into(),
                format!("Remember goal {index}"),
                volicord_context::ContextItemRole::Goal,
                format!("goal {index}"),
            )
            .unwrap();
    }
    let analysis = adapter
        .operations()
        .analyze(project_id, Vec::new())
        .unwrap()
        .value
        .unwrap();
    fs::write(repository.join("main.py"), "def after():\n    return 2\n").unwrap();
    let canonical = adapter.operations().canonical_basis(project_id).unwrap();
    let cli = cli_recall(&adapter, &project);
    let host = structured(&call(&mut adapter, "recall", json!({"project_id":project}))).clone();
    for output in [&cli, &host] {
        assert_eq!(output["goals"].as_array().unwrap().len(), 8);
        assert!(output["goals"]
            .as_array()
            .unwrap()
            .iter()
            .all(Value::is_string));
        let item = output["risks_assumptions_and_limits"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["role"] == "risk")
            .unwrap();
        assert_eq!(item["identity"], risk.context_item_id.to_string());
        assert_eq!(item["statement"], "Cache loss can interrupt resumption");
        assert_eq!(item["source_ids"], json!([risk.source_id.to_string()]));
        assert!(output["declared_assumptions"]
            .as_array()
            .unwrap()
            .contains(&json!("the repository stays local")));
        let snapshot = &output["snapshots"][0];
        assert_eq!(
            snapshot["analysis_snapshot"],
            analysis.analysis.identity.to_string()
        );
        assert_eq!(snapshot["freshness"]["state"], "stale");
        assert_ne!(
            snapshot["freshness"]["compared_repository_snapshot"],
            snapshot["repository_snapshot"]
        );
        assert!(snapshot["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|capability| capability["coverage"]["stale"]
                .as_array()
                .is_some_and(|areas| !areas.is_empty())));
        assert!(output["source_details"]
            .as_array()
            .unwrap()
            .iter()
            .all(|source| source["availability"].is_string() && source["freshness"].is_string()));
        assert!(output["omissions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|omission| omission["reason"] == "bound" && omission["kind"] == "context_goal"));
        assert!(output["omitted_count"].as_u64().unwrap() >= 2);
        assert!(!output.to_string().contains("Raw private preamble"));
    }
    fs::write(&analysis.stored_at, "{corrupt cache}").unwrap();
    let cli = cli_recall(&adapter, &project);
    let host = structured(&call(&mut adapter, "recall", json!({"project_id":project}))).clone();
    for output in [&cli, &host] {
        assert!(output["snapshots"].as_array().unwrap().is_empty());
        assert!(output["omissions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|omission| omission["reason"] == "failed_basis"
                && omission["expandable_basis"]
                    .as_str()
                    .unwrap()
                    .contains("doctor repair")));
        assert_eq!(output["goals"].as_array().unwrap().len(), 8);
    }
    assert_eq!(
        canonical,
        adapter.operations().canonical_basis(project_id).unwrap()
    );
    assert_eq!(
        fs::read_to_string(&analysis.stored_at).unwrap(),
        "{corrupt cache}"
    );
}

fn outside_interactions(
    source: volicord_context::SourceId,
) -> Vec<volicord_inquiry::InteractionReview> {
    volicord_inquiry::InteractionAxis::ALL.into_iter().map(|axis| volicord_inquiry::InteractionReview {
        axis,
        outcomes: vec![volicord_inquiry::InteractionOutcome {
            outcome_id: format!("fixture-{axis:?}"),
            scenario: format!("The isolated fixture does not change {axis:?}; its tested authority dimension is bounded separately"),
            credible_outcomes: vec![volicord_inquiry::InteractionResult { result_id: "unchanged".into(), description: "Existing fixture interaction behavior is preserved".into() }],
            affected_choice_ids: vec![],
            conclusion: volicord_inquiry::InteractionConclusion::NoIndependentFork {
                result_id: "unchanged".into(),
                basis: volicord_inquiry::NoIndependentForkBasis::OutsideAffectedScope,
                rationale: "The fixture Source bounds this test to its declared isolated choice; interactions are unchanged".into(),
            },
            source_basis: vec![source],
        }],
    }).collect()
}

fn outside_interactions_json(source: &str) -> Value {
    let mut value = serde_json::to_value(outside_interactions(parse_source_identity(source)))
        .expect("interaction JSON");
    for review in value.as_array_mut().expect("reviews") {
        review["outcomes"][0]["source_basis"] = json!([source]);
    }
    value
}

// Scale a history produced by the normal validated learning lifecycle. Direct
// fixture insertion changes only identities/history volume, not production writes.
fn assert_large_learning_recall(adapter: &mut HostAdapter, project: &str, learning_id: &str) {
    let project_id = parse_project(project);
    let before = structured(&call(adapter, "recall", json!({"project_id":project}))).clone();
    let basis = adapter.operations().candidate_basis(project_id).unwrap();
    let original = basis
        .candidates
        .iter()
        .find(|c| c.id.to_string() == learning_id)
        .unwrap();
    let understanding = structured(&call(
        adapter,
        "repository_understanding",
        json!({"project_id":project}),
    ))
    .clone();
    let reference = understanding["candidate_inspection"]["learning_references"]
        .as_array()
        .expect("Work inspection references")
        .iter()
        .find(|r| r["candidate_id"] == learning_id)
        .expect("Learning reference");
    let learning_work = original
        .content
        .as_ref()
        .unwrap()
        .learning_deliberation
        .as_ref()
        .unwrap()
        .goal_context_id;
    assert_eq!(reference["work_item_id"], learning_work.to_string());
    assert_eq!(reference["canonical_decision"], false);
    assert_eq!(reference["revision"], original.revision);
    assert_eq!(reference["inspect"]["tool"], "candidate_inspect");
    assert_eq!(reference["inspect"]["field"], "learning_deliberation");
    assert!(!reference.to_string().contains("agent_feedback"));
    let scoped = structured(&call(
        adapter,
        "recall",
        json!({"project_id":project,"learning_goal_context_id":learning_work.to_string()}),
    ))
    .clone();
    assert_eq!(
        scoped["learning_context_health"]["goal_context_id"],
        learning_work.to_string()
    );
    let entries = scoped["learning_context"]
        .as_array()
        .expect("scoped learning entries");
    assert!(entries
        .iter()
        .all(|entry| entry["goal_context_id"] == learning_work.to_string()));
    let entry = entries
        .iter()
        .find(|entry| entry["candidate_id"] == learning_id)
        .expect("exact Candidate");
    assert_eq!(entry["inspect"]["project_id"], project);
    assert_eq!(entry["inspect"]["revision"], original.revision);
    assert_eq!(entry["inspect"]["field"], "learning_deliberation");
    let absent = structured(&call(
        adapter,
        "recall",
        json!({"project_id":project,"learning_goal_context_id":"20202020202020202020202020202020"}),
    ))
    .clone();
    assert_eq!(absent["learning_context"], json!([]));
    let mut expired = basis.clone();
    expired
        .candidates
        .iter_mut()
        .find(|c| c.id == original.id)
        .unwrap()
        .retention
        .retained_until = Some(volicord_context::TimestampMicros::from_unix_micros(1));
    let resumed = volicord_projections::learning_resume_projection(
        &expired,
        volicord_context::TimestampMicros::from_unix_micros(2),
    );
    assert!(!resumed.items.iter().any(|c| c.candidate_id == original.id));
    assert!(resumed.withheld_count > 0);
    let connection = Connection::open(adapter.operations().layout().candidate_store()).unwrap();
    for index in 1..=80u8 {
        let mut candidate = original.clone();
        candidate.id = volicord_inquiry::CandidateId::from_bytes([index; 16]);
        let learning = candidate
            .content
            .as_mut()
            .unwrap()
            .learning_deliberation
            .as_mut()
            .unwrap();
        let mut round = learning.rounds[0].clone();
        round.agent_feedback = Some("The selected approach preserves the repository invariant and centralizes mutation checks. ".repeat(15));
        learning.rounds = vec![round; 16];
        learning.state = volicord_inquiry::LearningDeliberationState::Completed {
            round: 15,
            selected_alternatives: match &original
                .content
                .as_ref()
                .unwrap()
                .learning_deliberation
                .as_ref()
                .unwrap()
                .state
            {
                volicord_inquiry::LearningDeliberationState::Completed {
                    selected_alternatives,
                    ..
                } => selected_alternatives.clone(),
                _ => unreachable!(),
            },
        };
        let encoded = serde_json::to_string(&candidate).unwrap();
        assert!(
            encoded.len() < 131072,
            "fixture must fit maintained Candidate record bound"
        );
        connection.execute("INSERT INTO candidates(id,project_id,revision,record_json,created_at) VALUES(?1,?2,?3,?4,?5)", rusqlite::params![candidate.id.as_bytes().as_slice(), project_id.as_bytes().as_slice(), candidate.revision, encoded, candidate.created_at.as_unix_micros()]).unwrap();
    }
    drop(connection);
    let detailed = structured(&call(
        adapter,
        "candidate_inspect",
        json!({"project_id":project}),
    ))
    .clone();
    let old_learning = detailed["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| !c["learning_deliberation"].is_null())
        .take(64)
        .cloned()
        .collect::<Vec<_>>();
    let targeted = call(
        adapter,
        "candidate_inspect",
        json!({
            "project_id":project,"candidate_id":volicord_inquiry::CandidateId::from_bytes([80;16]).to_string()
        }),
    );
    assert_eq!(targeted["result"]["isError"], false);
    assert_eq!(
        structured(&targeted)["candidates"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        structured(&targeted)["candidates"][0]["identity"],
        volicord_inquiry::CandidateId::from_bytes([80; 16]).to_string()
    );
    assert!(structured(&targeted)["candidates"][0]["learning_deliberation"]["rounds"].is_array());
    let exact_candidate = volicord_inquiry::CandidateId::from_bytes([80; 16]);
    let mut args = json!({"project_id":project,"candidate_id":exact_candidate.to_string(),"revision":structured(&targeted)["candidates"][0]["revision"],"field":"learning_deliberation"});
    let mut retained = String::new();
    loop {
        let response = call(adapter, "candidate_inspect", args.clone());
        assert_eq!(response["result"]["isError"], false, "{response}");
        assert!(
            response["result"].to_string().len()
                <= volicord_operations::HOST_READ_RESULT_BYTE_BUDGET
        );
        let page = structured(&response);
        assert_eq!(page["metadata"]["retained_state"], "retained");
        retained.push_str(page["chunk"].as_str().unwrap());
        let Some(next) = page["next_offset"].as_u64() else {
            break;
        };
        args["offset"] = json!(next);
        args["expected_fingerprint"] = page["fingerprint"].clone();
    }
    let retained: Value = serde_json::from_str(&retained).unwrap();
    assert_eq!(retained["rounds"].as_array().unwrap().len(), 16);
    assert!(retained["rounds"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["agent_feedback"]
            .as_str()
            .unwrap()
            .ends_with("centralizes mutation checks. ")));

    let old_bytes = serde_json::to_vec(&old_learning).unwrap().len();
    assert!(
        old_bytes <= volicord_operations::HOST_READ_STRUCTURED_BYTE_BUDGET,
        "bounded Candidate inspection: {old_bytes}"
    );

    assert!(detailed.to_string().contains("serialized_byte_budget"));

    // Large polyglot coverage metadata, with actual snapshot identity and format.
    let directory = adapter
        .operations()
        .layout()
        .analysis_project_dir(project_id);
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let mut metadata = read_analysis_metadata(&path);
        for capability in metadata["capabilities"].as_array_mut().unwrap() {
            capability["coverage"]["included"] = json!((0..6000).map(|i| json!({"kind":"file","path":format!("packages/service-{i}/src/repository_metadata.py")})).collect::<Vec<_>>());
        }
        write_analysis_metadata(&path, &metadata);
    }
    let result = call(adapter, "recall", json!({"project_id":project}));
    let bytes = serde_json::to_vec(&result).unwrap();
    assert!(bytes.len() <= volicord_operations::HOST_READ_RESULT_BYTE_BUDGET);
    let roundtrip: Value = serde_json::from_slice(&bytes).unwrap();
    let recalled = structured(&roundtrip);
    assert!(
        roundtrip["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .len()
            < 128
    );
    let duplicated = json!({"result":{"content":[{"type":"text","text":recalled.to_string()}],"structuredContent":recalled,"isError":false}});
    assert!(
        bytes.len() < duplicated.to_string().len(),
        "complete data is encoded only once"
    );
    for key in [
        "goals",
        "goal_basis",
        "behaviorally_relevant_context",
        "decisions",
        "checkpoint",
        "open_questions",
    ] {
        assert_eq!(recalled[key], before[key], "large history lost {key}");
    }
    assert_eq!(
        recalled["workflow"]["blocks_ordinary_work"],
        before["workflow"]["blocks_ordinary_work"]
    );
    assert_eq!(
        recalled["workflow"]["required_next_action"],
        before["workflow"]["required_next_action"]
    );
    assert!(
        recalled["learning_context_health"]["omitted_count"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert!(recalled.to_string().contains("transport_omission"));
    assert!(!recalled["learning_context"].to_string().contains("rounds"));
    assert!(!recalled["learning_context"]
        .to_string()
        .contains("material_decomposition"));
    let repeated = call(adapter, "recall", json!({"project_id":project}));
    assert_eq!(structured(&repeated), recalled);
    let cli = cli_recall(adapter, project);
    assert_eq!(cli["snapshots"], recalled["snapshots"]);
    eprintln!(
        "Recall pre-change learning bytes={old_bytes}; bounded full MCP envelope bytes={}",
        bytes.len()
    );
}

#[test]
fn compact_materiality_large_state_builds_record_revise_inspect_without_probes() {
    let (temporary, mut adapter, project) = setup();
    fs::create_dir_all(temporary.path().join("repository/src")).unwrap();
    fs::write(
        temporary.path().join("repository/src/lib.rs"),
        "pub fn answer() -> u8 { 42 }\n",
    )
    .unwrap();
    let goal = structured(&call(
        &mut adapter,
        "context_record",
        json!({"project_id":project,
        "user_turn":"Preserve public results while organizing internal modules", "role":"goal","work_transition":"start_new",
        "statement":"Preserve public results while organizing internal modules"}),
    ))
    .clone();
    let analysis = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let seed_id = record_fixture_discovery(
        &adapter,
        &project,
        goal["context_item_id"].as_str().unwrap(),
        analysis["analysis_snapshot_id"].as_str().unwrap(),
        analysis["repository_source_id"].as_str().unwrap(),
        FixtureEngineeringChoice {
            id: "seed",
            affected_scope: "src/lib.rs",
            effect_category: EngineeringEffectCategory::ImplementationInternal,
        },
    );
    let basis = adapter
        .operations()
        .candidate_basis(parse_project(&project))
        .unwrap();
    let seed = basis
        .candidates
        .iter()
        .find(|record| record.id.to_string() == seed_id)
        .unwrap()
        .content
        .as_ref()
        .unwrap()
        .engineering_choice_discovery
        .as_ref()
        .unwrap();
    let choices = (0..32).map(|index| {
        let mut choice = seed.choices[0].clone();
        choice.choice_id = format!("internal-module-{index:02}");
        choice.summary = format!("Module {index}: preserve the existing public result while changing private organization");
        choice
    }).collect::<Vec<_>>();
    let source = parse_source_identity(analysis["repository_source_id"].as_str().unwrap());
    let discovery = adapter
        .operations()
        .record_engineering_choice_discovery(EngineeringChoiceDiscoveryDraft {
            project_id: parse_project(&project),
            goal_context_id: seed.goal_context_id,
            baseline_analysis_snapshot_id: seed.baseline_analysis_snapshot_id,
            session: "large-materiality".into(),
            source_operation: "bounded private organization review".into(),
            summary: "Review independent internal modules and their preserved outcomes".into(),
            material_boundary_review: complete_material_boundary_review(&choices, source),
            interaction_review: outside_interactions(source),
            choices,
        })
        .unwrap();
    // Only supported tools/list schema discovery. All mutation requests below go
    // directly to the adapter, bypassing call()'s test-only convenience defaults.
    let tools = adapter
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}))
        .unwrap();
    let schema = &tools["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "materiality_review")
        .unwrap()["inputSchema"];
    let record_schema = schema["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .find(|variant| variant["properties"]["action"]["enum"] == json!(["record"]))
        .unwrap();
    let old_duplicated_schema_shape = json!({"record_request":{"input_schema":record_schema},
        "judgment_contracts":record_schema["properties"]["judgments"]["items"]["oneOf"]});
    let old_bytes = old_duplicated_schema_shape.to_string().len();
    assert!(old_bytes > 300_000);
    let draft_args = json!({"action":"draft","project_id":project,
        "engineering_choice_discovery_candidate_id":discovery.discovery_candidate_id.to_string()});
    let mut largest = 0;
    for action in ["record", "revise"] {
        let response = call(&mut adapter, "materiality_review", draft_args.clone());
        let wire = serde_json::to_vec(&response).unwrap();
        largest = largest.max(wire.len());
        assert!(wire.len() < volicord_operations::HOST_READ_RESULT_BYTE_BUDGET);
        let draft = structured(&response);
        assert_eq!(draft["record_request"]["action"], action);
        assert_eq!(draft["judgment_templates"].as_array().unwrap().len(), 32);
        assert_eq!(
            draft["legal_judgment_variant_ids"]
                .as_array()
                .unwrap()
                .len(),
            14
        );
        assert_eq!(
            draft["learning_value_revision_bases"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        assert!(
            response["result"]["content"][0]["text"]
                .as_str()
                .unwrap()
                .len()
                < 128
        );
        let mut request = draft["record_request"]["skeleton"].clone();
        request["rationale"] = json!("Every module preserves the current public result; private organization stays within bounded discretion");
        request["learning_participation"] =
            draft_learning_participation(draft, "inactive", json!({}));
        if action == "record" {
            request["behavioral_context_basis"] = json!({"context_item_ids":[],"completeness_rationale":"No non-Goal behavioral Context exists in this fixture"});
        }
        request["judgments"] = json!(draft["judgment_templates"].as_array().unwrap().iter().map(|template| {
            let choice = template["discovery_owned"]["choice_id"].as_str().unwrap();
            draft_judgment(draft, choice, "agent_owned_implementation_choice", json!({
                "basis_summary":"Only private organization differs; public results remain fixed by the current Source",
                "ownership_source_ids":[analysis["repository_source_id"]],
                "learning_value":draft_learning_value(draft,"routine",json!({"rationale":"Routine private module organization carries no requested learning interruption"})),
            }))
        }).collect::<Vec<_>>());
        let result = adapter
            .handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"materiality_review","arguments":request}}))
            .unwrap();
        assert_eq!(result["result"]["isError"], false, "{result}");
    }
    let response = call(&mut adapter, "materiality_review", draft_args);
    let draft = structured(&response);
    assert_eq!(
        draft["pre_write_materiality_closure"]["current_authority_dimensions"]
            .as_array()
            .unwrap()
            .len(),
        32
    );
    assert_eq!(
        draft["pre_write_materiality_closure"]["artifact_categories"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
    let mut inspect = draft["pre_write_materiality_closure"]["inspect_request"]["skeleton"].clone();
    inspect["paths"] = json!(["src/lib.rs"]);
    inspect["components"] = json!([]);
    inspect["work_contexts"] = json!([]);
    inspect["coupled_artifact_review"] = json!({
        "assessments":draft["pre_write_materiality_closure"]["artifact_categories"].as_array().unwrap().iter().map(|category| json!({
            "category":category,"disposition":if category == "implementation" { json!({"state":"included","repository_paths":["src/lib.rs"]}) } else { json!({"state":"no_coupled_artifact"}) },
            "basis_summary":"Inspected this isolated fixture; its sole implementation artifact is src/lib.rs"
        })).collect::<Vec<_>>(),
        "materiality_closure":{"state":"no_new_material_outcome","rationale":"No current public result changes",
            "commitments":[{"commitment_id":"preserved-result","description":"Private module organization preserves the complete current outcome graph",
                "repository_paths":["src/lib.rs"],"temporal_effect":{"state":"no_temporal_change","outcome_id":"fixture-TemporalAndLifetime","result_id":"unchanged","rationale":"This fixture makes no temporal selection and preserves the current temporal results."},
                "outcome_binding":{"state":"private_equivalent","equivalence_rationale":"Every choice changes only private organization while preserving current public results"}}]}
    });
    let inspected = adapter
        .handle(json!({"jsonrpc":"2.0","id":3,"method":"tools/call",
        "params":{"name":"materiality_review","arguments":inspect}}))
        .unwrap();
    assert_eq!(inspected["result"]["isError"], false, "{inspected}");
    assert_eq!(
        structured(&inspected)["workflow"]["stage"],
        "ready_for_work"
    );
    let detail = call(
        &mut adapter,
        "candidate_inspect",
        draft["detailed_inspection"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(key, _)| key.as_str() != "tool")
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<serde_json::Map<_, _>>()
            .into(),
    );
    assert_eq!(detail["result"]["isError"], false, "{detail}");
    assert_eq!(
        structured(&detail)["candidates"].as_array().unwrap().len(),
        1
    );
    assert!(
        largest < old_bytes / 2,
        "draft must materially reduce the previous duplicated schemas"
    );
    eprintln!("Materiality previous duplicated schema bytes={old_bytes}; largest compact draft MCP envelope bytes={largest}");
}

fn discovery_authoring_fixture() -> (tempfile::TempDir, HostAdapter, String, Value, Value) {
    let (temporary, mut adapter, project) = setup();
    fs::write(temporary.path().join("repository/src.txt"),
        "Maintain the exact same externally observable result using either private inline or helper implementation. This fixture has no temporal, persistence, failure, multi-item, composition or reference-policy effect.\n").unwrap();
    let goal = structured(&call(&mut adapter,"context_record",json!({
        "project_id":project,"role":"goal","user_turn":"Maintain the private implementation with the same behavior",
        "statement":"Maintain the private implementation with the same behavior",
    }))).clone();
    let constraint = structured(&call(&mut adapter,"context_record",json!({
        "project_id":project,"role":"constraint","user_turn":"Keep observable behavior unchanged",
        "statement":"Keep observable behavior unchanged",
    }))).clone();
    let analyzed = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({"project_id":project}),
    ))
    .clone();
    let canonical_before = adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .unwrap();
    let candidate_before = adapter
        .operations()
        .candidate_basis(parse_project(&project))
        .unwrap();
    let response = call(
        &mut adapter,
        "engineering_choice_discovery",
        json!({
            "action":"draft","project_id":project,"baseline_analysis_snapshot_id":analyzed["analysis_snapshot_id"],
        }),
    );
    assert_eq!(response["result"]["isError"], false, "{response}");
    let draft = structured(&response).clone();
    assert_eq!(draft["goal_context_id"], goal["context_item_id"]);
    assert_eq!(
        draft["current_goal"]["current_host_sources"][0]["source_id"],
        goal["source_id"]
    );
    assert_eq!(
        draft["current_goal"]["current_host_sources"][0]["user_turn"],
        "Maintain the private implementation with the same behavior"
    );
    assert_eq!(
        draft["baseline_analysis_snapshot_id"],
        analyzed["analysis_snapshot_id"]
    );
    assert_eq!(
        draft["repository_source_id"],
        analyzed["repository_source_id"]
    );
    assert_eq!(
        draft["behavioral_context"][0]["context_item_id"],
        constraint["context_item_id"]
    );
    assert_eq!(
        draft["enum_inventories"]["effect_categories"]
            .as_array()
            .unwrap()
            .len(),
        11
    );
    assert_eq!(
        draft["enum_inventories"]["interaction_axes"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    assert_eq!(draft["canonical_mutation"], false);
    assert_eq!(draft["candidate_mutation"], false);
    assert_eq!(
        canonical_before,
        adapter
            .operations()
            .canonical_basis(parse_project(&project))
            .unwrap()
    );
    assert_eq!(
        candidate_before,
        adapter
            .operations()
            .candidate_basis(parse_project(&project))
            .unwrap()
    );
    assert!(response.to_string().len() <= volicord_operations::HOST_READ_RESULT_BYTE_BUDGET);
    let mut request = draft["record_request"].clone();
    request["summary"] = json!("Private implementation shape within settled behavior");
    let choice = &mut request["choices"][0];
    choice["summary"] = json!("Inline the implementation or extract a private helper");
    choice["affected_scope"] = json!(["src.txt"]);
    choice["technical_consequences"] =
        json!(["Private organization changes, observable behavior remains identical"]);
    choice["effect_categories"] = json!(["implementation_internal"]);
    choice["evidence_state"] = json!("sufficient");
    choice["relationship"] =
        draft["variant_templates"]["choice.relationship"][0]["skeleton"].clone();
    for (index, alternative) in choice["alternatives"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        alternative["summary"] = json!(if index == 0 {
            "Inline implementation"
        } else {
            "Private helper"
        });
        alternative["technical_consequences"] =
            json!(["Same observable result with different private structure"]);
        let mut closure = draft["variant_templates"]["choice.alternative.material_decomposition"]
            [0]["skeleton"]
            .clone();
        closure["rationale"] = json!(
            "The inspected fixture Source fixes all observable results; only private shape varies"
        );
        closure["residual_fork_closure"]["fixed_outcome"] =
            json!("Preserve the exact fixture result");
        closure["residual_fork_closure"]["credible_implementations"] =
            json!(["Inline private logic", "Extract a private helper"]);
        closure["residual_fork_closure"]["interaction_comparisons"] = json!([]);
        assert_eq!(
            closure["residual_fork_closure"]["source_basis"],
            json!([draft["repository_source_id"]])
        );
        alternative["material_decomposition"] = closure;
    }
    for boundary in request["material_boundary_review"].as_array_mut().unwrap() {
        boundary["reviewed_outcomes"] =
            json!(["The inspected fixture fixes all observable results within this category"]);
        if boundary["effect_category"] == "implementation_internal" {
            boundary["conclusion"] = draft["variant_templates"]
                ["material_boundary_review.conclusion"][0]["skeleton"]
                .clone();
            boundary["conclusion"]["choice_ids"] = json!(["choice-1"]);
        } else {
            boundary["conclusion"] = draft["variant_templates"]
                ["material_boundary_review.conclusion"][1]["skeleton"]
                .clone();
            boundary["conclusion"]["basis"] = json!("outside_affected_scope");
            boundary["conclusion"]["rationale"] =
                json!("The inspected fixture has no effect in this category");
        }
    }
    for interaction in request["interaction_review"].as_array_mut().unwrap() {
        let outcome = &mut interaction["outcomes"][0];
        outcome["scenario"] =
            json!("This private-only fixture does not alter this interaction axis");
        outcome["credible_outcomes"][0]["description"] =
            json!("The fixture result stays unchanged");
        outcome["affected_choice_ids"] = json!([]);
        outcome["conclusion"] = draft["variant_templates"]["interaction_review.outcome.conclusion"]
            [1]["skeleton"]
            .clone();
        outcome["conclusion"]["basis"] = json!("outside_affected_scope");
        outcome["conclusion"]["rationale"] =
            json!("Current fixture Source bounds this axis outside affected private structure");
        outcome["conclusion"]["result_id"] = outcome["credible_outcomes"][0]["result_id"].clone();
    }
    (temporary, adapter, project, draft, request)
}

#[test]
fn complete_no_fork_discovery_round_trips_without_placeholder_judgments() {
    let (temporary, mut adapter, project, draft, mut request) = discovery_authoring_fixture();
    request["choices"] = json!([]);
    for boundary in request["material_boundary_review"].as_array_mut().unwrap() {
        boundary["conclusion"] = json!({
            "state":"no_independent_fork", "basis":"settled_by_current_sources",
            "rationale":"The inspected fixture and bounded Goal preserve the same result; private test coverage introduces no material product fork.",
        });
    }
    for axis in request["interaction_review"].as_array_mut().unwrap() {
        axis["outcomes"][0]["conclusion"]["basis"] = json!("settled_by_current_sources");
    }
    let mut bare = request.clone();
    bare["material_boundary_review"] = json!([]);
    assert_eq!(
        call(&mut adapter, "engineering_choice_discovery", bare)["result"]["isError"],
        true
    );
    let recorded = call(&mut adapter, "engineering_choice_discovery", request);
    assert_eq!(recorded["result"]["isError"], false, "{recorded}");
    let materiality = structured(&call(&mut adapter, "materiality_review", json!({
        "action":"draft", "project_id":project,
        "engineering_choice_discovery_candidate_id":structured(&recorded)["discovery_candidate_id"],
    }))).clone();
    assert_eq!(
        materiality["record_request"]["skeleton"]["judgments"],
        json!([])
    );
    let mut review_request = draft_request(
        &materiality,
        "Inspected the complete Source-grounded no-fork review",
        json!({"state":"inactive"}),
        Vec::new(),
    );
    review_request["behavioral_context_basis"]["context_item_ids"] =
        json!([draft["behavioral_context"][0]["context_item_id"]]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let repository = temporary.path().join("repository");
        let file = repository.join("src.txt");
        let permissions = fs::metadata(&file).unwrap().permissions();
        fs::set_permissions(
            &file,
            fs::Permissions::from_mode(permissions.mode() ^ 0o100),
        )
        .unwrap();
        let late = call(&mut adapter, "materiality_review", review_request.clone());
        assert_eq!(late["result"]["isError"], true, "{late}");
        assert!(
            late.to_string()
                .contains("meaningful repository paths already changed: src.txt"),
            "{late}"
        );
        fs::set_permissions(&file, permissions).unwrap();

        let ignore = repository.join(".gitignore");
        symlink("src.txt", &ignore).unwrap();
        let unavailable = call(&mut adapter, "materiality_review", review_request.clone());
        assert_eq!(unavailable["result"]["isError"], true, "{unavailable}");
        assert!(
            unavailable
                .to_string()
                .contains("change attribution requires observed file contents"),
            "{unavailable}"
        );
        fs::remove_file(ignore).unwrap();
    }
    let reviewed = call(&mut adapter, "materiality_review", review_request);
    assert_eq!(reviewed["result"]["isError"], false, "{reviewed}");
    let canonical = adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .unwrap();
    assert!(canonical.active_questions.is_empty());
    assert!(canonical.active_decisions.is_empty());
}

#[test]
fn discovery_draft_round_trip_preserves_semantic_evidence_and_materiality_path() {
    let (_temporary, mut adapter, project, draft, request) = discovery_authoring_fixture();
    let contract_review = draft["public_contract_review"]
        .as_str()
        .expect("public contract review on the discovery draft");
    assert!(contract_review.contains("null/empty/default"));
    assert!(contract_review.contains("exact prior user choice"));
    let unfilled = call(
        &mut adapter,
        "engineering_choice_discovery",
        draft["record_request"].clone(),
    );
    assert_eq!(unfilled["result"]["isError"], true, "{unfilled}");
    let response = call(&mut adapter, "engineering_choice_discovery", request);
    assert_eq!(response["result"]["isError"], false, "{response}");
    let recorded = structured(&response).clone();
    let discovery_id = recorded["discovery_candidate_id"].clone();
    let materiality = structured(&call(&mut adapter,"materiality_review",json!({
        "action":"draft","project_id":project,"engineering_choice_discovery_candidate_id":discovery_id,
    }))).clone();
    assert_eq!(materiality["goal_context_id"], draft["goal_context_id"]);
    assert_eq!(
        materiality["baseline_analysis_snapshot_id"],
        draft["baseline_analysis_snapshot_id"]
    );
    for expected_action in ["record", "revise"] {
        let materiality = structured(&call(&mut adapter,"materiality_review",json!({
            "action":"draft","project_id":project,"engineering_choice_discovery_candidate_id":discovery_id,
        }))).clone();
        assert_eq!(materiality["record_request"]["action"], expected_action);
        let judgment = draft_judgment(
            &materiality,
            "choice-1",
            "agent_owned_implementation_choice",
            json!({
                "basis_summary":"Both alternatives preserve exact fixture behavior within private discretion",
                "authority_counterfactual":"The inspected fixture fixes observable behavior; only private organization varies",
                "learning_value":{"state":"routine","rationale":"No transferable material trade-off in this fixture"},
            }),
        );
        let mut review_request = draft_request(
            &materiality,
            "Inspected current fixture and behavioral Context",
            json!({"state":"inactive"}),
            vec![judgment],
        );
        if expected_action == "record" {
            review_request["behavioral_context_basis"]["context_item_ids"] =
                json!([draft["behavioral_context"][0]["context_item_id"]]);
        }
        let response = call(&mut adapter, "materiality_review", review_request);
        assert_eq!(response["result"]["isError"], false, "{response}");
    }
    assert!(adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .unwrap()
        .active_decisions
        .is_empty());
}

#[test]
fn pre_work_authoring_failures_report_exact_fields_and_supported_correction_paths() {
    let (_temporary, mut adapter, project, draft, valid) = discovery_authoring_fixture();
    let candidate_before = adapter
        .operations()
        .candidate_basis(parse_project(&project))
        .unwrap();
    let mut unknown_relationship = valid.clone();
    unknown_relationship["choices"][0]["relationship"] = json!({"state":"combined"});
    let mut missing_closure = valid.clone();
    missing_closure["choices"][0]["alternatives"][0]["material_decomposition"]
        ["residual_fork_closure"]
        .as_object_mut()
        .unwrap()
        .remove("credible_implementations");
    let mut unknown_effect = valid.clone();
    unknown_effect["choices"][0]["effect_categories"] = json!(["internal"]);
    let mut missing_interaction_basis = valid.clone();
    missing_interaction_basis["interaction_review"][0]["outcomes"][0]["conclusion"]
        .as_object_mut()
        .unwrap()
        .remove("basis");
    for (request,field,allowed) in [
        (unknown_relationship,"arguments.choices[0].relationship.state","independent"),
        (missing_closure,"arguments.choices[0].alternatives[0].material_decomposition.residual_fork_closure.credible_implementations","required"),
        (unknown_effect,"arguments.choices[0].effect_categories[0]","implementation_internal"),
        (missing_interaction_basis,"arguments.interaction_review[0].outcomes[0].conclusion.basis","required"),
    ] {
        let response = call(&mut adapter,"engineering_choice_discovery",request);
        assert_eq!(response["result"]["isError"],true,"{response}");
        let details = &structured(&response)["details"];
        assert_eq!(details["diagnostic"],"aggregate_schema_validation");
        let problems = details["problems"].to_string();
        assert!(problems.contains(field),"{details}");
        assert!(problems.contains(allowed),"{details}");
        assert_eq!(details["next_supported_action"]["tool"],"engineering_choice_discovery");
        assert_eq!(details["next_supported_action"]["action"],"draft");
        assert_eq!(details["bound_identities"]["goal_context_id"],draft["goal_context_id"]);
        assert_eq!(details["bound_identities"]["baseline_analysis_snapshot_id"],draft["baseline_analysis_snapshot_id"]);
    }
    let mut insufficient = valid.clone();
    insufficient["choices"][0]["alternatives"]
        .as_array_mut()
        .unwrap()
        .pop();
    let mut unrelated_source = valid.clone();
    unrelated_source["choices"][0]["alternatives"][0]["material_decomposition"]
        ["residual_fork_closure"]["source_basis"] =
        json!([draft["current_goal"]["current_host_sources"][0]["source_id"]]);
    let mut self_decomposition = valid.clone();
    self_decomposition["choices"][0]["alternatives"][0]["material_decomposition"] = json!({
        "state":"decomposed","choice_ids":["choice-1"],
    });
    for (request,field) in [
        (insufficient,"arguments.choices[0].alternatives"),
        (unrelated_source,"arguments.choices[0].alternatives[0].material_decomposition.residual_fork_closure.source_basis"),
        (self_decomposition,"arguments.choices[0].alternatives[0].material_decomposition.choice_ids"),
    ] {
        let response = call(&mut adapter,"engineering_choice_discovery",request);
        assert_eq!(response["result"]["isError"],true,"{response}");
        let details = &structured(&response)["details"];
        assert_eq!(details["diagnostic"],"authoring_semantic_validation","{details}");
        assert_eq!(details["field_path"],field,"{details}");
        assert_eq!(details["authoring_location"]["choice_id"],"choice-1");
        assert_eq!(details["next_supported_action"]["action"],"draft");
    }
    assert_eq!(
        candidate_before,
        adapter
            .operations()
            .candidate_basis(parse_project(&project))
            .unwrap()
    );
    let response = call(&mut adapter, "engineering_choice_discovery", valid);
    assert_eq!(response["result"]["isError"], false, "{response}");
    let recorded = structured(&response).clone();
    let materiality = structured(&call(&mut adapter,"materiality_review",json!({
        "action":"draft","project_id":project,"engineering_choice_discovery_candidate_id":recorded["discovery_candidate_id"],
    }))).clone();
    let judgment = draft_judgment(
        &materiality,
        "choice-1",
        "agent_owned_implementation_choice",
        json!({
            "basis_summary":"Only private fixture organization differs",
            "authority_counterfactual":"Source inspection fixes observable behavior and leaves private organization discretionary",
            "learning_value":{"state":"routine","rationale":"No material transferable learning fork"},
        }),
    );
    let mut review_request = draft_request(
        &materiality,
        "Source-grounded private fixture review",
        json!({"state":"inactive"}),
        vec![judgment],
    );
    review_request["behavioral_context_basis"]["context_item_ids"] =
        json!([draft["behavioral_context"][0]["context_item_id"]]);
    let candidate_before = adapter
        .operations()
        .candidate_basis(parse_project(&project))
        .unwrap();
    let mut unknown_disposition = review_request.clone();
    unknown_disposition["judgments"][0]["disposition"] = json!("implementation");
    let mut forbidden_authority = review_request.clone();
    forbidden_authority["judgments"][0]["contract_basis"] =
        json!(["not authority for private discretion"]);
    let contract = materiality["judgment_contracts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|contract| contract["variant_id"] == "agent_owned_implementation_choice")
        .unwrap();
    for field in [
        "bounded_implementation_discretion_rationale",
        "discretion_counterfactuals",
    ] {
        assert!(contract["required_fields"]
            .as_array()
            .unwrap()
            .contains(&json!(field)));
        assert!(contract["caller_must_semantically_provide"]
            .as_array()
            .unwrap()
            .contains(&json!(field)));
    }
    let mut missing_discretion = review_request.clone();
    missing_discretion["judgments"][0]
        .as_object_mut()
        .unwrap()
        .remove("bounded_implementation_discretion_rationale");
    let mut missing_counterfactuals = review_request.clone();
    missing_counterfactuals["judgments"][0]
        .as_object_mut()
        .unwrap()
        .remove("discretion_counterfactuals");
    let mut empty_counterfactuals = review_request.clone();
    empty_counterfactuals["judgments"][0]["discretion_counterfactuals"] = json!([]);
    for (request, field) in [
        (unknown_disposition, "arguments.judgments[0].disposition"),
        (forbidden_authority, "arguments.judgments[0].contract_basis"),
        (
            missing_discretion,
            "arguments.judgments[0].bounded_implementation_discretion_rationale",
        ),
        (
            missing_counterfactuals,
            "arguments.judgments[0].discretion_counterfactuals",
        ),
        (
            empty_counterfactuals,
            "arguments.judgments[0].discretion_counterfactuals",
        ),
    ] {
        let response = call(&mut adapter, "materiality_review", request);
        assert_eq!(response["result"]["isError"], true, "{response}");
        let details = &structured(&response)["details"];
        assert!(details["problems"].to_string().contains(field), "{details}");
        assert_eq!(
            details["next_supported_action"]["tool"],
            "materiality_review"
        );
        assert_eq!(details["next_supported_action"]["action"], "draft");
        assert_eq!(
            details["bound_identities"]["goal_context_id"],
            draft["goal_context_id"]
        );
        assert_eq!(
            details["bound_identities"]["baseline_analysis_snapshot_id"],
            draft["baseline_analysis_snapshot_id"]
        );
        assert_eq!(
            details["next_supported_action"]["engineering_choice_discovery_candidate_id"],
            recorded["discovery_candidate_id"]
        );
    }
    let mut unrelated_accounting_source = review_request.clone();
    unrelated_accounting_source["judgments"][0]["alternative_accounting"][0]["source_ids"] =
        json!([volicord_context::SourceId::from_bytes([255; 16]).to_string()]);
    let response = call(
        &mut adapter,
        "materiality_review",
        unrelated_accounting_source,
    );
    assert_eq!(response["result"]["isError"], true, "{response}");
    let details = &structured(&response)["details"];
    assert_eq!(
        details["diagnostic"], "authoring_semantic_validation",
        "{details}"
    );
    assert_eq!(
        details["field_path"],
        "arguments.judgments[0].alternative_accounting[0].source_ids"
    );
    assert_eq!(details["next_supported_action"]["action"], "draft");
    assert_eq!(
        candidate_before,
        adapter
            .operations()
            .candidate_basis(parse_project(&project))
            .unwrap()
    );
    let response = call(&mut adapter, "materiality_review", review_request);
    assert_eq!(response["result"]["isError"], false, "{response}");
}

#[test]
fn decision_selected_answers_persist_without_host_envelopes(
) -> Result<(), Box<dyn std::error::Error>> {
    use volicord_context::{Availability, PrincipalKind, SourceDraft, SourcePayload, Store};
    for asynchronous in [false, true] {
        let (_temporary, mut adapter, project) = setup();
        let project_id = parse_project(&project);
        let mut store = Store::open(adapter.operations().layout().canonical_store())?;
        let revision = store.get_project(project_id)?.revision;
        let source = store
            .record_source(
                OperationId::from_bytes([231; 16]),
                project_id,
                SourceDraft {
                    expected_project_revision: revision,
                    payload: SourcePayload::RepositorySnapshot {
                        revision: "selected-answer-test".into(),
                    },
                    actor: Principal {
                        kind: PrincipalKind::Repository,
                        identity: "selected-answer-test".into(),
                    },
                    observer: None,
                    availability: Availability::Available,
                },
            )?
            .value;
        drop(store);
        let submitted = structured(&call(
            &mut adapter,
            "candidate_manage",
            question_candidate_arguments(&project, &source.id.to_string(), 1, "Choose storage"),
        ))
        .clone();
        let promoted = structured(&call(&mut adapter, "candidate_manage", json!({
            "action":"promote_question", "project_id":project, "candidate_id":submitted["candidate_id"]
        }))).clone();
        let frontier = structured(&call(
            &mut adapter,
            "inquiry_frontier",
            json!({"project_id":project}),
        ))
        .clone();
        let mut args = json!({"project_id":project, "question_id":promoted["question_id"],
            "question_revision":frontier["questions"][0]["revision"],
            "presentation_receipt_id":frontier["questions"][0]["presentation_receipt_id"],
            "alternative_key":"local", "work_scope":"unresolved", "user_turn":"Choose local storage"});
        if asynchronous {
            args["async_reply"] = json!({"request_call_id":"request-actual", "question_index":0});
            args["response_origin"] = json!("delegated_test_operator");
            args["user_turn"] = json!("[delegated_test_operator]\r\nChoose local storage");
        }
        let before = adapter.operations().canonical_basis(project_id)?;
        for wrapper in [
            "<send_user_message_question_reply>[]</send_user_message_question_reply>",
            "<send_user_message_question_reply>{bad JSON}",
            "<unknown>Choose local storage</unknown>",
        ] {
            let mut bad = args.clone();
            bad["user_turn"] = json!(wrapper);
            assert_eq!(
                call(&mut adapter, "decision_record", bad)["result"]["isError"],
                true
            );
            assert_eq!(adapter.operations().canonical_basis(project_id)?, before);
        }
        for reference in [
            json!({"request_call_id":"", "question_index":0}),
            json!({"request_call_id":"actual", "question_index":true}),
            json!({"request_call_id":"actual", "question_index":-1}),
            json!({"request_call_id":"actual", "question_index":0, "answer":"invented"}),
        ] {
            let mut bad = args.clone();
            bad["async_reply"] = reference;
            assert_eq!(
                call(&mut adapter, "decision_record", bad)["result"]["isError"],
                true
            );
            assert_eq!(adapter.operations().canonical_basis(project_id)?, before);
        }
        let mut unsupported = args.clone();
        unsupported["response_origin"] = json!("authenticated_owner");
        assert_eq!(
            call(&mut adapter, "decision_record", unsupported)["result"]["isError"],
            true
        );
        assert_eq!(adapter.operations().canonical_basis(project_id)?, before);
        let mut rejected_arguments = args.clone();
        rejected_arguments["alternative_key"] = json!("not-a-displayed-alternative");
        let rejected_response = call(&mut adapter, "decision_record", rejected_arguments.clone());
        assert_eq!(rejected_response["result"]["isError"], false);
        let rejected_result = structured(&rejected_response);
        assert_eq!(rejected_result["all_succeeded"], false);
        let result = structured(&call(&mut adapter, "decision_record", args.clone())).clone();
        assert_eq!(result.get("response_origin"), args.get("response_origin"));
        assert_eq!(result["all_succeeded"], true, "{result}");
        assert_eq!(
            result["user_turn_content_provenance"],
            "caller_supplied_not_host_authenticated"
        );
        assert_eq!(result["async_reply"], args["async_reply"]);
        // Query persisted Product output, rather than only a helper return value.
        let db = Connection::open(adapter.operations().layout().canonical_store())?;
        let (answer, host, session): (String, String, String) = db.query_row(
            "SELECT locator, detail_one, detail_two FROM sources WHERE lower(hex(id)) = ?1",
            [result["user_response_source_id"]
                .as_str()
                .ok_or("response Source")?],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        assert_eq!(Some(answer.as_str()), args["user_turn"].as_str());
        assert_eq!(host, "codex");
        assert_eq!(session, adapter.host_session());
        assert_eq!(result["user_response_host_session"], session);
        let links: i64 = db.query_row("SELECT count(*) FROM decisions d
            JOIN question_response_sources r ON r.source_id=d.user_turn_source_id AND r.question_id=d.question_id
            JOIN question_decision_history_witnesses w ON w.response_source_id=r.source_id AND w.root_decision_id=d.id
            WHERE lower(hex(d.user_turn_source_id))=?1", [result["user_response_source_id"].as_str().ok_or("Source")?], |r| r.get(0))?;
        assert_eq!(links, 1);
        let canonical = adapter.operations().canonical_basis(project_id)?;
        let source = canonical
            .sources
            .iter()
            .find(|s| {
                s.source.id.to_string() == result["user_response_source_id"].as_str().unwrap()
            })
            .ok_or("recorded Source")?;
        assert_eq!(
            source.source.current_host_response_origin(),
            if asynchronous {
                volicord_context::CurrentHostResponseOrigin::DelegatedTestOperator
            } else {
                volicord_context::CurrentHostResponseOrigin::Unspecified
            }
        );
        let bundle = _temporary.path().join("selected-answer.bundle.json");
        adapter.operations().export_bundle(project_id, &bundle)?;
        let config = json!({"asynchronous":asynchronous, "arguments":args,
            "result":result, "frontier":frontier, "bundle":bundle,
            "rejected_arguments":rejected_arguments, "rejected_result":rejected_result});
        let input = _temporary.path().join("selected-answer-consumer.json");
        fs::write(&input, serde_json::to_vec(&config)?)?;
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../validation/dogfood/decision_transport_self_test.py");
        let output = Command::new("python3")
            .arg(script)
            .arg("--product")
            .arg(input)
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .output()?;
        assert!(
            output.status.success(),
            "Independent Product consumer failed: stdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(())
}

fn recovery_authoring_fixture() -> (tempfile::TempDir, HostAdapter, String, Value, Value, Value) {
    let (temporary, mut adapter, project, discovery_draft, request) = discovery_authoring_fixture();
    let recorded = call(&mut adapter, "engineering_choice_discovery", request);
    assert_eq!(recorded["result"]["isError"], false, "{recorded}");
    let materiality = structured(&call(&mut adapter, "materiality_review", json!({
        "action":"draft","project_id":project,
        "engineering_choice_discovery_candidate_id":structured(&recorded)["discovery_candidate_id"],
    }))).clone();
    let judgment = draft_judgment(
        &materiality,
        "choice-1",
        "agent_owned_implementation_choice",
        json!({
            "basis_summary":"Private organization within the inspected fixture contract",
            "learning_value":{"state":"routine","rationale":"Private organization requires no learning interruption"},
        }),
    );
    let mut request = draft_request(
        &materiality,
        "Current bounded review",
        json!({"state":"inactive"}),
        vec![judgment],
    );
    request["behavioral_context_basis"]["context_item_ids"] =
        json!([discovery_draft["behavioral_context"][0]["context_item_id"]]);
    (
        temporary,
        adapter,
        project,
        discovery_draft,
        materiality,
        request,
    )
}

fn execute_recovery(adapter: &mut HostAdapter, next: &Value) -> Value {
    let mut args = next.clone();
    let tool = args.as_object_mut().unwrap().remove("tool").unwrap();
    let response = call(adapter, tool.as_str().unwrap(), args);
    assert_eq!(response["result"]["isError"], false, "{response}");
    structured(&response).clone()
}

#[test]
fn workflow_recovery_is_callable_and_keeps_exact_retained_authority() {
    let (temporary, mut adapter, project, discovery, materiality, request) =
        recovery_authoring_fixture();
    let mut learning = request.clone();
    learning["learning_participation"] = json!({"state":"active",
        "user_turn_source_id":discovery["current_goal"]["current_host_sources"][0]["source_id"],
        "verbatim_statement":"An invented participation statement"});
    let mut delegation = request.clone();
    delegation["judgments"][0] = draft_judgment(
        &materiality,
        "choice-1",
        "delegated_implementation_choice_current_task",
        json!({
            "basis_summary":"Invalid claimed delegation", "delegation_statement":"An invented delegation statement",
            "delegated_scope":["src.txt"], "learning_value":{"state":"routine","rationale":"Routine"},
        }),
    );
    let mut alternatives = request.clone();
    alternatives["judgments"][0]["alternative_accounting"]
        .as_array_mut()
        .unwrap()
        .pop();
    let mut learning_authority = request.clone();
    learning_authority["judgments"][0]["learning_authority"]["independent_user_authority"] =
        json!(true);
    let candidates = adapter
        .operations()
        .candidate_basis(parse_project(&project))
        .unwrap();
    for (invalid, field) in [
        (
            learning,
            "arguments.learning_participation.verbatim_statement",
        ),
        (
            learning_authority,
            "arguments.judgments[0].learning_authority.independent_user_authority",
        ),
        (delegation, "arguments.judgments[0].delegation_statement"),
        (
            alternatives,
            "arguments.judgments[0].alternative_accounting",
        ),
    ] {
        let response = call(&mut adapter, "materiality_review", invalid);
        assert_eq!(response["result"]["isError"], true, "{response}");
        let details = &structured(&response)["details"];
        assert_eq!(details["field_path"], field, "{details}");
        assert_eq!(
            details["bound_identities"]["baseline_analysis_snapshot_id"],
            discovery["baseline_analysis_snapshot_id"]
        );
        let recovered = execute_recovery(&mut adapter, &details["next_supported_action"]);
        assert_eq!(recovered["record_request"]["action"], "record");
        assert_eq!(
            candidates,
            adapter
                .operations()
                .candidate_basis(parse_project(&project))
                .unwrap()
        );
    }
    fs::write(
        temporary.path().join("repository/src.txt"),
        "A premature meaningful mutation\n",
    )
    .unwrap();
    let late = call(&mut adapter, "materiality_review", request);
    assert_eq!(late["result"]["isError"], true, "{late}");
    let details = &structured(&late)["details"];
    assert_eq!(
        details["field_path"],
        "arguments.engineering_choice_discovery_candidate_id"
    );
    assert!(details["recovery_constraint"]
        .as_str()
        .unwrap()
        .contains("post-write snapshot"));
    execute_recovery(&mut adapter, &details["next_supported_action"]);
    assert_eq!(
        candidates,
        adapter
            .operations()
            .candidate_basis(parse_project(&project))
            .unwrap()
    );
    assert!(adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .unwrap()
        .active_decisions
        .is_empty());
}

#[test]
fn resume_draft_selects_newest_retained_review_instead_of_highest_revision() {
    let (temporary, mut adapter, project, _discovery, materiality, request) =
        recovery_authoring_fixture();
    let first = call(&mut adapter, "materiality_review", request.clone());
    assert_eq!(first["result"]["isError"], false, "{first}");
    let first_id = structured(&first)["review_candidate_id"].clone();
    let mut revise = request.clone();
    let object = revise.as_object_mut().unwrap();
    object.remove("engineering_choice_discovery_candidate_id");
    object.remove("behavioral_context_basis");
    revise["action"] = json!("revise");
    revise["review_candidate_id"] = first_id.clone();
    for _ in 0..2 {
        let response = call(&mut adapter, "materiality_review", revise.clone());
        assert_eq!(response["result"]["isError"], false, "{response}");
    }
    let second = call(&mut adapter, "materiality_review", request);
    assert_eq!(second["result"]["isError"], false, "{second}");
    let second_id = structured(&second)["review_candidate_id"].clone();
    assert_ne!(first_id, second_id);
    let mut restarted = HostAdapter::new(LocalOperations::new(
        RuntimeLayout::new(temporary.path().join("runtime")).unwrap(),
    ));
    let before = restarted
        .operations()
        .candidate_basis(parse_project(&project))
        .unwrap();
    let resumed = call(
        &mut restarted,
        "materiality_review",
        json!({"action":"draft","project_id":project,
        "engineering_choice_discovery_candidate_id":materiality["engineering_choice_discovery_candidate_id"]}),
    );
    assert_eq!(resumed["result"]["isError"], false, "{resumed}");
    let resumed = structured(&resumed);
    assert_eq!(resumed["record_request"]["action"], "revise");
    assert_eq!(resumed["current_review"]["candidate_id"], second_id);
    assert_eq!(resumed["current_review"]["revision"], 1);
    assert_eq!(
        resumed["baseline_analysis_snapshot_id"],
        materiality["baseline_analysis_snapshot_id"]
    );
    assert_eq!(
        before,
        restarted
            .operations()
            .candidate_basis(parse_project(&project))
            .unwrap()
    );
    revise["review_candidate_id"] = second_id.clone();
    revise["judgments"][0]["discretion_counterfactuals"]
        .as_array_mut()
        .unwrap()
        .pop();
    let rejected = call(&mut restarted, "materiality_review", revise);
    assert_eq!(rejected["result"]["isError"], true, "{rejected}");
    let details = &structured(&rejected)["details"];
    assert_eq!(
        details["field_path"],
        "arguments.judgments[0].discretion_counterfactuals"
    );
    assert_eq!(
        details["bound_identities"]["review_candidate_id"],
        second_id
    );
    assert_eq!(details["bound_identities"]["review_revision"], 1);
    let recovered = execute_recovery(&mut restarted, &details["next_supported_action"]);
    assert_eq!(
        recovered["record_request"]["prefilled_fields"]["review_candidate_id"],
        second_id
    );
    assert_eq!(
        before,
        restarted
            .operations()
            .candidate_basis(parse_project(&project))
            .unwrap()
    );
}

#[test]
fn candidate_order_rejection_recovers_exact_review_without_submission() {
    let (_temporary, mut adapter, project, _discovery, _materiality, request) =
        recovery_authoring_fixture();
    let review = call(&mut adapter, "materiality_review", request);
    assert_eq!(review["result"]["isError"], false, "{review}");
    let before = adapter
        .operations()
        .candidate_basis(parse_project(&project))
        .unwrap();
    let invalid = call(
        &mut adapter,
        "candidate_manage",
        json!({
            "action":"submit_question_from_materiality","project_id":project,
            "review_candidate_id":structured(&review)["review_candidate_id"],"dimension_id":"choice-1",
            "research_state":"ready_to_ask","research_state_basis":"Inspected fixture",
            "retention_basis":"Bounded work","bounded_summary":"Fixture","prompt":"Which approach?",
            "why_now":"Before work","alternatives":[{"key":"first","label":"First","consequence":"Private shape"}],
            "recommendation_key":"first","recommendation_rationale":"Fixture preference",
            "duplicate_basis":"Inspected current Questions","presentation_order":0,
        }),
    );
    assert_eq!(invalid["result"]["isError"], true, "{invalid}");
    let details = &structured(&invalid)["details"];
    assert!(details["problems"]
        .to_string()
        .contains("arguments.presentation_order"));
    assert_eq!(
        details["next_supported_action"]["candidate_id"],
        structured(&review)["review_candidate_id"]
    );
    execute_recovery(&mut adapter, &details["next_supported_action"]);
    assert_eq!(
        before,
        adapter
            .operations()
            .candidate_basis(parse_project(&project))
            .unwrap()
    );
    assert!(adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .unwrap()
        .active_decisions
        .is_empty());
}

#[test]
fn checkpoint_missing_work_review_identifies_the_current_basis() {
    let (_temporary, mut adapter, project, _, _, review_request) = recovery_authoring_fixture();
    let earlier = call(&mut adapter, "materiality_review", review_request);
    assert_eq!(earlier["result"]["isError"], false, "{earlier}");
    let turn = "Review the restored checkout and report the remaining work.";
    let goal = structured(&call(&mut adapter, "context_record", json!({
        "project_id":project,"user_turn":turn,"role":"goal","work_transition":"start_new","statement":turn
    })))["context_item_id"].clone();
    let analysis = structured(&call(
        &mut adapter,
        "repository_analyze",
        json!({
            "project_id":project,"goal_context_id":goal
        }),
    ))["analysis_snapshot_id"]
        .clone();
    assert!(goal.is_string() && analysis.is_string());
    let before = adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .unwrap();
    let refused = call(
        &mut adapter,
        "checkpoint_record",
        json!({
            "project_id":project,"goal_context_id":goal,"baseline_analysis_snapshot_id":analysis,
            "kind":"pause","work_state":"paused","applied_decision_ids":[],
            "verification_basis":{"state":"ordinary_change"},"verification":[{"state":"not_run"}],"next_step":"Review this Work's authority"
        }),
    );
    assert_eq!(refused["result"]["isError"], true, "{refused}");
    let error = structured(&refused);
    assert!(
        error["error"]
            .as_str()
            .unwrap()
            .contains("a Materiality Review is required for this Goal and baseline"),
        "{error}"
    );
    assert_eq!(error["details"]["checkpoint_recorded"], false);
    assert_eq!(
        error["details"]["bound_identities"]["goal_context_id"],
        goal
    );
    assert_eq!(
        error["details"]["bound_identities"]["baseline_analysis_snapshot_id"],
        analysis
    );
    assert_eq!(
        error["details"]["workflow"]["required_next_action"]["tool"],
        "engineering_choice_discovery"
    );
    let after = adapter
        .operations()
        .canonical_basis(parse_project(&project))
        .unwrap();
    assert_eq!(after.checkpoint_history, before.checkpoint_history);
    assert_eq!(after.active_decisions, before.active_decisions);
}

#[test]
fn compatibility_recovery_names_exact_evidence_and_never_publishes_failed_checkpoint() {
    let (_temporary, mut adapter, project, discovery, materiality, request) =
        recovery_authoring_fixture();
    let review = call(&mut adapter, "materiality_review", request);
    assert_eq!(review["result"]["isError"], false, "{review}");
    let draft = structured(&call(&mut adapter, "materiality_review", json!({"action":"draft","project_id":project,
        "engineering_choice_discovery_candidate_id":materiality["engineering_choice_discovery_candidate_id"]}))).clone();
    let mut inspect = draft["pre_write_materiality_closure"]["inspect_request"]["skeleton"].clone();
    inspect["paths"] = json!(["src.txt"]);
    inspect["coupled_artifact_review"] = json!({
        "assessments":draft["pre_write_materiality_closure"]["artifact_categories"].as_array().unwrap().iter().map(|category| json!({
            "category":category,"disposition":if category == "implementation" { json!({"state":"included","repository_paths":["src.txt"]}) } else { json!({"state":"no_coupled_artifact"}) },
            "basis_summary":"The inspected fixture has one implementation file and no coupled artifacts"
        })).collect::<Vec<_>>(),
        "materiality_closure":{"state":"no_new_material_outcome","rationale":"Only private organization within the fixed fixture contract",
            "commitments":[{"commitment_id":"private-organization","description":"Preserve the entire current outcome graph",
                "repository_paths":["src.txt"],"temporal_effect":{"state":"no_temporal_change","outcome_id":"temporal_and_lifetime-outcome-1","result_id":"temporal_and_lifetime-result-1","rationale":"Private organization preserves the fixed temporal result"},
                "outcome_binding":{"state":"private_equivalent","equivalence_rationale":"Private organization preserves the entire graph"}}]}
    });
    let bound = call(&mut adapter, "materiality_review", inspect);
    assert_eq!(bound["result"]["isError"], false, "{bound}");
    let code = "from pathlib import Path; assert Path('src.txt').read_text().startswith('Maintain the exact same')";
    let observed = std::process::Command::new("python3")
        .args(["-c", code])
        .current_dir(_temporary.path().join("repository"))
        .output()
        .unwrap();
    assert!(observed.status.success());
    let invocation = format!("python3 -c \"{code}\"");
    let valid = json!({"project_id":project,"goal_context_id":discovery["goal_context_id"],
        "baseline_analysis_snapshot_id":discovery["baseline_analysis_snapshot_id"],
        "kind":"completion","work_state":"completed","applied_decision_ids":[],
        "verification_basis":{"state":"behavior_preserving","preservation_rationale":"The focused command exercises the preserved result",
            "surfaces":[{"surface_id":"fixture-result","inspected_paths":["src.txt"],"preserved_contract":"Same fixture result",
                "verification_indices":[0],"coverage_rationale":"Focused fixture command exercises its result"}]},
        "verification":[{"state":"passed","command_label":"fixture result test","command_invocation":invocation,
            "exit_code":observed.status.code(),"termination":"exited","outcome":"Fixture result passed"}],"next_step":"Inspect the completed result"});
    let before = adapter
        .operations()
        .candidate_basis(parse_project(&project))
        .unwrap();
    for (path, value) in [
        ("inspected_paths", json!(["missing.py"])),
        ("verification_indices", json!([1])),
        ("verification_indices", json!([0, 0])),
    ] {
        let mut request = valid.clone();
        request["verification_basis"]["surfaces"][0][path] = value;
        let response = call(&mut adapter, "checkpoint_record", request);
        assert_eq!(response["result"]["isError"], true, "{response}");
        let details = &structured(&response)["details"];
        assert!(details["field_path"]
            .as_str()
            .unwrap()
            .starts_with(&format!("arguments.verification_basis.surfaces[0].{path}[")));
        assert_eq!(details["checkpoint_recorded"], false);
        assert_eq!(details["completion_ready"], false);
        assert_eq!(
            details["bound_identities"]["baseline_analysis_snapshot_id"],
            discovery["baseline_analysis_snapshot_id"]
        );
        execute_recovery(&mut adapter, &details["next_supported_action"]);
        assert_eq!(
            before,
            adapter
                .operations()
                .candidate_basis(parse_project(&project))
                .unwrap()
        );
        assert!(adapter
            .operations()
            .canonical_basis(parse_project(&project))
            .unwrap()
            .latest_checkpoint
            .is_none());
    }
    let response = call(&mut adapter, "checkpoint_record", valid);
    assert_eq!(response["result"]["isError"], false, "{response}");
}

#[test]
fn completed_discovery_evidence_preserves_unresolved_user_authority() {
    for evidence_state in [
        EngineeringChoiceEvidenceState::ResearchRequired,
        EngineeringChoiceEvidenceState::PrototypeRequired,
        EngineeringChoiceEvidenceState::Sufficient,
    ] {
        let (_temporary, mut adapter, project) = setup();
        let turn = "Implement the bounded reporting feature.";
        let goal = structured(&call(
            &mut adapter,
            "context_record",
            json!({
                "project_id":project, "user_turn":turn, "statement":turn,
                "role":"goal", "work_transition":"start_new"
            }),
        ))
        .clone();
        let baseline = structured(&call(
            &mut adapter,
            "repository_analyze",
            json!({"project_id":project}),
        ))
        .clone();
        let discovery = record_fixture_discovery_with_evidence(
            &adapter,
            &project,
            goal["context_item_id"].as_str().unwrap(),
            baseline["analysis_snapshot_id"].as_str().unwrap(),
            baseline["repository_source_id"].as_str().unwrap(),
            FixtureEngineeringChoice {
                id: "report-policy",
                affected_scope: "report output",
                effect_category: EngineeringEffectCategory::UserVisibleBehaviorOrDefault,
            },
            evidence_state,
        );
        let judgment = json!({
            "choice_id":"report-policy", "disposition":"unresolved_user_owned_outcome",
            "basis_summary":"Investigation does not choose the public reporting policy.",
            "authority_counterfactual":"Both public outputs satisfy the Goal; no current specification, contract, Decision or delegation chooses between them.",
            "materially_varying_outcomes":["default report output"], "contains_user_owned_outcome":true,
            "user_owned_outcomes":["default report output"],
            "ownership_rationale":"The alternatives change the public default rather than private implementation.",
            "ownership_source_ids":[baseline["repository_source_id"]],
            "alternative_accounting":unresolved_alternative_accounting("report-policy", &["first","second"], &baseline["repository_source_id"]),
            "learning_authority":{"state":"inactive"},
            "learning_value":{"state":"routine","rationale":"Learning participation is inactive."}
        });
        let pending = structured(&call(&mut adapter, "materiality_review", json!({
            "action":"record", "project_id":project, "engineering_choice_discovery_candidate_id":discovery,
            "rationale":"The original bounded investigation remains necessary.",
            "learning_participation":{"state":"inactive"}, "judgments":[judgment]
        }))).clone();
        assert_eq!(
            pending["workflow"]["stage"],
            if evidence_state == EngineeringChoiceEvidenceState::Sufficient {
                "question_candidate"
            } else {
                "research_or_prototype"
            },
            "{pending}"
        );
        let mut completed = judgment.clone();
        completed["evidence_completion_basis"] = json!(["The bounded scratch comparison establishes both implementations; the public default remains a user choice."]);
        let revision = json!({
            "action":"revise", "project_id":project, "review_candidate_id":pending["review_candidate_id"],
            "rationale":"Investigation is complete without settling the remaining public policy.", "learning_participation":{"state":"inactive"}, "judgments":[completed]
        });
        for (field, invalid) in [
            ("evidence_completion_basis", json!([])),
            (
                "contract_basis",
                json!(["An investigation is not a policy contract."]),
            ),
            (
                "research_basis",
                json!(["This generic authority field is not legal for an unresolved outcome."]),
            ),
        ] {
            let mut rejected = revision.clone();
            rejected["judgments"][0][field] = invalid;
            let result = call(&mut adapter, "materiality_review", rejected);
            assert_eq!(result["result"]["isError"], true, "{result}");
        }
        let result = call(&mut adapter, "materiality_review", revision);
        if evidence_state == EngineeringChoiceEvidenceState::Sufficient {
            assert_eq!(result["result"]["isError"], true, "{result}");
            assert!(structured(&result)["error"]
                .as_str()
                .unwrap()
                .contains("evidence_completion_basis is only valid"));
            continue;
        }
        assert_eq!(result["result"]["isError"], false, "{result}");
        let resolved_evidence = structured(&result);
        assert_eq!(
            resolved_evidence["review_candidate_id"],
            pending["review_candidate_id"]
        );
        assert_eq!(
            resolved_evidence["workflow"]["stage"], "question_candidate",
            "{resolved_evidence}"
        );
        assert_eq!(
            resolved_evidence["workflow"]["required_next_action"]["action"],
            "submit_question_from_materiality"
        );
        assert_eq!(resolved_evidence["workflow"]["blocks_ordinary_work"], true);
        let candidates = adapter
            .operations()
            .candidate_basis(parse_project(&project))
            .unwrap();
        let review = candidates
            .candidates
            .iter()
            .find_map(|c| c.content.as_ref()?.materiality_review.as_ref())
            .unwrap();
        let dimension = &review.dimensions[0];
        assert!(!dimension.basis.research_basis.is_empty());
        assert!(dimension
            .basis
            .kinds
            .contains(&WorkAuthorityBasisKind::NoSettlingAuthority));
        assert!(dimension.basis.kinds.contains(&match evidence_state {
            EngineeringChoiceEvidenceState::ResearchRequired =>
                WorkAuthorityBasisKind::ResearchEvidence,
            EngineeringChoiceEvidenceState::PrototypeRequired =>
                WorkAuthorityBasisKind::PrototypeEvidence,
            _ => unreachable!(),
        }));
        assert!(dimension.basis.decision_basis.is_empty());
        let canonical = structured(&call(
            &mut adapter,
            "canonical_inspect",
            json!({"project_id":project}),
        ))
        .clone();
        assert!(!canonical["records"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["kind"] == "decision"));
    }
}
