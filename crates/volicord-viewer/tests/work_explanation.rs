//! Fake responses test lifecycle only. Actual host generation proof uses this
//! fresh canonical fixture, the public prepare/record CLI, and the browser driver.
#[path = "../../volicord-operations/tests/support/reading_fixture.rs"]
#[allow(dead_code)]
mod reading_fixture;
use volicord_context::*;
use volicord_operations::{run_cli, CliExit, LocalOperations};
use volicord_projections::*;
use volicord_viewer::{ViewerAdapter, ViewerLocale, ViewerServer, ViewerView};

fn fake(plan: &ExplanationPlan) -> ExplanationRealization {
    ExplanationRealization {
        diagrams: Vec::new(),
        format_kind: EXPLANATION_KIND.into(),
        format_version: EXPLANATION_VERSION,
        plan_fingerprint: plan.fingerprint.clone(),
        language: plan.requested_language.clone(),
        generator: ExplanationGenerator {
            host: "unit-test-fake".into(),
            session: "fake".into(),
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
            text: format!("Fake unit-test paragraph for {question:?}"),
            evidence_keys: vec![key.into()],
        })
        .collect(),
    }
}
fn get(f: &reading_fixture::Fixture, path: &str) -> String {
    let server = ViewerServer::new(
        ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone())),
        f.project,
        ViewerLocale::English,
        ViewerView::Overview,
        "en".into(),
        "127.0.0.1:3219".parse().expect("address"),
    )
    .expect("server");
    let request = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:3219\r\n\r\n");
    let mut out = Vec::new();
    server
        .serve_connection(&mut request.as_bytes(), &mut out)
        .expect("HTTP");
    String::from_utf8(out).expect("UTF-8")
}

#[test]
fn explicit_work_navigation_preserves_scope_and_native_target_availability(
) -> Result<(), Box<dyn std::error::Error>> {
    let parent = tempfile::tempdir()?;
    let f = reading_fixture::rich_fixture_in(parent.path())?;
    let foreign_parent = tempfile::tempdir()?;
    let foreign = reading_fixture::rich_fixture_in(foreign_parent.path())?;
    let work = f.goals["relay"];
    let other = foreign.goals["relay"];
    let subject = ExplanationSubject::Work(work);
    let plan = f.operations.prepare_explanation(f.project, subject, "en")?;
    let mut response = fake(&plan);
    response.paragraphs[0].text = format!(
        "Read [this recorded Work](work:{work}) and [a missing destination](work:{other})."
    );
    f.operations
        .record_explanation(f.project, subject, "en", response)?;
    let canonical = f.operations.canonical_basis(f.project)?;
    let privacy = f.operations.privacy_status(f.project)?;
    let page = get(&f, &format!("/?view=work&work={work}&language=en"));
    assert!(page.contains(&format!(
        "class=\"authored-work-link\" data-work-reference=\"{work}\""
    )));
    assert!(page.contains(&format!("work={other}&amp;project={}", f.project)));
    let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let request = volicord_viewer::ViewerRequest {
        project_id: f.project,
        locale: ViewerLocale::English,
        requested_language: "en".into(),
        view: ViewerView::Overview,
        guarded_request: None,
    };
    let native = viewer
        .render_snapshot(&request, TimestampMicros::from_unix_micros(123))?
        .html;
    assert!(native.contains(&format!("href=\"#work-{work}\"")));
    assert!(!native.contains(&format!("href=\"#work-{other}\"")));
    assert!(native.contains("a missing destination · Work not included in this snapshot"));
    assert!(viewer
        .render(
            &volicord_viewer::ViewerRequest {
                view: ViewerView::Work { work: Some(other) },
                ..request
            },
            "scope-control"
        )
        .is_err());
    assert_eq!(canonical, f.operations.canonical_basis(f.project)?);
    assert_eq!(privacy, f.operations.privacy_status(f.project)?);
    Ok(())
}

#[test]
fn authored_decision_links_target_the_related_work_disclosure_in_live_and_export(
) -> Result<(), Box<dyn std::error::Error>> {
    let parent = tempfile::tempdir()?;
    let f = reading_fixture::rich_fixture_in(parent.path())?;
    let work = f.goals["older"];
    let decision = f.decisions["project"];
    let unrelated = DecisionId::from_bytes([0x97; 16]);
    for (language, label) in [("en", "Earlier choice"), ("ko", "앞선 선택")] {
        let subject = ExplanationSubject::Work(work);
        let plan = f
            .operations
            .prepare_explanation(f.project, subject, language)?;
        let mut response = fake(&plan);
        response.paragraphs[0].text = format!("Read [elsewhere](decision:{unrelated}).");
        response.paragraphs.insert(
            0,
            ExplanationParagraph {
                question: ExplanationQuestion::Synopsis,
                text: format!("Read [{label}](decision:{decision})."),
                evidence_keys: vec!["goal".into()],
                citations: vec![],
            },
        );
        f.operations
            .record_explanation(f.project, subject, language, response)?;
        let live = get(
            &f,
            &format!("/?view=work&work={work}&language={language}&locale={language}"),
        );
        let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
        let request = volicord_viewer::ViewerRequest {
            project_id: f.project,
            locale: if language == "ko" {
                ViewerLocale::Korean
            } else {
                ViewerLocale::English
            },
            requested_language: language.into(),
            view: ViewerView::Overview,
            guarded_request: None,
        };
        let export = viewer
            .render_snapshot(&request, TimestampMicros::from_unix_micros(123))?
            .html;
        for page in [&live, &export] {
            let body = page
                .split_once(&format!("data-related-decision=\"{decision}\" id=\""))
                .ok_or("rendered related Decision body")?
                .1;
            let anchor = body.split_once('"').ok_or("Decision body ID")?.0;
            assert!(page.contains(&format!(
                "class=\"authored-decision-link\" href=\"#{anchor}\">{label}</a>"
            )));
            assert!(page.contains("class=\"unavailable-decision-reference\""));
        }
    }
    Ok(())
}

#[test]
fn grounded_examples_and_tables_keep_original_units_and_withhold_after_deletion(
) -> Result<(), Box<dyn std::error::Error>> {
    let parent = tempfile::tempdir()?;
    let f = reading_fixture::rich_fixture_in(parent.path())?;
    let work = f.goals["relay"];
    let subject = ExplanationSubject::Work(work);
    for language in ["en", "ko"] {
        let plan = f
            .operations
            .prepare_explanation(f.project, subject, language)?;
        let mut response = fake(&plan);
        response.paragraphs[1].text =
            "```json\n{\"missing\":null,\"empty\":\"\",\"literal\":\"<script>\"}\n```".into();
        response.paragraphs[2].text = "| Condition | Result |\n| --- | --- |\n| α | one \\| two |\n| 중단 | <img src=x onerror=alert(1)> |".into();
        let original = response.clone();
        f.operations
            .record_explanation(f.project, subject, language, response)?;
        let before = f.operations.canonical_basis(f.project)?;
        let privacy = f.operations.privacy_status(f.project)?;
        let request = volicord_viewer::ViewerRequest {
            project_id: f.project,
            locale: if language == "ko" {
                ViewerLocale::Korean
            } else {
                ViewerLocale::English
            },
            requested_language: language.into(),
            view: ViewerView::Work { work: Some(work) },
            guarded_request: None,
        };
        let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
        for html in [
            viewer.render(&request, "examples-test")?.html,
            viewer
                .render_snapshot(&request, TimestampMicros::from_unix_micros(123))?
                .html,
        ] {
            assert!(html.contains("class=\"authored-example\""));
            assert!(html.contains("<th scope=\"col\">Condition</th>"));
            assert!(html.contains("<td>one | two</td>"));
            assert!(html.contains("&lt;script&gt;"));
            assert!(!html.contains("<img src=x"));
            assert!(html.contains("data-question=\"ReportedChange\""));
        }
        let read = f
            .operations
            .project_projection_selected(f.project, WorkSelector::ExactWork(work))?;
        let retained = read
            .selected_work
            .as_ref()
            .ok_or("Work")?
            .reading
            .explanations
            .iter()
            .find(|r| r.language == language)
            .and_then(|r| r.content.as_ref())
            .ok_or("article")?;
        assert_eq!(
            retained.realization, original,
            "formatting never rewrites text, offsets, seals or grounding"
        );
        assert_eq!(before, f.operations.canonical_basis(f.project)?);
        assert_eq!(privacy, f.operations.privacy_status(f.project)?);
        f.operations.delete_explanations(f.project, subject)?;
        let removed = viewer.render(&request, "deleted-example")?.html;
        assert!(!removed.contains("class=\"authored-example\""));
        assert!(!removed.contains("<th scope=\"col\">Condition</th>"));
    }
    Ok(())
}

#[test]
fn current_situation_uses_typed_history_not_completion_words_in_report_text(
) -> Result<(), Box<dyn std::error::Error>> {
    for completed in [false, true] {
        let mut input: serde_json::Value = serde_json::from_str(reading_fixture::SCENARIO)?;
        input["prior_checkpoint_count"] = 0.into();
        input["later_checkpoint_count"] = 0.into();
        input["works"][0]["checkpoints"] = serde_json::json!([
            {"key":"earlier","work":if completed {"Completed"}else{"InProgress"},"verification":"Passed","state_change":"implementation completed: unstructured quotation only","paths":[]},
            {"key":"latest","work":"Paused","verification":"Failed","state_change":null,"paths":[]}
        ]);
        let f = reading_fixture::fixture_scenario(input)?;
        for language in ["en", "ko"] {
            let html = get(
                &f,
                &format!(
                    "/?view=work&work={}&language={language}&locale={language}",
                    f.goals["older"]
                ),
            );
            let summary = html
                .split("class=\"work-situation\"")
                .nth(1)
                .ok_or("situation")?
                .split("</p>")
                .next()
                .ok_or("end")?;
            assert_eq!(
                summary.contains(if language == "en" {
                    "An earlier work record says completed"
                } else {
                    "이전에 완료로 기록된 이력"
                }),
                completed
            );
            assert!(!summary.contains(if language == "en" {
                "retest"
            } else {
                "재검증"
            }));
            assert_eq!(html.matches("data-warning=\"failure\"").count(), 1);
            assert!(html.contains("data-unresolved-failed-reports=\"1\""));
        }
    }
    Ok(())
}

#[test]
fn reserved_checks_heading_is_rendered_as_a_distinct_report_heading(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture()?;
    let work = f.goals["older"];
    let subject = ExplanationSubject::Work(work);
    for (language, parent, report) in [
        ("en", "Verification and limits", "Verification report"),
        ("ko", "검증과 한계", "검증 보고"),
    ] {
        let plan = f
            .operations
            .prepare_explanation(f.project, subject, language)?;
        let mut authored = fake(&plan);
        authored.paragraphs.insert(
            3,
            ExplanationParagraph {
                question: ExplanationQuestion::SectionHeading,
                text: parent.into(),
                evidence_keys: vec!["verification".into()],
                citations: Vec::new(),
            },
        );
        f.operations
            .record_explanation(f.project, subject, language, authored)?;
        let html = get(
            &f,
            &format!("/?view=work&work={work}&language={language}&locale={language}"),
        );
        let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
        let snapshot = viewer
            .render_snapshot(
                &volicord_viewer::ViewerRequest {
                    project_id: f.project,
                    locale: if language == "ko" {
                        ViewerLocale::Korean
                    } else {
                        ViewerLocale::English
                    },
                    requested_language: language.into(),
                    view: ViewerView::Overview,
                    guarded_request: None,
                },
                TimestampMicros::from_unix_micros(123),
            )?
            .html;
        let work_marker = format!("data-work-layout=\"grouped\" data-work-id=\"{work}\"");
        for page in [&html, &snapshot] {
            let article = page
                .split_once(&work_marker)
                .and_then(|(_, rest)| rest.split_once("</article>"))
                .ok_or("selected Work article")?
                .0;
            let (reading, supporting) = article
                .split_once("data-reading-group=\"checks\"")
                .ok_or("checks group")?;
            assert!(!reading.contains(&format!(">{report}</h3>")));
            assert_eq!(supporting.matches(&format!(">{parent}</h2>")).count(), 1);
            assert_eq!(supporting.matches(&format!(">{report}</h3>")).count(), 1);
            assert!(!supporting.contains(&format!(">{parent}</h3>")));
        }
        let retained = f
            .operations
            .read_explanation_page(f.project, subject, language, 0, None)?;
        assert!(retained["chunk"]
            .as_str()
            .ok_or("retained explanation")?
            .contains(parent));
    }
    Ok(())
}

#[test]
fn reused_execution_keeps_both_checkpoint_reports_across_cli_mcp_live_and_offline(
) -> Result<(), Box<dyn std::error::Error>> {
    // Authored negative history, not a genuine task or an inferred retest.
    // Two reports deliberately reference the same original failing Command
    // Source; the later passing report references a different Source.
    let mut input: serde_json::Value = serde_json::from_str(reading_fixture::SCENARIO)?;
    input["prior_checkpoint_count"] = serde_json::json!(0);
    input["later_checkpoint_count"] = serde_json::json!(0);
    input["works"][0]["checkpoints"] = serde_json::json!([
        {"key":"first-failure","work":"Paused","verification":"Failed","outcome":"3 VM tests reported failed; widget assertion failed","state_change":null,"paths":[]},
        {"key":"same-run-reported-again","work":"Paused","verification":"Failed","outcome":"same original 3 VM tests reported failed again","state_change":null,"paths":[]},
        {"key":"different-check","work":"Paused","verification":"Passed","outcome":"an unrelated diagnostic exited zero; assertions unspecified","state_change":null,"paths":[]}
    ]);
    let f = reading_fixture::fixture_scenario(input)?;
    let work = f.goals["older"];
    let before = f.operations.canonical_basis(f.project)?;
    let privacy = f.operations.privacy_status(f.project)?;
    let report = f.operations.read_work_verification(f.project, work)?;
    assert_eq!(report.checks.len(), 3);
    assert_eq!(report.executions.len(), 2);
    assert_eq!(report.report_count(ReportedCheckState::Failed), 2);
    assert_eq!(report.report_count(ReportedCheckState::Passed), 1);
    let en_summary = report.report_summary(FixedLocale::English);
    let ko_summary = report.report_summary(FixedLocale::Korean);
    assert!(en_summary.contains(
        "Verification reports (Work Checkpoint history): 1 passed report · 2 failed reports"
    ));
    assert!(en_summary.contains("no test total is inferred"));
    assert!(ko_summary.contains("검증 보고 (Work Checkpoint 이력): 통과 보고 1건 · 실패 보고 2건"));
    // The unstructured three-test quotations remain unchanged. They supply
    // neither six unique tests nor a test count for the unrelated passing report.
    let projection = f
        .operations
        .project_projection_selected(f.project, WorkSelector::ExactWork(work))?;
    let selected = projection.selected_work.ok_or("selected Work")?;
    for locale in [FixedLocale::English, FixedLocale::Korean] {
        let answers = work_answers(&selected, "en", locale);
        let summary = answers
            .facts
            .iter()
            .find(|f| f.question == "VerificationReportSummary")
            .ok_or("report summary")?;
        assert_eq!(summary.text, report.report_summary(locale));
        assert_eq!(summary.evidence_keys.len(), 3);
    }
    let failed = report
        .executions
        .iter()
        .find(|e| e.exit_code == Some(1))
        .ok_or("failed run")?;
    let passed = report
        .executions
        .iter()
        .find(|e| e.exit_code == Some(0))
        .ok_or("independent run")?;
    assert_ne!(failed.source_id, passed.source_id);
    assert_eq!(failed.checkpoint_reports.len(), 2);
    assert_eq!(passed.checkpoint_reports.len(), 1);
    assert_ne!(failed.checkpoint_reports[0], failed.checkpoint_reports[1]);
    for (check, key) in report.checks.iter().zip([
        "first-failure",
        "same-run-reported-again",
        "different-check",
    ]) {
        assert_eq!(check.original.checkpoint_id, f.checkpoints[key].to_string());
        assert_eq!(check.retest_comparison, RetestComparison::Unresolved);
        assert_eq!(check.assertion_result, EvidenceDetail::NotObserved);
        assert_eq!(check.applicability, VerificationApplicability::Unknown);
    }
    let expected = serde_json::to_value(&report)?;
    assert_eq!(
        expected["report_count_unit"],
        "checkpoint_verification_report"
    );
    assert_eq!(
        expected["report_count_scope"],
        "selected_work_checkpoint_history"
    );
    assert_eq!(
        expected["reported_test_count_basis"],
        "original_report_text_only"
    );
    assert_eq!(
        expected["report_counts"],
        serde_json::json!({"total":3,"passed":1,"failed":2,"partial":0,"not_run":0})
    );
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    assert_eq!(
        run_cli(
            [
                "--runtime".to_owned(),
                f.operations.layout().root().to_string_lossy().into_owned(),
                "--project".into(),
                f.project.to_string(),
                "--json".into(),
                "work".into(),
                "verification".into(),
                "--work".into(),
                work.to_string(),
            ],
            &mut stdout,
            &mut stderr
        ),
        CliExit::SUCCESS,
        "{}",
        String::from_utf8_lossy(&stderr)
    );
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&stdout)?["verification_report"],
        expected
    );
    let mut host =
        volicord_host::HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let mcp = host
        .handle(
            serde_json::json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
        "params":{"name":"work_explanation","arguments":{"action":"verification",
            "project_id":f.project.to_string(),"work_item_id":work.to_string()}}}),
        )
        .ok_or("MCP response")?;
    assert_eq!(mcp["result"]["isError"], false, "{mcp}");
    assert_eq!(
        mcp["result"]["structuredContent"]["verification_report"],
        expected
    );
    let live = get(&f, &format!("/?view=work&work={work}"));
    assert!(live.starts_with("HTTP/1.1 200"));
    assert!(live.contains(&en_summary));
    assert!(!live.contains("Recorded checks: "));
    let korean = get(&f, &format!("/?view=work&work={work}&locale=ko"));
    assert!(korean.contains(&ko_summary));
    for execution in &report.executions {
        assert_eq!(
            live.matches(&format!(
                "data-execution-source=\"{}\"",
                execution.source_id
            ))
            .count(),
            1
        );
    }
    for check in &report.checks {
        assert!(live.contains(check.original_outcome.as_deref().ok_or("original report")?));
    }
    let offline = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()))
        .render_snapshot(
            &volicord_viewer::ViewerRequest {
                project_id: f.project,
                locale: ViewerLocale::English,
                view: ViewerView::Work { work: Some(work) },
                requested_language: "en".into(),
                guarded_request: None,
            },
            TimestampMicros::from_unix_micros(123),
        )?
        .html;
    assert!(!offline.contains("<script"));
    assert!(!offline.contains("<form"));
    assert!(offline.contains(&en_summary));
    for check in &report.checks {
        assert!(offline.contains(check.original_outcome.as_deref().ok_or("original report")?));
    }
    if let Some(root) = std::env::var_os("VOLICORD_VERIFICATION_JOURNEY_CAPTURE") {
        let root = std::path::PathBuf::from(root);
        assert!(root.is_absolute());
        std::fs::create_dir_all(&root)?;
        std::fs::write(
            root.join("verification-report.json"),
            serde_json::to_vec_pretty(&report)?,
        )?;
        std::fs::write(root.join("cli.json"), stdout)?;
        std::fs::write(root.join("mcp.json"), serde_json::to_vec_pretty(&mcp)?)?;
        std::fs::write(root.join("live.http"), live)?;
        std::fs::write(root.join("offline.html"), offline)?;
        std::fs::write(root.join("origin.txt"), "Authored negative control. Reused original Command Source, separate Checkpoints and independent later passing diagnostic. No observed comparable retest, autonomous article, genuine task or human acceptance.\n")?;
    }
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    assert_eq!(
        privacy.managed_derived,
        f.operations.privacy_status(f.project)?.managed_derived
    );
    Ok(())
}
#[test]
fn preparation_record_read_correction_delete_and_forget_use_current_operations(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let work = f.goals["relay"];
    let before = f.operations.canonical_basis(f.project)?;
    let plan = f
        .operations
        .prepare_explanation(f.project, ExplanationSubject::Work(work), "ko")?;
    assert!(plan
        .evidence
        .iter()
        .any(|e| e.key == "result" && e.content.to_string().contains("sequence")));
    assert!(plan
        .evidence
        .iter()
        .any(|e| e.key == "verification" && e.content.to_string().contains("reordered-response")));
    assert!(f
        .operations
        .privacy_status(f.project)?
        .managed_derived
        .is_empty());
    let input = f.repository.join("fake-response.json");
    std::fs::write(&input, serde_json::to_vec(&fake(&plan))?)?;
    let args = vec![
        "--runtime".to_owned(),
        f.operations.layout().root().to_string_lossy().into_owned(),
        "--project".into(),
        f.project.to_string(),
        "--json".into(),
        "work".into(),
        "explain".into(),
        "record".into(),
        "--work".into(),
        work.to_string(),
        "--language".into(),
        "ko".into(),
        "--input".into(),
        input.to_string_lossy().into_owned(),
    ];
    let (mut output, mut errors) = (Vec::new(), Vec::new());
    assert_eq!(
        run_cli(args, &mut output, &mut errors),
        CliExit::SUCCESS,
        "{}",
        String::from_utf8_lossy(&errors)
    );
    let stored: serde_json::Value = serde_json::from_slice(&output)?;
    assert_eq!(
        stored["explanation"]["generator_identity_status"],
        "self_reported_not_independently_verified"
    );
    let page = get(
        &f,
        &format!("/?view=work&work={work}&locale=ko&language=ko"),
    );
    assert!(page.contains("class=\"doc-head\""));
    assert!(page.contains("Fake unit-test paragraph"));
    assert!(page.contains("data-question=\"Purpose\" lang=\"ko\" data-content-language=\"ko\""));
    let mixed = get(
        &f,
        &format!("/?view=work&work={work}&locale=en&language=ko"),
    );
    assert!(mixed.contains("<html lang=\"en\">"));
    assert!(mixed.contains("data-question=\"Purpose\" lang=\"ko\" data-content-language=\"ko\""));
    let snapshot = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()))
        .render_snapshot(
            &volicord_viewer::ViewerRequest {
                project_id: f.project,
                locale: ViewerLocale::English,
                view: ViewerView::Overview,
                requested_language: "ko".into(),
                guarded_request: None,
            },
            TimestampMicros::from_unix_micros(123),
        )?
        .html;
    assert!(snapshot.contains("data-question=\"Purpose\" lang=\"ko\" data-content-language=\"ko\""));
    assert!(snapshot.contains("Fake unit-test paragraph"));
    assert!(!snapshot.contains("<form"));

    let action = "Run a browser check with slow responses and confirm loading feedback.";
    assert!(page.contains(&format!(
        "data-question=\"RecordedNextStep\">기록된 다음 행동 인용 (원문 언어): {action}</p>"
    )));
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    // Exact requested language, not UI locale; no hidden generation on reads.
    let untranslated = get(
        &f,
        &format!("/?view=work&work={work}&locale=ko&language=fr"),
    );
    assert!(!untranslated.contains("Fake unit-test paragraph"));
    assert!(untranslated.contains(action));
    let source = before
        .context_items
        .iter()
        .find(|c| c.id == work)
        .ok_or("Goal")?
        .source_basis[0];
    f.operations.correct_context_item(
        f.project,
        work,
        ContextItemCorrectionDraft {
            expected_revision: 1,
            corrected_statement: format!(
                "{}.",
                before
                    .context_items
                    .iter()
                    .find(|c| c.id == work)
                    .ok_or("Goal")?
                    .statement
            ),
            user_authorization_source_id: source,
            kind: CorrectionKind::Expression,
        },
    )?;
    let stale = get(
        &f,
        &format!("/?view=work&work={work}&locale=ko&language=ko"),
    );
    if let Some(root) = std::env::var_os("VOLICORD_READER_CONTROL_CAPTURE") {
        let root = std::path::PathBuf::from(root);
        std::fs::create_dir_all(&root)?;
        let request = volicord_viewer::ViewerRequest {
            project_id: f.project,
            locale: ViewerLocale::Korean,
            view: ViewerView::Work { work: Some(work) },
            requested_language: "ko".into(),
            guarded_request: None,
        };
        let snapshot = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()))
            .render_snapshot(&request, TimestampMicros::from_unix_micros(123))?;
        std::fs::write(root.join("stale-offline.html"), snapshot.html)?;
        std::fs::write(
            root.join("stale-control.json"),
            serde_json::to_vec_pretty(&serde_json::json!({
                "classification":"synthetic correction/staleness control; not normal article success",
                "project":f.project.to_string(),"work":work.to_string(),"human_acceptance":"pending"
            }))?,
        )?;
    }
    assert!(stale.contains("근거가 변경"));
    assert!(!stale.contains("Fake unit-test paragraph"));
    assert!(stale.contains(&format!(
        "data-question=\"RecordedNextStep\">기록된 다음 행동 인용 (원문 언어): {action}</p>"
    )));
    assert!(f
        .operations
        .record_explanation(f.project, ExplanationSubject::Work(work), "ko", fake(&plan))
        .is_err());
    assert_eq!(
        f.operations
            .delete_explanations(f.project, ExplanationSubject::Work(work))?,
        1
    );
    let fresh =
        f.operations
            .prepare_explanation(f.project, ExplanationSubject::Work(work), "ko")?;
    f.operations.record_explanation(
        f.project,
        ExplanationSubject::Work(work),
        "ko",
        fake(&fresh),
    )?;
    assert!(get(&f, &format!("/?view=work&work={work}&language=ko")).contains(action));
    let cp = f.checkpoints["relay-change"];
    assert!(
        f.operations
            .forget_record(f.project, CanonicalRecordId::Checkpoint(cp), source)?
            .managed_derived_cleanup_completed
    );
    assert!(f
        .operations
        .privacy_status(f.project)?
        .managed_derived
        .iter()
        .all(|r| r.content.is_none()));
    let bytes = std::fs::read(f.operations.layout().privacy_store())?;
    assert!(!bytes
        .windows(b"Fake unit-test paragraph".len())
        .any(|window| window == b"Fake unit-test paragraph"));
    let page = get(&f, &format!("/?view=work&work={work}&language=ko"));
    assert!(!page.contains("Fake unit-test paragraph"));
    assert!(!page.contains("data-question=\"RecordedNextStep\""));
    assert!(page.contains("data-question=\"NextStepAvailability\""));
    Ok(())
}
#[test]
fn malformed_language_foreign_basis_and_versions_cannot_be_recorded(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let work = f.goals["export"];
    let plan =
        f.operations
            .prepare_explanation(f.project, ExplanationSubject::Work(work), "fr-CA")?;
    assert!(plan
        .evidence
        .iter()
        .any(|e| e.key == "verification" && e.content.to_string().contains("Failed")));
    for mutation in 0..5 {
        let mut response = fake(&plan);
        match mutation {
            0 => response.format_version += 1,
            1 => response.language = "en".into(),
            2 => response.plan_fingerprint = "wrong".into(),
            3 => response.paragraphs[1].evidence_keys = vec!["foreign".into()],
            _ => response.paragraphs[1].evidence_keys = vec!["goal".into()],
        }
        assert!(f
            .operations
            .record_explanation(f.project, ExplanationSubject::Work(work), "fr-CA", response)
            .is_err());
    }
    assert!(f
        .operations
        .privacy_status(f.project)?
        .managed_derived
        .is_empty());
    Ok(())
}
#[test]
fn conflict_corrupt_cache_and_absent_verification_do_not_claim_success(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut input = reading_fixture::rich_scenario()?;
    input["works"][1]["checkpoints"][0]["verification"] = serde_json::Value::Null;
    let f = reading_fixture::fixture_scenario(input)?;
    for (locale, label) in [
        ("en", "No verification recorded in a Checkpoint"),
        ("ko", "Checkpoint에 기록된 검증 없음"),
    ] {
        let page = get(
            &f,
            &format!("/?view=work&work={}&locale={locale}", f.goals["same_title"]),
        );
        assert!(page.contains(label), "{label}: {page}");
    }
    let work = f.goals["export"];
    let plan = f
        .operations
        .prepare_explanation(f.project, ExplanationSubject::Work(work), "en")?;
    f.operations.record_explanation(
        f.project,
        ExplanationSubject::Work(work),
        "en",
        fake(&plan),
    )?;
    let mut store = Store::open(f.operations.layout().canonical_store())?;
    store.record_contradiction(
        OperationId::from_bytes([0x81; 16]),
        f.project,
        CanonicalRecordId::ContextItem(work),
        CanonicalRecordId::ContextItem(f.goals["relay"]),
    )?;
    drop(store);
    let changed =
        f.operations
            .prepare_explanation(f.project, ExplanationSubject::Work(work), "en")?;
    assert!(!changed.conflicts.is_empty());
    let page = get(&f, &format!("/?view=work&work={work}"));
    assert!(page.contains("The explanation basis changed; the article cannot be shown as current."));
    assert!(!page.contains("Fake unit-test paragraph"));
    f.operations
        .delete_explanations(f.project, ExplanationSubject::Work(work))?;
    f.operations.record_explanation(
        f.project,
        ExplanationSubject::Work(work),
        "en",
        fake(&changed),
    )?;
    let page = get(&f, &format!("/?view=work&work={work}"));
    assert!(page.contains("The evidence includes a recorded contradiction."));
    assert!(!page.contains("The evidence includes a record that supersedes an earlier record."));
    f.operations
        .delete_explanations(f.project, ExplanationSubject::Work(work))?;
    let canonical = f.operations.canonical_basis(f.project)?;
    let source = canonical
        .context_items
        .iter()
        .find(|c| c.id == work)
        .ok_or("Goal")?
        .source_basis[0];
    let grounding =
        volicord_repository_intelligence::CanonicalGrounding::from_read_basis(&canonical)?;
    for (content,label) in [("broken JSON".to_owned(),"Retained content is corrupt."),
        (serde_json::json!({"realization":{"format_kind":EXPLANATION_KIND,"format_version":EXPLANATION_VERSION+1}}).to_string(),"The retained format is unsupported.")] {
        let mut privacy=volicord_privacy::PrivacyStore::open_with(f.operations.layout().privacy_store(),
            DeterministicIdGenerator::new([if content=="broken JSON" {[0xff;16]} else {[0x01;16]}]),
            FixedClock::new(TimestampMicros::from_unix_micros(i64::MAX-1)))?;
        privacy.record_managed_derived(volicord_privacy::ManagedDerivedDraft {
            project_id:f.project,kind:volicord_privacy::ManagedDerivedKind::CachedSummary,
            provider:None,model:None,purpose:format!("explanation:work:{work}:en"),analysis_snapshot:None,
            included_sources:vec![grounding.source_reference(source)?],canonical_links:vec![volicord_privacy::ManagedCanonicalLink::ContextItem(work)],
            content,uncertainty:None,retained_until:None,retention_basis:"Unit-test corrupt cache fixture".into() })?;
        drop(privacy);
        let page = get(&f,&format!("/?view=work&work={work}"));
        assert!(page.contains(label), "{label}: {page}");
        assert!(page.contains("data-question=\"RecordedNextStep\""));
        assert!(page.contains("Remove abandoned temporary files"));
        assert!(page.contains("local CLI/MCP"));
        assert!(!page.contains("delete and regenerate"));
        let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
        let snapshot = viewer.render_snapshot(&volicord_viewer::ViewerRequest {
            project_id: f.project,
            locale: ViewerLocale::English,
            requested_language: "en".into(),
            view: ViewerView::Work { work: Some(work) },
            guarded_request: None,
        }, TimestampMicros::from_unix_micros(951_782_400_123_456))?;
        assert!(snapshot.html.contains("Exported at"));
        assert!(snapshot.html.contains("2000.02.29 00:00 UTC · Unix µs: 951782400123456"));
        assert!(!snapshot.html.contains("delete and regenerate"));
        assert!(!snapshot.html.contains("<form"));
        assert!(!snapshot.html.contains("<script"));
        f.operations.delete_explanations(f.project,ExplanationSubject::Work(work))?;
    }
    assert_eq!(canonical, f.operations.canonical_basis(f.project)?);
    Ok(())
}

#[test]
fn seed_work_explanation_runtime() -> Result<(), Box<dyn std::error::Error>> {
    let disposable = tempfile::tempdir()?;
    let output = std::env::var_os("VOLICORD_EXPLANATION_FIXTURE_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap_or(disposable.path().to_owned());
    std::fs::create_dir_all(&output)?;
    let f = if let Some(case) = std::env::var_os("VOLICORD_EXPLANATION_SIZE_CASE") {
        reading_fixture::scenario_in(
            &output,
            reading_fixture::explanation_size_scenario(
                case.to_str().ok_or("fixture case must be UTF-8")?,
            )?,
        )?
    } else {
        reading_fixture::rich_fixture_in(&output)?
    };
    let manifest = serde_json::json!({"project":f.project.to_string(),"runtime":f.operations.layout().root(),"repository":f.repository,
        "decisions":f.decisions.iter().map(|(k,v)|(k,v.to_string())).collect::<std::collections::BTreeMap<_,_>>(),
        "goals":f.goals.iter().map(|(k,v)|(k,v.to_string())).collect::<std::collections::BTreeMap<_,_>>()});
    std::fs::write(
        output.join("fixture.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    assert!(f
        .operations
        .privacy_status(f.project)?
        .managed_derived
        .is_empty());
    if std::env::var_os("VOLICORD_EXPLANATION_FIXTURE_ROOT").is_some() {
        let _ = f._temporary.keep();
    }
    Ok(())
}

#[test]
fn shared_answers_survive_restart_and_block_deleted_document_and_snapshot_publication(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut input = reading_fixture::rich_scenario()?;
    // Recall intentionally selects the latest Work. Arrange the subject last;
    // unrelated source cases must not accidentally define this lifecycle test.
    let works = input["works"].as_array_mut().ok_or("works")?;
    let index = works
        .iter()
        .position(|w| w["key"] == "checksum")
        .ok_or("checksum")?;
    let subject_work = works.remove(index);
    works.push(subject_work);
    let f = reading_fixture::fixture_scenario(input)?;
    let work = f.goals["checksum"];
    let subject = ExplanationSubject::Work(work);
    let plan = f.operations.prepare_explanation(f.project, subject, "ko")?;
    f.operations
        .record_explanation(f.project, subject, "ko", fake(&plan))?;
    let decision = f.decisions["project"];
    let dp = f.operations.prepare_explanation(
        f.project,
        ExplanationSubject::Decision(decision),
        "ko",
    )?;
    let mut response = fake(&plan);
    response.plan_fingerprint = dp.fingerprint.clone();
    response.paragraphs = [
        (ExplanationQuestion::UserRationale, "user_rationale"),
        (ExplanationQuestion::Recommendation, "recommendation"),
        (ExplanationQuestion::Consequences, "consequences"),
        (ExplanationQuestion::Applicability, "applicability"),
    ]
    .into_iter()
    .map(|(question, key)| ExplanationParagraph {
        citations: Vec::new(),
        question,
        text: format!("Fake decision lifecycle paragraph {question:?}"),
        evidence_keys: vec![key.into()],
    })
    .collect();
    f.operations.record_explanation(
        f.project,
        ExplanationSubject::Decision(decision),
        "ko",
        response,
    )?;
    let restarted = LocalOperations::new(f.operations.layout().clone());
    let (p, profile) = restarted.project_projection_profiled(f.project)?;
    // Work appears in several sections and Decision in catalog/resume; each
    // retained subject/language freshness basis is prepared exactly once.
    assert_eq!(profile.explanation_basis_preparations, 2);
    let selected = p
        .work_history
        .iter()
        .find(|w| w.work_item_id == work)
        .ok_or("Work")?;
    assert_eq!(selected.work_item_id, work);
    let expected = work_answers(selected, "ko", FixedLocale::Korean);
    assert_eq!(
        expected,
        work_answers(
            restarted
                .recall(f.project)?
                .selected_work
                .as_ref()
                .ok_or("Recall Work")?,
            "ko",
            FixedLocale::Korean
        )
    );
    assert!(decision_answers(
        p.resume
            .decisions
            .iter()
            .find(|d| d.decision_id == decision)
            .ok_or("Decision")?,
        "ko",
        FixedLocale::Korean
    )
    .text()
    .contains("Fake decision lifecycle paragraph"));
    for command in ["status", "recall", "decisions"] {
        for locale in ["en", "ko"] {
            let args = [
                "--runtime".to_string(),
                f.operations.layout().root().to_string_lossy().into_owned(),
                "--project".into(),
                f.project.to_string(),
                "--locale".into(),
                locale.into(),
                command.into(),
                "--language".into(),
                "ko".into(),
            ];
            let (mut out, mut errors) = (Vec::new(), Vec::new());
            assert_eq!(
                run_cli(args, &mut out, &mut errors),
                CliExit::SUCCESS,
                "{}",
                String::from_utf8_lossy(&errors)
            );
            let human = String::from_utf8(out)?;
            if command == "recall" {
                assert!(!human.contains("Fake unit-test paragraph"));
                assert!(!human.contains("Fake decision lifecycle paragraph"));
                assert!(human.contains("work verification"));
            } else {
                assert!(human.contains(if command == "decisions" {
                    "Fake decision lifecycle paragraph"
                } else {
                    "Fake unit-test paragraph"
                }));
            }
            assert!(!human.contains("Audit record"));
            assert!(!human.contains(&f.project.to_string()));
            assert!(!human.contains(&work.to_string()));
            assert!(!human.contains("source_details"));
            assert!(!human.contains("NotRequested"));
            assert!(human.contains("--json"));
            assert!(human.contains(if locale == "ko" {
                "호스트 해석"
            } else {
                "Host interpretation"
            }));
            assert!(human.contains(if locale == "ko" {
                "기록된 사실과 파생 상태"
            } else {
                "Recorded facts and derived states"
            }));
        }
    }
    // The compact Recall supplies exact subject/language references instead of
    // embedding the full reader. Recover both actual publications through that
    // public Operations page path; later deletion/forgetting checks stay below.
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    assert_eq!(
        run_cli(
            vec![
                "--runtime".into(),
                f.operations.layout().root().to_string_lossy().into_owned(),
                "--project".into(),
                f.project.to_string(),
                "--json".into(),
                "recall".into(),
                "--language".into(),
                "ko".into()
            ],
            &mut out,
            &mut errors
        ),
        CliExit::SUCCESS
    );
    let recalled: serde_json::Value = serde_json::from_slice(&out)?;
    assert_eq!(recalled["reading_profile"], "resume");
    let decision_ref = &recalled["decisions"]
        .as_array()
        .ok_or("decisions")?
        .iter()
        .find(|row| row["identity"] == decision.to_string())
        .ok_or("Decision reference")?["reading_reference"];
    for (reference, subject, text, expected_plan) in [
        (
            &recalled["selected_work"]["reading_references"]["article"],
            subject,
            "Fake unit-test paragraph",
            plan.fingerprint.as_str(),
        ),
        (
            decision_ref,
            ExplanationSubject::Decision(decision),
            "Fake decision lifecycle paragraph",
            dp.fingerprint.as_str(),
        ),
    ] {
        let args = &reference["inspect"]["arguments"];
        assert_eq!(reference["inspect"]["tool"], "explanation_read");
        assert_eq!(args["project_id"], f.project.to_string());
        assert_eq!(
            args["subject_id"],
            match subject {
                ExplanationSubject::Work(id) => id.to_string(),
                ExplanationSubject::Decision(id) => id.to_string(),
                _ => return Err("unexpected subject".into()),
            }
        );
        assert_eq!(args["language"], "ko");
        assert_eq!(reference["plan_fingerprint"], expected_plan);
        let mut offset = args["offset"].as_u64().ok_or("offset")? as usize;
        let mut fingerprint: Option<String> = None;
        let mut recovered = String::new();
        loop {
            let page = restarted.read_explanation_page(
                f.project,
                subject,
                args["language"].as_str().ok_or("language")?,
                offset,
                fingerprint.as_deref(),
            )?;
            assert_eq!(page["publication_id"], reference["publication_id"]);
            recovered.push_str(page["chunk"].as_str().ok_or("chunk")?);
            let Some(next) = page["next_offset"].as_u64() else {
                break;
            };
            offset = next as usize;
            fingerprint = Some(
                page["fingerprint"]
                    .as_str()
                    .ok_or("fingerprint")?
                    .to_owned(),
            );
        }
        let complete: serde_json::Value = serde_json::from_str(&recovered)?;
        assert!(complete.to_string().contains(text));
    }
    let request = DocumentRequest {
        requested_language: "ko".into(),
        fixed_locale: FixedLocale::Korean,
        generated_at: TimestampMicros::from_unix_micros(123),
        generator: GeneratorIdentity {
            generator: "unit-test".into(),
            agent: None,
            model: None,
        },
        requested_destinations: Vec::new(),
    };
    for (language, locale) in [
        ("en", FixedLocale::English),
        ("ko", FixedLocale::Korean),
        ("fr-CA", FixedLocale::English),
    ] {
        let request = DocumentRequest {
            requested_language: language.into(),
            fixed_locale: locale,
            ..request.clone()
        };
        for selector in [
            WorkSelector::LatestWork,
            WorkSelector::ExactWork(work),
            WorkSelector::ExactWork(f.goals["older"]),
            WorkSelector::Repository,
        ] {
            let (coordinated, profile, documents, _) = restarted.project_documents_read_profiled(
                f.project,
                selector,
                ProjectionDetail::default(),
                &request,
            )?;
            assert_eq!(profile.analysis_snapshot_decodes, 1);
            assert_eq!(profile.candidate_reads, 1);
            if selector == WorkSelector::LatestWork {
                assert_eq!(profile.explanation_basis_preparations, 2);
            }
            assert_eq!(
                documents,
                restarted.documents_from_projection(&coordinated, &request)?
            );
            for document in [
                &documents.project_architecture_guide,
                &documents.decision_report,
                &documents.implementation_plan,
                &documents.handoff_resume,
            ] {
                assert_eq!(
                    document.metadata.canonical_read_fingerprint,
                    coordinated.canonical_read_fingerprint
                );
                assert_eq!(document.metadata.requested_language, language);
            }
        }
    }
    let documents = restarted.documents(f.project, &request)?;
    for d in [
        &documents.project_architecture_guide,
        &documents.decision_report,
        &documents.implementation_plan,
        &documents.handoff_resume,
    ] {
        assert!(d
            .body
            .sections
            .iter()
            .filter(|s| s.role == DocumentSectionRole::Reading)
            .flat_map(|s| &s.claims)
            .any(|c| c
                .text
                .contains("Fake unit-test paragraph for ReportedChange")));
        assert!(d
            .metadata
            .explanations
            .iter()
            .any(|e| e.subject == subject && e.language == "ko"));
        assert!(d
            .markdown
            .content
            .contains("설명 생성기 식별 정보는 자체 보고입니다"));
        assert!(!d
            .markdown
            .content
            .contains("Explanation grounding</summary>"));
        let audit: serde_json::Value = serde_json::from_slice(&d.markdown_audit_json()?)?;
        assert_eq!(
            audit["metadata"]["explanations"],
            serde_json::to_value(&d.metadata.explanations)?
        );
        assert_eq!(
            audit["document"]["sha256"],
            explanation_text_hash(&d.markdown.content)
        );
        assert!(d
            .html
            .content
            .contains("self_reported_not_independently_verified"));
        assert!(!d
            .body
            .sections
            .iter()
            .filter(|s| s.role == DocumentSectionRole::Reading)
            .flat_map(|s| &s.claims)
            .any(|c| c.text.contains("Audit record")
                || c.text.contains("Fake unit-test paragraph for Verification")));
    }
    let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let vr = volicord_viewer::ViewerRequest {
        project_id: f.project,
        locale: ViewerLocale::Korean,
        view: ViewerView::Overview,
        requested_language: "ko".into(),
        guarded_request: None,
    };
    let page = viewer.render_snapshot(&vr, TimestampMicros::from_unix_micros(123))?;
    assert!(page.html.contains("Fake unit-test paragraph"));
    restarted.delete_explanations(f.project, subject)?;
    let doc_path = f.repository.join("deleted-document.html");
    assert!(restarted
        .publish_document(&documents.handoff_resume, OutputFormat::Html, &doc_path)
        .is_err());
    assert!(!doc_path.exists());
    let audit_path = f.repository.join("deleted-document-audit");
    assert!(restarted
        .publish_document_with_audit(&documents.handoff_resume, &audit_path)
        .is_err());
    assert!(!audit_path.exists());
    let snapshot_path = f.repository.join("deleted-snapshot.html");
    assert!(restarted
        .publish_viewer_snapshot(
            &page.html,
            &snapshot_path,
            f.project,
            &page.canonical_read_fingerprint,
            &page.explanations,
            &[],
        )
        .is_err());
    assert!(!snapshot_path.exists());
    assert!(!restarted
        .documents(f.project, &request)?
        .handoff_resume
        .metadata
        .explanations
        .iter()
        .any(|e| e.subject == subject && e.language == "ko"));
    let fresh = restarted.prepare_explanation(f.project, subject, "ko")?;
    restarted.record_explanation(f.project, subject, "ko", fake(&fresh))?;
    assert!(viewer
        .render_snapshot(&vr, TimestampMicros::from_unix_micros(124))?
        .html
        .contains("Fake unit-test paragraph"));
    let source = restarted
        .canonical_basis(f.project)?
        .context_items
        .iter()
        .find(|c| c.id == work)
        .ok_or("Goal")?
        .source_basis[0];
    restarted.forget_record(
        f.project,
        CanonicalRecordId::Checkpoint(f.checkpoints["checksum-change"]),
        source,
    )?;
    assert!(!viewer
        .render_snapshot(&vr, TimestampMicros::from_unix_micros(125))?
        .html
        .contains("Fake unit-test paragraph"));
    assert!(restarted
        .publish_document(
            &documents.handoff_resume,
            OutputFormat::Markdown,
            &f.repository.join("forgotten.md")
        )
        .is_err());
    Ok(())
}

#[test]
fn unrelated_work_pagination_and_failed_generation_preserve_exact_answers(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let work = f.goals["relay"];
    let subject = ExplanationSubject::Work(work);
    let plan = f.operations.prepare_explanation(f.project, subject, "en")?;
    f.operations
        .record_explanation(f.project, subject, "en", fake(&plan))?;
    let canonical = f.operations.canonical_basis(f.project)?;
    // Independent source identity and exact selected revision, before reading output.
    let cp = canonical
        .checkpoint_history
        .iter()
        .find(|c| c.id == f.checkpoints["relay-change"])
        .ok_or("checkpoint")?;
    let result = plan
        .evidence
        .iter()
        .find(|e| e.key == "result")
        .ok_or("result")?;
    assert_eq!(result.identity, cp.id.to_string());
    assert_eq!(result.revision, cp.revision);
    assert_eq!(result.field, "state_change");
    assert_eq!(result.content, serde_json::json!(cp.state_change));
    // A partial or failed attempt cannot replace the last successful realization.
    for mutation in 0..3 {
        let mut response = fake(&plan);
        match mutation {
            0 => {
                response.paragraphs.clear();
            }
            1 => response.paragraphs[0].text.clear(),
            _ => response.paragraphs[1].evidence_keys = vec!["unprepared-key".into()],
        }
        assert!(f
            .operations
            .record_explanation(f.project, subject, "en", response)
            .is_err());
    }
    assert_eq!(
        f.operations
            .privacy_status(f.project)?
            .managed_derived
            .len(),
        1
    );
    let mut store = Store::open(f.operations.layout().canonical_store())?;
    let other = canonical
        .checkpoint_history
        .iter()
        .find(|c| c.work_item_id == Some(f.goals["same_title"]))
        .ok_or("other checkpoint")?;
    store.record_checkpoint(
        OperationId::from_bytes([0xa8; 16]),
        f.project,
        CheckpointDraft {
            expected_project_revision: canonical.project.revision,
            work_item_id: other.work_item_id,
            kind: CheckpointKind::Handoff,
            goal: other.goal.clone(),
            work_state: WorkState::Completed,
            state_change: Some("Unrelated completed Work: CSV bytes replaced.".into()),
            source_basis: other.source_basis.clone(),
            changed_source_basis: other.changed_source_basis.clone(),
            changed_paths: other.changed_paths.clone(),
            applied_decisions: other.applied_decisions.clone(),
            verification: Vec::new(),
            user_review: other.user_review.clone(),
            user_acceptance: other.user_acceptance.clone(),
            known_limits: Vec::new(),
            non_goals: Vec::new(),
            open_questions: Vec::new(),
            next_step: "Other Work only".into(),
            handoff_to: Some("next".into()),
        },
    )?;
    drop(store);
    assert_eq!(
        f.operations.prepare_explanation(f.project, subject, "en")?,
        plan
    );
    for page in [0, 1, 20] {
        let (p, _) = f.operations.project_projection_detail_profiled(
            f.project,
            WorkSelector::ExactWork(work),
            ProjectionDetail {
                work_page: page,
                ..Default::default()
            },
        )?;
        let w = p.selected_work.ok_or("exact Work")?;
        assert_eq!(
            w.reading
                .answers
                .result
                .as_ref()
                .ok_or("result")?
                .basis
                .record,
            ReadingRecord::Checkpoint(cp.id)
        );
        assert_eq!(
            w.reading
                .answers
                .latest_state
                .as_ref()
                .ok_or("state")?
                .checkpoint_id,
            cp.id
        );
        for locale in [FixedLocale::English, FixedLocale::Korean] {
            let answer = work_answers(&w, "en", locale);
            assert_eq!(
                answer.prose[1].text,
                "Fake unit-test paragraph for ReportedChange"
            );
            assert_eq!(answer.explanation_state, ExplanationState::Current);
            assert!(!answer.text().contains("CSV bytes replaced"));
        }
    }
    Ok(())
}

#[test]
fn recorded_action_preserves_full_text_and_distinguishes_missing_information(
) -> Result<(), Box<dyn std::error::Error>> {
    let long = format!(
        "{}Confirm the pending indicator under slow responses.",
        "Review the recorded setup. ".repeat(20)
    );
    for direction in [None, Some(""), Some("   "), Some(long.as_str())] {
        let mut input = reading_fixture::rich_scenario()?;
        let selected = input["works"]
            .as_array_mut()
            .ok_or("works")?
            .iter_mut()
            .find(|w| w["key"] == "relay")
            .ok_or("relay")?;
        if let Some(text) = direction {
            selected["checkpoints"][0]["next_step"] = serde_json::json!(text);
        } else {
            selected["checkpoints"] = serde_json::json!([]);
        }
        if direction.is_some_and(|s| s.trim().is_empty()) {
            // Canonical authoring rejects blank direction rather than fabricating
            // one. A deficient read DTO must likewise never inherit an old step.
            assert!(reading_fixture::fixture_scenario(input).is_err());
            let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
            let mut work = f
                .operations
                .project_projection_selected(f.project, WorkSelector::ExactWork(f.goals["relay"]))?
                .selected_work
                .ok_or("Work")?;
            work.reading.next_step.original_text = direction.map(str::to_owned);
            let answers = work_answers(&work, "en", FixedLocale::English);
            assert!(answers.recorded_next_action().is_none());
            assert_eq!(
                answers.next_step_answer().ok_or("gap")?.role,
                AnswerRole::Unavailable
            );
            continue;
        }
        let f = reading_fixture::fixture_scenario(input)?;
        let work = f.goals["relay"];
        let projection = f
            .operations
            .project_projection_selected(f.project, WorkSelector::ExactWork(work))?;
        let selected = projection.selected_work.as_ref().ok_or("Work")?;
        let answers = work_answers(selected, "en", FixedLocale::English);
        let page = get(&f, &format!("/?view=work&work={work}"));
        if direction.is_some_and(|s| !s.trim().is_empty()) {
            assert_eq!(
                answers
                    .recorded_next_action()
                    .ok_or("action")?
                    .recorded_text,
                long
            );
            assert!(page.contains(&format!("data-question=\"RecordedNextStep\">Recorded next action quotation (original language): {long}</p>")));
        } else {
            assert!(answers.recorded_next_action().is_none());
            assert!(!page.contains("data-question=\"RecordedNextStep\""));
            assert_eq!(
                answers.next_step_answer().ok_or("gap")?.role,
                AnswerRole::Unavailable
            );
            assert!(page.contains(if direction.is_none() {
                "this Work has no Checkpoint"
            } else {
                "latest Checkpoint"
            }));
        }
        assert!(f
            .operations
            .project_projection_selected(
                f.project,
                WorkSelector::ExactWork(ContextItemId::from_bytes([0; 16]))
            )
            .is_err());
    }
    Ok(())
}

#[test]
fn large_retained_envelopes_keep_complete_viewer_reading_and_bounded_documents(
) -> Result<(), Box<dyn std::error::Error>> {
    for case in ["metadata_heavy", "near_read_limit"] {
        let f =
            reading_fixture::fixture_scenario(reading_fixture::explanation_size_scenario(case)?)?;
        let work = f.goals["relay"];
        let canonical = f.operations.canonical_basis(f.project)?;
        for language in ["en", "ko"] {
            let subject = ExplanationSubject::Work(work);
            let plan = f
                .operations
                .prepare_explanation(f.project, subject, language)?;
            let mut response = fake(&plan);
            response.language = language.into();
            let size = serde_json::to_vec(&response)?.len();
            response.paragraphs[0]
                .text
                .push_str(&"x".repeat(16384 - size));
            let expected = response.paragraphs[0].text.clone();
            let retained = f
                .operations
                .record_explanation(f.project, subject, language, response)?;
            assert!(serde_json::to_vec(&retained)?.len() > 16384);
            let decision = f.decisions["project"];
            let dp = f.operations.prepare_explanation(
                f.project,
                ExplanationSubject::Decision(decision),
                language,
            )?;
            let mut dr = fake(&dp);
            dr.language = language.into();
            dr.paragraphs = [
                (ExplanationQuestion::UserRationale, "user_rationale"),
                (ExplanationQuestion::Recommendation, "recommendation"),
                (ExplanationQuestion::Consequences, "consequences"),
                (ExplanationQuestion::Applicability, "applicability"),
            ]
            .into_iter()
            .map(|(question, key)| ExplanationParagraph {
                citations: Vec::new(),
                question,
                text: format!("Authored Decision consumer control {question:?}"),
                evidence_keys: vec![key.into()],
            })
            .collect();
            f.operations.record_explanation(
                f.project,
                ExplanationSubject::Decision(decision),
                language,
                dr,
            )?;
            let restarted = LocalOperations::new(f.operations.layout().clone());
            let projection =
                restarted.project_projection_selected(f.project, WorkSelector::ExactWork(work))?;
            let answers = work_answers(
                projection.selected_work.as_ref().ok_or("selected")?,
                language,
                FixedLocale::English,
            );
            assert_eq!(answers.explanation_state, ExplanationState::Current);
            assert_eq!(answers.prose[0].text, expected);
            assert!(answers.recorded_next_action().is_some());
            let page = get(&f, &format!("/?view=work&work={work}&language={language}"));
            assert!(page.contains(&expected));
            let decision_page = get(
                &f,
                &format!("/?view=work&work={}&language={language}", f.goals["older"]),
            );
            assert!(decision_page.contains("Authored Decision consumer control"));
            let request = DocumentRequest {
                requested_language: language.into(),
                fixed_locale: if language == "ko" {
                    FixedLocale::Korean
                } else {
                    FixedLocale::English
                },
                generated_at: TimestampMicros::from_unix_micros(123),
                generator: GeneratorIdentity {
                    generator: "structural-size-control".into(),
                    agent: None,
                    model: None,
                },
                requested_destinations: Vec::new(),
            };
            let documents = restarted.documents_from_projection(&projection, &request)?;
            for document in [
                &documents.project_architecture_guide,
                &documents.decision_report,
                &documents.implementation_plan,
                &documents.handoff_resume,
            ] {
                assert!(!document.markdown.content.contains(&expected));
                assert!(!document.html.content.contains(&expected));
                let summary = document
                    .body
                    .sections
                    .iter()
                    .flat_map(|section| &section.claims)
                    .find(|claim| claim.identity == format!("work-summary:{work}"))
                    .ok_or("Work summary")?;
                assert!(summary.text.contains(if language == "ko" {
                    "검증 보고"
                } else {
                    "Verification reports"
                }));
                assert!(document
                    .metadata
                    .explanations
                    .iter()
                    .any(|e| e.subject == subject && e.language == language));
            }
            let destination = f._temporary.path().join(format!("{case}-{language}.html"));
            let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
            let vr = volicord_viewer::ViewerRequest {
                project_id: f.project,
                locale: if language == "ko" {
                    ViewerLocale::Korean
                } else {
                    ViewerLocale::English
                },
                view: ViewerView::Overview,
                requested_language: language.into(),
                guarded_request: None,
            };
            viewer.export_snapshot_at(&vr, TimestampMicros::from_unix_micros(123), &destination)?;
            let snapshot = std::fs::read_to_string(&destination)?;
            assert!(snapshot.contains(&expected));
            assert!(snapshot.contains("Authored Decision consumer control"));
        }
        assert_eq!(canonical, f.operations.canonical_basis(f.project)?);
    }
    Ok(())
}

#[test]
fn same_work_course_survives_verification_retry_resume_and_missing_sources(
) -> Result<(), Box<dyn std::error::Error>> {
    for no_change in [false, true] {
        let mut input = reading_fixture::rich_scenario()?;
        let work_input = input["works"]
            .as_array_mut()
            .ok_or("works")?
            .iter_mut()
            .find(|w| w["key"] == "relay")
            .ok_or("relay")?;
        work_input["checkpoints"] = serde_json::json!([
            {"key":"investigate","work":"InProgress","verification":"Failed",
             "review":"NotRequested","acceptance":"NotRequested","paths":[],
             "state_change":"Investigated inverted response arrival; the regression failed.",
             "outcome":"Inverted arrival regression failed", "next_step":"Add the sequence guard",
             "limits":["Browser behavior untested"]},
            {"key":"fix","work":"Completed","verification":"Passed",
             "review":"NotRequested","acceptance":"NotRequested",
             "paths": if no_change { vec![] } else { vec!["runtime/query_boundary.ts"] },
             "state_change":if no_change {"Investigation only: no code change was made."} else {
                 "Tagged requests with a sequence; stale responses cannot replace newer results. Cancellation was not added."},
             "outcome":"Only the inverted arrival unit regression passed",
             "next_step":"Check browser loading feedback", "limits":["Browser behavior untested"]},
            {"key":"resume","work":"Paused","verification":"Passed",
             "review":"NotRequested","acceptance":"NotRequested","paths":[],
             "state_change":"Resumed and reran only the unit regression.",
             "outcome":"Unit regression passed again", "next_step":"Check browser loading feedback",
             "limits":["Browser behavior remains untested"]}
        ]);
        let f = reading_fixture::fixture_scenario(input)?;
        let work = f.goals["relay"];
        let subject = ExplanationSubject::Work(work);
        let plan = f.operations.prepare_explanation(f.project, subject, "en")?;
        let cp = f.checkpoints["fix"];
        let change_key = format!("change:{cp}");
        assert!(plan.evidence.iter().any(|e| e.key == change_key
            && e.content["reported_change"]
                .as_str()
                .is_some_and(|s| s.contains(if no_change {
                    "no code change"
                } else {
                    "Cancellation was not added"
                }))));
        assert_eq!(
            plan.evidence
                .iter()
                .filter(|e| e.key.starts_with("course:"))
                .count(),
            3
        );
        assert!(plan.evidence.iter().any(
            |e| e.key == "result" && e.content.as_str().is_some_and(|s| s.contains("Resumed"))
        ));
        let mut response = fake(&plan);
        for p in response.paragraphs.iter_mut().filter(|p| {
            matches!(
                p.question,
                ExplanationQuestion::ReportedChange | ExplanationQuestion::ExpectedEffect
            )
        }) {
            p.evidence_keys = vec![change_key.clone()];
        }
        response.generator.host = "authored-grounded-control".into();
        response.paragraphs[0].text =
            "Users need current-query results when responses arrive out of order.".into();
        response.paragraphs[1].text = if no_change {
            "The failed arrival regression was investigated. No code change was reported; later unit reruns passed."
        } else {
            "The failed arrival regression was investigated. Requests were tagged with a sequence so stale responses cannot replace newer results; cancellation was not added."
        }.into();
        response.paragraphs[1]
            .evidence_keys
            .push(format!("change:{}", f.checkpoints["investigate"]));
        response.paragraphs[2].text = if no_change {
            "No changed runtime effect is established by this investigation."
        } else {
            "Visible results should follow the latest query; no network cancellation is claimed."
        }
        .into();
        response.paragraphs[3].text = "The failed unit regression was retried successfully. Only unit checks are recorded; browser behavior remains untested.".into();
        response.paragraphs[3].evidence_keys.extend([
            format!("history:{}", f.checkpoints["investigate"]),
            format!("history:{}", f.checkpoints["fix"]),
            format!("limits:{}", f.checkpoints["resume"]),
        ]);
        response.paragraphs[4].text = "Check browser loading feedback.".into();
        let supported_fixture = |realization: &ExplanationRealization| {
            let wording = realization
                .paragraphs
                .iter()
                .map(|p| p.text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            wording.contains("browser behavior remains untested")
                && wording.contains("failed unit regression")
                && ![
                    "browser checks passed",
                    "requests were cancelled",
                    "user accepted",
                ]
                .iter()
                .any(|claim| wording.contains(claim))
        };
        assert!(supported_fixture(&response));
        for unsupported in [
            "browser checks passed",
            "requests were cancelled",
            "user accepted",
        ] {
            let mut counterexample = response.clone();
            counterexample.paragraphs[3].text.push_str(unsupported);
            assert!(!supported_fixture(&counterexample));
        }
        validate_explanation(&plan, &response)?;
        let mut wrong = response.clone();
        wrong.paragraphs[1].evidence_keys = vec!["next_step".into()];
        assert!(validate_explanation(&plan, &wrong).is_err());
        wrong.paragraphs[1].evidence_keys = vec![format!("change:{}", f.checkpoints["other"])];
        assert!(validate_explanation(&plan, &wrong).is_err());
        f.operations
            .record_explanation(f.project, subject, "en", response)?;
        let exact = f
            .operations
            .project_projection_selected(f.project, WorkSelector::ExactWork(work))?;
        let selected = exact.selected_work.as_ref().ok_or("Work")?;
        let overview = exact
            .work_overview
            .completed
            .items
            .iter()
            .chain(&exact.work_overview.remaining.items)
            .find(|w| w.work_item_id == work)
            .ok_or("overview")?;
        assert_eq!(selected.reading, overview.reading);
        let answers = work_answers(selected, "en", FixedLocale::English);
        assert!(answers.facts.iter().any(
            |a| a.question == "HistoricalVerification" && a.text.contains("regression failed")
        ));
        assert!(answers
            .facts
            .iter()
            .any(|a| a.question == "HistoricalVerification"
                && a.text.contains("unit regression passed")));
        assert!(answers
            .facts
            .iter()
            .any(|a| a.question == "UserAcceptance" && !a.text.contains("Accepted")));
        assert!(answers.facts.iter().any(|a| a.question == "RecordedLimits"
            && a.text.contains("Browser behavior remains untested")
            && a.evidence_keys
                .iter()
                .any(|k| k.contains(&f.checkpoints["resume"].to_string()))));
        let page = get(&f, &format!("/?view=work&work={work}"));
        assert!(page.contains("Inverted arrival regression failed"));
        let mut canonical = f.operations.canonical_basis(f.project)?;
        let source = canonical
            .context_items
            .iter()
            .find(|c| c.id == work)
            .ok_or("goal")?
            .source_basis[0];
        canonical.sources.retain(|s| s.source.id != source);
        let incomplete = prepare_explanation(&canonical, subject, "en")?;
        assert_ne!(incomplete.fingerprint, plan.fingerprint);
        assert!(incomplete
            .source_status
            .iter()
            .any(|s| s["identity"] == source.to_string() && s["availability"] == "Unavailable"));
        assert!(validate_explanation(&incomplete, &fake(&plan)).is_err());
    }
    Ok(())
}

#[test]
fn decision_context_is_exact_scoped_and_shared_with_documents_and_recall(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let canonical = f.operations.canonical_basis(f.project)?;
    let id = f.decisions["explicit"];
    let subject = ExplanationSubject::Decision(id);
    let d = canonical
        .active_decisions
        .iter()
        .find(|d| d.decision.id == id)
        .ok_or("Decision")?;
    let q = canonical
        .terminal_question_history
        .iter()
        .find(|q| q.id == d.decision.question_id)
        .ok_or("Question")?;
    let plan = f.operations.prepare_explanation(f.project, subject, "en")?;
    assert_eq!(
        plan.evidence
            .iter()
            .find(|e| e.key == "recommendation")
            .ok_or("recommendation")?
            .content["alternative_key"],
        "remote"
    );
    assert_eq!(
        plan.evidence
            .iter()
            .find(|e| e.key == "choice")
            .ok_or("choice")?
            .content["chosen_alternative_key"],
        "local"
    );
    let context = plan
        .evidence
        .iter()
        .find(|e| e.key == "question_context")
        .ok_or("context")?;
    assert_eq!(context.record_kind, "question");
    assert_eq!(context.identity, q.id.to_string());
    assert_eq!(context.revision, d.decision.question_revision);
    assert_eq!(context.content["problem"], q.prompt_basis);
    assert_eq!(
        plan.evidence
            .iter()
            .find(|e| e.key == "user_rationale")
            .ok_or("rationale")?
            .content,
        serde_json::Value::Null
    );
    let mut response = fake(&plan);
    response.paragraphs = [
        (ExplanationQuestion::Synopsis, vec!["question_context"], "Which boundary should support the recorded work?"),
        (ExplanationQuestion::UserRationale, vec!["user_rationale", "choice", "question_context"], "The recorded question asks about the boundary. The user chose local; no user rationale is recorded."),
        (ExplanationQuestion::Recommendation, vec!["recommendation"], "The agent recommended remote. The recorded rationale says: Prefer a bounded local boundary. The fields are retained separately without inferring another intended recommendation."),
        (ExplanationQuestion::Consequences, vec!["consequences"], "These are expected alternative consequences; selecting local is not proof of implementation."),
        (ExplanationQuestion::Applicability, vec!["applicability"], "The choice applies to its recorded Work scope and needs review."),
    ].into_iter().map(|(question, keys, text)| ExplanationParagraph { citations: Vec::new(), question,
        text:text.into(), evidence_keys:keys.into_iter().map(str::to_owned).collect() }).collect();
    f.operations
        .record_explanation(f.project, subject, "en", response)?;
    let p = f
        .operations
        .project_projection_selected(f.project, WorkSelector::ExactWork(f.goals["older"]))?;
    let selected = p
        .selected_work_decisions
        .iter()
        .find(|d| d.decision.decision_id == id)
        .ok_or("scoped")?;
    assert_eq!(
        selected
            .decision
            .question_context
            .as_ref()
            .ok_or("context")?
            .prompt,
        q.prompt_basis
    );
    let recall = p
        .resume
        .decisions
        .iter()
        .find(|d| d.decision_id == id)
        .ok_or("Recall")?;
    assert_eq!(
        decision_answers(&selected.decision, "en", FixedLocale::English),
        decision_answers(recall, "en", FixedLocale::English)
    );
    let answers = decision_answers(recall, "en", FixedLocale::English);
    assert!(answers
        .facts
        .iter()
        .any(|a| a.question == "QuestionContext" && a.text.contains(&q.prompt_basis)));
    let page = get(&f, &format!("/?view=work&work={}", f.goals["older"]));
    assert!(page.contains("Recorded question context quotation"));
    assert!(page.contains("no user rationale is recorded"));
    assert!(page.contains("The agent recommended remote."));
    let decision = page
        .split_once(&format!("data-related-decision=\"{id}\""))
        .ok_or("rendered Decision")?
        .1;
    let (reading, originals) = decision
        .split_once("class=\"record-box decision-originals\"")
        .ok_or("Decision reading and originals")?;
    assert!(reading.contains("Which boundary should support the recorded work?"));
    let (opening, remainder) = reading
        .split_once("<details class=\"record-box publication-metadata\">")
        .ok_or("repository status disclosure")?;
    assert!(opening.contains("decision-opening-question"));
    assert!(opening.contains("No rationale was recorded."));
    assert!(remainder.contains("<details class=\"decision-synopsis\">"));
    assert!(originals.contains("Which boundary should support the recorded work?"));
    assert_eq!(
        selected.decision.recommended_alternative_key.as_deref(),
        Some("remote")
    );
    assert_eq!(
        selected.decision.chosen_alternative_key.as_deref(),
        Some("local")
    );
    let work_plan = f.operations.prepare_explanation(
        f.project,
        ExplanationSubject::Work(f.goals["older"]),
        "en",
    )?;
    assert!(work_plan
        .evidence
        .iter()
        .any(|e| e.key == format!("decision:{id}:question_context")));
    assert!(!work_plan
        .evidence
        .iter()
        .any(|e| e.identity == f.decisions["other_work"].to_string()));
    let request = DocumentRequest {
        requested_language: "en".into(),
        fixed_locale: FixedLocale::English,
        generated_at: TimestampMicros::from_unix_micros(123),
        generator: GeneratorIdentity {
            generator: "context-control".into(),
            agent: None,
            model: None,
        },
        requested_destinations: Vec::new(),
    };
    let documents = f.operations.documents_from_projection(&p, &request)?;
    assert!(documents
        .decision_report
        .markdown
        .content
        .contains(&q.prompt_basis));
    let mut changed = canonical.clone();
    let newer = changed
        .terminal_question_history
        .iter_mut()
        .find(|q| q.id == d.decision.question_id)
        .ok_or("q")?;
    newer.revision += 1;
    newer.prompt_basis =
        "UNSUPPORTED newer question must not substitute for displayed history".into();
    let unavailable = prepare_explanation(&changed, subject, "en")?;
    assert_ne!(plan.fingerprint, unavailable.fingerprint);
    assert_eq!(
        unavailable
            .evidence
            .iter()
            .find(|e| e.key == "question_context")
            .ok_or("missing context")?
            .content["availability"],
        "Unavailable"
    );
    assert!(!serde_json::to_string(&unavailable)?.contains("UNSUPPORTED newer question"));
    assert!(validate_explanation(&unavailable, &fake(&plan)).is_err());
    assert_eq!(canonical, f.operations.canonical_basis(f.project)?);
    Ok(())
}

#[test]
fn authored_sections_and_comparisons_reach_live_and_offline_without_enum_titles(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let work = f.goals["relay"];
    let plan = f
        .operations
        .prepare_explanation(f.project, ExplanationSubject::Work(work), "en")?;
    let mut article = fake(&plan);
    article.paragraphs = [
        (
            ExplanationQuestion::Heading,
            "Investigating the recorded result",
        ),
        (
            ExplanationQuestion::Synopsis,
            "This authored control exercises record-grounded reading.",
        ),
        (
            ExplanationQuestion::SectionHeading,
            "What the observation can tell us",
        ),
        (
            ExplanationQuestion::Narrative,
            concat!(
                "The following comparison preserves reported conditions separately from conclusions.\n\n",
                "```sh\nprintf '%s\\n' observed\n```\n",
                "Read the result before comparing conditions."
            ),
        ),
        (
            ExplanationQuestion::SectionHeading,
            "Conditions and measured outcomes",
        ),
        (
            ExplanationQuestion::ComparisonCondition,
            "A recorded Checkpoint reports verification",
        ),
        (
            ExplanationQuestion::ComparisonResult,
            "The report alone does not establish current source coverage",
        ),
        (
            ExplanationQuestion::SectionHeading,
            "Results of the recorded checks",
        ),
        (
            ExplanationQuestion::Verification,
            "The recorded checks have a bounded scope.",
        ),
        (ExplanationQuestion::SectionHeading, "What to inspect next"),
        (
            ExplanationQuestion::NextStep,
            "Review the reported result before proceeding.",
        ),
    ]
    .into_iter()
    .map(|(question, text)| ExplanationParagraph {
        question,
        text: text.into(),
        evidence_keys: if question == ExplanationQuestion::NextStep {
            vec!["next_step".into()]
        } else {
            vec!["goal".into(), "verification".into()]
        },
        citations: Vec::new(),
    })
    .collect();
    f.operations
        .record_explanation(f.project, ExplanationSubject::Work(work), "en", article)?;
    let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let request = volicord_viewer::ViewerRequest {
        project_id: f.project,
        locale: ViewerLocale::English,
        view: ViewerView::Work { work: Some(work) },
        requested_language: "en".into(),
        guarded_request: None,
    };
    let live = get(&f, &format!("/?view=work&work={work}"));
    let offline = viewer
        .render_snapshot(&request, TimestampMicros::from_unix_micros(1))?
        .html;
    for page in [live, offline] {
        assert!(page.contains(">What the observation can tell us</h3>"));
        assert!(page.contains(">What to inspect next</h3>"));
        assert!(page.contains(">Conditions and measured outcomes</h3>"));
        let selected_work = page
            .split_once(&format!(
                "data-work-layout=\"grouped\" data-work-id=\"{work}\""
            ))
            .ok_or("Work article")?
            .1;
        let reading = selected_work
            .split_once("data-reading-group=\"work\"")
            .ok_or("reading")?
            .1;
        let (body, checks) = reading
            .split_once("data-reading-group=\"checks\"")
            .ok_or("checks")?;
        let checks = checks
            .split_once("data-reading-group=\"records\"")
            .ok_or("records")?
            .0;
        assert!(!body.contains("data-question=\"Verification\""));
        assert!(body.contains(
            "data-example-language=\"sh\">printf &#39;%s\\n&#39; observed</code></pre><p>Read the result before comparing conditions.</p>"
        ));
        assert!(body.contains("What to inspect next"));
        assert_eq!(checks.matches("data-question=\"Verification\"").count(), 1);
        assert!(checks.contains("Results of the recorded checks</h3>"));
        assert!(checks.contains("The recorded checks have a bounded scope."));
        assert!(!page.contains("comparison-card"));
        assert!(page.contains("<p class=\"work-identifier\"><span>Work ID</span>"));
        assert!(page.contains(&format!("<code>{work}</code></p>")));
        let condition = page
            .find("data-question=\"ComparisonCondition\"")
            .ok_or("condition")?;
        let result = page
            .find("data-question=\"ComparisonResult\"")
            .ok_or("result")?;
        assert!(condition < result);
        assert!(page[condition..result].contains("</p>"));
        assert!(
            page.find("What the observation can tell us")
                .ok_or("first")?
                < page.find("What to inspect next").ok_or("last")?
        );
        assert!(!page.contains(">Change / investigation</h3>"));
    }
    Ok(())
}

#[test]
fn independent_verification_report_is_readable_with_no_article(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let work = f.goals["relay"];
    let before = f.operations.canonical_basis(f.project)?;
    let report = f.operations.read_work_verification(f.project, work)?;
    assert!(!report.checks.is_empty());
    let request = volicord_viewer::ViewerRequest {
        project_id: f.project,
        locale: ViewerLocale::English,
        view: ViewerView::Work { work: Some(work) },
        requested_language: "en".into(),
        guarded_request: None,
    };
    let offline = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()))
        .render_snapshot(&request, TimestampMicros::from_unix_micros(1))?
        .html;
    for page in [get(&f, &format!("/?view=work&work={work}")), offline] {
        assert!(page.contains("verification-report"));
        assert!(page.contains("verification-check"));
        assert!(page.contains("Original verification report quotation"));
        assert!(page.contains("Comparison unresolved"));
        assert!(page.contains("Exit status proves no assertions"));
    }
    let mut korean = request.clone();
    korean.locale = ViewerLocale::Korean;
    korean.requested_language = "ko".into();
    let offline = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()))
        .render_snapshot(&korean, TimestampMicros::from_unix_micros(1))?
        .html;
    for page in [
        get(
            &f,
            &format!("/?view=work&work={work}&locale=ko&language=ko"),
        ),
        offline,
    ] {
        assert!(page.contains("<p class=\"work-identifier\"><span>작업 ID</span>"));
        assert!(page.contains(&format!("<code>{work}</code></p>")));
    }
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    Ok(())
}

#[test]
fn verification_only_snapshot_revalidates_retention_without_any_article(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let work = f.goals["goal_only"];
    let analysis = f
        .operations
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    let source = f
        .operations
        .run_work_command(volicord_operations::WorkCommandRequest {
            project_id: f.project,
            work_item_id: work,
            analysis_snapshot_id: analysis,
            command_label: "Observed independent command".into(),
            program: "python3".into(),
            arguments: vec!["-B".into(), "-c".into(), "print('not an assertion')".into()],
            timeout: std::time::Duration::from_secs(3),
            retain_seconds: 3600,
        })?
        .source_id;
    let request = volicord_viewer::ViewerRequest {
        project_id: f.project,
        locale: ViewerLocale::English,
        view: ViewerView::Work { work: Some(work) },
        requested_language: "en".into(),
        guarded_request: None,
    };
    let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let page = viewer.render_snapshot(&request, TimestampMicros::from_unix_micros(1))?;
    assert!(page.explanations.is_empty());
    assert!(!page.verification_basis.is_empty());
    assert!(page.html.contains("verification-execution"));
    assert!(page.html.contains("execution-time tree was not rechecked"));
    let permitted = f._temporary.path().join("permitted.html");
    f.operations.publish_viewer_snapshot(
        &page.html,
        &permitted,
        f.project,
        &page.canonical_read_fingerprint,
        &page.explanations,
        &page.verification_basis,
    )?;
    let canonical = f.operations.canonical_basis(f.project)?;
    f.operations
        .delete_work_source_observation(f.project, work, source)?;
    let denied = f._temporary.path().join("deleted-execution.html");
    assert!(f
        .operations
        .publish_viewer_snapshot(
            &page.html,
            &denied,
            f.project,
            &page.canonical_read_fingerprint,
            &page.explanations,
            &page.verification_basis
        )
        .is_err());
    assert!(!denied.exists());
    assert_eq!(canonical, f.operations.canonical_basis(f.project)?);
    let fresh = viewer.render_snapshot(&request, TimestampMicros::from_unix_micros(2))?;
    assert!(fresh.verification_basis.is_empty());
    assert!(!fresh.html.contains("execution-time tree was not rechecked"));
    assert!(fresh.html.contains("Observed independent command")); // canonical label survives
    Ok(())
}

#[test]
fn recorded_decision_reason_remains_readable_without_generated_article(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let id = f.decisions["explicit"];
    let request = volicord_viewer::ViewerRequest {
        project_id: f.project,
        locale: ViewerLocale::English,
        view: ViewerView::Work {
            work: Some(f.goals["older"]),
        },
        requested_language: "en".into(),
        guarded_request: None,
    };
    let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    for page in [
        get(&f, &format!("/?view=work&work={}", f.goals["older"])),
        viewer
            .render_snapshot(&request, TimestampMicros::from_unix_micros(1))?
            .html,
    ] {
        let selected = page
            .split(&format!("id=\"work-{}-decision-{id}\"", f.goals["older"]))
            .nth(1)
            .ok_or("selected decision")?;
        let recorded = selected
            .split("class=\"reading-section recorded-choice\"")
            .nth(1)
            .ok_or("recorded choice")?
            .split("</section>")
            .next()
            .ok_or("section")?;
        assert!(recorded.contains("Prefer a bounded local boundary"));
        assert!(recorded.contains("User rationale is not recorded"));
        assert!(recorded.contains("expected consequences, not verified implementation effects"));
        assert!(!recorded.contains("<pre>"));
        assert!(!page.contains("<details class=\"record-box\" open"));
    }
    Ok(())
}

#[test]
fn verification_displays_distinct_named_executions_and_numeric_facts_without_article(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let work = f.goals["goal_only"];
    let analysis = f
        .operations
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    let mut runs = Vec::new();
    for exit in [3, 0] {
        let result = f
            .operations
            .run_work_command(volicord_operations::WorkCommandRequest {
                project_id: f.project,
                work_item_id: work,
                analysis_snapshot_id: analysis,
                command_label: "Same <check> & label".into(),
                program: "python3".into(),
                arguments: vec![
                    "-c".into(),
                    format!("print('output is not an assertion'); raise SystemExit({exit})"),
                ],
                timeout: std::time::Duration::from_secs(3),
                retain_seconds: 3600,
            })?;
        runs.push((result.source_id, exit));
    }
    let before = f.operations.canonical_basis(f.project)?;
    let request = volicord_viewer::ViewerRequest {
        project_id: f.project,
        locale: ViewerLocale::English,
        view: ViewerView::Work { work: Some(work) },
        requested_language: "en".into(),
        guarded_request: None,
    };
    for page in [
        get(&f, &format!("/?view=work&work={work}")),
        ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()))
            .render_snapshot(&request, TimestampMicros::from_unix_micros(1))?
            .html,
    ] {
        for (id, exit) in &runs {
            let row = page
                .split(&format!("data-execution-source=\"{id}\""))
                .nth(1)
                .ok_or("exact run")?
                .split("</article>")
                .next()
                .ok_or("run end")?;
            assert!(row.contains("Same &lt;check&gt; &amp; label"));
            assert!(row.contains(&format!("Numeric exit code</dt><dd>{exit}</dd>")));
            assert!(row.contains("Execution environment observation</dt><dd>Not observed</dd>"));
            assert!(row.contains("Execution assertion interpretation</dt><dd>No assertion interpretation in this execution record; Checkpoint reports are separate.</dd>"));
            assert!(row.contains("Started</dt>"));
            assert!(row.contains("Ended</dt>"));
            assert!(row.contains("execution-time tree was not rechecked"));
            assert!(row.contains("No Checkpoint assertion report is linked"));
            assert!(!row.contains("SelectedAnalysisOnlyNotRechecked"));
            assert!(!row.contains("Some(0)"));
        }
        assert!(page.contains("Complete verification read model (JSON)"));
        assert!(page.contains("No admitted article claims are available to index"));
    }
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    Ok(())
}
