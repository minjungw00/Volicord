//! Transport probes use labeled test interpretations; capability evidence is
//! independently generated through the active host and installed browser path.
#[path = "../../volicord-operations/tests/support/reading_fixture.rs"]
#[allow(dead_code)]
mod reading_fixture;
use serde_json::{json, Value};
use volicord_host::HostAdapter;
use volicord_operations::LocalOperations;
use volicord_projections::*;

#[test]
fn focused_repository_mcp_preserves_exact_article_scope_and_source_deletion(
) -> Result<(), Box<dyn std::error::Error>> {
    use volicord_operations::{
        RepositoryClaimRange, RepositoryExplanationDraft, RepositoryFileObservationRequest,
        RepositoryReaderUnit,
    };
    let f = reading_fixture::fixture()?;
    let analysis = f
        .operations
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    let path = "runtime/query_boundary.ts";
    let body = std::fs::read(f.repository.join(path))?;
    let observation = f
        .operations
        .observe_repository_file(RepositoryFileObservationRequest {
            project_id: f.project,
            analysis_snapshot_id: analysis,
            path: path.into(),
            byte_range: None,
            retain_seconds: 3600,
        })?;
    let text = observation["source_id"].as_str().ok_or("Source")?;
    let mut bytes = [0; 16];
    for (n, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[n * 2..n * 2 + 2], 16)?;
    }
    let source = volicord_context::SourceId::from_bytes(bytes);
    let plan = f.operations.prepare_explanation(
        f.project,
        ExplanationSubject::Repository(analysis),
        "en",
    )?;
    let realization = f.operations.compose_repository_explanation(f.project,analysis,RepositoryExplanationDraft {
        diagrams: Vec::new(),
        plan_fingerprint:plan.fingerprint.clone(),language:"en".into(),
        generator:ExplanationGenerator {host:"authored-transport-control".into(),session:"synthetic".into(),agent:None,model:None},
        paragraphs:vec![RepositoryReaderUnit {question:ExplanationQuestion::Observation,text:"This authored control reads the query boundary; it establishes no runtime execution or whole repository understanding.".into(),evidence_keys:vec!["repository_basis".into()],sources:vec![RepositoryClaimRange {source_id:source,start_byte:0,end_byte:body.len(),claim:None}]}],
    })?;
    f.operations.record_explanation(
        f.project,
        ExplanationSubject::Repository(analysis),
        "en",
        realization,
    )?;
    let before = f.operations.canonical_basis(f.project)?;
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let request = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"repository_understanding","arguments":{"project_id":f.project.to_string(),"requested_language":"en","reading_focus":"repository_explanation"}}});
    let response = host.handle(request.clone()).ok_or("response")?;
    assert_eq!(response["result"]["isError"], false, "{response}");
    let data = &response["result"]["structuredContent"];
    assert_eq!(data["project_id"], f.project.to_string());
    assert_eq!(data["read_only"], true);
    assert!(data.get("selected_work").is_none());
    let readback = &data["handoff_readback"];
    assert_eq!(readback["article_state"], "current");
    assert_eq!(readback["has_overview_introduction"], false);
    assert_eq!(readback["has_article_body"], true);
    assert_eq!(readback["reading_complete"], false);
    let recovery = data["authoring_handoff"]["cli_arguments"]
        .as_array()
        .ok_or("refinement route")?;
    assert_eq!(recovery.last(), Some(&json!("refinement")));
    let answers = &data["repository_explanation"];
    assert_eq!(answers["explanation_state"], "current");
    assert_eq!(answers["provenance"]["subject"]["kind"], "repository");
    assert_eq!(
        answers["provenance"]["subject"]["identity"],
        analysis.to_string()
    );
    assert_eq!(answers["provenance"]["fingerprint"], plan.fingerprint);
    assert_eq!(
        answers["prose"][0]["citations"][0]["source_id"],
        source.to_string()
    );
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    f.operations
        .delete_repository_source_observation(f.project, analysis, source)?;
    let response = host.handle(request).ok_or("response")?;
    let unavailable = &response["result"]["structuredContent"]["repository_explanation"];
    assert_ne!(unavailable["explanation_state"], "current");
    assert!(unavailable["provenance"].is_null());
    assert!(!unavailable["prose"]
        .to_string()
        .contains("authored control reads"));
    Ok(())
}

#[test]
fn mcp_consumers_preserve_question_answers_and_separate_original_evidence(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut input = reading_fixture::rich_scenario()?;
    let works = input["works"].as_array_mut().ok_or("works")?;
    let n = works
        .iter()
        .position(|w| w["key"] == "relay")
        .ok_or("relay")?;
    let last = works.remove(n);
    works.push(last);
    let f = reading_fixture::fixture_scenario(input)?;
    let work = f.goals["relay"];
    let subject = ExplanationSubject::Work(work);
    let plan = f.operations.prepare_explanation(f.project, subject, "ko")?;
    let response = ExplanationRealization {
        diagrams: Vec::new(),
        format_kind: EXPLANATION_KIND.into(),
        format_version: EXPLANATION_VERSION,
        plan_fingerprint: plan.fingerprint.clone(),
        language: "ko".into(),
        generator: ExplanationGenerator {
            host: "transport-test".into(),
            session: "synthetic".into(),
            agent: None,
            model: None,
        },
        paragraphs: [
            (ExplanationQuestion::Purpose, "goal"),
            (ExplanationQuestion::ReportedChange, "result"),
            (ExplanationQuestion::ExpectedEffect, "result"),
            (ExplanationQuestion::Verification, "verification"),
            (ExplanationQuestion::NextStep, "next_step"),
        ]
        .into_iter()
        .map(|(q, key)| ExplanationParagraph {
            citations: Vec::new(),
            question: q,
            text: format!("Transport-only Korean-requested paragraph {q:?}"),
            evidence_keys: vec![key.into()],
        })
        .collect(),
    };
    let retained = f
        .operations
        .record_explanation(f.project, subject, "ko", response)?;
    assert_eq!(retained.evidence.len(), plan.evidence.len());
    let provenance = ExplanationProvenance::from(&retained);
    let keys: std::collections::BTreeSet<_> =
        provenance.evidence.iter().map(|e| e.key.as_str()).collect();
    assert_eq!(
        keys,
        ["goal", "result", "verification", "next_step"]
            .into_iter()
            .collect()
    );
    assert_eq!(
        provenance.uncited_evidence_count,
        plan.evidence.len() - keys.len()
    );
    for reference in &provenance.evidence {
        let original = retained
            .evidence
            .iter()
            .find(|e| e.key == reference.key)
            .ok_or("retained reference")?;
        assert_eq!(reference, original);
    }
    let before = f.operations.canonical_basis(f.project)?;
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    for tool in ["recall", "repository_understanding"] {
        for locale in ["en", "ko"] {
            let result=host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,"arguments":{"project_id":f.project.to_string(),"requested_language":"ko","fixed_locale":locale}}})).ok_or("MCP response")?;
            assert_eq!(result["result"]["isError"], false, "{result}");
            let data: Value = result["result"]["structuredContent"].clone();
            let selected = &data["selected_work"];
            assert_eq!(selected["work_item_id"], work.to_string(), "{data}");
            if tool == "recall" {
                assert_eq!(selected["reading_profile"], "resume");
                assert!(selected.get("answers").is_none());
                let reference = &selected["reading_references"]["article"];
                assert_eq!(reference["plan_fingerprint"], plan.fingerprint);
                assert_eq!(
                    reference["inspect"]["arguments"]["subject_id"],
                    work.to_string()
                );
                assert_eq!(reference["inspect"]["arguments"]["language"], "ko");
                let page = host.handle(json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{
                    "name":reference["inspect"]["tool"],"arguments":reference["inspect"]["arguments"]
                }})).ok_or("referenced publication")?;
                assert_eq!(page["result"]["isError"], false, "{page}");
            } else {
                assert_eq!(
                    selected["answers"]["prose"][1]["text"],
                    "Transport-only Korean-requested paragraph ReportedChange"
                );
                assert_eq!(selected["answers"]["provenance"]["subject"]["kind"], "work");
                assert_eq!(
                    selected["answers"]["provenance"]["fingerprint"],
                    plan.fingerprint
                );
                assert!(selected["answers"].to_string().contains(if locale == "ko" {
                    "통과"
                } else {
                    "passed"
                }));
                // Retained canonical facts (including exact next-action quotations) survive.
                // Only generated prose must disappear; the whole DTO is not a prose surface.
                assert!(!selected["answers"]["prose"]
                    .to_string()
                    .contains("감사 참고"));
                let basis = selected["answers"]["provenance"]["evidence"]
                    .as_array()
                    .ok_or("answer basis")?
                    .iter()
                    .find(|e| e["key"] == "result")
                    .ok_or("exact result basis")?;
                assert_eq!(basis["identity"], f.checkpoints["relay-change"].to_string());
                assert_eq!(basis["revision"], 1);
                assert_eq!(basis["field"], "state_change");
            }
            if let Some(original) = selected["evidence"]["result"]["original_text"].as_str() {
                assert!(original.contains("감사 참고"));
            } else {
                assert_eq!(
                    selected["evidence"]["transport_omission"]["reason"],
                    "serialized_byte_budget"
                );
                assert!(
                    selected["evidence"]["transport_omission"]["omitted_field_count"]
                        .as_u64()
                        .ok_or("omission count")?
                        > 0
                );
            }
        }
    }
    // Deleting the retained answer must not restore the retired excerpt reader.
    f.operations.delete_explanations(f.project, subject)?;
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let result=host.handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"recall","arguments":{"project_id":f.project.to_string(),"requested_language":"ko","fixed_locale":"ko"}}})).ok_or("MCP response")?;
    let selected = &result["result"]["structuredContent"]["selected_work"];
    assert_eq!(
        selected["reading_references"]["article"]["explanation_state"],
        "deleted"
    );
    assert!(selected["reading_references"]["article"]["publication_id"].is_null());
    // Retained canonical facts (including exact next-action quotations) survive.
    // Only generated prose must disappear; the whole DTO is not a prose surface.
    assert!(selected.get("answers").is_none());
    assert!(!selected.to_string().contains("Transport-only"));
    assert!(
        selected["evidence"]["result"]["original_text"].is_string()
            || selected["evidence"]["transport_omission"]["omitted_field_count"]
                .as_u64()
                .is_some_and(|n| n > 0)
    );
    assert_eq!(f.operations.canonical_basis(f.project)?, before);
    Ok(())
}

#[test]
fn recorded_action_is_readable_without_generated_interpretation(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut input = reading_fixture::rich_scenario()?;
    let works = input["works"].as_array_mut().ok_or("works")?;
    let n = works
        .iter()
        .position(|w| w["key"] == "relay")
        .ok_or("relay")?;
    let last = works.remove(n);
    works.push(last);
    let f = reading_fixture::fixture_scenario(input)?;
    let expected = "Run a browser check with slow responses and confirm loading feedback.";
    let args = vec![
        "--runtime".into(),
        f.operations.layout().root().to_string_lossy().into_owned(),
        "--project".into(),
        f.project.to_string(),
        "--json".into(),
        "recall".into(),
    ];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    assert_eq!(
        volicord_operations::run_cli(args, &mut out, &mut err),
        volicord_operations::CliExit::SUCCESS
    );
    let cli: Value = serde_json::from_slice(&out)?;
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let response = host
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"recall","arguments":{"project_id":f.project.to_string()}}}))
        .ok_or("MCP")?;
    let mcp = &response["result"]["structuredContent"];
    // Assert both real product reads before testing either transport's verdict.
    assert_eq!(cli["next_step"], mcp["next_step"]);
    assert_eq!(cli["next_step"], expected);
    let before = f.operations.canonical_basis(f.project)?;
    let work = f.goals["relay"];
    let subject = ExplanationSubject::Work(work);
    let cp = before
        .checkpoint_history
        .iter()
        .find(|c| c.id == f.checkpoints["relay-change"])
        .ok_or("Checkpoint")?;
    let check = |state: &str,
                 action: &str,
                 checkpoint: String|
     -> Result<(), Box<dyn std::error::Error>> {
        for locale in ["en", "ko"] {
            let args = vec![
                "--runtime".into(),
                f.operations.layout().root().to_string_lossy().into_owned(),
                "--project".into(),
                f.project.to_string(),
                "--locale".into(),
                locale.into(),
                "--json".into(),
                "recall".into(),
                "--language".into(),
                "en".into(),
            ];
            let (mut out, mut err) = (Vec::new(), Vec::new());
            assert_eq!(
                volicord_operations::run_cli(args, &mut out, &mut err),
                volicord_operations::CliExit::SUCCESS
            );
            let cli: Value = serde_json::from_slice(&out)?;
            let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
            for tool in ["recall", "repository_understanding"] {
                let response = host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
                    "params":{"name":tool,"arguments":{"project_id":f.project.to_string(),"requested_language":"en","fixed_locale":locale}}})).ok_or("MCP")?;
                assert_eq!(response["result"]["isError"], false, "{response}");
                let data = &response["result"]["structuredContent"];
                let selected = &data["selected_work"];
                let fact = if tool == "recall" {
                    assert_eq!(
                        selected["reading_references"]["article"]["explanation_state"],
                        state
                    );
                    &selected["next_action"]
                } else {
                    let answers = &selected["answers"];
                    assert_eq!(answers["explanation_state"], state);
                    answers["facts"]
                        .as_array()
                        .ok_or("facts")?
                        .iter()
                        .find(|a| a["question"] == "RecordedNextStep")
                        .ok_or("recorded action")?
                };
                assert_eq!(fact["role"], "deterministic_facts");
                assert!(fact["text"]
                    .as_str()
                    .ok_or("action text")?
                    .ends_with(action));
                assert_eq!(fact["recorded_action"]["recorded_text"], action);
                assert_eq!(fact["recorded_action"]["work_item_id"], work.to_string());
                assert_eq!(fact["recorded_action"]["checkpoint_id"], checkpoint);
                assert_eq!(fact["recorded_action"]["revision"], 1);
                assert_eq!(fact["recorded_action"]["field"], "next_step");
                assert_eq!(
                    fact["evidence_keys"],
                    json!([format!("checkpoint:{checkpoint}@1:next_step")])
                );
                assert_eq!(
                    fact["recorded_action"]["source_ids"],
                    json!(cp
                        .source_basis
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>())
                );
                if tool == "recall" {
                    assert_eq!(data["next_step"], action);
                    assert_eq!(cli["next_step"], action);
                    assert_eq!(cli["selected_work"]["next_action"], *fact);
                }
            }
        }
        Ok(())
    };
    check("missing", expected, cp.id.to_string())?;
    let realize = |plan: &ExplanationPlan| ExplanationRealization {
        diagrams: Vec::new(),
        format_kind: EXPLANATION_KIND.into(),
        format_version: EXPLANATION_VERSION,
        plan_fingerprint: plan.fingerprint.clone(),
        language: "en".into(),
        generator: ExplanationGenerator {
            host: "unit-test-fake".into(),
            session: "synthetic".into(),
            agent: None,
            model: None,
        },
        paragraphs: [
            (ExplanationQuestion::Purpose, "goal"),
            (ExplanationQuestion::ReportedChange, "result"),
            (ExplanationQuestion::ExpectedEffect, "result"),
            (ExplanationQuestion::Verification, "verification"),
            (ExplanationQuestion::NextStep, "next_step"),
        ]
        .into_iter()
        .map(|(question, key)| ExplanationParagraph {
            citations: Vec::new(),
            question,
            text: if question == ExplanationQuestion::NextStep {
                "Check loading feedback in a slow-response browser session.".into()
            } else {
                format!("Synthetic {question:?}")
            },
            evidence_keys: vec![key.into()],
        })
        .collect(),
    };
    let plan = f.operations.prepare_explanation(f.project, subject, "en")?;
    f.operations
        .record_explanation(f.project, subject, "en", realize(&plan))?;
    check("current", expected, cp.id.to_string())?;
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    let goal = before
        .context_items
        .iter()
        .find(|g| g.id == work)
        .ok_or("Goal")?;
    f.operations.correct_context_item(
        f.project,
        work,
        volicord_context::ContextItemCorrectionDraft {
            expected_revision: goal.revision,
            corrected_statement: format!("{}.", goal.statement),
            user_authorization_source_id: goal.source_basis[0],
            kind: volicord_context::CorrectionKind::Expression,
        },
    )?;
    check("stale", expected, cp.id.to_string())?;
    assert!(f
        .operations
        .record_explanation(f.project, subject, "en", realize(&plan))
        .is_err());
    let fresh = f.operations.prepare_explanation(f.project, subject, "en")?;
    f.operations
        .record_explanation(f.project, subject, "en", realize(&fresh))?;
    check("current", expected, cp.id.to_string())?;
    // A new canonical direction invalidates the old interpretation and updates
    // the ordinary answer with the new Checkpoint's basis, even on restart.
    let mut store = volicord_context::Store::open(f.operations.layout().canonical_store())?;
    let next = store
        .record_checkpoint(
            volicord_context::OperationId::from_bytes([0xc9; 16]),
            f.project,
            volicord_context::CheckpointDraft {
                expected_project_revision: before.project.revision,
                work_item_id: Some(work),
                kind: cp.kind,
                goal: cp.goal.clone(),
                work_state: cp.work_state,
                state_change: None,
                source_basis: cp.source_basis.clone(),
                changed_source_basis: vec![],
                changed_paths: vec![],
                applied_decisions: cp.applied_decisions.clone(),
                verification: cp.verification.clone(),
                user_review: cp.user_review.clone(),
                user_acceptance: cp.user_acceptance.clone(),
                known_limits: vec![],
                non_goals: vec![],
                open_questions: vec![],
                next_step: "Inspect the pending indicator before changing request cancellation."
                    .into(),
                handoff_to: Some("next".into()),
            },
        )?
        .value;
    drop(store);
    check("stale", &next.next_step, next.id.to_string())?;
    f.operations.delete_explanations(f.project, subject)?;
    check("deleted", &next.next_step, next.id.to_string())?;
    let supporting_source = cp
        .source_basis
        .iter()
        .find(|id| **id != goal.source_basis[0])
        .ok_or("supporting Source")?;
    f.operations.forget_record(
        f.project,
        volicord_context::CanonicalRecordId::Source(*supporting_source),
        goal.source_basis[0],
    )?;
    let recalled = f.operations.recall(f.project)?;
    let answers = work_answers(
        recalled.selected_work.as_ref().ok_or("Work")?,
        "en",
        FixedLocale::English,
    );
    let action = answers.recorded_next_action().ok_or("action")?;
    assert_eq!(action.recorded_text, next.next_step);
    // Forgetting scrubs the dependency from canonical provenance. Do not revive
    // its identity/status or body from previously generated evidence.
    assert!(!action.source_ids.contains(&supporting_source.to_string()));
    assert!(!action
        .source_status
        .iter()
        .any(|s| s["source_id"] == supporting_source.to_string()));
    assert_eq!(answers.provenance, None);
    Ok(())
}

#[test]
fn naturalistic_consumer_checks_product_recalls_across_correction(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut input = reading_fixture::rich_scenario()?;
    let works = input["works"].as_array_mut().ok_or("works")?;
    let position = works
        .iter()
        .position(|w| w["key"] == "relay")
        .ok_or("relay")?;
    let last = works.remove(position);
    works.push(last);
    let f = reading_fixture::fixture_scenario(input)?;
    let work = f.goals["relay"];
    let subject = ExplanationSubject::Work(work);
    let basis = f.operations.canonical_basis(f.project)?;
    let goal = basis
        .context_items
        .iter()
        .find(|g| g.id == work)
        .ok_or("Goal")?;
    let cp = basis
        .checkpoint_history
        .iter()
        .find(|c| c.id == f.checkpoints["relay-change"])
        .ok_or("Checkpoint")?;
    let realize = |plan: &ExplanationPlan| ExplanationRealization {
        diagrams: Vec::new(),
        format_kind: EXPLANATION_KIND.into(),
        format_version: EXPLANATION_VERSION,
        plan_fingerprint: plan.fingerprint.clone(),
        language: "en".into(),
        generator: ExplanationGenerator {
            host: "structural-support".into(),
            session: "authored-fixture".into(),
            agent: None,
            model: None,
        },
        paragraphs: [
            ExplanationQuestion::Purpose,
            ExplanationQuestion::ReportedChange,
            ExplanationQuestion::ExpectedEffect,
            ExplanationQuestion::Verification,
            ExplanationQuestion::NextStep,
        ]
        .into_iter()
        .map(|question| ExplanationParagraph {
            citations: Vec::new(),
            question,
            text: format!("Structural support {question:?}"),
            evidence_keys: plan.evidence.iter().map(|e| e.key.clone()).collect(),
        })
        .collect(),
    };
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let call = |host: &mut HostAdapter,
                name: &str,
                arguments: Value|
     -> Result<Value, Box<dyn std::error::Error>> {
        let response = host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call", "params":{"name":name,"arguments":arguments}})).ok_or("MCP")?;
        assert_eq!(response["result"]["isError"], false, "{response}");
        Ok(response["result"].clone())
    };
    let plan = f.operations.prepare_explanation(f.project, subject, "en")?;
    f.operations
        .record_explanation(f.project, subject, "en", realize(&plan))?;
    let before = call(
        &mut host,
        "recall",
        json!({"project_id":f.project.to_string(),"requested_language":"en"}),
    )?;
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    assert_eq!(
        volicord_operations::run_cli(
            vec![
                "--runtime".into(),
                f.operations.layout().root().to_string_lossy().into_owned(),
                "--project".into(),
                f.project.to_string(),
                "--json".into(),
                "recall".into(),
                "--language".into(),
                "en".into()
            ],
            &mut stdout,
            &mut stderr
        ),
        volicord_operations::CliExit::SUCCESS
    );
    let cli: Value = serde_json::from_slice(&stdout)?;
    assert_eq!(
        cli["selected_work"],
        before["structuredContent"]["selected_work"]
    );
    assert_eq!(cli["reading_profile"], "resume");
    assert!(cli["selected_work"].get("answers").is_none());
    let before_full = call(
        &mut host,
        "repository_understanding",
        json!({"project_id":f.project.to_string(),"requested_language":"en"}),
    )?;
    let args = json!({"project_id":f.project.to_string(),"action":"correct_context","record_id":work.to_string(),
        "expected_revision":1,"corrected_text":format!("{}.",goal.statement),"user_turn":"Correct punctuation only."});
    let mutation = call(&mut host, "canonical_mutate", args.clone())?;
    assert_eq!(mutation["structuredContent"]["revision"], 2);
    let corrected = f.operations.canonical_basis(f.project)?;
    let new_goal = corrected
        .context_items
        .iter()
        .find(|g| g.id == work)
        .ok_or("corrected Goal")?;
    assert_eq!(new_goal.source_basis, goal.source_basis);
    assert!(corrected.sources.iter().any(
        |s| s.source.id.to_string() == mutation["structuredContent"]["user_response_source_id"]
    ));
    assert!(!goal
        .source_basis
        .iter()
        .any(|s| s.to_string() == mutation["structuredContent"]["user_response_source_id"]));
    let plan = f.operations.prepare_explanation(f.project, subject, "en")?;
    f.operations
        .record_explanation(f.project, subject, "en", realize(&plan))?;
    let after = call(
        &mut host,
        "recall",
        json!({"project_id":f.project.to_string(),"requested_language":"en"}),
    )?;
    let after_full = call(
        &mut host,
        "repository_understanding",
        json!({"project_id":f.project.to_string(),"requested_language":"en"}),
    )?;
    let bundle = f._temporary.path().join("final.bundle.json");
    f.operations.export_bundle(f.project, &bundle)?;
    let config = json!({"project":f.project.to_string(),"work":work.to_string(),"source":goal.source_basis[0].to_string(),
        "checkpoint":cp.id.to_string(),"next_step":cp.next_step,"before":before["structuredContent"],"before_cli":cli,
        "after":after["structuredContent"],"before_full":before_full["structuredContent"],"after_full":after_full["structuredContent"],"mutation_arguments":args,"mutation_result":mutation,"bundle":bundle});
    let config_path = f._temporary.path().join("consumer.json");
    std::fs::write(&config_path, serde_json::to_vec(&config)?)?;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("crates")?
        .parent()
        .ok_or("workspace root")?;
    let output = std::process::Command::new("python3")
        .arg("-B")
        .arg(root.join("validation/dogfood/answer_product_support.py"))
        .arg(config_path)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .output()?;
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[test]
fn metadata_heavy_explanations_remain_bounded_without_replacing_recorded_action(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut input = reading_fixture::explanation_size_scenario("metadata_heavy")?;
    let works = input["works"].as_array_mut().ok_or("works")?;
    let n = works
        .iter()
        .position(|w| w["key"] == "relay")
        .ok_or("relay")?;
    let last = works.remove(n);
    works.push(last);
    let f = reading_fixture::fixture_scenario(input)?;
    let work = f.goals["relay"];
    let subject = ExplanationSubject::Work(work);
    let plan = f.operations.prepare_explanation(f.project, subject, "ko")?;
    let response = ExplanationRealization {
        diagrams: Vec::new(),
        format_kind: EXPLANATION_KIND.into(),
        format_version: EXPLANATION_VERSION,
        plan_fingerprint: plan.fingerprint.clone(),
        language: "ko".into(),
        generator: ExplanationGenerator {
            host: "structural-host-control".into(),
            session: "disposable".into(),
            agent: None,
            model: None,
        },
        paragraphs: [
            (ExplanationQuestion::Purpose, "goal"),
            (ExplanationQuestion::ReportedChange, "result"),
            (ExplanationQuestion::ExpectedEffect, "result"),
            (ExplanationQuestion::Verification, "verification"),
            (ExplanationQuestion::NextStep, "next_step"),
        ]
        .into_iter()
        .map(|(question, key)| ExplanationParagraph {
            citations: Vec::new(),
            question,
            text: format!("구조 전송 검증: {question:?}"),
            evidence_keys: vec![key.into()],
        })
        .collect(),
    };
    let retained = f
        .operations
        .record_explanation(f.project, subject, "ko", response)?;
    assert!(serde_json::to_vec(&retained)?.len() > 16384);
    let expected = "Run a browser check with slow responses and confirm loading feedback.";
    let canonical = f.operations.canonical_basis(f.project)?;
    for retained in [true, false] {
        if !retained {
            f.operations.delete_explanations(f.project, subject)?;
        }
        let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
        for tool in ["recall", "repository_understanding"] {
            let response=host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,
                "arguments":{"project_id":f.project.to_string(),"requested_language":"ko","fixed_locale":"ko"}}})).ok_or("MCP")?;
            assert_eq!(response["result"]["isError"], false, "{response}");
            let data = &response["result"]["structuredContent"];
            if tool == "recall" {
                assert!(
                    serde_json::to_vec(&response)?.len()
                        <= volicord_operations::HOST_READ_RESULT_BYTE_BUDGET
                );
                assert!(
                    serde_json::to_vec(data)?.len()
                        <= volicord_operations::HOST_READ_STRUCTURED_BYTE_BUDGET
                );
                assert_eq!(data["next_step"], expected);
                assert!(data.to_string().contains("serialized_byte_budget"));
            } else if retained {
                // repository_understanding is a full local read, not the bounded
                // Recall wire contract; no fictitious shared byte ceiling.
                assert_eq!(
                    data["selected_work"]["answers"]["explanation_state"],
                    "current"
                );
                assert_eq!(
                    data["selected_work"]["answers"]["provenance"]["fingerprint"],
                    plan.fingerprint
                );
            }
            assert_eq!(data["selected_work"]["work_item_id"], work.to_string());
            assert!(data.to_string().contains("RecordedNextStep"));
        }
    }
    assert_eq!(canonical, f.operations.canonical_basis(f.project)?);
    Ok(())
}

#[test]
fn historical_adversity_keeps_lossless_cli_and_exact_bounded_mcp_audit(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut input: Value = serde_json::from_str(reading_fixture::SCENARIO)?;
    input["prior_checkpoint_count"] = json!(0);
    input["later_checkpoint_count"] = json!(0);
    input["unassociated_checkpoint"] = json!(false);
    input["works"][1]["checkpoints"] = json!([]);
    input["works"][0]["checkpoints"][0]["state_change"] = json!("Reported relay change");
    let f = reading_fixture::fixture_scenario(input)?;
    let before = f.operations.canonical_basis(f.project)?;
    for locale in ["en", "ko"] {
        let base = vec![
            "--runtime".into(),
            f.operations.layout().root().to_string_lossy().into_owned(),
            "--project".into(),
            f.project.to_string(),
            "--locale".into(),
            locale.into(),
        ];
        let mut args = base.clone();
        args.extend(["--json".into(), "status".into()]);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        assert_eq!(
            volicord_operations::run_cli(args, &mut out, &mut err),
            volicord_operations::CliExit::SUCCESS
        );
        assert!(err.is_empty());
        let cli: Value = serde_json::from_slice(&out)?;
        let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
        for tool in ["recall", "repository_understanding"] {
            let response = host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
                "params":{"name":tool,"arguments":{"project_id":f.project.to_string(),"fixed_locale":locale}}})).ok_or("MCP response")?;
            assert_eq!(response["result"]["isError"], false);
            let selected = &response["result"]["structuredContent"]["selected_work"];
            assert_eq!(selected["work_item_id"], f.goals["older"].to_string());
            if tool == "recall" {
                assert_eq!(selected["reading_profile"], "resume");
                assert_eq!(
                    selected["checkpoint_ids"],
                    cli["selected_work"]["checkpoint_ids"]
                );
                assert_eq!(
                    selected["verification_report"]["report_counts"],
                    cli["selected_work"]["verification_report"]["report_counts"]
                );
                assert_eq!(
                    selected["verification_report"]["report_counts"]["failed"],
                    1
                );
                assert!(selected.get("answers").is_none());
            } else {
                assert_eq!(selected["answers"], cli["selected_work"]["answers"]);
            }
            let facts = cli["selected_work"]["answers"]["facts"]
                .as_array()
                .ok_or("facts")?;
            assert_eq!(
                facts
                    .iter()
                    .filter(|a| a["question"] == "HistoricalAdversity")
                    .count(),
                1
            );
            assert!(!facts.iter().any(|a| a["question"] == "AdverseObservation"));
            let states = cli["selected_work"]["evidence"]["states"]
                .as_array()
                .ok_or("complete CLI audit")?;
            assert_eq!(states.len(), 3);
            if let Some(delivered) = selected["evidence"]["states"].as_array() {
                assert_eq!(delivered, states);
            } else if tool != "recall" {
                assert!(
                    selected.to_string().contains("transport_omission"),
                    "missing audit requires an explicit transport omission"
                );
            }
            // Full CLI audit stays lossless; bounded MCP must recover every
            // retained verification/review/acceptance field at its exact revision.
            for (state, cp) in states.iter().zip(&before.checkpoint_history) {
                for field in ["verification", "user_review", "user_acceptance"] {
                    let mut args = json!({"project_id":f.project.to_string(),"record_kind":"checkpoint","record_id":cp.id.to_string(),"revision":cp.revision,"field":field,"work_item_id":cp.work_item_id.map(|id|id.to_string()),"offset":0});
                    let mut recovered = String::new();
                    loop {
                        let response=host.handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"canonical_inspect","arguments":args}})).ok_or("MCP field response")?;
                        assert_eq!(response["result"]["isError"], false, "{response}");
                        let detail = &response["result"]["structuredContent"];
                        recovered.push_str(detail["chunk"].as_str().ok_or("exact field chunk")?);
                        let Some(next) = detail["next_offset"].as_u64() else {
                            break;
                        };
                        args["offset"] = json!(next);
                        args["expected_fingerprint"] = detail["fingerprint"].clone();
                    }
                    assert_eq!(
                        serde_json::from_str::<Value>(&recovered)?,
                        state[field],
                        "{tool}/{field}"
                    );
                }
            }
            // Preserve every event, exact timestamp, status array, outcome, revision and provenance.
            for (state, cp) in states.iter().zip(&before.checkpoint_history) {
                assert_eq!(state["checkpoint_id"], cp.id.to_string());
                assert_eq!(state["checkpoint_revision"], cp.revision);
                assert_eq!(
                    state["observed_at_unix_micros"],
                    cp.recorded_at.as_unix_micros()
                );
                assert_eq!(
                    state["work_source_basis"],
                    json!(cp
                        .source_basis
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>())
                );
                assert_eq!(
                    state["verification"]
                        .as_array()
                        .ok_or("verification array")?
                        .len(),
                    cp.verification.len()
                );
                for (v, fact) in state["verification"]
                    .as_array()
                    .ok_or("verification")?
                    .iter()
                    .zip(&cp.verification)
                {
                    assert_eq!(
                        v["source_id"],
                        json!(fact.source_id.map(|id| id.to_string()))
                    );
                    assert_eq!(v["outcome"], json!(fact.outcome));
                }
                assert_eq!(
                    state["user_review"]["source_id"],
                    json!(cp.user_review.source_id.map(|id| id.to_string()))
                );
                assert_eq!(
                    state["user_acceptance"]["source_id"],
                    json!(cp.user_acceptance.source_id.map(|id| id.to_string()))
                );
            }
            for (index, verification, review, acceptance) in [
                (0, "passed", "pending", "rejected"),
                (1, "failed", "reviewed", "pending"),
                (2, "not_run", "not_requested", "rejected"),
            ] {
                assert_eq!(states[index]["verification"][0]["state"], verification);
                assert_eq!(states[index]["user_review"]["state"], review);
                assert_eq!(states[index]["user_acceptance"]["state"], acceptance);
            }
        }
        for command in ["status", "recall"] {
            let mut args = base.clone();
            args.push(command.into());
            let (mut out, mut err) = (Vec::new(), Vec::new());
            assert_eq!(
                volicord_operations::run_cli(args, &mut out, &mut err),
                volicord_operations::CliExit::SUCCESS
            );
            let text = String::from_utf8(out)?;
            assert!(text.contains(if locale == "en" {
                "User acceptance: rejected"
            } else {
                "사용자 수락: 거부됨"
            }));
            assert!(text.contains(if locale == "en" {
                "Prior adverse history"
            } else {
                "과거 문제 이력"
            }));
            if command == "status" {
                for cp in &before.checkpoint_history {
                    assert!(
                        text.contains(&cp.recorded_at.as_unix_micros().to_string()),
                        "full status keeps every original event time readable"
                    );
                }
            } else {
                assert!(
                    text.contains("work verification"),
                    "resume links the full verification audit"
                );
            }
        }
    }
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    Ok(())
}

#[test]
fn mcp_work_consumers_recover_omitted_verification_through_operations_detail_reads(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut scenario: Value = serde_json::from_str(reading_fixture::SCENARIO)?;
    let exact = "한글🙂\"\\\n".repeat(700);
    scenario["prior_checkpoint_count"] = json!(0);
    scenario["later_checkpoint_count"] = json!(0);
    scenario["unassociated_checkpoint"] = json!(false);
    scenario["works"][0]["checkpoints"] = json!([scenario["works"][0]["checkpoints"][0].clone()]);
    scenario["works"][0]["checkpoints"][0]["state_change"] = json!(exact);
    scenario["works"][0]["checkpoints"][0]["outcome"] = json!(exact);
    let works = scenario["works"].as_array_mut().ok_or("works")?;
    let large = works.remove(0);
    works.push(large);
    let f = reading_fixture::fixture_scenario(scenario)?;
    let cp = f
        .operations
        .canonical_basis(f.project)?
        .checkpoint_history
        .into_iter()
        .find(|cp| cp.state_change.as_deref() == Some(exact.as_str()))
        .ok_or("checkpoint")?;
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let invoke = |host: &mut HostAdapter,
                  tool: &str,
                  args: Value|
     -> Result<Value, Box<dyn std::error::Error>> {
        let response=host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,"arguments":args}})).ok_or("response")?;
        assert_eq!(response["result"]["isError"], false, "{response}");
        let result = &response["result"];
        assert!(result.to_string().len() <= volicord_operations::HOST_READ_RESULT_BYTE_BUDGET);
        assert!(
            result["structuredContent"].to_string().len()
                <= volicord_operations::HOST_READ_STRUCTURED_BYTE_BUDGET
        );
        assert!(result["content"][0]["text"].as_str().ok_or("text")?.len() < 128);
        Ok(result["structuredContent"].clone())
    };
    let recall = invoke(
        &mut host,
        "recall",
        json!({"project_id":f.project.to_string()}),
    )?;
    assert!(recall.to_string().contains("serialized_byte_budget"));
    // A large original verification report must not be repeated across the
    // independently selected current state dimensions in the resume response.
    let evidence = &recall["selected_work"]["evidence"];
    for (dimension, field) in [
        ("latest_state", "work_state"),
        ("verification", "verification"),
        ("review", "user_review"),
        ("acceptance", "user_acceptance"),
    ] {
        let state = &evidence[dimension];
        assert!(state.get(field).is_some(), "{dimension}: {state}");
        assert_eq!(state["detail_inspection"]["field"], field);
        assert_eq!(state["detail_inspection"]["offset"], 0);
        for other in [
            "work_state",
            "verification",
            "user_review",
            "user_acceptance",
        ] {
            assert_eq!(state.get(other).is_some(), other == field);
        }
        let mut args = state["detail_inspection"].clone();
        args.as_object_mut().ok_or("locator")?.remove("tool");
        args["project_id"] = json!(f.project.to_string());
        let mut recovered = String::new();
        loop {
            let page = invoke(&mut host, "canonical_inspect", args.clone())?;
            recovered.push_str(page["chunk"].as_str().ok_or("state chunk")?);
            let Some(next) = page["next_offset"].as_u64() else {
                break;
            };
            args["offset"] = json!(next);
            args["expected_fingerprint"] = page["fingerprint"].clone();
        }
        let original: Value = serde_json::from_str(&recovered)?;
        if field == "verification" {
            assert_eq!(original[0]["outcome"], exact);
        } else {
            assert_eq!(original, state[field], "{dimension} exact original field");
        }
    }
    let report = &evidence["verification"]["verification"][0];
    assert_eq!(report["outcome_recorded"], true);
    assert!(report.get("outcome").is_none());
    assert!(report.get("detail_inspection").is_none());
    assert_eq!(report["verification_index"], 0);
    let locator = &evidence["verification"]["detail_inspection"];
    assert_eq!(locator["record_id"], cp.id.to_string());
    assert_eq!(locator["revision"], cp.revision);
    let mut offset = 0;
    let mut fingerprint = None;
    let mut found = false;
    loop {
        let mut args = json!({"project_id":f.project.to_string(),"offset":offset});
        if let Some(value) = &fingerprint {
            args["expected_fingerprint"] = json!(value);
        }
        let page = invoke(&mut host, "canonical_inspect", args)?;
        found |= page["records"]
            .as_array()
            .ok_or("records")?
            .iter()
            .any(|r| r["identity"] == cp.id.to_string());
        let Some(next) = page["next_offset"].as_u64() else {
            break;
        };
        offset = next;
        fingerprint = page["fingerprint"].as_str().map(str::to_owned);
    }
    assert!(found);
    let mut args = json!({"project_id":f.project.to_string(),"record_kind":"checkpoint","record_id":cp.id.to_string(),"revision":cp.revision,"field":"verification","work_item_id":cp.work_item_id.map(|id|id.to_string())});
    let mut recovered = String::new();
    loop {
        let page = invoke(&mut host, "canonical_inspect", args.clone())?;
        recovered.push_str(page["chunk"].as_str().ok_or("chunk")?);
        let Some(next) = page["next_offset"].as_u64() else {
            break;
        };
        args["offset"] = json!(next);
        args["expected_fingerprint"] = page["fingerprint"].clone();
    }
    let verification: Value = serde_json::from_str(&recovered)?;
    assert_eq!(verification[0]["outcome"], exact);
    assert_eq!(
        verification[0]["source_id"],
        json!(cp.verification[0].source_id.map(|id| id.to_string()))
    );
    Ok(())
}

#[test]
fn mcp_detail_readback_preserves_availability_privacy_and_original_omissions(
) -> Result<(), Box<dyn std::error::Error>> {
    use volicord_context::CanonicalRecordId;
    let f = reading_fixture::fixture()?;
    let before = f.operations.canonical_basis(f.project)?;
    let cp = before
        .checkpoint_history
        .iter()
        .find(|cp| cp.verification.iter().any(|v| v.source_id.is_some()))
        .ok_or("checkpoint")?;
    let source = cp.verification[0].source_id.ok_or("Source")?;
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let invoke = |host: &mut HostAdapter,
                  tool: &str,
                  args: Value|
     -> Result<Value, Box<dyn std::error::Error>> {
        let response=host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,"arguments":args}})).ok_or("response")?;
        assert!(
            response["result"].to_string().len()
                <= volicord_operations::HOST_READ_RESULT_BYTE_BUDGET
        );
        Ok(response["result"].clone())
    };
    let recall_args = json!({"project_id":f.project.to_string()});
    let original = invoke(&mut host, "recall", recall_args.clone())?["structuredContent"].clone();
    let args = json!({"project_id":f.project.to_string(),"record_kind":"checkpoint","record_id":cp.id.to_string(),"revision":cp.revision,"field":"verification"});
    let exact = invoke(&mut host, "canonical_inspect", args.clone())?;
    assert_eq!(exact["isError"], false);
    assert_eq!(
        exact["structuredContent"]["metadata"]["retained_state"],
        "retained"
    );
    let reread = invoke(&mut host, "recall", recall_args)?["structuredContent"].clone();
    assert_eq!(original["omitted_count"], reread["omitted_count"]);
    assert_eq!(original["omissions"], reread["omissions"]);
    assert_eq!(original, reread);
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    let user = before
        .sources
        .iter()
        .find(|s| {
            matches!(
                s.source.payload,
                volicord_context::SourcePayload::CurrentHostUserTurn { .. }
            )
        })
        .ok_or("user Source")?
        .source
        .id;
    let denied = invoke(
        &mut host,
        "canonical_inspect",
        json!({"project_id":f.project.to_string(),"record_kind":"source","record_id":user.to_string(),"revision":1,"field":"body"}),
    )?;
    assert_eq!(
        denied["structuredContent"]["reason"],
        "source_body_policy_withheld"
    );
    assert!(denied["structuredContent"].get("chunk").is_none());
    f.operations
        .forget_record(f.project, CanonicalRecordId::Source(source), user)?;
    let mut continuation = args.clone();
    continuation["expected_fingerprint"] = exact["structuredContent"]["fingerprint"].clone();
    let stale = invoke(&mut host, "canonical_inspect", continuation)?;
    assert_eq!(stale["isError"], true);
    assert!(stale["structuredContent"].get("chunk").is_none());
    let partial = invoke(&mut host, "canonical_inspect", args)?;
    assert_eq!(partial["isError"], false);
    assert_eq!(
        partial["structuredContent"]["metadata"]["retained_state"],
        "partially_retained"
    );
    assert_eq!(
        partial["structuredContent"]["metadata"]["forgotten_source_count"],
        1
    );
    assert_eq!(
        partial["structuredContent"]["metadata"]["source_status"][0]["state"],
        "forgotten"
    );
    Ok(())
}
