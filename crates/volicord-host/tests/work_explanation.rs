//! Authored structural controls exercise real Product production and storage.
//! They do not qualify live model generation or independently approve meaning.
use serde_json::{json, Value};
use std::{error::Error, fs};
use volicord_context::{ContextItemId, ContextItemRole, ProjectId, SourceId};
use volicord_host::HostAdapter;
use volicord_operations::{FileObservationRequest, LocalOperations, RuntimeLayout};
use volicord_projections::*;

#[test]
fn pinned_command_origin_preserves_observation_and_does_not_color_labels_or_mixed_logs(
) -> Result<(), Box<dyn Error>> {
    use std::{process::Command, time::Duration};
    use volicord_operations::{CodeOriginRequest, WorkCommandRequest};
    let mut f = Fixture::new()?;
    let repo = f.temp.path().join("repo");
    let python = "def value():\n    return 7\n";
    let javascript = "export function double(x) { return x * 2; }\n";
    fs::write(repo.join("math.js"), javascript)?;
    for args in [
        vec!["init", "-q"],
        vec!["add", "."],
        vec![
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-qm",
            "origin fixture",
        ],
    ] {
        assert!(Command::new("git")
            .current_dir(&repo)
            .args(args)
            .status()?
            .success());
    }
    let revision = String::from_utf8(
        Command::new("git")
            .current_dir(&repo)
            .args(["rev-parse", "HEAD"])
            .output()?
            .stdout,
    )?
    .trim()
    .to_owned();
    let analysis = f
        .host
        .operations()
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    let canonical = f.host.operations().canonical_basis(f.project)?;
    for (path, bytes, positive) in [
        ("main.py", python, true),
        ("math.js", javascript, true),
        (
            "main.py",
            "running check\ndef value():\n    return 7\nOK\n",
            false,
        ),
        ("main.py", "plain log\n", false),
    ] {
        let capture = f.host.operations().run_work_command(WorkCommandRequest {
            project_id: f.project,
            work_item_id: f.work,
            analysis_snapshot_id: analysis,
            command_label: "misleading.py".into(),
            program: "printf".into(),
            arguments: vec!["%s".into(), bytes.into()],
            timeout: Duration::from_secs(5),
            retain_seconds: 3600,
        })?;
        let before =
            f.host
                .operations()
                .read_explanation_source(f.project, f.work, capture.source_id)?;
        let canonical_before = f.host.operations().canonical_basis(f.project)?;
        let request = CodeOriginRequest {
            field: "stdout".into(),
            start_byte: 0,
            end_byte: bytes.len(),
            path: path.into(),
            revision: revision.clone(),
            origin_start_byte: 0,
            origin_end_byte: if path == "main.py" {
                python.len()
            } else {
                javascript.len()
            },
        };
        let bad_revision = CodeOriginRequest {
            revision: "0".repeat(40),
            ..request.clone()
        };
        assert!(f
            .host
            .operations()
            .verify_work_code_origin(f.project, f.work, capture.source_id, bad_revision)
            .is_err());
        let bad_range = CodeOriginRequest {
            origin_start_byte: 1,
            ..request.clone()
        };
        assert!(f
            .host
            .operations()
            .verify_work_code_origin(f.project, f.work, capture.source_id, bad_range)
            .is_err());
        let verified = f.host.operations().verify_work_code_origin(
            f.project,
            f.work,
            capture.source_id,
            request,
        );
        assert_eq!(verified.is_ok(), positive, "{verified:?}");
        assert_eq!(
            before,
            f.host
                .operations()
                .read_explanation_source(f.project, f.work, capture.source_id)?
        );
        assert_eq!(
            canonical_before,
            f.host.operations().canonical_basis(f.project)?
        );
        let generation = f.generate()?;
        f.read(&generation, capture.source_id)?;
        let mut args = f.args("compose");
        args["generation_id"] = generation["generation_id"].clone();
        args["draft"] = json!({"plan_fingerprint":generation["plan"]["fingerprint"],"language":"en",
            "generator":{"host":"fixture","session":"origin","agent":null,"model":null},
            "paragraphs":[
                {"question":"heading","text":"Inspect retained command output","evidence_keys":["goal"],"sources":[]},
                {"question":"synopsis","text":"A controlled fixture checks code origin without asserting an executed test outcome.","evidence_keys":["goal"],"sources":[]},
                {"question":"observation","text":"A retained command output was inspected.","evidence_keys":["goal"],"sources":[
                {"source_id":capture.source_id.to_string(),"field":"stdout","use_kind":"observed_execution","start_byte":0,"end_byte":bytes.len(),"claim":null}]}]});
        let composed = success(&mut f.host, args)?;
        let realization: ExplanationRealization =
            serde_json::from_value(composed["realization"].clone())?;
        let record = f.record_args(&generation, &realization)?;
        success(&mut f.host, record)?;
        let projection = f.host.operations().project_projection(f.project)?;
        let answers = work_answers(
            projection
                .work_history
                .iter()
                .find(|w| w.work_item_id == f.work)
                .ok_or("Work")?,
            "en",
            FixedLocale::English,
        );
        let excerpt = answers.source_excerpts.first().ok_or("excerpt")?;
        assert_eq!(excerpt.text, bytes);
        assert_eq!(excerpt.citation.field, "stdout");
        assert_eq!(excerpt.citation.start_line, 1);
        assert_eq!(excerpt.code_origin.is_some(), positive);
        if let Some(origin) = &excerpt.code_origin {
            assert_eq!(origin.path, path);
            assert_eq!(origin.revision, revision);
            assert_eq!(origin.start_line, 1);
        }
        let provenance = answers.provenance.ok_or("provenance")?;
        let selector = volicord_operations::ExplanationCitationSelection {
            publication_id: provenance.publication_id.ok_or("publication")?,
            realization_fingerprint: explanation_text_hash(&serde_json::to_string(&realization)?),
            unit_index: 2,
            citation_index: 0,
            offset: 0,
        };
        let page = f.host.operations().read_explanation_citation(
            f.project,
            ExplanationSubject::Work(f.work),
            "en",
            &selector,
        )?;
        assert_eq!(page["chunk"]["code_origin"].is_object(), positive);
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        let exit = volicord_operations::run_cli(
            [
                "--runtime",
                f.host
                    .operations()
                    .layout()
                    .root()
                    .to_str()
                    .ok_or("runtime")?,
                "--project",
                &f.project.to_string(),
                "status",
                "--language",
                "en",
            ],
            &mut stdout,
            &mut stderr,
        );
        assert_eq!(exit.code(), 0, "{}", String::from_utf8_lossy(&stderr));
        let human = String::from_utf8(stdout)?;
        assert_eq!(human.contains("Verified code origin:"), positive);
        assert!(human.contains("Command output lines"));
        f.host
            .operations()
            .delete_work_source_observation(f.project, f.work, capture.source_id)?;
        assert!(f
            .host
            .operations()
            .read_explanation_citation(f.project, ExplanationSubject::Work(f.work), "en", &selector)
            .is_err());
    }
    // Only the explicitly requested execution Sources were added. Origin
    // verification itself does not alter Work/Goal/Checkpoint canonical state.
    let after = f.host.operations().canonical_basis(f.project)?;
    assert_eq!(canonical.context_items, after.context_items);
    assert_eq!(canonical.checkpoint_history, after.checkpoint_history);
    Ok(())
}

fn call(host: &mut HostAdapter, args: Value) -> Value {
    host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"work_explanation","arguments":args}})).unwrap_or(Value::Null)
}
fn success(host: &mut HostAdapter, args: Value) -> Result<Value, Box<dyn Error>> {
    let response = call(host, args);
    if response["result"]["isError"] != false {
        return Err(response.to_string().into());
    }
    Ok(response["result"]["structuredContent"].clone())
}
struct Fixture {
    temp: tempfile::TempDir,
    host: HostAdapter,
    project: ProjectId,
    work: ContextItemId,
    source: SourceId,
}

#[test]
fn canonical_evidence_read_requires_the_exact_live_explanation_request(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::with_goal(&"정확한🙂 근거를 읽습니다. ".repeat(200))?;
    let before = f.host.operations().canonical_basis(f.project)?;
    let privacy = f.host.operations().privacy_status(f.project)?;
    let generation = f.generate()?;
    let mut args = f.args("read_evidence");
    args["generation_id"] = generation["generation_id"].clone();
    args["evidence_key"] = json!("goal");
    let first = success(&mut f.host, args.clone())?;
    assert_eq!(first["read_only"], true);
    assert!(!first.to_string().contains("PRIVATE_TURN_SENTINEL"));
    assert!(first["next_offset"].is_number());
    args["offset"] = first["next_offset"].clone();
    assert_eq!(call(&mut f.host, args.clone())["result"]["isError"], true);
    args["expected_fingerprint"] = first["fingerprint"].clone();
    let second = success(&mut f.host, args.clone())?;
    assert_eq!(second["evidence_key"], "goal");
    args["work_item_id"] = json!(ContextItemId::from_bytes([83; 16]).to_string());
    assert_eq!(call(&mut f.host, args.clone())["result"]["isError"], true);
    args["work_item_id"] = json!(f.work.to_string());
    args["generation_id"] = json!("unknown-request");
    assert_eq!(call(&mut f.host, args)["result"]["isError"], true);
    assert_eq!(before, f.host.operations().canonical_basis(f.project)?);
    assert_eq!(privacy, f.host.operations().privacy_status(f.project)?);
    f.host.operations().record_current_host_user_context(
        f.project,
        "fixture".into(),
        "changed-basis".into(),
        "Record Project purpose: Demonstrate exact evidence paging".into(),
        ContextItemRole::ProjectPurpose,
        "Demonstrate exact evidence paging".into(),
    )?;
    let mut stale = f.args("read_evidence");
    stale["generation_id"] = generation["generation_id"].clone();
    stale["evidence_key"] = json!("goal");
    assert_eq!(call(&mut f.host, stale)["result"]["isError"], true);
    let mut produce = f.args("produce");
    produce["language"] = json!("en");
    produce["reason"] = json!("boundary");
    let production = success(&mut f.host, produce.clone())?;
    let mut read = f.args("read_evidence");
    read["generation_id"] = production["generation_id"].clone();
    read["evidence_key"] = json!("goal");
    let privacy = f.host.operations().privacy_status(f.project)?;
    success(&mut f.host, read.clone())?;
    assert_eq!(privacy, f.host.operations().privacy_status(f.project)?);
    produce["reason"] = json!("refinement");
    success(&mut f.host, produce)?;
    assert_eq!(call(&mut f.host, read)["result"]["isError"], true);
    Ok(())
}
impl Fixture {
    fn new() -> Result<Self, Box<dyn Error>> {
        Self::with_goal("Explain value; investigate before recommending a change.")
    }
    fn with_goal(goal: &str) -> Result<Self, Box<dyn Error>> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().join("repo");
        fs::create_dir(&root)?;
        fs::write(root.join("main.py"), "def value():\n    return 7\n")?;
        // Inventory/source capability is independent of structural language support.
        fs::write(root.join("caller.custom"), "value()\n")?;
        fs::write(
            root.join("test.py"),
            "from main import value\nassert value() == 7\n",
        )?;
        let ops = LocalOperations::new(RuntimeLayout::new(temp.path().join("runtime"))?);
        let project = ops
            .initialize_project("explain actual value", Some(&root))?
            .project
            .id;
        let work = ops
            .record_current_host_user_context(
                project,
                "fixture".into(),
                "structural-control".into(),
                format!("{goal} Unrelated private turn content: PRIVATE_TURN_SENTINEL."),
                ContextItemRole::Goal,
                goal.into(),
            )?
            .context_item_id;
        let analysis = ops
            .analyze(project, vec![])?
            .value
            .ok_or("analysis")?
            .analysis
            .identity;
        let source = ops
            .observe_work_file(FileObservationRequest {
                byte_range: None,
                project_id: project,
                work_item_id: work,
                analysis_snapshot_id: analysis,
                path: "main.py".into(),
                before_source_id: None,
                retain_seconds: 3600,
            })?
            .source_id;
        Ok(Self {
            temp,
            host: HostAdapter::new(ops),
            project,
            work,
            source,
        })
    }
    fn args(&self, action: &str) -> Value {
        json!({"action":action,"project_id":self.project.to_string(),"work_item_id":self.work.to_string()})
    }
    fn generate(&mut self) -> Result<Value, Box<dyn Error>> {
        let mut args = self.args("generate");
        args["language"] = json!("en");
        success(&mut self.host, args)
    }
    fn read(&mut self, generation: &Value, source: SourceId) -> Result<Value, Box<dyn Error>> {
        let mut args = self.args("read_source");
        args["generation_id"] = generation["generation_id"].clone();
        args["source_id"] = json!(source.to_string());
        success(&mut self.host, args)
    }
    fn record_args(
        &self,
        generation: &Value,
        response: &ExplanationRealization,
    ) -> Result<Value, Box<dyn Error>> {
        let mut args = self.args("record");
        args["generation_id"] = generation["generation_id"].clone();
        args["realization"] = serde_json::to_value(response)?;
        Ok(args)
    }
}
fn response(generation: &Value, read: &Value) -> Result<ExplanationRealization, Box<dyn Error>> {
    let plan: ExplanationPlan = serde_json::from_value(generation["plan"].clone())?;
    let observation = &read["observation"];
    let text="The observed function returns the constant 7. No code change or execution result is established.";
    let evidence = observation["detail"]["body"].as_str().ok_or("body")?;
    let citation = ExplanationCitation {
        source_id: read["citation_basis"]["source_id"]
            .as_str()
            .ok_or("source")?
            .into(),
        source_revision: 1,
        observation_fingerprint: read["observation_fingerprint"]
            .as_str()
            .ok_or("fingerprint")?
            .into(),
        analysis_snapshot_id: observation["analysis_snapshot_id"]
            .as_str()
            .ok_or("analysis")?
            .into(),
        repository_snapshot_id: observation["repository_snapshot_id"]
            .as_str()
            .ok_or("repository")?
            .into(),
        repository_source_id: read["citation_basis"]["repository_source_id"]
            .as_str()
            .ok_or("repository Source")?
            .into(),
        locator: "main.py".into(),
        field: "body".into(),
        start_line: observation["detail"]["region"]["start_line"]
            .as_u64()
            .unwrap_or(1) as usize
            + 1,
        end_line: observation["detail"]["region"]["start_line"]
            .as_u64()
            .unwrap_or(1) as usize
            + 1,
        start_byte: observation["detail"]["region"]["start_byte"]
            .as_u64()
            .unwrap_or(0) as usize
            + 13,
        end_byte: observation["detail"]["region"]["start_byte"]
            .as_u64()
            .unwrap_or(0) as usize
            + evidence.len(),
        range_sha256: explanation_text_hash(&evidence[13..]),
        claim_start_byte: 0,
        claim_end_byte: 43,
        claim_sha256: explanation_text_hash(&text[..43]),
        use_kind: ExplanationSourceUse::CurrentCode,
    };
    let paragraphs = [
        (
            ExplanationQuestion::Purpose,
            "goal",
            "Investigate the value behavior.",
        ),
        (ExplanationQuestion::ReportedChange, "goal", text),
        (
            ExplanationQuestion::ExpectedEffect,
            "goal",
            "No implemented change is reported.",
        ),
        (
            ExplanationQuestion::Verification,
            "goal",
            "Execution verification is not recorded.",
        ),
        (
            ExplanationQuestion::NextStep,
            "next_step",
            "No independently accepted next step is recorded.",
        ),
    ]
    .into_iter()
    .map(|(question, key, text)| ExplanationParagraph {
        question,
        text: text.into(),
        evidence_keys: vec![key.into()],
        citations: if question == ExplanationQuestion::ReportedChange {
            vec![citation.clone()]
        } else {
            vec![]
        },
    })
    .collect();
    Ok(ExplanationRealization {
        diagrams: Vec::new(),
        format_kind: EXPLANATION_KIND.into(),
        format_version: EXPLANATION_VERSION,
        plan_fingerprint: plan.fingerprint,
        language: plan.requested_language,
        generator: ExplanationGenerator {
            host: "authored-structural-control".into(),
            session: "fixture".into(),
            agent: None,
            model: None,
        },
        paragraphs,
    })
}

#[test]
fn retrieved_source_cannot_replace_required_canonical_grounding() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let generation = f.generate()?;
    assert_eq!(
        generation["plan"]["question_grounding"],
        json!([
            {"question":"purpose","required_any_evidence_keys":["goal"]},
            {"question":"reported_change","required_any_evidence_keys":["goal"]},
            {"question":"expected_effect","required_any_evidence_keys":["goal"]},
            {"question":"verification","required_any_evidence_keys":["goal"]},
            {"question":"next_step","required_any_evidence_keys":["next_step"]},
            {"question":"limits","required_any_evidence_keys":[]},
            {"question":"heading","required_any_evidence_keys":[]},
            {"question":"synopsis","required_any_evidence_keys":[]},
            {"question":"section_heading","required_any_evidence_keys":[]},
            {"question":"narrative","required_any_evidence_keys":[]},
            {"question":"comparison_condition","required_any_evidence_keys":[]},
            {"question":"comparison_result","required_any_evidence_keys":[]},
            {"question":"observation","required_any_evidence_keys":[]},
            {"question":"comparison","required_any_evidence_keys":[]},
            {"question":"reading_point","required_any_evidence_keys":[]},
            {"question":"flow_step","required_any_evidence_keys":[]}
        ])
    );
    assert_eq!(generation["plan"]["evidence"][1]["content"], Value::Null);
    let read = f.read(&generation, f.source)?;
    let valid = response(&generation, &read)?;
    let mut original = valid.clone();
    original.paragraphs[1].evidence_keys.clear();
    let args = f.record_args(&generation, &original)?;
    let rejected = call(&mut f.host, args);
    assert_eq!(rejected["result"]["isError"], true);
    assert!(
        rejected["result"]["structuredContent"]["details"]["problems"]
            .as_array()
            .ok_or("schema problems")?
            .iter()
            .any(|p| {
                p.as_str().is_some_and(|p| {
                    p.contains("paragraphs[1].evidence_keys must contain at least 1")
                })
            })
    );
    println!("First submission rejected despite exact retrieved Source citation: {rejected}");
    let projection = f.host.operations().project_projection(f.project)?;
    let work = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("Work")?;
    assert_eq!(
        work_answers(work, "en", FixedLocale::English).explanation_state,
        ExplanationState::Missing
    );

    // This explicitly separate opportunity does not rewrite the first failure.
    let next = f.generate()?;
    f.read(&next, f.source)?;
    let args = f.record_args(&next, &valid)?;
    success(&mut f.host, args)?;
    let previous = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived;
    for variant in 0..5 {
        let attempt = f.generate()?;
        f.read(&attempt, f.source)?;
        let mut invalid = valid.clone();
        match variant {
            0 => invalid.paragraphs[1].evidence_keys.clear(),
            1 => invalid.paragraphs[1].evidence_keys = vec!["fabricated".into()],
            2 => invalid.paragraphs[0].evidence_keys = vec!["next_step".into()],
            3 => invalid.paragraphs.push(ExplanationParagraph {
                question: ExplanationQuestion::Recommendation,
                text: "Host advice is not a Work question.".into(),
                evidence_keys: vec!["goal".into()],
                citations: vec![],
            }),
            _ => {
                let mut malformed = f.record_args(&attempt, &valid)?;
                malformed["realization"]["paragraphs"][1]
                    .as_object_mut()
                    .ok_or("paragraph")?
                    .remove("evidence_keys");
                assert_eq!(call(&mut f.host, malformed)["result"]["isError"], true);
                assert_eq!(
                    previous,
                    f.host
                        .operations()
                        .privacy_status(f.project)?
                        .managed_derived
                );
                continue;
            }
        }
        let args = f.record_args(&attempt, &invalid)?;
        assert_eq!(
            call(&mut f.host, args)["result"]["isError"],
            true,
            "variant {variant}"
        );
        assert_eq!(
            previous,
            f.host
                .operations()
                .privacy_status(f.project)?
                .managed_derived
        );
    }
    Ok(())
}

fn citation_for(
    read: &Value,
    field: &str,
    selected: &str,
    paragraph: &str,
    claim: &str,
    use_kind: ExplanationSourceUse,
) -> Result<ExplanationCitation, Box<dyn Error>> {
    let observation = &read["observation"];
    let detail = &observation["detail"];
    let body = if field == "body" {
        &detail["body"]
    } else {
        &detail[field]["body"]
    }
    .as_str()
    .ok_or("body")?;
    let start = body.find(selected).ok_or("selected bytes")?;
    let claim_start = paragraph.find(claim).ok_or("claim bytes")?;
    let locator = if field == "body" {
        "main.py"
    } else {
        "Check changed value"
    };
    Ok(ExplanationCitation {
        source_id: read["citation_basis"]["source_id"]
            .as_str()
            .ok_or("source")?
            .into(),
        source_revision: 1,
        observation_fingerprint: read["observation_fingerprint"]
            .as_str()
            .ok_or("fingerprint")?
            .into(),
        analysis_snapshot_id: observation["analysis_snapshot_id"]
            .as_str()
            .ok_or("analysis")?
            .into(),
        repository_snapshot_id: observation["repository_snapshot_id"]
            .as_str()
            .ok_or("repository")?
            .into(),
        repository_source_id: read["citation_basis"]["repository_source_id"]
            .as_str()
            .ok_or("repository source")?
            .into(),
        locator: locator.into(),
        field: field.into(),
        start_byte: start,
        end_byte: start + selected.len(),
        start_line: 1 + body[..start].bytes().filter(|b| *b == b'\n').count(),
        end_line: 1 + body[..start + selected.len() - 1]
            .bytes()
            .filter(|b| *b == b'\n')
            .count(),
        range_sha256: explanation_text_hash(selected),
        claim_start_byte: claim_start,
        claim_end_byte: claim_start + claim.len(),
        claim_sha256: explanation_text_hash(claim),
        use_kind,
    })
}

#[test]
fn changed_work_preparation_exposes_actual_question_grounding_for_first_record(
) -> Result<(), Box<dyn Error>> {
    use std::time::Duration;
    use volicord_context::*;
    use volicord_operations::WorkCommandRequest;
    let mut f = Fixture::with_goal("Change the returned value from 7 to 9 and check it.")?;
    let before_source = f.source;
    fs::write(
        f.temp.path().join("repo/main.py"),
        "def value():\n    return 9\n",
    )?;
    let analysis = f
        .host
        .operations()
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    f.source = f
        .host
        .operations()
        .observe_work_file(FileObservationRequest {
            byte_range: None,
            project_id: f.project,
            work_item_id: f.work,
            analysis_snapshot_id: analysis,
            path: "main.py".into(),
            before_source_id: Some(before_source),
            retain_seconds: 3600,
        })?
        .source_id;
    let execution = f
        .host
        .operations()
        .run_work_command(WorkCommandRequest {
            project_id: f.project,
            work_item_id: f.work,
            analysis_snapshot_id: analysis,
            command_label: "Check changed value".into(),
            program: "python3".into(),
            arguments: vec![
                "-B".into(),
                "-c".into(),
                "from main import value; assert value() == 9; print('값: 9')".into(),
            ],
            timeout: Duration::from_secs(5),
            retain_seconds: 3600,
        })?
        .source_id;
    // Explicit authored canonical report through the Kernel's public producer;
    // actual observed before/after bytes and execution remain separate Sources.
    let canonical = f.host.operations().canonical_basis(f.project)?;
    let mut store = Store::open(f.host.operations().layout().canonical_store())?;
    let checkpoint = store
        .record_checkpoint(
            OperationId::from_bytes([0xa7; 16]),
            f.project,
            CheckpointDraft {
                expected_project_revision: canonical.project.revision,
                work_item_id: Some(f.work),
                kind: CheckpointKind::Handoff,
                goal: "Change the returned value from 7 to 9 and check it.".into(),
                work_state: WorkState::Paused,
                state_change: Some(
                    "Changed value from 7 to 9; callers receive the new constant.".into(),
                ),
                source_basis: vec![f.source, before_source, execution],
                changed_source_basis: vec![f.source],
                changed_paths: vec!["main.py".into()],
                applied_decisions: vec![],
                verification: vec![VerificationFact {
                    scoped_run: None,
                    state: VerificationState::Passed,
                    source_id: Some(execution),
                    outcome: Some("Value assertion passed; stdout reports 값: 9.".into()),
                }],
                user_review: UserReviewFact {
                    state: UserReviewState::NotRequested,
                    source_id: None,
                },
                user_acceptance: UserAcceptanceFact {
                    state: UserAcceptanceState::NotRequested,
                    source_id: None,
                },
                known_limits: vec!["Caller integration was not executed.".into()],
                non_goals: vec![],
                open_questions: vec![],
                next_step: "Check caller integration.".into(),
                handoff_to: Some("caller integration follow-up".into()),
            },
        )?
        .value;
    drop(store);
    let canonical = f.host.operations().canonical_basis(f.project)?;
    let privacy = f.host.operations().privacy_status(f.project)?;
    let generation = f.generate()?;
    let rules = &generation["plan"]["question_grounding"];
    let change_key = format!("change:{}", checkpoint.id);
    assert_eq!(
        rules,
        &json!([
            {"question":"purpose","required_any_evidence_keys":["goal"]},
            {"question":"reported_change","required_any_evidence_keys":["result",change_key]},
            {"question":"expected_effect","required_any_evidence_keys":["result",change_key]},
            {"question":"verification","required_any_evidence_keys":["verification"]},
            {"question":"next_step","required_any_evidence_keys":["next_step"]},
            {"question":"limits","required_any_evidence_keys":[]},
            {"question":"heading","required_any_evidence_keys":[]},
            {"question":"synopsis","required_any_evidence_keys":[]},
            {"question":"section_heading","required_any_evidence_keys":[]},
            {"question":"narrative","required_any_evidence_keys":[]},
            {"question":"comparison_condition","required_any_evidence_keys":[]},
            {"question":"comparison_result","required_any_evidence_keys":[]},
            {"question":"observation","required_any_evidence_keys":[]},
            {"question":"comparison","required_any_evidence_keys":[]},
            {"question":"reading_point","required_any_evidence_keys":[]},
            {"question":"flow_step","required_any_evidence_keys":[]}
        ])
    );
    let current = f.read(&generation, f.source)?;
    let before = f.read(&generation, before_source)?;
    let command = f.read(&generation, execution)?;
    assert_eq!(canonical, f.host.operations().canonical_basis(f.project)?);
    assert_eq!(privacy, f.host.operations().privacy_status(f.project)?);
    let mut realization = response(&generation, &current)?;
    realization.paragraphs[0].text =
        "The requested Work raises the returned value from 7 to 9.".into();
    let changed =
        "The Work reports changing the constant: previously it returned 7; now it returns 9.";
    realization.paragraphs[1] = ExplanationParagraph {
        question: ExplanationQuestion::ReportedChange,
        text: changed.into(),
        evidence_keys: vec!["result".into()],
        citations: vec![
            citation_for(
                &before,
                "body",
                "return 7",
                changed,
                "previously it returned 7",
                ExplanationSourceUse::BeforeCode,
            )?,
            citation_for(
                &current,
                "body",
                "return 9",
                changed,
                "now it returns 9",
                ExplanationSourceUse::CurrentCode,
            )?,
        ],
    };
    let effect = "The reported update changes the expected caller value to 9; the current function returns 9.";
    realization.paragraphs[2] = ExplanationParagraph {
        question: ExplanationQuestion::ExpectedEffect,
        text: effect.into(),
        evidence_keys: vec![change_key],
        citations: vec![citation_for(
            &current,
            "body",
            "return 9",
            effect,
            "the current function returns 9",
            ExplanationSourceUse::CurrentCode,
        )?],
    };
    let verified = "기록된 검증은 값 검사를 통과했다. 관측 stdout은 값: 9이다. Caller integration remains unverified.";
    realization.paragraphs[3] = ExplanationParagraph {
        question: ExplanationQuestion::Verification,
        text: verified.into(),
        evidence_keys: vec!["verification".into(), format!("limits:{}", checkpoint.id)],
        citations: vec![citation_for(
            &command,
            "stdout",
            "값: 9",
            verified,
            "관측 stdout은 값: 9",
            ExplanationSourceUse::ObservedExecution,
        )?],
    };
    realization.paragraphs[4].text =
        "The recorded next action is to check caller integration.".into();
    let first = f.record_args(&generation, &realization)?;
    let retained = success(&mut f.host, first)?;
    assert_eq!(
        retained["explanation"]["realization"],
        serde_json::to_value(&realization)?
    );
    assert_eq!(
        retained["explanation"]["semantic_approval_status"],
        "not_established"
    );
    let projection = f.host.operations().project_projection(f.project)?;
    let work = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("Work")?;
    let answers = work_answers(work, "en", FixedLocale::English);
    assert_eq!(answers.explanation_state, ExplanationState::Current);
    assert!(answers.text().contains("관측 stdout은 값: 9"));
    assert_eq!(canonical, f.host.operations().canonical_basis(f.project)?);

    let previous = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived;
    let other = f
        .host
        .operations()
        .record_current_host_user_context(
            f.project,
            "fixture".into(),
            "foreign-work".into(),
            "Inspect unrelated work.".into(),
            ContextItemRole::Goal,
            "Inspect unrelated work.".into(),
        )?
        .context_item_id;
    let mut store = Store::open(f.host.operations().layout().canonical_store())?;
    let foreign_checkpoint = store
        .record_checkpoint(
            OperationId::from_bytes([0xa8; 16]),
            f.project,
            CheckpointDraft {
                expected_project_revision: canonical.project.revision,
                work_item_id: Some(other),
                kind: checkpoint.kind,
                goal: "Inspect unrelated work.".into(),
                work_state: checkpoint.work_state,
                state_change: Some("Unrelated report with overlapping paths.".into()),
                source_basis: checkpoint.source_basis.clone(),
                changed_source_basis: checkpoint.changed_source_basis.clone(),
                changed_paths: checkpoint.changed_paths.clone(),
                applied_decisions: vec![],
                verification: checkpoint.verification.clone(),
                user_review: checkpoint.user_review.clone(),
                user_acceptance: checkpoint.user_acceptance.clone(),
                known_limits: vec![],
                non_goals: vec![],
                open_questions: vec![],
                next_step: "Continue unrelated work.".into(),
                handoff_to: Some("unrelated".into()),
            },
        )?
        .value;
    drop(store);
    for question in 0..7 {
        let attempt = f.generate()?;
        for source in [f.source, before_source, execution] {
            f.read(&attempt, source)?;
        }
        let mut wrong = realization.clone();
        if question < 5 {
            wrong.paragraphs[question].evidence_keys =
                vec![if question == 0 { "result" } else { "goal" }.into()];
        } else {
            wrong.paragraphs[1].evidence_keys = vec![if question == 5 {
                "latest_state".into()
            } else {
                format!("change:{}", foreign_checkpoint.id)
            }];
        }
        let args = f.record_args(&attempt, &wrong)?;
        assert_eq!(
            call(&mut f.host, args)["result"]["isError"],
            true,
            "question {question}"
        );
        assert_eq!(
            previous,
            f.host
                .operations()
                .privacy_status(f.project)?
                .managed_derived
        );
    }
    Ok(())
}

#[test]
fn explicit_generation_retrieval_record_read_and_delete_are_separate() -> Result<(), Box<dyn Error>>
{
    let mut f = Fixture::new()?;
    let before = f.host.operations().canonical_basis(f.project)?;
    let records = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived;
    let mut prepare = f.args("prepare");
    prepare["language"] = json!("en");
    let prepared = success(&mut f.host, prepare)?;
    assert!(!prepared.to_string().contains("PRIVATE_TURN_SENTINEL"));
    assert_eq!(prepared["generation_status"], "not_requested");
    assert_eq!(prepared["read_only"], true);
    assert!(prepared.get("generation_id").is_none());
    let mut unrequested = f.args("read_source");
    unrequested["generation_id"] = json!("prepare-is-not-generation");
    unrequested["source_id"] = json!(f.source.to_string());
    assert_eq!(call(&mut f.host, unrequested)["result"]["isError"], true);
    // Reading a missing explanation stays missing; it cannot manufacture prose.
    let projection = f.host.operations().project_projection(f.project)?;
    let work = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("Work reading")?;
    assert_eq!(
        work_answers(work, "en", FixedLocale::English).explanation_state,
        ExplanationState::Missing
    );
    let privacy_before = f.host.operations().privacy_status(f.project)?;
    assert!(privacy_before.current_opt_in.is_none());
    assert!(privacy_before.requests.is_empty());
    let generation = f.generate()?;
    assert!(!generation.to_string().contains("PRIVATE_TURN_SENTINEL"));
    assert_eq!(
        generation["generation_status"],
        "awaiting_host_interpretation"
    );
    assert_eq!(before, f.host.operations().canonical_basis(f.project)?);
    assert_eq!(
        records,
        f.host
            .operations()
            .privacy_status(f.project)?
            .managed_derived
    );
    let read = f.read(&generation, f.source)?;
    // An explicit explanation request does not supply background transmission consent.
    assert_eq!(
        privacy_before,
        f.host.operations().privacy_status(f.project)?
    );
    let realization = response(&generation, &read)?;
    let record = f.record_args(&generation, &realization)?;
    let recorded = success(&mut f.host, record.clone())?;
    assert_eq!(
        recorded["generation_status"],
        "recorded_host_interpretation"
    );
    assert_eq!(
        recorded["explanation"]["semantic_approval_status"],
        "not_established"
    );
    assert_eq!(
        recorded["explanation"]["generator_identity_status"],
        "self_reported_not_independently_verified"
    );
    assert_eq!(call(&mut f.host, record)["result"]["isError"], true);
    let projection = f.host.operations().project_projection(f.project)?;
    let work = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("Work reading")?;
    let answers = work_answers(work, "en", FixedLocale::English);
    assert_eq!(answers.explanation_state, ExplanationState::Current);
    assert!(answers.text().contains("main.py:2–2"));
    assert!(!answers
        .provenance
        .as_ref()
        .ok_or("provenance")?
        .citations
        .is_empty());
    let canonical = f.host.operations().canonical_basis(f.project)?;
    assert_eq!(canonical, before);
    assert!(canonical.active_decisions.is_empty());
    assert!(canonical
        .context_items
        .iter()
        .all(|i| i.role != ContextItemRole::Learning));
    let deleted = f.args("delete");
    success(&mut f.host, deleted)?;
    assert_eq!(f.host.operations().canonical_basis(f.project)?, before);
    assert!(f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived
        .iter()
        .filter(|r| r.purpose.starts_with("explanation:"))
        .all(|r| r.content.is_none()));
    Ok(())
}

#[test]
fn citation_metadata_uses_response_headroom_without_expanding_source_authority(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let canonical = f.host.operations().canonical_basis(f.project)?;
    let provider_before = f.host.operations().privacy_status(f.project)?;
    let generation = f.generate()?;
    let read = f.read(&generation, f.source)?;
    let mut realization = response(&generation, &read)?;
    let citation = realization.paragraphs[1].citations[0].clone();
    // Authored size control: repeated valid bindings reproduce citation overhead,
    // not additional facts, independently approved meaning, or live generation.
    realization.paragraphs[1].citations = vec![citation; 24];
    let expanded_bytes = serde_json::to_vec(&realization.paragraphs)?.len();
    let bytes = serde_json::to_vec(&realization)?.len();
    assert!(expanded_bytes > 16_384 && expanded_bytes <= 32_768);
    assert!(bytes < expanded_bytes && bytes <= EXPLANATION_BYTE_LIMIT);
    assert_eq!(
        generation["plan"]["retention_budget"]["retained_byte_limit"],
        164_864
    );
    let args = f.record_args(&generation, &realization)?;
    let retained = success(&mut f.host, args)?;
    assert_eq!(
        retained["explanation"]["realization"],
        serde_json::to_value(&realization)?
    );
    let projection = f.host.operations().project_projection(f.project)?;
    let work = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("Work")?;
    let answers = work_answers(work, "en", FixedLocale::English);
    assert_eq!(answers.explanation_state, ExplanationState::Current);
    assert_eq!(answers.source_excerpts.len(), 1);
    let before_rejection = f.host.operations().privacy_status(f.project)?;
    let next = f.generate()?;
    f.read(&next, f.source)?;
    realization.paragraphs[1].citations[0].claim_sha256 = explanation_text_hash("forged claim");
    let args = f.record_args(&next, &realization)?;
    assert_eq!(call(&mut f.host, args)["result"]["isError"], true);
    assert_eq!(
        before_rejection,
        f.host.operations().privacy_status(f.project)?
    );
    assert_eq!(canonical, f.host.operations().canonical_basis(f.project)?);
    let privacy = f.host.operations().privacy_status(f.project)?;
    assert_eq!(privacy.current_opt_in, provider_before.current_opt_in);
    assert_eq!(privacy.requests, provider_before.requests);
    Ok(())
}

#[test]
fn complete_publication_pages_preserve_independent_units_bindings_and_lifetimes(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let generation = f.generate()?;
    let read = f.read(&generation, f.source)?;
    let mut realized = response(&generation, &read)?;
    // One unit exceeds a page, including multibyte characters and JSON escapes.
    realized.paragraphs.push(ExplanationParagraph {
        question: ExplanationQuestion::Narrative,
        text: format!("Authored transport control: {}", "한🙂\"\\\n".repeat(1800)),
        evidence_keys: vec!["goal".into()],
        citations: vec![],
    });
    let citation = realized.paragraphs[1].citations[0].clone();
    realized.paragraphs[1].citations = vec![citation; 8];
    let diagram_claim_hash = explanation_text_hash(&realized.paragraphs[1].text[..45]);
    // The first binding grounds the complete caption; the remaining bindings
    // independently exercise narrower subclaim reconstruction.
    for c in realized.paragraphs[1].citations.iter_mut().skip(1) {
        c.claim_end_byte = 45;
        c.claim_sha256 = diagram_claim_hash.clone();
    }
    realized.paragraphs[1].citations[0].claim_end_byte = realized.paragraphs[1].text.len();
    realized.paragraphs[1].citations[0].claim_sha256 =
        explanation_text_hash(&realized.paragraphs[1].text);
    let select = |needle: &str| -> Result<DiagramLabel, Box<dyn Error>> {
        let start_byte = realized.paragraphs[1]
            .text
            .find(needle)
            .ok_or("diagram claim")?;
        Ok(DiagramLabel {
            text: needle.to_owned(),
            unit: 1,
            start_byte,
            end_byte: start_byte + needle.len(),
        })
    };
    realized.diagrams = vec![GroundedDiagram {
        id: "constant-result".into(),
        title: select("function returns the constant 7")?,
        caption_unit: 1,
        semantic_fingerprint: String::new(),
        meaning: DiagramMeaning::Concept {
            nodes: vec![
                DiagramNode {
                    identifier: None,
                    id: "function".into(),
                    kind: DiagramNodeKind::Component,
                    label: select("function")?,
                },
                DiagramNode {
                    identifier: None,
                    id: "result".into(),
                    kind: DiagramNodeKind::Component,
                    label: select("constant 7")?,
                },
            ],
            relations: vec![DiagramRelation {
                id: "returns".into(),
                from: "function".into(),
                to: "result".into(),
                kind: DiagramRelationKind::Produces,
                label: select("returns the constant 7")?,
                condition: None,
            }],
        },
    }];
    seal_diagrams(&mut realized)?;

    let args = f.record_args(&generation, &realized)?;
    let receipt = success(&mut f.host, args)?;
    let original = receipt["explanation"].clone();
    let before = f.host.operations().canonical_basis(f.project)?;
    let privacy_before = f.host.operations().privacy_status(f.project)?;
    let base = json!({"action":"page","project_id":f.project.to_string(),"subject_kind":"work",
        "subject_id":f.work.to_string(),"language":"en","offset":0});
    fn page(host: &mut HostAdapter, args: Value) -> Value {
        host.handle(json!({"jsonrpc":"2.0","id":17,"method":"tools/call","params":{"name":"explanation_read","arguments":args}})).unwrap_or(Value::Null)
    }
    let mut args = base.clone();
    let mut encoded = String::new();
    let mut pages = 0;
    let mut envelope_max = 0;
    let mut continuation = Value::Null;
    loop {
        let response = page(&mut f.host, args.clone());
        assert_eq!(response["result"]["isError"], false, "{response}");
        envelope_max = envelope_max.max(response.to_string().len());
        assert!(response.to_string().len() < 262_144);
        let result = &response["result"]["structuredContent"];
        let chunk = result["chunk"].as_str().ok_or("chunk")?;
        assert!(chunk.len() <= 8192);
        assert_eq!(result["offset"], encoded.len());
        encoded.push_str(chunk);
        pages += 1;
        if result["next_offset"].is_null() {
            assert_eq!(result["state"], "complete");
            assert_eq!(result["remaining_utf8_bytes"], 0);
            assert_eq!(result["total_utf8_bytes"], encoded.len());
            break;
        }
        args["offset"] = result["next_offset"].clone();
        args["expected_fingerprint"] = result["fingerprint"].clone();
        continuation = args.clone();
    }
    assert!(pages >= 3);
    let doc: Value = serde_json::from_str(&encoded)?;
    assert_eq!(doc["publication_id"], receipt["publication_id"]);
    let citation_read = json!({"action":"citation","project_id":f.project.to_string(),
        "subject_kind":"work","subject_id":f.work.to_string(),"language":"en",
        "publication_id":doc["publication_id"],
        "realization_fingerprint":doc["provenance"]["realization_fingerprint"],
        "unit_index":1,"citation_index":0,"offset":0});
    let selected = page(&mut f.host, citation_read.clone());
    assert_eq!(selected["result"]["isError"], false, "{selected}");
    assert_eq!(
        selected["result"]["structuredContent"]["publication_id"],
        doc["publication_id"]
    );
    let mut foreign = citation_read.clone();
    foreign["publication_id"] = json!("00".repeat(16));
    assert_eq!(page(&mut f.host, foreign)["result"]["isError"], true);
    assert_eq!(doc["diagrams"], original["realization"]["diagrams"]);
    // Independent retained inspection, not compact_publication as the oracle.
    let stored: ExplanationRealization = serde_json::from_value(original["realization"].clone())?;
    assert_eq!(stored, realized);
    for (unit, expected) in doc["units"]
        .as_array()
        .ok_or("units")?
        .iter()
        .zip(&stored.paragraphs)
    {
        assert_eq!(unit["question"], serde_json::to_value(expected.question)?);
        assert_eq!(unit["text"], expected.text);
        assert_eq!(
            unit["evidence_keys"],
            serde_json::to_value(&expected.evidence_keys)?
        );
        let mut expanded = Vec::new();
        for claim in unit["citations"].as_array().ok_or("citations")? {
            let mut c =
                doc["bindings"][claim["binding"].as_u64().ok_or("binding")? as usize].clone();
            for field in ["claim_start_byte", "claim_end_byte", "claim_sha256"] {
                c[field] = claim[field].clone();
            }
            expanded.push(c);
        }
        assert_eq!(json!(expanded), serde_json::to_value(&expected.citations)?);
    }
    assert_eq!(
        doc["units"].as_array().ok_or("units")?.len(),
        realized.paragraphs.len()
    );
    assert_eq!(doc["bindings"].as_array().ok_or("bindings")?.len(), 1);
    assert_eq!(
        doc["provenance"]["generator"],
        original["realization"]["generator"]
    );
    assert_eq!(
        doc["provenance"]["generated_at_unix_micros"],
        original["generated_at_unix_micros"]
    );
    for (field, value) in [
        ("language", json!("ko")),
        ("subject_kind", json!("work_summary")),
        ("subject_id", json!("00".repeat(16))),
        ("project_id", json!("00".repeat(16))),
        ("expected_fingerprint", json!("00".repeat(32))),
        ("offset", json!(1)),
    ] {
        let mut wrong = continuation.clone();
        wrong[field] = value;
        // A valid arbitrary UTF-8 offset remains supported; only identity and
        // missing/changed token are rejected, not page-size multiples.
        if field != "offset" {
            assert_eq!(page(&mut f.host, wrong)["result"]["isError"], true);
        }
    }
    let mut missing = continuation.clone();
    missing
        .as_object_mut()
        .ok_or("args")?
        .remove("expected_fingerprint");
    assert_eq!(page(&mut f.host, missing)["result"]["isError"], true);
    assert_eq!(before, f.host.operations().canonical_basis(f.project)?);
    assert_eq!(
        privacy_before,
        f.host.operations().privacy_status(f.project)?
    );
    // A warm reader must still observe all repository dependencies on every
    // request, including uncited files and same-size edits with restored mtimes.
    // No canonical revision or earlier complete publication can prove equality.
    for (path, edited) in [
        ("main.py", "def value():\n    return 8\n"),
        ("caller.custom", "other()\n"),
    ] {
        let path = f.temp.path().join("repo").join(path);
        let original_bytes = fs::read(&path)?;
        let original_mtime = fs::metadata(&path)?.modified()?;
        fs::write(&path, edited)?;
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_times(fs::FileTimes::new().set_modified(original_mtime))?;
        assert_eq!(fs::metadata(&path)?.len(), original_bytes.len() as u64);
        assert_eq!(before, f.host.operations().canonical_basis(f.project)?);
        // The accepted retained-reading policy preserves this exact page;
        // current correspondence is now an independent typed notice.
        let historical = page(&mut f.host, continuation.clone());
        assert_eq!(historical["result"]["isError"], false);
        assert_eq!(
            historical["result"]["structuredContent"]["applicability"]["repository_comparison"],
            "changed"
        );
        fs::write(&path, original_bytes)?;
        fs::File::options()
            .write(true)
            .open(&path)?
            .set_times(fs::FileTimes::new().set_modified(original_mtime))?;
        let restored = page(&mut f.host, continuation.clone());
        assert_eq!(restored["result"]["isError"], false, "{restored}");
    }
    let repository = f.temp.path().join("repo");
    let unavailable = f.temp.path().join("unavailable-repository");
    fs::rename(&repository, &unavailable)?;
    let historical = page(&mut f.host, continuation.clone());
    assert_eq!(historical["result"]["isError"], false);
    assert_eq!(
        historical["result"]["structuredContent"]["applicability"]["repository_comparison"],
        "unavailable"
    );
    fs::rename(&unavailable, &repository)?;
    assert_eq!(
        page(&mut f.host, continuation.clone())["result"]["isError"],
        false
    );
    // Same wording and plan recorded again is still a different publication.
    f.host.operations().record_explanation(
        f.project,
        ExplanationSubject::Work(f.work),
        "en",
        realized,
    )?;
    let rejected = page(&mut f.host, citation_read.clone());
    assert_eq!(
        rejected["result"]["isError"], true,
        "old exact wording is a different publication"
    );
    assert_eq!(
        rejected["result"]["structuredContent"]["details"]["reason"],
        "changed"
    );
    assert_eq!(
        page(&mut f.host, continuation.clone())["result"]["isError"],
        true
    );
    let fresh = page(&mut f.host, base.clone());
    assert_eq!(fresh["result"]["isError"], false);
    let fresh = &fresh["result"]["structuredContent"];
    let mut current_citation = citation_read;
    current_citation["publication_id"] = fresh["publication_id"].clone();
    assert_eq!(
        page(&mut f.host, current_citation)["result"]["isError"],
        false
    );
    assert_eq!(
        fresh["applicability"]["repository_comparison"],
        "verified_at_read"
    );
    let mut current_continuation = base.clone();
    current_continuation["offset"] = fresh["next_offset"].clone();
    current_continuation["expected_fingerprint"] = fresh["fingerprint"].clone();
    f.host
        .operations()
        .delete_work_source_observation(f.project, f.work, f.source)?;
    assert_eq!(page(&mut f.host, base)["result"]["isError"], true);
    let denied = page(&mut f.host, current_continuation);
    assert_eq!(denied["result"]["isError"], true);
    assert!(denied["result"]["structuredContent"].get("chunk").is_none());
    eprintln!(
        "publication retained={} projected={} max_mcp_envelope={} pages={pages} excerpt={}",
        original.to_string().len(),
        encoded.len(),
        envelope_max,
        0
    );
    Ok(())
}

#[test]
fn wrong_scopes_ranges_hashes_bindings_and_denied_retrieval_preserve_previous_record(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let generation = f.generate()?;
    let read = f.read(&generation, f.source)?;
    let valid = response(&generation, &read)?;
    let args = f.record_args(&generation, &valid)?;
    success(&mut f.host, args)?;
    let previous = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived;
    let next = f.generate()?;
    // Neither another runtime nor a fresh server can inherit a live request.
    for runtime in ["foreign-runtime", "runtime"] {
        let ops = LocalOperations::new(RuntimeLayout::new(f.temp.path().join(runtime))?);
        let mut foreign_host = HostAdapter::new(ops);
        let mut prepare = f.args("prepare");
        prepare["language"] = json!("en");
        assert_eq!(
            call(&mut foreign_host, prepare)["result"]["isError"],
            runtime == "foreign-runtime"
        );
        let mut read = f.args("read_source");
        read["generation_id"] = next["generation_id"].clone();
        read["source_id"] = json!(f.source.to_string());
        assert_eq!(call(&mut foreign_host, read)["result"]["isError"], true);
        let record = f.record_args(&next, &valid)?;
        assert_eq!(call(&mut foreign_host, record)["result"]["isError"], true);
    }
    // A known valid fingerprint from a previous request is not retrieval here.
    let args = f.record_args(&next, &valid)?;
    assert_eq!(call(&mut f.host, args)["result"]["isError"], true);
    f.read(&next, f.source)?;
    for variant in 0..11 {
        let mut invalid = valid.clone();
        let c = &mut invalid.paragraphs[1].citations[0];
        match variant {
            0 => c.source_revision = 2,
            1 => c.start_byte = usize::MAX,
            2 => c.range_sha256 = explanation_text_hash("wrong bytes"),
            3 => c.claim_sha256 = explanation_text_hash("wrong wording"),
            4 => c.observation_fingerprint = explanation_text_hash("wrong retrieval"),
            5 => c.locator = "test.py".into(),
            6 => c.use_kind = ExplanationSourceUse::BeforeCode,
            7 => c.field = "user_turn".into(),
            8 => c.repository_snapshot_id = "0".repeat(64),
            9 => c.start_line = 1,
            _ => invalid.paragraphs[1].text = "Edited wording requires new claim bindings.".into(),
        }
        let args = f.record_args(&next, &invalid)?;
        assert_eq!(
            call(&mut f.host, args)["result"]["isError"],
            true,
            "variant {variant}"
        );
        assert_eq!(
            f.host
                .operations()
                .privacy_status(f.project)?
                .managed_derived,
            previous
        );
    }
    let other = f
        .host
        .operations()
        .initialize_project("foreign", None)?
        .project
        .id;
    let mut foreign = f.record_args(&next, &valid)?;
    foreign["project_id"] = json!(other.to_string());
    assert_eq!(call(&mut f.host, foreign)["result"]["isError"], true);
    let args = f.record_args(&next, &valid)?;
    success(&mut f.host, args)?;
    Ok(())
}

#[test]
fn changed_and_deleted_sources_cannot_publish_current_prose_and_recovery_is_explicit(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let generation = f.generate()?;
    let read = f.read(&generation, f.source)?;
    let valid = response(&generation, &read)?;
    let args = f.record_args(&generation, &valid)?;
    success(&mut f.host, args)?;
    let projection_before = f.host.operations().project_projection(f.project)?;
    let work_before = projection_before
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("Work")?;
    let provenance = work_answers(work_before, "en", FixedLocale::English)
        .provenance
        .ok_or("provenance")?;
    let previous = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived;
    let next = f.generate()?;
    f.read(&next, f.source)?;
    fs::write(
        f.temp.path().join("repo/main.py"),
        "def value():\n    return 9\n",
    )?;
    let stale_destination = f.temp.path().join("stale-snapshot.html");
    assert!(f
        .host
        .operations()
        .publish_viewer_snapshot(
            "<p>Previously rendered explanation</p>",
            &stale_destination,
            f.project,
            &projection_before.canonical_read_fingerprint,
            &[provenance],
            &[],
        )
        .is_ok());
    assert!(stale_destination.exists());
    let args = f.record_args(&next, &valid)?;
    assert_eq!(call(&mut f.host, args)["result"]["isError"], true);
    assert_eq!(
        f.host
            .operations()
            .privacy_status(f.project)?
            .managed_derived,
        previous
    );
    let projection = f.host.operations().project_projection(f.project)?;
    let work = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("Work")?;
    let reading = work_answers(work, "en", FixedLocale::English);
    assert_eq!(reading.explanation_state, ExplanationState::Current);
    assert!(reading.provenance.is_some());
    assert_eq!(
        reading.applicability.repository_comparison,
        RepositoryComparisonState::Changed
    );
    assert!(!reading.facts.is_empty());
    fs::write(
        f.temp.path().join("repo/main.py"),
        "def value():\n    return 7\n",
    )?;
    f.host
        .operations()
        .delete_work_source_observation(f.project, f.work, f.source)?;
    let args = f.record_args(&next, &valid)?;
    assert_eq!(call(&mut f.host, args)["result"]["isError"], true);
    assert!(f.read(&next, f.source).is_err());
    fs::remove_file(f.temp.path().join("repo/main.py"))?;
    let projection = f.host.operations().project_projection(f.project)?;
    let work = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("Work")?;
    assert_ne!(
        work_answers(work, "en", FixedLocale::English).explanation_state,
        ExplanationState::Current
    );
    Ok(())
}

#[test]
fn explicit_equal_pair_expiry_and_semantic_limit_survive_real_storage() -> Result<(), Box<dyn Error>>
{
    for excerpt in [false, true] {
        explicit_pair_expiry(excerpt)?;
    }
    Ok(())
}
fn explicit_pair_expiry(excerpt: bool) -> Result<(), Box<dyn Error>> {
    use std::time::{Duration, Instant};
    use volicord_context::{Clock, SystemClock};

    let mut f = Fixture::new()?;
    let byte_range = if excerpt {
        let prefix = "# context\n".repeat(2000);
        let body = "def value():\n    return 7\n";
        fs::write(
            f.temp.path().join("repo/main.py"),
            format!("{prefix}{body}"),
        )?;
        let a = f
            .host
            .operations()
            .analyze(f.project, vec![])?
            .value
            .ok_or("analysis")?;
        let range = volicord_operations::FileByteRange {
            start_byte: prefix.len(),
            end_byte: prefix.len() + body.len(),
        };
        f.source = f
            .host
            .operations()
            .observe_work_file(FileObservationRequest {
                project_id: f.project,
                work_item_id: f.work,
                analysis_snapshot_id: a.analysis.identity,
                path: "main.py".into(),
                byte_range: Some(range),
                before_source_id: None,
                retain_seconds: 3600,
            })?
            .source_id;
        Some(range)
    } else {
        None
    };
    let generation = f.generate()?;
    let before = f.read(&generation, f.source)?;
    let analysis = volicord_operations::AnalysisSnapshotId::from_hex(
        before["observation"]["analysis_snapshot_id"]
            .as_str()
            .ok_or("analysis")?,
    )?;
    // Reading, composition and recording must finish while the Source is
    // permitted; their setup is not a one-second performance contract. Keep
    // a scheduling margin, then test the exact recorded UTC expiry below.
    let after_receipt = f
        .host
        .operations()
        .observe_work_file(FileObservationRequest {
            byte_range,
            project_id: f.project,
            work_item_id: f.work,
            analysis_snapshot_id: analysis,
            path: "main.py".into(),
            before_source_id: Some(f.source),
            retain_seconds: 10,
        })?;
    let after = after_receipt.source_id;
    let after_read = f.read(&generation, after)?;
    assert_eq!(
        after_read["observation"]["detail"]["comparison"],
        "no_change"
    );
    let mut realized = response(&generation, &after_read)?;
    let mut prior = response(&generation, &before)?.paragraphs[1]
        .citations
        .remove(0);
    prior.use_kind = ExplanationSourceUse::BeforeCode;
    realized.paragraphs[1].citations.push(prior);
    // Eligible bytes cannot certify causality. This authored false interpretation
    // is intentionally structurally eligible and remains explicitly unapproved.
    realized.paragraphs[1].text =
        "The observation proves the entire application has no defects.".into();
    let new_claim = realized.paragraphs[1].text.clone();
    for c in &mut realized.paragraphs[1].citations {
        c.claim_start_byte = 0;
        c.claim_end_byte = new_claim.len();
        c.claim_sha256 = explanation_text_hash(&new_claim);
    }
    let mut continuation = realized.paragraphs[0].clone();
    continuation.text = "Additional reader context remains an interpretation.".into();
    realized.paragraphs.insert(1, continuation);
    let args = f.record_args(&generation, &realized)?;
    let recorded = success(&mut f.host, args)?;
    assert_eq!(
        recorded["explanation"]["semantic_approval_status"],
        "not_established"
    );
    let retained = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived
        .into_iter()
        .find(|r| r.purpose.starts_with("explanation:"))
        .ok_or("record")?;
    let expiry = after_receipt.retained_until_unix_micros;
    assert_eq!(
        retained.retained_until, None,
        "normally admitted explanation retention is independent of Source TTL"
    );
    let projection = f.host.operations().project_projection(f.project)?;
    let work = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("Work")?;
    assert_eq!(
        work_answers(work, "en", FixedLocale::English).explanation_state,
        ExplanationState::Current,
        "the permitted publication must be readable before expiry"
    );
    assert!(SystemClock.now()?.as_unix_micros() < expiry);
    // Recording consumes its generation. Prepare this independent inspection
    // while the Source is valid, then require a fresh lifetime check on use.
    let inspection = f.generate()?;
    f.read(&inspection, after)?;
    let wait_limit = Instant::now() + Duration::from_secs(20);
    while SystemClock.now()?.as_unix_micros() < expiry && Instant::now() < wait_limit {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        SystemClock.now()?.as_unix_micros() >= expiry,
        "expiry assertions require the original UTC deadline to have elapsed"
    );
    let mut read_args = f.args("read_source");
    read_args["generation_id"] = inspection["generation_id"].clone();
    read_args["source_id"] = json!(after.to_string());
    let expired = call(&mut f.host, read_args);
    assert_eq!(expired["result"]["isError"], true);
    assert_eq!(
        expired["result"]["structuredContent"]["details"]["reason"], "expired",
        "{expired}"
    );
    let projection = f.host.operations().project_projection(f.project)?;
    let work = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("Work")?;
    let reading = work_answers(work, "en", FixedLocale::English);
    assert_eq!(reading.explanation_state, ExplanationState::Current);
    assert!(reading.provenance.is_some());
    assert!(reading
        .applicability
        .source_ranges
        .iter()
        .any(|r| r.limitation == Some(ExplanationFailureReason::Expired)));
    Ok(())
}

#[test]
fn source_scope_and_command_failure_remain_actual_observations() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let generation = f.generate()?;
    let read = f.read(&generation, f.source)?;
    let analysis = volicord_operations::AnalysisSnapshotId::from_hex(
        read["observation"]["analysis_snapshot_id"]
            .as_str()
            .ok_or("analysis")?,
    )?;
    let command = f
        .host
        .operations()
        .run_work_command(volicord_operations::WorkCommandRequest {
            project_id: f.project,
            work_item_id: f.work,
            analysis_snapshot_id: analysis,
            command_label: "observed failed experiment".into(),
            program: "python3".into(),
            arguments: vec![
                "-c".into(),
                "import sys; print('failure evidence'); sys.exit(3)".into(),
            ],
            timeout: std::time::Duration::from_secs(5),
            retain_seconds: 3600,
        })?
        .source_id;
    let observed = f.read(&generation, command)?;
    assert_eq!(observed["observation"]["detail"]["exit_code"], 3);
    // Resolve the command locator through the same public, Work-scoped read
    // available to the generating host, rather than copying the producer input.
    let metadata = f
        .host
        .handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"canonical_inspect","arguments":{"project_id":f.project.to_string(),
        "work_item_id":f.work.to_string(),"record_kind":"source","record_id":command.to_string(),
        "revision":1,"field":"observation"}}}))
        .ok_or("metadata response")?;
    assert_eq!(metadata["result"]["isError"], false, "{metadata}");
    let observation: Value = serde_json::from_str(
        metadata["result"]["structuredContent"]["chunk"]
            .as_str()
            .ok_or("metadata chunk")?,
    )?;
    let mut realized = response(&generation, &read)?;
    let mut citation = realized.paragraphs[1].citations[0].clone();
    let basis = &observed["citation_basis"];
    citation.source_id = command.to_string();
    citation.observation_fingerprint = basis["observation_fingerprint"]
        .as_str()
        .ok_or("fingerprint")?
        .into();
    citation.analysis_snapshot_id = basis["analysis_snapshot_id"]
        .as_str()
        .ok_or("analysis")?
        .into();
    citation.repository_snapshot_id = basis["repository_snapshot_id"]
        .as_str()
        .ok_or("repository")?
        .into();
    citation.repository_source_id = basis["repository_source_id"]
        .as_str()
        .ok_or("repository Source")?
        .into();
    citation.locator = observation["payload"]["command_label"]
        .as_str()
        .ok_or("command locator")?
        .into();
    citation.field = "stdout".into();
    citation.use_kind = ExplanationSourceUse::ObservedExecution;
    let output = observed["observation"]["detail"]["stdout"]["body"]
        .as_str()
        .ok_or("stdout")?;
    citation.start_byte = 0;
    citation.end_byte = output.len();
    citation.range_sha256 = explanation_text_hash(output);
    citation.start_line = 1;
    citation.end_line = 1;
    realized.paragraphs[3].text="The observed experiment exited with code 3; this is a failure, not implementation verification.".into();
    citation.claim_start_byte = 0;
    citation.claim_end_byte = realized.paragraphs[3].text.len();
    citation.claim_sha256 = explanation_text_hash(&realized.paragraphs[3].text);
    realized.paragraphs[3].citations = vec![citation];
    let args = f.record_args(&generation, &realized)?;
    success(&mut f.host, args)?;
    let previous = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived;
    let negative = f.generate()?;
    f.read(&negative, f.source)?;
    f.read(&negative, command)?;
    for wrong_role in [false, true] {
        let mut invalid = realized.clone();
        if wrong_role {
            invalid.paragraphs[3].citations[0].use_kind = ExplanationSourceUse::CurrentCode;
        } else {
            invalid.paragraphs[3].citations[0].locator = "unobserved command label".into();
        }
        let args = f.record_args(&negative, &invalid)?;
        assert_eq!(call(&mut f.host, args)["result"]["isError"], true);
        assert_eq!(
            previous,
            f.host
                .operations()
                .privacy_status(f.project)?
                .managed_derived
        );
    }
    // Separate unsupported-language callers are permitted without a parser.
    let custom = f
        .host
        .operations()
        .observe_work_file(FileObservationRequest {
            byte_range: None,
            project_id: f.project,
            work_item_id: f.work,
            analysis_snapshot_id: analysis,
            path: "caller.custom".into(),
            before_source_id: None,
            retain_seconds: 3600,
        })?
        .source_id;
    let next = f.generate()?;
    assert_eq!(
        f.read(&next, custom)?["observation"]["detail"]["body"],
        "value()\n"
    );
    let other = f
        .host
        .operations()
        .record_current_host_user_context(
            f.project,
            "fixture".into(),
            "other".into(),
            "Separate Work".into(),
            ContextItemRole::Goal,
            "Separate Work".into(),
        )?
        .context_item_id;
    let mut args = f.args("read_source");
    args["work_item_id"] = json!(other.to_string());
    args["generation_id"] = next["generation_id"].clone();
    args["source_id"] = json!(f.source.to_string());
    assert_eq!(call(&mut f.host, args)["result"]["isError"], true);
    Ok(())
}

#[test]
#[cfg(target_os = "linux")]
fn redirected_current_source_root_cannot_publish_identical_bytes() -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let generation = f.generate()?;
    let read = f.read(&generation, f.source)?;
    let valid = response(&generation, &read)?;
    let root = f.temp.path().join("repo");
    let moved = f.temp.path().join("moved");
    fs::rename(&root, &moved)?;
    std::os::unix::fs::symlink(&moved, &root)?;
    let args = f.record_args(&generation, &valid)?;
    assert_eq!(call(&mut f.host, args)["result"]["isError"], true);
    assert!(f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived
        .iter()
        .all(|r| !r.purpose.starts_with("explanation:")));
    Ok(())
}

#[test]
fn cited_code_is_utf8_bounded_deduplicated_and_counts_omissions() -> Result<(), Box<dyn Error>> {
    for excerpt in [false, true] {
        cited_code_bounds(excerpt)?;
    }
    Ok(())
}
fn cited_code_bounds(excerpt: bool) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let body = format!("def value():\n    return 7 # {}\n", "한".repeat(4000));
    let prefix = if excerpt {
        "# context\n".repeat(2000)
    } else {
        String::new()
    };
    fs::write(
        f.temp.path().join("repo/main.py"),
        format!("{prefix}{body}"),
    )?;
    let analysis = f
        .host
        .operations()
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    f.source = f
        .host
        .operations()
        .observe_work_file(FileObservationRequest {
            byte_range: excerpt.then_some(volicord_operations::FileByteRange {
                start_byte: prefix.len(),
                end_byte: prefix.len() + body.len(),
            }),
            project_id: f.project,
            work_item_id: f.work,
            analysis_snapshot_id: analysis,
            path: "main.py".into(),
            before_source_id: None,
            retain_seconds: 3600,
        })?
        .source_id;
    let generation = f.generate()?;
    let read = f.read(&generation, f.source)?;
    let mut realized = response(&generation, &read)?;
    let base = realized.paragraphs[1].citations[0].clone();
    for offset in [0, 13, 26, 28, 31, 34, 37] {
        let mut c = base.clone();
        c.start_byte = prefix.len() + offset;
        c.start_line = if excerpt { 2000 } else { 0 } + if offset == 0 { 1 } else { 2 };
        c.range_sha256 = explanation_text_hash(&body[offset..]);
        realized.paragraphs[1].citations.push(c);
    }
    let args = f.record_args(&generation, &realized)?;
    success(&mut f.host, args)?;
    let projection = f.host.operations().project_projection(f.project)?;
    let w = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("work")?;
    let answers = work_answers(w, "en", FixedLocale::English);
    assert_eq!(answers.explanation_state, ExplanationState::Current);
    let used: usize = answers.source_excerpts.iter().map(|e| e.text.len()).sum();
    assert!(used <= EXPLANATION_SOURCE_EXCERPT_BYTE_LIMIT);
    assert_eq!(
        answers.omitted_source_excerpt_count + answers.source_excerpts.len(),
        7
    );
    assert_eq!(
        answers.source_excerpts.len(),
        EXPLANATION_SOURCE_EXCERPT_BYTE_LIMIT / body.len(),
        "only complete overlapping ranges fit; no unusable prefixes"
    );
    let mut keys = std::collections::BTreeSet::new();
    for e in &answers.source_excerpts {
        assert!(e.text.len() <= 16_384);
        assert_eq!(e.omitted_utf8_bytes, 0);
        assert_eq!(
            e.text,
            body[e.citation.start_byte - prefix.len()..e.displayed_end_byte - prefix.len()]
        );
        assert_eq!(
            e.omitted_utf8_bytes,
            e.citation.end_byte - e.displayed_end_byte
        );
        assert_eq!(e.displayed_end_line, if excerpt { 2002 } else { 2 });
        assert!(keys.insert((e.citation.start_byte, e.citation.end_byte)));
    }
    assert_eq!(keys.len() + answers.omitted_source_excerpt_count, 7);
    Ok(())
}

#[test]
fn large_file_excerpt_mcp_citations_use_independent_absolute_coordinates(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    // 26,000 bytes / 1,000 lines before the mechanism. Unicode crosses read chunks.
    let prefix = "# surrounding 한 context\n".repeat(1000);
    let mechanism = "def value():\n    return 7 # 한\n";
    let file = format!("{prefix}{mechanism}# unobserved tail\n");
    assert!(file.len() > 16_384);
    let start = prefix.len();
    let end = start + mechanism.len();
    fs::write(f.temp.path().join("repo/main.py"), &file)?;
    let analysis = f
        .host
        .operations()
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?;
    let mut request = json!({"action":"observe_file","project_id":f.project.to_string(),
        "work_item_id":f.work.to_string(),"analysis_snapshot_id":analysis.analysis.identity.to_string(),
        "path":"main.py","retain_seconds":3600});
    let source_call = |host: &mut HostAdapter, args: Value| {
        host.handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"work_source","arguments":args}})).unwrap_or(Value::Null)
    };
    // Reproduce the whole-file limitation through the actual Product adapter.
    assert_eq!(
        source_call(&mut f.host, request.clone())["result"]["isError"],
        true
    );
    let canonical_before = f.host.operations().canonical_basis(f.project)?;
    for range in [
        json!({"start_byte":end,"end_byte":start}),
        json!({"start_byte":-1,"end_byte":end}),
        json!({"start_byte":1.5,"end_byte":end}),
        json!({"start_byte":start,"end_byte":end,"unapproved":true}),
    ] {
        request["byte_range"] = range;
        assert_eq!(
            source_call(&mut f.host, request.clone())["result"]["isError"],
            true
        );
    }
    assert_eq!(
        canonical_before,
        f.host.operations().canonical_basis(f.project)?
    );
    request["byte_range"] = json!({"start_byte":start,"end_byte":end});
    let receipt = source_call(&mut f.host, request.clone());
    assert_eq!(receipt["result"]["isError"], false, "{receipt}");
    let id = format!(
        "{:0>32}",
        receipt["result"]["structuredContent"]["source_id"]
            .as_str()
            .ok_or("source")?
    );
    let bytes = (0..32)
        .step_by(2)
        .map(|i| u8::from_str_radix(&id[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()?;
    f.source = serde_json::from_value(json!(bytes))?;
    // The supported Source reader supplies exactly the authorized region, no prefix/tail.
    let generation = f.generate()?;
    let before_reads = f.host.operations().privacy_status(f.project)?;
    let read = f.read(&generation, f.source)?;
    assert_eq!(read["observation"]["detail"]["body"], mechanism);
    assert!(!read.to_string().contains("surrounding"));
    assert!(!read.to_string().contains("unobserved tail"));
    assert_eq!(
        read["observation"]["detail"]["representation"],
        "bounded_excerpt"
    );
    let region = &read["observation"]["detail"]["region"];
    assert_eq!(region["start_byte"], 26_000);
    assert_eq!(region["end_byte"], 26_032);
    assert_eq!(region["start_line"], 1001);
    assert_eq!(region["end_line"], 1002);
    assert_eq!(region["file_utf8_bytes"], file.len());
    assert_eq!(
        read["observation"]["detail"]["sha256"],
        explanation_text_hash(&file).trim_start_matches("sha256:")
    );
    assert_eq!(f.host.operations().privacy_status(f.project)?, before_reads);
    let mut realized = response(&generation, &read)?;
    let c = &mut realized.paragraphs[1].citations[0];
    c.start_byte = start + 13;
    c.end_byte = end;
    c.start_line = 1002;
    c.end_line = 1002;
    for variant in 0..7 {
        let mut bad = realized.clone();
        let c = &mut bad.paragraphs[1].citations[0];
        match variant {
            0 => {
                c.start_byte = 13;
                c.end_byte = mechanism.len();
                c.start_line = 2;
                c.end_line = 2;
            }
            1 => c.start_byte = start - 1,
            2 => c.end_byte = end + 1,
            3 => c.start_line = 2,
            4 => c.use_kind = ExplanationSourceUse::BeforeCode,
            5 => c.range_sha256 = explanation_text_hash("altered excerpt"),
            _ => c.end_byte = end - 2, // Cuts the final three-byte character.
        }
        let args = f.record_args(&generation, &bad)?;
        assert_eq!(
            call(&mut f.host, args)["result"]["isError"],
            true,
            "variant {variant}"
        );
    }
    let args = f.record_args(&generation, &realized)?;
    success(&mut f.host, args)?;
    let projection = f.host.operations().project_projection(f.project)?;
    let w = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("work")?;
    let answers = work_answers(w, "en", FixedLocale::English);
    assert_eq!(answers.explanation_state, ExplanationState::Current);
    assert_eq!(answers.source_excerpts[0].text, &mechanism[13..]);
    assert_eq!(answers.source_excerpts[0].displayed_end_byte, end);
    assert_eq!(answers.source_excerpts[0].displayed_end_line, 1002);
    assert_eq!(
        answers.source_excerpts[0].observation_region.as_ref(),
        Some(region)
    );
    // Even changes outside the retained excerpt invalidate current evidence.
    fs::write(
        f.temp.path().join("repo/main.py"),
        file.replacen("surrounding", "SURROUNDING", 1),
    )?;
    assert_eq!(source_call(&mut f.host, request)["result"]["isError"], true);
    let projection = f.host.operations().project_projection(f.project)?;
    let w = projection
        .work_history
        .iter()
        .find(|w| w.work_item_id == f.work)
        .ok_or("work")?;
    assert_eq!(
        work_answers(w, "en", FixedLocale::English).explanation_state,
        ExplanationState::Current
    );
    // Historical retained read never substitutes the changed filesystem version.
    assert_eq!(
        f.host
            .operations()
            .read_explanation_source(f.project, f.work, f.source)?["observation"]["detail"]["body"],
        mechanism
    );
    f.host
        .operations()
        .delete_work_source_observation(f.project, f.work, f.source)?;
    assert!(f
        .host
        .operations()
        .read_explanation_source(f.project, f.work, f.source)
        .is_err());
    Ok(())
}

/// Each display role must traverse the actual request, grounding and dependency
/// lifecycle. In particular a title-only dependency cannot survive deletion.
#[test]
fn every_reader_unit_is_grounded_atomic_and_invalidated_through_mcp() -> Result<(), Box<dyn Error>>
{
    use ExplanationQuestion::*;
    for role in [
        Heading,
        Synopsis,
        Purpose,
        Observation,
        Comparison,
        ReadingPoint,
        Limits,
    ] {
        let mut f = Fixture::new()?;
        let generation = f.generate()?;
        let read = f.read(&generation, f.source)?;
        let mut valid = response(&generation, &read)?;
        let text = "The observed function returns 7.";
        let citation = citation_for(
            &read,
            "body",
            "return 7",
            text,
            text,
            ExplanationSourceUse::CurrentCode,
        )?;
        valid.paragraphs = vec![ExplanationParagraph {
            question: role,
            text: text.into(),
            evidence_keys: vec!["goal".into()],
            citations: vec![citation],
        }];
        // Partial documents need no invented answers to absent questions.
        let args = f.record_args(&generation, &valid)?;
        success(&mut f.host, args)?;
        let previous = f
            .host
            .operations()
            .privacy_status(f.project)?
            .managed_derived;
        for variant in 0..9 {
            let attempt = f.generate()?;
            f.read(&attempt, f.source)?;
            let mut invalid = valid.clone();
            match variant {
                0 => invalid.paragraphs[0].evidence_keys = vec!["foreign-work-key".into()],
                1 => invalid.paragraphs[0].text.push_str(" changed"), // old claim hash/range no longer binds changed suffix? bind whole below
                2 => invalid.paragraphs[0].citations[0].source_revision += 1,
                3 => invalid.language = "fr".into(),
                4 => invalid.format_version = EXPLANATION_VERSION - 1,
                5 => invalid.format_version = EXPLANATION_VERSION + 1,
                6 => invalid.paragraphs[0].citations[0].source_id = "01".repeat(16),
                7 => {
                    invalid.paragraphs[0].text =
                        "한".repeat(EXPLANATION_PARAGRAPH_CHARACTER_LIMIT + 1)
                }
                _ => invalid.paragraphs[0].evidence_keys.clear(),
            }
            if variant == 1 {
                invalid.paragraphs[0].citations[0].claim_end_byte =
                    invalid.paragraphs[0].text.len();
            }
            let args = f.record_args(&attempt, &invalid)?;
            assert_eq!(
                call(&mut f.host, args)["result"]["isError"],
                true,
                "{role:?}/{variant}"
            );
            assert_eq!(
                previous,
                f.host
                    .operations()
                    .privacy_status(f.project)?
                    .managed_derived
            );
        }
        let projection = f.host.operations().project_projection(f.project)?;
        let w = projection
            .work_history
            .iter()
            .find(|w| w.work_item_id == f.work)
            .ok_or("work")?;
        let answers = work_answers(w, "en", FixedLocale::English);
        assert_eq!(answers.prose.len(), 1);
        assert_eq!(answers.prose[0].question, format!("{role:?}"));
        assert_eq!(answers.source_excerpts[0].text, "return 7");
        if role == Heading {
            assert_eq!(answers.reading_title(), Some(text));
        } else {
            assert_eq!(
                answers.reading_title(),
                None,
                "another unit is not an authored heading"
            );
        }
        f.host
            .operations()
            .delete_work_source_observation(f.project, f.work, f.source)?;
        let projection = f.host.operations().project_projection(f.project)?;
        let w = projection
            .work_history
            .iter()
            .find(|w| w.work_item_id == f.work)
            .ok_or("work")?;
        let answers = work_answers(w, "en", FixedLocale::English);
        assert_eq!(answers.explanation_state, ExplanationState::Deleted);
        assert!(answers.provenance.is_none() && answers.source_excerpts.is_empty());
        assert!(answers.reading_title().is_none() && answers.synopsis().is_none());
    }
    Ok(())
}

#[test]
fn work_source_authoring_uses_verified_metadata_without_certifying_graph_integrity(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let generation = f.generate()?;
    let source = f.read(&generation, f.source)?;
    let analysis = source["observation"]["analysis_snapshot_id"]
        .as_str()
        .ok_or("analysis")?;
    let path = f
        .host
        .operations()
        .layout()
        .analysis_project_dir(f.project)
        .join(format!("{analysis}.json"));
    let manifest: Value = serde_json::from_slice(&fs::read(&path)?)?;
    let blobs = path.parent().ok_or("analysis directory")?.join("blobs");
    let graph = blobs.join(format!(
        "{}.values",
        manifest["values_blob"].as_str().ok_or("values")?
    ));
    let metadata = blobs.join(format!(
        "{}.metadata",
        manifest["metadata_blob"].as_str().ok_or("metadata")?
    ));
    let mut args = f.args("compose");
    args["generation_id"] = generation["generation_id"].clone();
    args["draft"] = json!({"plan_fingerprint":generation["plan"]["fingerprint"],"language":"en",
        "generator":{"host":"control","session":"source-metadata","agent":null,"model":null},
        "paragraphs":[
            {"question":"heading","text":"Inspect the value","evidence_keys":["goal"],"sources":[]},
            {"question":"synopsis","text":"A source observation, not an execution.","evidence_keys":["goal"],"sources":[]},
            {"question":"observation","text":"The inspected function returns 7.","evidence_keys":["goal"],"sources":[
                {"source_id":f.source.to_string(),"field":"body","use_kind":"current_code","start_byte":17,"end_byte":25,"claim":null}]}]});
    let healthy = success(&mut f.host, args.clone())?;
    fs::write(&graph, b"corrupt graph")?;
    let without_graph = success(&mut f.host, args.clone())?;
    assert_eq!(healthy["realization"], without_graph["realization"]);
    let realization = serde_json::from_value(without_graph["realization"].clone())?;
    let record = f.record_args(&generation, &realization)?;
    success(&mut f.host, record.clone())?;
    assert!(f
        .host
        .operations()
        .health(Some(f.project))
        .issues
        .iter()
        .any(|issue| {
            issue.kind == volicord_operations::HealthIssueKind::Corrupt
                && issue.scope.starts_with("derived_analysis:")
        }));
    let previous = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived;
    fs::write(&metadata, b"corrupt metadata")?;
    assert_eq!(call(&mut f.host, args)["result"]["isError"], true);
    assert_eq!(call(&mut f.host, record)["result"]["isError"], true);
    assert_eq!(
        previous,
        f.host
            .operations()
            .privacy_status(f.project)?
            .managed_derived
    );
    assert_eq!(fs::read(graph)?, b"corrupt graph");
    assert_eq!(fs::read(metadata)?, b"corrupt metadata");
    Ok(())
}

#[test]
fn compose_work_name_summary_and_unicode_citations_without_manual_bindings(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let generation = f.generate()?;
    let draft = json!({"plan_fingerprint":generation["plan"]["fingerprint"],"language":"en",
    "generator":{"host":"test","session":"authored-control","agent":null,"model":null},
    "paragraphs":[
        {"question":"heading","text":"Inspect the returned value","evidence_keys":["goal"],"sources":[]},
        {"question":"synopsis","text":"The request is to investigate the value before recommending changes. The retained file returns 7; no execution or completed change is recorded.","evidence_keys":["goal"],"sources":[]},
        {"question":"purpose","text":"값을 확인합니다: return 7.","evidence_keys":["goal"],"sources":[{"source_id":f.source.to_string(),"field":"body","use_kind":"current_code","start_byte":17,"end_byte":25,"claim":null}]}
    ]});
    let mut compose = f.args("compose");
    compose["generation_id"] = generation["generation_id"].clone();
    compose["draft"] = draft;
    // Even Product-bound metadata cannot bypass retrieval in this host request.
    assert_eq!(
        call(&mut f.host, compose.clone())["result"]["isError"],
        true
    );
    f.read(&generation, f.source)?;
    let composed = success(&mut f.host, compose.clone())?;
    assert_eq!(composed["retained"], false);
    assert_eq!(
        composed["realization"]["format_version"],
        volicord_projections::EXPLANATION_VERSION
    );
    let response: ExplanationRealization = serde_json::from_value(composed["realization"].clone())?;
    let args = f.record_args(&generation, &response)?;
    success(&mut f.host, args)?;
    let projection = f
        .host
        .operations()
        .project_projection_selected(f.project, WorkSelector::ExactWork(f.work))?;
    let selected = projection.selected_work.ok_or("selected Work")?;
    assert_eq!(
        work_answers(&selected, "en", FixedLocale::English).reading_title(),
        Some("Inspect the returned value")
    );
    assert!(selected.creation_event.is_some());
    assert!(selected.latest_work_record_event.is_none());
    let previous = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived;
    let next = f.generate()?;
    f.read(&next, f.source)?;
    compose["generation_id"] = next["generation_id"].clone();
    let mut malformed = compose.clone();
    malformed["draft"]["diagrams"] = json!([{"id":"control",
        "title":{"text":"Control","unit":0,"start_byte":0,"end_byte":7},
        "caption_unit":0,"meaning":{"kind":"flow","nodes":[],"relations":[]}}]);
    let refused = call(&mut f.host, malformed);
    assert_eq!(refused["result"]["isError"], true);
    assert!(refused.to_string().contains("meaning.kind"), "{refused}");
    assert!(refused.to_string().contains("flowchart"), "{refused}");
    assert_eq!(
        previous,
        f.host
            .operations()
            .privacy_status(f.project)?
            .managed_derived
    );
    // Split a multibyte claim, then foreign Work/Project and malformed input.
    compose["draft"]["paragraphs"][2]["sources"][0]["claim"] = json!({"start_byte":1,"end_byte":4});
    assert_eq!(
        call(&mut f.host, compose.clone())["result"]["isError"],
        true
    );
    compose["draft"]["paragraphs"][2]["sources"][0]["claim"] = Value::Null;
    compose["work_item_id"] = json!("01".repeat(16));
    assert_eq!(
        call(&mut f.host, compose.clone())["result"]["isError"],
        true
    );
    compose["work_item_id"] = json!(f.work.to_string());
    compose["project_id"] = json!("01".repeat(16));
    assert_eq!(call(&mut f.host, compose)["result"]["isError"], true);
    assert_eq!(
        previous,
        f.host
            .operations()
            .privacy_status(f.project)?
            .managed_derived
    );
    // Fresh record-only production remains possible after detailed code disappears.
    f.host
        .operations()
        .delete_work_source_observation(f.project, f.work, f.source)?;
    let current = f
        .host
        .operations()
        .project_projection_selected(f.project, WorkSelector::ExactWork(f.work))?;
    assert_eq!(
        current.selected_work.ok_or("work")?.reading.explanations[0].state,
        ExplanationState::Deleted
    );
    let fresh = f.generate()?;
    let mut record_only = f.args("compose");
    record_only["generation_id"] = fresh["generation_id"].clone();
    let mut draft = json!({"plan_fingerprint":fresh["plan"]["fingerprint"],"language":"en",
    "generator":{"host":"test","session":"fresh-record-only","agent":null,"model":null},
    "paragraphs":[
        {"question":"heading","text":"Investigate value before a change","evidence_keys":["goal"],"sources":[]},
        {"question":"synopsis","text":"The user requested an investigation before recommending a change. No Checkpoint records an approach or result yet; technical evidence is unavailable.","evidence_keys":["goal"],"sources":[]}
    ]});
    record_only["draft"] = draft.clone();
    let fresh_composed = success(&mut f.host, record_only.clone())?;
    let response = serde_json::from_value(fresh_composed["realization"].clone())?;
    let args = f.record_args(&fresh, &response)?;
    success(&mut f.host, args)?;
    let current = f
        .host
        .operations()
        .project_projection_selected(f.project, WorkSelector::ExactWork(f.work))?;
    assert_eq!(
        work_answers(
            &current.selected_work.ok_or("work")?,
            "en",
            FixedLocale::English
        )
        .reading_title(),
        Some("Investigate value before a change")
    );
    // Missing name cannot be admitted as normal Work composition.
    let final_request = f.generate()?;
    record_only["generation_id"] = final_request["generation_id"].clone();
    draft["paragraphs"]
        .as_array_mut()
        .ok_or("paragraphs")?
        .remove(0);
    record_only["draft"] = draft;
    assert_eq!(call(&mut f.host, record_only)["result"]["isError"], true);
    // A new recorded outcome invalidates the entire previous realization.
    use volicord_context::*;
    let canonical = f.host.operations().canonical_basis(f.project)?;
    let source = canonical
        .context_items
        .iter()
        .find(|i| i.id == f.work)
        .ok_or("Goal")?
        .source_basis[0];
    let retained_before = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived;
    let mut store = Store::open(f.host.operations().layout().canonical_store())?;
    store.record_checkpoint(
        OperationId::from_bytes([0xac; 16]),
        f.project,
        CheckpointDraft {
            expected_project_revision: canonical.project.revision,
            work_item_id: Some(f.work),
            kind: CheckpointKind::Handoff,
            goal: "Explain value; investigate before recommending a change.".into(),
            work_state: WorkState::Paused,
            state_change: Some("Investigation paused without a recommended change.".into()),
            source_basis: vec![source],
            changed_source_basis: vec![],
            changed_paths: vec![],
            applied_decisions: vec![],
            verification: vec![],
            user_review: UserReviewFact {
                state: UserReviewState::NotRequested,
                source_id: None,
            },
            user_acceptance: UserAcceptanceFact {
                state: UserAcceptanceState::NotRequested,
                source_id: None,
            },
            known_limits: vec![],
            non_goals: vec![],
            open_questions: vec![],
            next_step: "Inspect callers".into(),
            handoff_to: Some("next investigation".into()),
        },
    )?;
    let current = f
        .host
        .operations()
        .project_projection_selected(f.project, WorkSelector::ExactWork(f.work))?;
    let work = current.selected_work.ok_or("Work")?;
    assert_eq!(work.reading.explanations[0].state, ExplanationState::Stale);
    assert!(work_answers(&work, "en", FixedLocale::English)
        .reading_title()
        .is_none());
    assert!(work.latest_work_record_event.is_some());
    assert_eq!(
        retained_before,
        f.host
            .operations()
            .privacy_status(f.project)?
            .managed_derived
    );
    // The previous plan cannot overwrite a prior record after the changed result.
    assert!(f
        .host
        .operations()
        .record_explanation(f.project, ExplanationSubject::Work(f.work), "en", response)
        .is_err());
    assert_eq!(
        retained_before,
        f.host
            .operations()
            .privacy_status(f.project)?
            .managed_derived
    );
    Ok(())
}

#[test]
fn editorial_fragments_are_grounded_before_public_read_and_cannot_survive_source_deletion(
) -> Result<(), Box<dyn Error>> {
    // Source-first expectations precede authored transport controls, not model output.
    // The fixture is a no-change investigation, not an observed repair.
    let mut f = Fixture::new()?;
    let generation = f.generate()?;
    let read = f.read(&generation, f.source)?;
    assert_eq!(
        read["observation"]["detail"]["body"],
        "def value():\n    return 7\n"
    );
    for role in [
        "section_heading",
        "narrative",
        "comparison_condition",
        "comparison_result",
        "flow_step",
        "reading_point",
    ] {
        let selection = json!({"source_id":f.source.to_string(),"field":"body","use_kind":"current_code","start_byte":0,"end_byte":25,"claim":null});
        let fragment = |question: &str, text: &str| json!({"question":question,"text":text,"evidence_keys":["goal"],"sources":[selection.clone()]});
        let mut paragraphs = vec![
            json!({"question":"heading","text":"Investigating a constant return","evidence_keys":["goal"],"sources":[]}),
            json!({"question":"synopsis","text":"Inspect the value before recommending a change; execution remains unobserved.","evidence_keys":["goal"],"sources":[]}),
        ];
        if role == "comparison_condition" || role == "comparison_result" {
            paragraphs.push(fragment(
                "comparison_condition",
                "Calling value without arguments",
            ));
            paragraphs.push(fragment("comparison_result", "The function body returns the literal 7; this is a source reading, not an execution."));
        } else {
            paragraphs.push(fragment(role, "Reading the constant return"));
            if role == "section_heading" {
                paragraphs.push(json!({"question":"narrative","text":"This investigation has no observed execution.","evidence_keys":["goal"],"sources":[]}));
            }
        }
        let mut args = f.args("compose");
        args["generation_id"] = generation["generation_id"].clone();
        args["draft"] = json!({"plan_fingerprint":generation["plan"]["fingerprint"],"language":"en","generator":{"host":"authored-control","session":"source-first","agent":null,"model":null},"paragraphs":paragraphs});
        let composed = success(&mut f.host, args.clone())?;
        let realization: ExplanationRealization =
            serde_json::from_value(composed["realization"].clone())?;
        assert_eq!(
            realization.citations().count(),
            if role.starts_with("comparison_") {
                2
            } else {
                1
            }
        );
        // Malformed pair and a foreign key cannot be admitted by any renderer.
        if role == "comparison_condition" {
            args["draft"]["paragraphs"]
                .as_array_mut()
                .ok_or("units")?
                .pop();
            assert_eq!(call(&mut f.host, args)["result"]["isError"], true);
        }
    }
    // The only technical dependency is on the section label. It still invalidates
    // the complete article: no post-hoc rescue of the title/synopsis.
    let mut args = f.args("compose");
    args["generation_id"] = generation["generation_id"].clone();
    args["draft"] = json!({"plan_fingerprint":generation["plan"]["fingerprint"],"language":"en","generator":{"host":"test","session":"label-only","agent":null,"model":null},"paragraphs":[
        {"question":"heading","text":"Inspect a return","evidence_keys":["goal"],"sources":[]},
        {"question":"synopsis","text":"A no-change investigation; no command was observed.","evidence_keys":["goal"],"sources":[]},
        {"question":"section_heading","text":"The constant return","evidence_keys":["goal"],"sources":[{"source_id":f.source.to_string(),"field":"body","use_kind":"current_code","start_byte":0,"end_byte":25,"claim":null}]},
        {"question":"narrative","text":"No execution was observed in this investigation.","evidence_keys":["goal"],"sources":[]}]});
    let composed = success(&mut f.host, args)?;
    let response: ExplanationRealization = serde_json::from_value(composed["realization"].clone())?;
    // A heading-only skeleton is not an authored section. Rejection is atomic;
    // the same valid generation request remains usable after correction.
    let mut empty = response.clone();
    empty.paragraphs.pop();
    let bad = f.record_args(&generation, &empty)?;
    assert_eq!(call(&mut f.host, bad)["result"]["isError"], true);
    let args = f.record_args(&generation, &response)?;
    success(&mut f.host, args)?;
    f.host
        .operations()
        .delete_work_source_observation(f.project, f.work, f.source)?;
    let projection = f
        .host
        .operations()
        .project_projection_selected(f.project, WorkSelector::ExactWork(f.work))?;
    let work = projection.selected_work.ok_or("work")?;
    let answers = work_answers(&work, "en", FixedLocale::English);
    assert!(answers.reading_title().is_none());
    assert!(answers
        .prose
        .iter()
        .all(|p| p.role != AnswerRole::GeneratedInterpretation));
    Ok(())
}

#[test]
fn verification_report_is_a_public_read_without_a_generation_request() -> Result<(), Box<dyn Error>>
{
    let mut f = Fixture::new()?;
    let analysis = f
        .host
        .operations()
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    let mut sources = Vec::new();
    for (label, script) in [
        ("observed failure", "raise AssertionError('failed')"),
        ("independent pass", "assert 2 + 2 == 4"),
    ] {
        sources.push(
            f.host
                .operations()
                .run_work_command(volicord_operations::WorkCommandRequest {
                    project_id: f.project,
                    work_item_id: f.work,
                    analysis_snapshot_id: analysis,
                    command_label: label.into(),
                    program: "python3".into(),
                    arguments: vec!["-B".into(), "-c".into(), script.into()],
                    timeout: std::time::Duration::from_secs(3),
                    retain_seconds: 3600,
                })?
                .source_id,
        );
    }
    let before = f
        .host
        .operations()
        .privacy_status(f.project)?
        .managed_derived;
    let args = f.args("verification");
    let read = success(&mut f.host, args.clone())?;
    assert_eq!(read["read_only"], true);
    assert!(read["verification_report"]["checks"]
        .as_array()
        .ok_or("checks")?
        .is_empty());
    let runs = read["verification_report"]["executions"]
        .as_array()
        .ok_or("executions")?;
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0]["source_id"], sources[0].to_string());
    assert_eq!(runs[0]["exit_code"], 1);
    assert_eq!(runs[1]["source_id"], sources[1].to_string());
    assert_eq!(runs[1]["exit_code"], 0);
    assert_eq!(runs[0]["observation"]["state"], "observed");
    assert_eq!(runs[1]["assertion_result"]["state"], "not_observed");
    let mut wrong = args;
    wrong["work_item_id"] = json!("01".repeat(16));
    assert_eq!(call(&mut f.host, wrong)["result"]["isError"], true);
    assert_eq!(
        before,
        f.host
            .operations()
            .privacy_status(f.project)?
            .managed_derived
    );
    Ok(())
}

fn produce(
    f: &mut Fixture,
    scope: &str,
    language: &str,
    reason: &str,
) -> Result<Value, Box<dyn Error>> {
    let mut args = f.args("produce");
    args["scope"] = json!(scope);
    args["language"] = json!(language);
    args["reason"] = json!(reason);
    success(&mut f.host, args)
}
#[test]
fn work_production_reviews_each_material_command_output_mode() -> Result<(), Box<dyn Error>> {
    let mut fixture = Fixture::new()?;
    for language in ["en", "ko"] {
        let generation = produce(&mut fixture, "article", language, "initiation")?;
        let instructions = generation["next_action"]
            .as_str()
            .ok_or("Work article production instructions")?;
        assert!(instructions.contains("default display and flag-selected format"));
        assert!(
            instructions.contains("diagnostic prefixes, output streams, structure and exit status")
        );
    }
    Ok(())
}

fn production_status(
    f: &mut Fixture,
    scope: &str,
    language: &str,
) -> Result<Value, Box<dyn Error>> {
    let mut args = f.args("status");
    args["scope"] = json!(scope);
    args["language"] = json!(language);
    success(&mut f.host, args)
}
fn production_draft(generation: &Value, scope: &str, text: &str) -> Value {
    json!({"plan_fingerprint":generation["plan"]["fingerprint"],"language":generation["plan"]["requested_language"],
        "generator":{"host":"authored-control","session":"production","agent":null,"model":null},
        "paragraphs":[{"question":if scope=="name" {"heading"} else {"synopsis"},"text":text,
        "evidence_keys":generation["plan"]["evidence"].as_array().unwrap().iter().map(|e|e["key"].clone()).collect::<Vec<_>>(),"sources":[]}]})
}
fn publish_production(
    f: &mut Fixture,
    generation: &Value,
    scope: &str,
    text: &str,
) -> Result<Value, Box<dyn Error>> {
    let mut args = f.args("compose");
    args["scope"] = json!(scope);
    args["generation_id"] = generation["generation_id"].clone();
    args["draft"] = production_draft(generation, scope, text);
    let composed = success(&mut f.host, args)?;
    if scope == "summary" {
        let mut review = f.args("review");
        review["scope"] = json!(scope);
        review["generation_id"] = generation["generation_id"].clone();
        review["realization"] = composed["realization"].clone();
        review["comparison_article_publication"] =
            generation["comparison_article_publication"].clone();
        review["checks"] = json!(generation["reader_review_obligations"].as_array().ok_or("summary obligations")?.iter().map(|obligation| json!({"obligation":obligation,"outcome":"addressed","rationale":"The fixture synopsis matches the exact prepared record and the available article scope.","unit_indices":[0]})).collect::<Vec<_>>());
        success(&mut f.host, review)?;
    }
    let mut args = f.args("record");
    args["scope"] = json!(scope);
    args["generation_id"] = generation["generation_id"].clone();
    args["realization"] = composed["realization"].clone();
    success(&mut f.host, args)
}

#[test]
fn summary_handoff_review_tracks_exact_same_language_article_without_hiding_the_summary(
) -> Result<(), Box<dyn Error>> {
    use volicord_projections::{ExplanationGenerator, ExplanationParagraph, ExplanationQuestion};
    let mut f = Fixture::new()?;
    let ops = LocalOperations::new(f.host.operations().layout().clone());
    let (project, work) = (f.project, f.work);
    let canonical = ops.canonical_basis(project)?;
    let article = ExplanationSubject::Work(work);
    let publish_article = |language: &str, wording: &str| -> Result<String, Box<dyn Error>> {
        let plan = ops.prepare_explanation(project, article, language)?;
        let result = ops.record_explanation(
            project,
            article,
            language,
            ExplanationRealization {
                format_kind: volicord_projections::EXPLANATION_KIND.into(),
                format_version: volicord_projections::EXPLANATION_VERSION,
                plan_fingerprint: plan.fingerprint,
                language: language.into(),
                generator: ExplanationGenerator {
                    host: "fixture".into(),
                    session: "comparison".into(),
                    agent: None,
                    model: None,
                },
                paragraphs: vec![ExplanationParagraph {
                    question: ExplanationQuestion::Synopsis,
                    text: wording.into(),
                    evidence_keys: vec!["goal".into()],
                    citations: vec![],
                }],
                diagrams: Vec::new(),
            },
        )?;
        Ok(result.publication_id.ok_or("current Article ID")?)
    };
    let name = "The requested investigation remains open.";
    let opening = produce(&mut f, "summary", "en", "initiation")?;
    let mut attempt = f.args("compose");
    attempt["scope"] = json!("summary");
    attempt["generation_id"] = opening["generation_id"].clone();
    attempt["draft"] = production_draft(&opening, "summary", name);
    let composed = success(&mut f.host, attempt)?;
    let mut attempt = f.args("record");
    attempt["scope"] = json!("summary");
    attempt["generation_id"] = opening["generation_id"].clone();
    attempt["realization"] = composed["realization"].clone();
    assert_eq!(call(&mut f.host, attempt)["result"]["isError"], true);
    let original = publish_production(&mut f, &opening, "summary", name)?;
    assert_eq!(
        production_status(&mut f, "summary", "en")?["content_complete"],
        true
    );
    publish_article("ko", "요청한 조사는 남아 있습니다.")?;
    assert_eq!(
        production_status(&mut f, "summary", "en")?["content_complete"],
        true
    );
    let first = publish_article("en", "Investigate the requested behavior.")?;
    let status = production_status(&mut f, "summary", "en")?;
    assert_eq!(status["comparison_article_publication"], first);
    assert_eq!(status["publication_id"], original["publication_id"]);
    assert_eq!(status["content_complete"], false);
    assert_eq!(status["reader_review_required"], true);
    let read = ops.read_explanation_page(
        f.project,
        ExplanationSubject::WorkSummary(f.work),
        "en",
        0,
        None,
    )?;
    assert_eq!(read["publication_id"], original["publication_id"]);
    let stale_review = produce(&mut f, "summary", "en", "refinement")?;
    assert_eq!(stale_review["comparison_article_publication"], first);
    let updated = publish_article("en", "The requested investigation is still open.")?;
    assert!(publish_production(&mut f, &stale_review, "summary", name).is_err());
    let final_review = produce(&mut f, "summary", "en", "refinement")?;
    assert_eq!(final_review["comparison_article_publication"], updated);
    publish_production(&mut f, &final_review, "summary", name)?;
    let status = production_status(&mut f, "summary", "en")?;
    assert_eq!(
        status["reader_review"]["comparison_article_publication"],
        updated
    );
    assert_eq!(status["content_complete"], true);
    let replacement = publish_article("en", "The investigation is still an open work item.")?;
    assert_ne!(replacement, updated);
    assert_eq!(
        production_status(&mut f, "summary", "en")?["reader_review_required"],
        true
    );
    assert_eq!(canonical, ops.canonical_basis(f.project)?);
    Ok(())
}

#[test]
fn ordinary_production_skips_unchanged_recovers_restart_and_keeps_scope_language_authority(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    assert_eq!(production_status(&mut f, "name", "ko")?["state"], "needed");
    let canonical = f.host.operations().canonical_basis(f.project)?;
    let name = produce(&mut f, "name", "ko", "initiation")?;
    assert_eq!(name["generation_status"], "awaiting_host_interpretation");
    assert!(name["production_id"].is_string());
    assert_eq!(
        production_status(&mut f, "name", "ko")?["live_request"],
        true
    );
    let layout = f.host.operations().layout().clone();
    f.host = HostAdapter::new(LocalOperations::new(layout));
    assert_eq!(
        production_status(&mut f, "name", "ko")?["state"],
        "resume_required"
    );
    let mut old = f.args("compose");
    old["scope"] = json!("name");
    old["generation_id"] = name["generation_id"].clone();
    old["draft"] = production_draft(&name, "name", "값 보존 조사");
    assert_eq!(call(&mut f.host, old)["result"]["isError"], true);
    let retry = produce(&mut f, "name", "ko", "initiation")?;
    let published = publish_production(&mut f, &retry, "name", "값 보존 조사")?;
    assert_eq!(
        production_status(&mut f, "name", "ko")?["state"],
        "complete"
    );
    let before = f.host.operations().privacy_status(f.project)?;
    for _ in 0..3 {
        assert_eq!(
            produce(&mut f, "name", "ko", "progress")?["generation_status"],
            "skipped_unchanged_basis"
        );
        assert_eq!(production_status(&mut f, "name", "en")?["state"], "needed");
        assert_eq!(
            production_status(&mut f, "summary", "ko")?["state"],
            "needed"
        );
    }
    assert_eq!(before, f.host.operations().privacy_status(f.project)?);
    assert_eq!(canonical, f.host.operations().canonical_basis(f.project)?);
    let refined = produce(&mut f, "name", "ko", "refinement")?;
    let mut fail = f.args("fail");
    fail["scope"] = json!("name");
    fail["generation_id"] = refined["generation_id"].clone();
    fail["failure"] = json!("interrupted");
    let failed = success(&mut f.host, fail)?;
    assert_eq!(failed["state"], "failed");
    assert_eq!(failed["read_only"], false);
    assert_eq!(failed["metadata_written"], true);
    assert_eq!(production_status(&mut f, "name", "ko")?["read_only"], true);
    // A failed refinement leaves the previous independent publication readable.
    let page = f.host.operations().read_explanation_page(
        f.project,
        ExplanationSubject::WorkName(f.work),
        "ko",
        0,
        None,
    )?;
    assert_eq!(page["publication_id"], published["publication_id"]);
    let retry = produce(&mut f, "name", "ko", "progress")?;
    assert_ne!(retry["generation_id"], Value::Null);
    let published2 = publish_production(&mut f, &retry, "name", "반환 값 보존 조사")?;
    assert_ne!(published["publication_id"], published2["publication_id"]);
    // An old in-process attempt cannot replace a newer production intention.
    let superseded = produce(&mut f, "summary", "ko", "initiation")?;
    let current = produce(&mut f, "summary", "ko", "progress")?;
    assert!(publish_production(
        &mut f,
        &superseded,
        "summary",
        "요청된 조사이며 결과는 아직 보고되지 않았습니다."
    )
    .is_err());
    publish_production(
        &mut f,
        &current,
        "summary",
        "값 보존 여부를 조사할 예정이며 아직 결과는 보고되지 않았습니다.",
    )?;
    // Complete public MCP reassembly uses the actual publication, no write or renewal.
    let before = f.host.operations().privacy_status(f.project)?;
    let mut next = 0;
    let mut fingerprint = Value::Null;
    let mut chunks = String::new();
    loop {
        let mut args = json!({"action":"page","project_id":f.project.to_string(),"subject_kind":"work_name","subject_id":f.work.to_string(),"language":"ko","offset":next});
        if next > 0 {
            args["expected_fingerprint"] = fingerprint.clone();
        }
        let reply=f.host.handle(json!({"jsonrpc":"2.0","id":77,"method":"tools/call","params":{"name":"explanation_read","arguments":args}})).ok_or("reply")?;
        assert_eq!(reply["result"]["isError"], false, "{reply}");
        let page = &reply["result"]["structuredContent"];
        chunks.push_str(page["chunk"].as_str().ok_or("chunk")?);
        fingerprint = page["fingerprint"].clone();
        if page["state"] == "complete" {
            break;
        }
        next = page["next_offset"].as_u64().ok_or("next")?;
    }
    let document: Value = serde_json::from_str(&chunks)?;
    assert!(document.to_string().contains("반환 값 보존 조사"));
    assert_eq!(before, f.host.operations().privacy_status(f.project)?);
    Ok(())
}

#[test]
fn resuming_work_exposes_previously_published_languages_after_basis_change(
) -> Result<(), Box<dyn Error>> {
    use volicord_context::{
        CheckpointDraft, CheckpointKind, OperationId, Store, UserAcceptanceFact,
        UserAcceptanceState, UserReviewFact, UserReviewState, WorkState,
    };
    let mut f = Fixture::new()?;
    let mut editions = f.args("editions");
    editions["scope"] = json!("summary");
    for (language, text) in [("en", "Investigate the value"), ("ko", "반환 값 조사")] {
        let generation = produce(&mut f, "summary", language, "initiation")?;
        publish_production(&mut f, &generation, "summary", text)?;
    }
    let before = f.host.operations().canonical_basis(f.project)?;
    assert_eq!(
        success(&mut f.host, editions.clone())?["published_languages"],
        json!(["en", "ko"])
    );
    {
        let mut store = Store::open(f.host.operations().layout().canonical_store())?;
        store.record_checkpoint(
            OperationId::from_bytes([0xc1; 16]),
            f.project,
            CheckpointDraft {
                expected_project_revision: before.project.revision,
                work_item_id: Some(f.work),
                kind: CheckpointKind::Handoff,
                goal: "Investigate the value".into(),
                work_state: WorkState::Paused,
                state_change: Some("The investigation is recorded and ready for follow-up.".into()),
                source_basis: vec![f.source],
                changed_source_basis: vec![],
                changed_paths: vec![],
                applied_decisions: vec![],
                verification: vec![],
                user_review: UserReviewFact {
                    state: UserReviewState::NotRequested,
                    source_id: None,
                },
                user_acceptance: UserAcceptanceFact {
                    state: UserAcceptanceState::NotRequested,
                    source_id: None,
                },
                known_limits: vec![],
                non_goals: vec![],
                open_questions: vec![],
                next_step: "Read the captured result.".into(),
                handoff_to: Some("result review".into()),
            },
        )?;
    }
    let generation = produce(&mut f, "summary", "en", "boundary")?;
    publish_production(
        &mut f,
        &generation,
        "summary",
        "The recorded investigation is paused.",
    )?;
    let checkpoint_basis = f.host.operations().canonical_basis(f.project)?;
    let privacy = f.host.operations().privacy_status(f.project)?;
    assert_eq!(
        success(&mut f.host, editions.clone())?["published_languages"],
        json!(["en", "ko"])
    );
    assert_eq!(
        production_status(&mut f, "summary", "ko")?["state"],
        "basis_changed"
    );
    assert!(f
        .host
        .operations()
        .read_explanation_page(
            f.project,
            ExplanationSubject::WorkSummary(f.work),
            "ko",
            0,
            None
        )
        .is_err());
    let mut after = editions.clone();
    after["after_language"] = json!("en");
    assert_eq!(
        success(&mut f.host, after)?["published_languages"],
        json!(["ko"])
    );
    let mut article = editions.clone();
    article["scope"] = json!("article");
    assert_eq!(
        success(&mut f.host, article)?["published_languages"],
        json!([])
    );
    assert_eq!(
        checkpoint_basis,
        f.host.operations().canonical_basis(f.project)?
    );
    assert_eq!(privacy, f.host.operations().privacy_status(f.project)?);
    let generation = produce(&mut f, "summary", "ko", "boundary")?;
    let new_edition =
        publish_production(&mut f, &generation, "summary", "조사를 일시 중지했습니다.")?;
    let response = f.host.operations().read_explanation_page(
        f.project,
        ExplanationSubject::WorkSummary(f.work),
        "ko",
        0,
        None,
    )?;
    assert_eq!(response["publication_id"], new_edition["publication_id"]);
    Ok(())
}

#[test]
fn ordinary_goal_handoff_keeps_same_project_works_distinct_without_hidden_production(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let retained = f.host.operations().privacy_status(f.project)?;
    let args = json!({"project_id":f.project.to_string(),"role":"goal","work_transition":"start_new",
        "user_turn":"Inspect caller forwarding without altering the value function.","statement":"Inspect caller forwarding without altering the value function."});
    let reply=f.host.handle(json!({"jsonrpc":"2.0","id":90,"method":"tools/call","params":{"name":"context_record","arguments":args}})).ok_or("reply")?;
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    let response = &reply["result"]["structuredContent"];
    assert_eq!(response["explanation_production"]["action"], "produce");
    assert_eq!(response["explanation_production"]["reason"], "initiation");
    assert_eq!(
        response["explanation_production"]["inspect_editions"]["arguments"]["action"],
        "editions"
    );
    assert_eq!(retained, f.host.operations().privacy_status(f.project)?);
    let first = f.work;
    let generation = produce(&mut f, "name", "en", "initiation")?;
    publish_production(
        &mut f,
        &generation,
        "name",
        "Investigate the returned value",
    )?;
    f.work = f
        .host
        .operations()
        .canonical_basis(f.project)?
        .context_items
        .iter()
        .find(|c| c.id.to_string() == response["context_item_id"].as_str().unwrap_or_default())
        .ok_or("Work")?
        .id;
    assert_ne!(first, f.work);
    let generation = produce(&mut f, "name", "en", "initiation")?;
    // A current request for another scope/Work/language cannot be substituted.
    let mut wrong = f.args("compose");
    wrong["scope"] = json!("summary");
    wrong["generation_id"] = generation["generation_id"].clone();
    wrong["draft"] = production_draft(&generation, "name", "Inspect caller forwarding");
    assert_eq!(call(&mut f.host, wrong)["result"]["isError"], true);
    let mut foreign = f.args("compose");
    foreign["work_item_id"] = json!(first.to_string());
    foreign["scope"] = json!("name");
    foreign["generation_id"] = generation["generation_id"].clone();
    foreign["draft"] = production_draft(&generation, "name", "Inspect caller forwarding");
    assert_eq!(call(&mut f.host, foreign)["result"]["isError"], true);
    let mut foreign = f.args("compose");
    foreign["scope"] = json!("name");
    foreign["generation_id"] = generation["generation_id"].clone();
    foreign["draft"] = production_draft(&generation, "name", "Inspect caller forwarding");
    foreign["draft"]["language"] = json!("ko");
    assert_eq!(call(&mut f.host, foreign)["result"]["isError"], true);
    publish_production(&mut f, &generation, "name", "Inspect caller forwarding")?;
    let projection = f.host.operations().project_projection(f.project)?;
    let names = projection
        .work_history
        .iter()
        .filter_map(|w| {
            work_answers(w, "en", FixedLocale::English)
                .card_name()
                .map(|s| s.to_owned())
        })
        .collect::<Vec<_>>();
    assert!(names.contains(&"Inspect caller forwarding".to_owned()));
    assert!(names.contains(&"Investigate the returned value".to_owned()));
    Ok(())
}

#[test]
fn normal_article_production_requires_an_actual_diagram_assessment_and_preserves_incomplete_outcomes(
) -> Result<(), Box<dyn Error>> {
    let mut f = Fixture::new()?;
    let canonical = f.host.operations().canonical_basis(f.project)?;
    let workflow = f.host.operations().workflow_after_recall(f.project)?;
    assert!(workflow.blocks_ordinary_work);
    let generation = produce(&mut f, "article", "en", "boundary")?;
    let read = f.read(&generation, f.source)?;
    let realized = response(&generation, &read)?;
    let args = f.record_args(&generation, &realized)?;
    let before = f.host.operations().privacy_status(f.project)?;
    let rejected = call(&mut f.host, args.clone());
    assert_eq!(rejected["result"]["isError"], true, "{rejected}");
    assert!(rejected.to_string().contains("diagram assessment"));
    assert_eq!(before, f.host.operations().privacy_status(f.project)?);
    let mut assess = f.args("assess");
    assess["generation_id"] = generation["generation_id"].clone();
    assess["assessment"] = json!({"outcome":"authored","rationale":"The intended illustration compares the function with its returned constant."});
    let assessed = success(&mut f.host, assess.clone())?;
    assert_eq!(assessed["read_only"], false);
    assert_eq!(assessed["metadata_written"], true);
    // A declared authored outcome cannot hide an empty figure list.
    assert_eq!(call(&mut f.host, args.clone())["result"]["isError"], true);
    assess["assessment"] = json!({"outcome":"not_needed","rationale":"The reader question is only whether this one expression returns a constant. The exact single return statement and concise prose answer it; there is no relational or temporal explanation requiring a figure."});
    success(&mut f.host, assess)?;
    assert_eq!(
        call(&mut f.host, args.clone())["result"]["isError"],
        true,
        "diagram-only assessment cannot complete reader review"
    );
    let mut reader = f.args("review");
    reader["generation_id"] = generation["generation_id"].clone();
    reader["realization"] = serde_json::to_value(&realized)?;
    reader["checks"] = json!(generation["reader_review_obligations"].as_array().ok_or("reader inventory")?.iter().map(|id|json!({"obligation":id,"outcome":"addressed","rationale":"Controlled single-expression Source fixture; this active-host declaration is not an independent meaning or Human verdict.","unit_indices":if id == "language_review" || id == "state_and_next_action" {(0..realized.paragraphs.len()).collect::<Vec<_>>()}else{vec![0]}})).collect::<Vec<_>>());
    success(&mut f.host, reader)?;
    success(&mut f.host, args)?;
    let status = production_status(&mut f, "article", "en")?;
    assert_eq!(status["content_complete"], true);
    assert_eq!(status["diagram_assessment"]["outcome"], "not_needed");
    assert_eq!(canonical, f.host.operations().canonical_basis(f.project)?);
    assert_eq!(
        workflow,
        f.host.operations().workflow_after_recall(f.project)?
    );
    let generation = produce(&mut f, "article", "en", "refinement")?;
    // An exact valid realization from the previous generation carries no
    // Source-reading authority into this one, even on an unchanged plan.
    let mut borrowed = f.args("review");
    borrowed["generation_id"] = generation["generation_id"].clone();
    borrowed["realization"] = serde_json::to_value(&realized)?;
    borrowed["checks"] = json!(generation["reader_review_obligations"].as_array().ok_or("reader inventory")?.iter().map(|id|json!({"obligation":id,"outcome":"addressed","rationale":"Adversarial attempt to reuse the preceding request's Source retrieval.","unit_indices":(0..realized.paragraphs.len()).collect::<Vec<_>>()})).collect::<Vec<_>>());
    let before = f.host.operations().privacy_status(f.project)?;
    assert_eq!(call(&mut f.host, borrowed)["result"]["isError"], true);
    assert_eq!(before, f.host.operations().privacy_status(f.project)?);
    let read = f.read(&generation, f.source)?;
    let realized = response(&generation, &read)?;
    let mut assess = f.args("assess");
    assess["generation_id"] = generation["generation_id"].clone();
    assess["assessment"] = json!({"outcome":"insufficient_evidence","rationale":"A wider caller-order explanation was considered, but the caller was not observed; the retained function alone cannot establish that order. The prose remains limited to the actual function."});
    success(&mut f.host, assess.clone())?;
    let mut wrong = assess;
    wrong["work_item_id"] = json!("01".repeat(16));
    assert_eq!(call(&mut f.host, wrong)["result"]["isError"], true);
    let args = f.record_args(&generation, &realized)?;
    let mut reader = f.args("review");
    reader["generation_id"] = generation["generation_id"].clone();
    reader["realization"] = serde_json::to_value(&realized)?;
    reader["checks"] = json!(generation["reader_review_obligations"].as_array().ok_or("reader inventory")?.iter().map(|id|json!({"obligation":id,"outcome":"insufficient_evidence","rationale":"The wider caller meaning remains unobserved in this controlled Source fixture.","unit_indices":if id == "language_review" {(0..realized.paragraphs.len()).collect::<Vec<_>>()}else{vec![0]}})).collect::<Vec<_>>());
    success(&mut f.host, reader)?;
    success(&mut f.host, args)?;
    let status = production_status(&mut f, "article", "en")?;
    assert_eq!(status["content_complete"], false);
    assert_eq!(
        status["diagram_assessment"]["outcome"],
        "insufficient_evidence"
    );
    // Explicitly incomplete figures do not cause automatic repeated prose cost.
    let before = f.host.operations().privacy_status(f.project)?;
    assert_eq!(
        produce(&mut f, "article", "en", "progress")?["generation_status"],
        "skipped_unchanged_basis"
    );
    assert_eq!(before, f.host.operations().privacy_status(f.project)?);
    Ok(())
}
