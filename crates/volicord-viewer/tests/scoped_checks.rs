//! Original authored task/control plus actual command assertions; no human verdict.
#[path = "../../volicord-operations/tests/support/scoped_check_fixture.rs"]
#[allow(dead_code)]
mod fixture;
use serde_json::{json, Value};
use std::{error::Error, fs};
use volicord_context::{
    CheckpointDraft, CheckpointKind, OperationId, Store, TimestampMicros, UserAcceptanceFact,
    UserAcceptanceState, UserReviewFact, UserReviewState, WorkState,
};
use volicord_host::HostAdapter;
use volicord_operations::*;
use volicord_projections::*;
use volicord_viewer::*;

#[test]
fn check_reports_preserve_explicit_work_state_and_remain_in_verification(
) -> Result<(), Box<dyn Error>> {
    let f = fixture::fixture()?;
    let selected = || {
        f.ops
            .project_projection_selected_profiled(f.project, WorkSelector::ExactWork(f.work))
    };
    let assert_catalogue_state = |state, label| -> Result<(), Box<dyn Error>> {
        let catalogue = f.ops.query_work_catalogue(
            f.project,
            &WorkCatalogueQuery {
                state: Some(state),
                ..Default::default()
            },
            "en",
        )?;
        assert!(catalogue.entries.iter().any(|row| row.id == f.work));
        let (projection, _) = selected()?;
        assert_eq!(
            projection.work_state_counts.get(&state),
            Some(&if state == UnderstandingWorkState::Open {
                2
            } else {
                1
            })
        );
        let viewer = ViewerAdapter::new(LocalOperations::new(f.ops.layout().clone()));
        for (language, locale) in [("en", ViewerLocale::English), ("ko", ViewerLocale::Korean)] {
            for view in [ViewerView::Overview, ViewerView::Work { work: None }] {
                let (page, _) = viewer.render_profiled(
                    &ViewerRequest {
                        project_id: f.project,
                        locale,
                        requested_language: language.into(),
                        view,
                        guarded_request: None,
                    },
                    "state-control",
                )?;
                let row = page
                    .html
                    .split_once(&format!("id=\"row-{}\"", f.work))
                    .and_then(|(_, rest)| rest.split_once('>'))
                    .ok_or("Work row")?
                    .0;
                assert!(
                    row.contains(&format!("data-work-state=\"{label}\"")),
                    "{row}"
                );
            }
        }
        Ok(())
    };
    assert_eq!(
        selected()?.0.selected_work.ok_or("Work")?.state,
        UnderstandingWorkState::Open
    );
    assert_catalogue_state(UnderstandingWorkState::Open, "open")?;

    for (number, kind, work_state, shown) in [
        (
            1,
            CheckpointKind::Completion,
            WorkState::Completed,
            UnderstandingWorkState::Completed,
        ),
        (
            2,
            CheckpointKind::Pause,
            WorkState::Paused,
            UnderstandingWorkState::Paused,
        ),
    ] {
        let basis = f.ops.canonical_basis(f.project)?;
        let observation = basis.latest_checkpoint.ok_or("initial report")?;
        let mut store = Store::open(f.ops.layout().canonical_store())?;
        let explicit = store
            .record_checkpoint(
                OperationId::from_bytes([number; 16]),
                f.project,
                CheckpointDraft {
                    expected_project_revision: basis.project.revision,
                    work_item_id: Some(f.work),
                    kind,
                    goal: observation.goal,
                    work_state,
                    state_change: Some("Explicit Work state from operator".into()),
                    source_basis: observation.source_basis,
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
                    next_step: "Read the recorded result".into(),
                    handoff_to: None,
                },
            )?
            .value;
        drop(store);
        let report = f.ops.record_work_check(
            f.project,
            fixture::recording(f.work, f.passed.source_id, true),
        )?;
        let work = selected()?.0.selected_work.ok_or("Work")?;
        assert_eq!(work.state, shown);
        assert_eq!(report.effective_work_state, work_state.as_str());
        assert_catalogue_state(shown, work_state.as_str())?;
        assert_eq!(
            work.reading
                .answers
                .latest_state
                .ok_or("explicit state")?
                .checkpoint_id,
            explicit.id
        );
        assert_eq!(
            work.reading
                .answers
                .verification
                .ok_or("verification")?
                .checkpoint_id,
            report.checkpoint_id
        );
        assert!(work.checkpoint_ids.contains(&report.checkpoint_id));
    }
    Ok(())
}

#[test]
fn handoff_markdown_summarizes_the_timeline_and_keeps_original_reports_in_audit(
) -> Result<(), Box<dyn Error>> {
    let f = fixture::fixture()?;
    let document = f
        .ops
        .documents(
            f.project,
            &DocumentRequest {
                requested_language: "en".into(),
                fixed_locale: FixedLocale::English,
                generated_at: TimestampMicros::from_unix_micros(123),
                generator: GeneratorIdentity {
                    generator: "scoped-check-control".into(),
                    agent: None,
                    model: None,
                },
                requested_destinations: Vec::new(),
            },
        )?
        .handoff_resume;
    let report_label = "Verification-only report. The effective Work state is unchanged.";
    let markdown = &document.markdown.content;
    let timeline = markdown
        .split_once("## Checkpoint timeline")
        .and_then(|(_, after)| after.split_once("\n## "))
        .ok_or("Markdown timeline summary")?
        .0;
    assert!(timeline.contains("This document includes 2 Checkpoint records."));
    assert!(timeline.contains("--with-audit"));
    assert!(timeline.lines().count() <= 4);
    assert!(!timeline.contains("work state=paused"));
    assert!(document.html.content.contains(report_label));
    let audit: Value = serde_json::from_slice(&document.markdown_audit_json()?)?;
    let claims = audit["body"]["sections"]
        .as_array()
        .and_then(|sections| sections.iter().find(|section| section["key"] == "timeline"))
        .and_then(|timeline| timeline["claims"].as_array())
        .ok_or("audit timeline")?;
    assert_eq!(
        claims
            .iter()
            .filter(|claim| claim["text"] == report_label)
            .count(),
        2
    );
    for receipt in [f.failed, f.passed] {
        assert!(claims
            .iter()
            .any(|claim| claim["identity"]
                == format!("checkpoint:{}:next-step", receipt.checkpoint_id)));
    }
    Ok(())
}

#[test]
fn passing_repeat_preserves_report_provenance_without_inventing_a_failure(
) -> Result<(), Box<dyn Error>> {
    let f = fixture::fixture()?;
    let repeat = f.ops.run_work_check(
        fixture::command(&f.ops, f.project, f.work)?,
        fixture::declaration(),
    )?;
    let mut recording = fixture::recording(f.work, repeat.source_id, true);
    recording.retest = Some(volicord_context::CheckRetestBasis {
        checkpoint_id: f.passed.checkpoint_id,
        checkpoint_revision: f.passed.checkpoint_revision,
        verification_index: 0,
        source_id: f.passed.source_id,
        target_relation: volicord_context::CheckTargetRelation::SameArtifacts,
        rationale: "Repeat the existing passing assertion on unchanged declared artifacts".into(),
    });
    f.ops.record_work_check(f.project, recording)?;
    let report = f.ops.read_work_verification(f.project, f.work)?;
    assert!(matches!(
        report.checks[2].retest_comparison,
        RetestComparison::Comparable {
            earlier_assertion: volicord_context::AssertionState::Passed,
            later_assertion: volicord_context::AssertionState::Passed,
            ..
        }
    ));
    let execution = report
        .executions
        .iter()
        .find(|execution| execution.source_id == repeat.source_id.to_string())
        .ok_or("repeat execution")?;
    assert!(matches!(
        execution.assertion_result,
        EvidenceDetail::NotObserved
    ));
    assert_eq!(execution.checkpoint_reports.len(), 1);
    let before = f.ops.canonical_basis(f.project)?;
    for (language, locale, report_label, execution_heading) in [
        (
            "en",
            ViewerLocale::English,
            "Original report remains recorded",
            "Execution assertion interpretation",
        ),
        (
            "ko",
            ViewerLocale::Korean,
            "원래 보고는 보존하며",
            "실행의 검사 조건 해석",
        ),
    ] {
        let request = ViewerRequest {
            project_id: f.project,
            locale,
            view: ViewerView::Work { work: Some(f.work) },
            requested_language: language.into(),
            guarded_request: None,
        };
        let adapter = ViewerAdapter::new(LocalOperations::new(f.ops.layout().clone()));
        let snapshot = adapter.render_snapshot(&request, TimestampMicros::from_unix_micros(123))?;
        let server = ViewerServer::new(
            ViewerAdapter::new(LocalOperations::new(f.ops.layout().clone())),
            f.project,
            locale,
            ViewerView::Overview,
            language.into(),
            "127.0.0.1:3219".parse()?,
        )?;
        let http = format!("GET /?view=work&work={}&locale={language}&language={language} HTTP/1.1\r\nHost: 127.0.0.1:3219\r\n\r\n", f.work);
        let mut response = Vec::new();
        server.serve_connection(&mut http.as_bytes(), &mut response)?;
        let live = String::from_utf8(response)?;
        assert!(live.starts_with("HTTP/1.1 200"));
        for html in [&live, &snapshot.html] {
            let row = html
                .split(&format!("data-execution-source=\"{}\"", repeat.source_id))
                .nth(1)
                .ok_or("repeat row")?
                .split("</article>")
                .next()
                .ok_or("row end")?;
            assert!(row.contains("Passed → Passed"));
            assert!(row.contains(report_label));
            assert!(!row.contains("Original failure") && !row.contains("원래 실패"));
            let execution_limit = row
                .split_once(&format!("<dt>{execution_heading}</dt><dd>"))
                .ok_or("execution interpretation field")?
                .1
                .split_once("</dd>")
                .ok_or("execution interpretation end")?
                .0;
            assert!(execution_limit.contains("Checkpoint"));
            assert!(execution_limit.contains(if language == "ko" {
                "해석이 없습니다"
            } else {
                "No assertion interpretation"
            }));
            assert!(!execution_limit.contains("actual=7"));
            // A genuine earlier failure still exists as its own original report.
            assert!(html.contains(&f.failed.checkpoint_id.to_string()));
            assert!(html.contains("actual=3; expected=7"));
            assert!(!html.contains("data-warning=\"history\""));
            assert!(!html.contains("data-warning=\"historical\""),
                "an explicitly compared passing rerun keeps its failed original without a historical opening alert");
        }
    }
    assert_eq!(before, f.ops.canonical_basis(f.project)?);
    Ok(())
}

#[test]
fn scoped_comparison_has_equal_cli_mcp_public_live_and_offline_facts_without_an_article(
) -> Result<(), Box<dyn Error>> {
    let f = fixture::fixture()?;
    let before = f.ops.canonical_basis(f.project)?;
    let privacy = f.ops.privacy_status(f.project)?;
    let report = f.ops.read_work_verification(f.project, f.work)?;
    let json_report = serde_json::to_value(&report)?;
    assert!(matches!(
        report.checks[1].retest_comparison,
        RetestComparison::Comparable {
            earlier_assertion: volicord_context::AssertionState::Failed,
            later_assertion: volicord_context::AssertionState::Passed,
            ..
        }
    ));
    let mut host = HostAdapter::new(LocalOperations::new(f.ops.layout().clone()));
    let mcp=host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"work_explanation","arguments":{"action":"verification","project_id":f.project.to_string(),"work_item_id":f.work.to_string()}}})).ok_or("MCP")?;
    assert_eq!(mcp["result"]["isError"], false, "{mcp}");
    assert_eq!(
        mcp["result"]["structuredContent"]["verification_report"],
        json_report
    );
    let projection = f
        .ops
        .project_projection_selected(f.project, WorkSelector::ExactWork(f.work))?;
    assert_eq!(
        projection
            .selected_work
            .ok_or("work")?
            .reading
            .verification_report,
        report
    );
    let mut captures = Vec::new();
    for (language, locale) in [("en", ViewerLocale::English), ("ko", ViewerLocale::Korean)] {
        let argv = vec![
            "--runtime".to_string(),
            f.ops.layout().root().to_string_lossy().into_owned(),
            "--project".into(),
            f.project.to_string(),
            "--json".into(),
            "work".into(),
            "verification".into(),
            "--work".into(),
            f.work.to_string(),
        ];
        let mut stdout = Vec::new();
        let mut stderr = Vec::new();
        assert_eq!(
            run_cli(argv.iter().map(String::as_str), &mut stdout, &mut stderr),
            CliExit::SUCCESS,
            "{}",
            String::from_utf8_lossy(&stderr)
        );
        let cli: Value = serde_json::from_slice(&stdout)?;
        assert_eq!(cli["verification_report"], json_report);
        let adapter = ViewerAdapter::new(LocalOperations::new(f.ops.layout().clone()));
        let request = ViewerRequest {
            project_id: f.project,
            locale,
            view: ViewerView::Work { work: Some(f.work) },
            requested_language: language.into(),
            guarded_request: None,
        };
        let snapshot = adapter.render_snapshot(&request, TimestampMicros::from_unix_micros(123))?;
        let server = ViewerServer::new(
            ViewerAdapter::new(LocalOperations::new(f.ops.layout().clone())),
            f.project,
            locale,
            ViewerView::Overview,
            language.into(),
            "127.0.0.1:3219".parse()?,
        )?;
        let request=format!("GET /?view=work&work={}&locale={language}&language={language} HTTP/1.1\r\nHost: 127.0.0.1:3219\r\n\r\n",f.work);
        let mut out = Vec::new();
        server.serve_connection(&mut request.as_bytes(), &mut out)?;
        let live = String::from_utf8(out)?;
        assert!(live.starts_with("HTTP/1.1 200"), "{live}");
        let label = if language == "en" {
            "Explicit comparable rerun"
        } else {
            "명시적 비교 가능 재실행"
        };
        for html in [&live, &snapshot.html] {
            assert!(html.contains(label));
            assert!(html.contains("value.equals.seven"));
            let article = html
                .split_once(&format!("id=\"work-{}\"", f.work))
                .ok_or("exact Work article")?
                .1;
            let section = article
                .split_once("class=\"reading-section verification-report\"")
                .ok_or("verification disclosure")?
                .1;
            let summary = section.split_once("</summary>").ok_or("group summary")?.0;
            let (count, explanation) = if language == "en" {
                ("2 groups", "Each group shows one observed execution with its linked reports, or one standalone Checkpoint verification report.")
            } else {
                ("2개 묶음", "각 묶음은 관측된 실행 한 건과 이에 연결된 보고, 또는 단독 Checkpoint 검증 보고 한 건을 보여 줍니다.")
            };
            assert!(summary.contains(count), "{summary}");
            assert!(section.contains(explanation));
            for check in &report.checks {
                assert!(html.contains(check.original_outcome.as_deref().ok_or("quote")?));
            }
            for receipt in [&f.failed, &f.passed] {
                assert_eq!(
                    html.matches(&format!("data-execution-source=\"{}\"", receipt.source_id))
                        .count(),
                    1
                );
            }
            // Inspect the independently serialized typed model, rather than using
            // rendered text as the oracle for expected original identities.
            let needle = format!("data-verification-work=\"{}\"", f.work);
            let start = html.find(&needle).ok_or("exact Work JSON disclosure")?;
            let encoded = html[start..]
                .split_once("<pre>")
                .ok_or("JSON start")?
                .1
                .split_once("</pre>")
                .ok_or("JSON end")?
                .0;
            let decoded = encoded
                .replace("&quot;", "\"")
                .replace("&#39;", "'")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&");
            let embedded: Value = serde_json::from_str(&decoded)?;
            assert_eq!(embedded, json_report);
        }
        assert!(!snapshot.html.contains("<script"));
        assert!(!snapshot.html.contains("<form"));
        let destination = f.temp.path().join(format!("verification-{language}.html"));
        f.ops.publish_viewer_snapshot(
            &snapshot.html,
            &destination,
            f.project,
            &snapshot.canonical_read_fingerprint,
            &snapshot.explanations,
            &snapshot.verification_basis,
        )?;
        assert_eq!(fs::read_to_string(&destination)?, snapshot.html);
        captures.push((language, live, snapshot.html));
    }
    assert_eq!(before, f.ops.canonical_basis(f.project)?);
    assert_eq!(
        privacy.managed_derived,
        f.ops.privacy_status(f.project)?.managed_derived
    );
    if let Some(root) = std::env::var_os("VOLICORD_SCOPED_CHECK_JOURNEY_CAPTURE") {
        let root = std::path::PathBuf::from(root);
        assert!(root.is_absolute());
        fs::create_dir(&root)?;
        fs::write(root.join("classification.txt"),"Task-owned controlled execution. Actual failing and passing Python assertions, original exact Sources and Checkpoints. Explicit local capture. Trusted SessionStart capture Blocked (absent); ordinary-user capture, model/human review and acceptance unobserved.\n")?;
        let head = std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .output()?;
        let status = std::process::Command::new("git")
            .args(["status", "--porcelain"])
            .output()?;
        assert_eq!(head.status.code(), Some(0));
        assert_eq!(status.status.code(), Some(0));
        fs::write(
            root.join("candidate.json"),
            serde_json::to_vec_pretty(
                &json!({"git_head":String::from_utf8(head.stdout)?.trim(),"worktree_status":String::from_utf8(status.stdout)?,"classification":"task_owned_control","capture_authority":"explicit_local_capture","trusted_host_capture":"blocked_no_activation","ordinary_user_capture":"not_observed","human_review":"not_observed","invocation":["python3","-B","check.py"]}),
            )?,
        )?;
        f.ops
            .export_bundle(f.project, &root.join("original-canonical-bundle.json"))?;
        let mut cli_json = Vec::new();
        let mut cli_text = Vec::new();
        let mut errors = Vec::new();
        let base = [
            "--runtime".to_string(),
            f.ops.layout().root().to_string_lossy().into_owned(),
            "--project".into(),
            f.project.to_string(),
        ];
        let tail = [
            "work".to_string(),
            "verification".into(),
            "--work".into(),
            f.work.to_string(),
        ];
        assert_eq!(
            run_cli(
                base.iter()
                    .map(String::as_str)
                    .chain(["--json"])
                    .chain(tail.iter().map(String::as_str)),
                &mut cli_json,
                &mut errors
            ),
            CliExit::SUCCESS
        );
        assert_eq!(
            run_cli(
                base.iter().chain(tail.iter()).map(String::as_str),
                &mut cli_text,
                &mut errors
            ),
            CliExit::SUCCESS
        );
        assert!(errors.is_empty());
        fs::write(root.join("cli.json"), cli_json)?;
        fs::write(root.join("cli.txt"), cli_text)?;
        fs::write(
            root.join("verification-report.json"),
            serde_json::to_vec_pretty(&report)?,
        )?;
        fs::write(root.join("mcp.json"), serde_json::to_vec_pretty(&mcp)?)?;
        for (language, live, offline) in captures {
            fs::write(root.join(format!("live-{language}.http")), live)?;
            fs::write(root.join(format!("offline-{language}.html")), offline)?;
        }
        for (label, receipt) in [("failure", &f.failed), ("rerun", &f.passed)] {
            fs::write(
                root.join(format!("original-{label}.json")),
                serde_json::to_vec_pretty(&f.ops.read_explanation_source(
                    f.project,
                    f.work,
                    receipt.source_id,
                )?)?,
            )?;
        }
    }
    Ok(())
}
