//! Real executable lifecycle coverage; labeled interpretations test structure only.
#[path = "support/reading_fixture.rs"]
#[allow(dead_code)]
mod reading_fixture;
use serde_json::{json, Value};
use std::process::Command;
use volicord_projections::{EXPLANATION_KIND, EXPLANATION_VERSION};

fn invoke(
    f: &reading_fixture::Fixture,
    args: &[&str],
) -> Result<Value, Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_volicord"))
        .args([
            "--runtime",
            f.operations.layout().root().to_str().ok_or("runtime")?,
            "--project",
            &f.project.to_string(),
            "--json",
        ])
        .args(args)
        .current_dir(&f.repository)
        .output()?;
    assert!(
        output.status.success(),
        "{:?}: {}",
        args,
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}
fn canonical_content(
    f: &reading_fixture::Fixture,
    plan: &volicord_projections::ExplanationPlan,
    evidence: &volicord_projections::ExplanationEvidence,
) -> Result<Value, Box<dyn std::error::Error>> {
    if evidence.content["content_kind"] != "paged_canonical_evidence" {
        return Ok(evidence.content.clone());
    }
    let work = plan.subject.work().ok_or("Work")?.to_string();
    let mut offset = 0;
    let mut fingerprint: Option<String> = None;
    let mut bytes = String::new();
    loop {
        let mut args = vec![
            "work".into(),
            "explain".into(),
            "read-evidence".into(),
            "--work".into(),
            work.clone(),
            "--language".into(),
            plan.requested_language.clone(),
            "--plan-fingerprint".into(),
            plan.fingerprint.clone(),
            "--evidence-key".into(),
            evidence.key.clone(),
            "--offset".into(),
            offset.to_string(),
        ];
        if let Some(ref fingerprint) = fingerprint {
            args.extend(["--expected-fingerprint".into(), fingerprint.clone()]);
        }
        let page = invoke(f, &args.iter().map(String::as_str).collect::<Vec<_>>())?;
        bytes.push_str(page["chunk"].as_str().ok_or("chunk")?);
        fingerprint = Some(
            page["fingerprint"]
                .as_str()
                .ok_or("fingerprint")?
                .to_owned(),
        );
        match page["next_offset"].as_u64() {
            Some(next) => offset = next as usize,
            None => break,
        }
    }
    assert_eq!(
        bytes.len(),
        evidence.content["byte_length"].as_u64().ok_or("length")? as usize
    );
    assert_eq!(
        volicord_projections::explanation_text_hash(&bytes),
        evidence.content["sha256"]
    );
    Ok(serde_json::from_str(&bytes)?)
}
fn contains_answer(value: &Value, kind: &str, state: &str, fingerprint: Option<&str>) -> bool {
    match value {
        Value::Object(fields) => {
            (fields.get("explanation_state") == Some(&json!(state))
                && fingerprint.is_none_or(|fp| {
                    value["provenance"]["fingerprint"] == fp
                        && value["provenance"]["subject"]["kind"] == kind
                }))
                || fields
                    .values()
                    .any(|v| contains_answer(v, kind, state, fingerprint))
        }
        Value::Array(items) => items
            .iter()
            .any(|v| contains_answer(v, kind, state, fingerprint)),
        _ => false,
    }
}
#[test]
fn malformed_author_input_reports_bounded_decoder_causes_without_writing(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let analysis = f
        .operations
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity
        .to_string();
    let work = f.goals["older"].to_string();
    let prepared = invoke(&f, &["work", "explain", "prepare", "--work", &work])?;
    let instructions = prepared["plan"]["instructions"]
        .as_str()
        .ok_or("instructions")?;
    assert!(instructions.contains("meaning.kind: concept/component/flowchart/state/sequence"));
    let canonical = f.operations.canonical_basis(f.project)?;
    let retained = f.operations.privacy_status(f.project)?.managed_derived;
    let base = json!({"plan_fingerprint":prepared["plan"]["fingerprint"],"language":"en",
        "generator":{"host":"control","session":"malformed-input","agent":null,"model":null},
        "paragraphs":[{"question":"heading","text":"Control","evidence_keys":["goal"],"sources":[]}],
        "diagrams":[]});
    for (index, kind, action, invalid, expected) in [
        (0, "work", "compose", "role", "narrative"),
        (1, "repository", "compose", "diagram", "flowchart"),
        (2, "work", "record", "role", "narrative"),
        (3, "work", "compose", "long", "unknown variant"),
    ] {
        let mut draft = base.clone();
        if invalid == "diagram" {
            draft["diagrams"] = json!([{"id":"control","title":{"text":"Control","unit":0,"start_byte":0,"end_byte":7},
                "caption_unit":0,"meaning":{"kind":"flow","nodes":[],"relations":[]}}]);
        } else {
            draft["paragraphs"][0]["question"] = json!(if invalid == "long" {
                format!("{}UNEXPOSED_TAIL", "x\n".repeat(4096))
            } else {
                "architecture".into()
            });
        }
        if action == "record" {
            draft["format_kind"] = json!(EXPLANATION_KIND);
            draft["format_version"] = json!(EXPLANATION_VERSION);
        }
        let input = f._temporary.path().join(format!("malformed-{index}.json"));
        std::fs::write(&input, serde_json::to_vec(&draft)?)?;
        let (selector, identity) = if kind == "repository" {
            ("--analysis", &analysis)
        } else {
            ("--work", &work)
        };
        let result = Command::new(env!("CARGO_BIN_EXE_volicord"))
            .args([
                "--runtime",
                f.operations.layout().root().to_str().ok_or("runtime")?,
                "--project",
                &f.project.to_string(),
                "--json",
                kind,
                "explain",
                action,
                selector,
                identity,
                "--input",
                input.to_str().ok_or("input")?,
            ])
            .output()?;
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        let error = String::from_utf8(result.stderr)?;
        assert!(
            error.contains("unknown variant") && error.contains(expected),
            "{error}"
        );
        assert!(error.len() < 1024 && !error.contains("UNEXPOSED_TAIL"));
        assert_eq!(canonical, f.operations.canonical_basis(f.project)?);
        assert_eq!(
            retained,
            f.operations.privacy_status(f.project)?.managed_derived
        );
    }
    Ok(())
}

#[test]
fn actual_work_and_decision_prepare_record_delete_readback(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let before = f.operations.canonical_basis(f.project)?;
    for (kind, selector, id, read, questions) in [
        (
            "work",
            "--work",
            f.goals["relay"].to_string(),
            "status",
            vec![
                "purpose",
                "reported_change",
                "expected_effect",
                "verification",
                "next_step",
            ],
        ),
        (
            "decision",
            "--decision",
            f.decisions["project"].to_string(),
            "decisions",
            vec![
                "user_rationale",
                "recommendation",
                "consequences",
                "applicability",
            ],
        ),
    ] {
        for language in ["en", "ko"] {
            let prepared = invoke(
                &f,
                &[
                    kind,
                    "explain",
                    "prepare",
                    selector,
                    &id,
                    "--language",
                    language,
                ],
            )?;
            let plan = &prepared["plan"];
            assert_eq!(prepared["operation"], "explanation_prepare");
            let keys: Vec<_> = plan["evidence"]
                .as_array()
                .ok_or("evidence")?
                .iter()
                .map(|e| e["key"].clone())
                .collect();
            let response = json!({"format_kind":"volicord_explanation", "format_version":volicord_projections::EXPLANATION_VERSION,"diagrams":[],
                "plan_fingerprint":plan["fingerprint"], "language":language,
                "generator":{"host":"cli-lifecycle-test","session":"synthetic","agent":null,"model":null},
                "paragraphs":questions.iter().map(|q| json!({"question":q,"citations":[],
                    "text":format!("Labeled lifecycle fixture {q}"),"evidence_keys":keys})).collect::<Vec<_>>()});
            let input = f._temporary.path().join("response.json");
            std::fs::write(&input, serde_json::to_vec(&response)?)?;
            let recorded = invoke(
                &f,
                &[
                    kind,
                    "explain",
                    "record",
                    selector,
                    &id,
                    "--language",
                    language,
                    "--input",
                    input.to_str().ok_or("input")?,
                ],
            )?;
            assert_eq!(recorded["operation"], "explanation_record");
            assert_eq!(recorded["explanation"]["realization"], response);
            let readback = invoke(&f, &[read, "--language", language])?;
            assert!(
                contains_answer(&readback, kind, "current", plan["fingerprint"].as_str()),
                "{readback}"
            );
            let mut bad = response;
            bad["plan_fingerprint"] = json!("sha256:".to_owned() + &"0".repeat(64));
            std::fs::write(&input, serde_json::to_vec(&bad)?)?;
            let rejected = Command::new(env!("CARGO_BIN_EXE_volicord"))
                .args([
                    "--runtime",
                    f.operations.layout().root().to_str().ok_or("runtime")?,
                    "--project",
                    &f.project.to_string(),
                    "--json",
                    kind,
                    "explain",
                    "record",
                    selector,
                    &id,
                    "--language",
                    language,
                    "--input",
                    input.to_str().ok_or("input")?,
                ])
                .output()?;
            assert!(!rejected.status.success());
            assert_ne!(
                rejected.status.code(),
                Some(2),
                "must be Product rejection, not parser error"
            );
        }
        let deleted = invoke(&f, &[kind, "explain", "delete", selector, &id])?;
        assert_eq!(deleted["operation"], "explanation_delete");
        for language in ["en", "ko"] {
            let readback = invoke(&f, &[read, "--language", language])?;
            assert!(!readback.to_string().contains("Labeled lifecycle fixture"));
        }
    }
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    Ok(())
}

#[test]
fn campaign_explanations_preserve_corrected_history() -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::explanation_size_scenario(
        "metadata_heavy",
    )?)?;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .ok_or("crates")?
        .parent()
        .ok_or("workspace root")?;
    let head = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output()?;
    assert!(head.status.success());
    // Pin executable bytes against concurrent support builds in Cargo target.
    let binary = f._temporary.path().join("volicord");
    std::fs::copy(env!("CARGO_BIN_EXE_volicord"), &binary)?;
    let config = json!({"binary": binary,
        "runtime": f.operations.layout().root(), "repository": f.repository,
        "project": f.project.to_string(), "work": f.goals["relay"].to_string(),
        "decision": f.decisions["project"].to_string(),
        "candidate_head": String::from_utf8(head.stdout)?.trim()});
    let output = Command::new("python3")
        .arg(root.join("validation/dogfood/explanation_product_support.py"))
        .arg(serde_json::to_string(&config)?)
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
fn work_preparation_keeps_change_meaning_before_later_verification_report(
) -> Result<(), Box<dyn std::error::Error>> {
    use volicord_projections::ExplanationSubject;
    let f = reading_fixture::fixture()?;
    let work = f.goals["older"];
    let before = f.operations.canonical_basis(f.project)?;
    let plan = f
        .operations
        .prepare_explanation(f.project, ExplanationSubject::Work(work), "en")?;
    let reports = plan
        .evidence
        .iter()
        .filter(|e| e.key.starts_with("change:"))
        .collect::<Vec<_>>();
    assert!(reports.len() >= 2);
    for checkpoint in before.checkpoint_history.iter().filter(|c| {
        c.work_item_id == Some(work)
            && c.state_change
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
    }) {
        let evidence = reports
            .iter()
            .find(|e| e.identity == checkpoint.id.to_string())
            .ok_or("lost same-Work change report")?;
        assert_eq!(
            canonical_content(&f, &plan, evidence)?["reported_change"],
            serde_json::json!(checkpoint.state_change)
        );
        assert_eq!(evidence.revision, checkpoint.revision);
        assert_eq!(evidence.field, "state_change");
        assert_eq!(
            evidence.sources,
            checkpoint
                .source_basis
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        );
    }
    assert!(!reports.iter().any(|e| before
        .checkpoint_history
        .iter()
        .any(|c| c.id.to_string() == e.identity && c.work_item_id != Some(work))));
    let scopes = plan
        .evidence
        .iter()
        .filter(|e| e.key.starts_with("change_scope:"))
        .map(|e| canonical_content(&f, &plan, e))
        .collect::<Result<Vec<_>, _>>()?;
    assert!(scopes.iter().any(|value| value["paths"]
        .as_array()
        .is_some_and(|paths| !paths.is_empty())));
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    let decision = f.operations.prepare_explanation(
        f.project,
        ExplanationSubject::Decision(f.decisions["explicit"]),
        "en",
    )?;
    assert!(decision
        .evidence
        .iter()
        .find(|e| e.key == "user_rationale")
        .ok_or("user reason")?
        .content
        .is_null());
    assert!(decision
        .evidence
        .iter()
        .find(|e| e.key == "choice")
        .ok_or("choice")?
        .content["chosen_alternative_key"]
        .is_string());
    assert!(decision
        .evidence
        .iter()
        .find(|e| e.key == "recommendation")
        .ok_or("recommendation")?
        .content["rationale"]
        .is_string());
    Ok(())
}

#[test]
fn decision_compose_cli_binds_recorded_reason_without_json_hash_authoring(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let id = f.decisions["explicit"].to_string();
    let prepare = invoke(
        &f,
        &[
            "decision",
            "explain",
            "prepare",
            "--decision",
            &id,
            "--language",
            "en",
        ],
    )?;
    let plan = &prepare["plan"];
    assert!(plan["evidence"]
        .as_array()
        .ok_or("evidence")?
        .iter()
        .any(|e| e["key"] == "recommendation"
            && e["content"]["rationale"] == "Prefer a bounded local boundary"));
    let draft = json!({"plan_fingerprint":plan["fingerprint"],"language":"en","generator":{"host":"authored-control","session":"cli","agent":null,"model":null},"paragraphs":[
        {"question":"heading","text":"A bounded local choice","evidence_keys":["choice"],"sources":[]},
        {"question":"synopsis","text":"The agent recommended a bounded local boundary; user rationale remains unrecorded.","evidence_keys":["recommendation","user_rationale"],"sources":[]},
        {"question":"section_heading","text":"Recorded recommendation","evidence_keys":["recommendation"],"sources":[]},
        {"question":"narrative","text":"Prefer a bounded local boundary is the recorded recommendation rationale, not an inferred user reason.","evidence_keys":["recommendation","user_rationale"],"sources":[]}]});
    let input = f._temporary.path().join("article.json");
    std::fs::write(&input, serde_json::to_vec(&draft)?)?;
    let composed = invoke(
        &f,
        &[
            "decision",
            "explain",
            "compose",
            "--decision",
            &id,
            "--input",
            input.to_str().ok_or("path")?,
        ],
    )?;
    assert_eq!(
        composed["realization"]["format_version"],
        volicord_projections::EXPLANATION_VERSION
    );
    std::fs::write(&input, serde_json::to_vec(&composed["realization"])?)?;
    invoke(
        &f,
        &[
            "decision",
            "explain",
            "record",
            "--decision",
            &id,
            "--language",
            "en",
            "--input",
            input.to_str().ok_or("path")?,
        ],
    )?;
    let read = invoke(&f, &["decisions", "--language", "en"])?;
    assert!(read.to_string().contains("Recorded recommendation"));
    Ok(())
}

#[test]
fn human_cli_reads_parallel_diagrams_and_exact_grounding() -> Result<(), Box<dyn std::error::Error>>
{
    human_cli_diagram_case(false)?;
    human_cli_diagram_case(true)
}

fn human_cli_diagram_case(controls: bool) -> Result<(), Box<dyn std::error::Error>> {
    use volicord_operations::*;
    use volicord_projections::*;
    let root = tempfile::tempdir()?;
    let repo = root.path().join("repo");
    std::fs::create_dir(&repo)?;
    let plain="import asyncio\nasync def run(enabled):\n    if enabled:\n        return await asyncio.gather(worker(), worker())\n";
    let code = if controls {
        format!("{plain}# \x1b]52;c;untrusted\x07\n")
    } else {
        plain.to_owned()
    };
    std::fs::write(repo.join("run.py"), &code)?;
    let ops = LocalOperations::new(RuntimeLayout::new(root.path().join("runtime"))?);
    let project = ops
        .initialize_project("Independent workers", Some(&repo))?
        .project
        .id;
    let analysis = ops
        .analyze(project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    let source = ops.observe_repository_file(RepositoryFileObservationRequest {
        project_id: project,
        analysis_snapshot_id: analysis,
        path: "run.py".into(),
        byte_range: None,
        retain_seconds: 3600,
    })?;
    let source = source["source_id"].as_str().ok_or("source")?;
    let bytes = (0..16)
        .map(|i| u8::from_str_radix(&source[i * 2..i * 2 + 2], 16))
        .collect::<Result<Vec<_>, _>>()?;
    let source = volicord_context::SourceId::from_slice(&bytes)?;
    let plan = ops.prepare_explanation(project, ExplanationSubject::Repository(analysis), "en")?;
    let text="Scheduler starts Worker calls in parallel if enabled. This is static implementation, not an execution trace.";
    let label = |s: &str| -> Result<DiagramLabel, Box<dyn std::error::Error>> {
        let start = text.find(s).ok_or("label")?;
        Ok(DiagramLabel {
            text: (*s).to_owned(),
            unit: 0,
            start_byte: start,
            end_byte: start + s.len(),
        })
    };
    let diagram = GroundedDiagram {
        id: "workers".into(),
        title: label("Worker calls")?,
        caption_unit: 0,
        semantic_fingerprint: String::new(),
        meaning: DiagramMeaning::Sequence {
            participants: [
                ("scheduler", "Scheduler"),
                ("first", "Worker"),
                ("second", "Worker"),
            ]
            .into_iter()
            .map(|(id, name)| {
                Ok(DiagramNode {
                    identifier: Some(DiagramLabel {
                        text: id.into(),
                        ..label(name)?
                    }),
                    id: id.into(),
                    kind: DiagramNodeKind::Participant,
                    label: label(name)?,
                })
            })
            .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?,
            groups: vec![DiagramGroup {
                order: DiagramOrder::Parallel,
                condition: Some(label("enabled")?),
                messages: [("first-call", "first"), ("second-call", "second")]
                    .into_iter()
                    .map(|(id, to)| {
                        Ok(DiagramMessage {
                            id: id.into(),
                            from: "scheduler".into(),
                            to: to.into(),
                            kind: DiagramMessageKind::Call,
                            label: label("starts Worker calls")?,
                        })
                    })
                    .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?,
            }],
        },
    };
    let realization = ops.compose_repository_explanation(
        project,
        analysis,
        RepositoryExplanationDraft {
            diagrams: vec![diagram],
            plan_fingerprint: plan.fingerprint,
            language: "en".into(),
            generator: ExplanationGenerator {
                host: "authored-control".into(),
                session: "cli".into(),
                agent: None,
                model: None,
            },
            paragraphs: vec![RepositoryReaderUnit {
                question: ExplanationQuestion::Narrative,
                text: text.into(),
                evidence_keys: vec!["repository_basis".into()],
                sources: vec![RepositoryClaimRange {
                    source_id: source,
                    start_byte: 0,
                    end_byte: code.len(),
                    claim: None,
                }],
            }],
        },
    )?;
    let retained = ops.record_explanation(
        project,
        ExplanationSubject::Repository(analysis),
        "en",
        realization,
    )?;
    let output = Command::new(env!("CARGO_BIN_EXE_volicord"))
        .args([
            "--runtime",
            ops.layout().root().to_str().ok_or("runtime")?,
            "--project",
            &project.to_string(),
            "repository",
            "explain",
            "read",
            "--language",
            "en",
        ])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("parallel (no relative order asserted) [if enabled]"));
    assert!(stdout.contains("[message=first-call; from=scheduler; to=first]"));
    assert!(stdout.contains("[message=second-call; from=scheduler; to=second]"));
    assert!(stdout.contains("unit=0 citation=0"));
    assert!(stdout.contains(
        retained
            .publication_id
            .as_deref()
            .ok_or("publication identity")?
    ));
    if controls {
        assert!(!stdout.contains('\x1b'));
        assert!(!stdout.contains('\x07'));
        assert!(stdout.contains("\\u{001b}"));
        assert!(stdout.contains("--json preserves exact Source bytes"));
    } else {
        assert!(stdout.contains(&code));
    }
    let korean = Command::new(env!("CARGO_BIN_EXE_volicord"))
        .args([
            "--runtime",
            ops.layout().root().to_str().ok_or("runtime")?,
            "--project",
            &project.to_string(),
            "--locale",
            "ko",
            "repository",
            "explain",
            "read",
            "--language",
            "en",
        ])
        .output()?;
    assert!(korean.status.success());
    let korean = String::from_utf8(korean.stdout)?;
    assert!(korean.contains("병렬 (상대 순서 없음) [조건: enabled]"));
    assert!(korean.contains("Scheduler (scheduler) → Worker (first) · 호출: starts Worker calls"));
    assert!(korean.contains("[message=first-call; from=scheduler; to=first]"));
    assert!(korean.contains(
        retained
            .publication_id
            .as_deref()
            .ok_or("publication identity")?
    ));
    let raw = Command::new(env!("CARGO_BIN_EXE_volicord"))
        .args([
            "--runtime",
            ops.layout().root().to_str().ok_or("runtime")?,
            "--project",
            &project.to_string(),
            "--json",
            "repository",
            "explain",
            "read",
            "--language",
            "en",
        ])
        .output()?;
    assert!(raw.status.success());
    let raw: Value = serde_json::from_slice(&raw.stdout)?;
    assert_eq!(raw["answers"]["source_excerpts"][0]["text"], code);
    ops.delete_repository_source_observation(project, analysis, source)?;
    let lost = Command::new(env!("CARGO_BIN_EXE_volicord"))
        .args([
            "--runtime",
            ops.layout().root().to_str().ok_or("runtime")?,
            "--project",
            &project.to_string(),
            "repository",
            "explain",
            "read",
            "--language",
            "en",
        ])
        .output()?;
    let lost = String::from_utf8(lost.stdout)?;
    assert!(!lost.contains("message=first-call"));
    assert!(!lost.contains("asyncio.gather(worker(), worker())"));
    Ok(())
}
