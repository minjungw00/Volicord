//! Authored, source-first public consumer controls; not a model or human verdict.
#[path = "../../volicord-operations/tests/support/reading_fixture.rs"]
#[allow(dead_code)]
mod reading_fixture;
use serde_json::{json, Value};
use std::error::Error;
use volicord_context::*;
use volicord_host::HostAdapter;
use volicord_operations::*;
use volicord_projections::*;
use volicord_viewer::*;

fn assert_fragments(html: &str) {
    let mut ids = std::collections::BTreeSet::new();
    for rest in html.split(" id=\"").skip(1) {
        let id = rest.split('"').next().unwrap_or_default();
        assert!(ids.insert(id), "duplicate fragment: {id}");
    }
    for rest in html.split(" href=\"#").skip(1) {
        let target = rest.split('"').next().unwrap_or_default();
        assert!(ids.contains(target), "missing fragment: {target}");
    }
}
fn call(host: &mut HostAdapter, tool: &str, args: Value) -> Result<Value, Box<dyn Error>> {
    let result = host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,"arguments":args}})).ok_or("MCP response")?;
    assert_eq!(result["result"]["isError"], false, "{result}");
    Ok(result["result"]["structuredContent"].clone())
}
fn fixture() -> Result<reading_fixture::Fixture, Box<dyn Error>> {
    let mut input: Value = serde_json::from_str(reading_fixture::SCENARIO)?;
    input["prior_checkpoint_count"] = json!(0);
    input["later_checkpoint_count"] = json!(0);
    input["decisions"] = json!([{"key":"explicit","scope":"relay","user_rationale":null,"recommendation_rationale":"Keep the observed boundary local","state":"ReviewDue"}]);
    input["unassociated_checkpoint"] = json!(false);
    input["works"] = json!([{"key":"relay","title":"Investigate whether readQuery changes the supplied value.","paths":["runtime/query_boundary.ts"],"checkpoints":[{
        "key":"inspection","work":"Paused","verification":"NotRun","review":"Pending","acceptance":"NotRequested",
        "state_change":"Inspected readQuery: it returns the supplied value. No patch was made.","next_step":"Ask for review of the investigation","limits":["No automated verification was run."]}]}]);
    reading_fixture::fixture_scenario(input)
}
fn get(f: &reading_fixture::Fixture, path: &str) -> Result<String, Box<dyn Error>> {
    let server = ViewerServer::new(
        ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone())),
        f.project,
        ViewerLocale::English,
        ViewerView::Overview,
        "en".into(),
        "127.0.0.1:3219".parse()?,
    )?;
    let request = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:3219\r\n\r\n");
    let mut out = Vec::new();
    server.serve_connection(&mut request.as_bytes(), &mut out)?;
    let html = String::from_utf8(out)?;
    assert!(html.starts_with("HTTP/1.1 200"), "{html}");
    Ok(html)
}
fn cli(f: &reading_fixture::Fixture, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let argv = [
        "--runtime".to_owned(),
        f.operations.layout().root().to_string_lossy().into_owned(),
        "--project".into(),
        f.project.to_string(),
    ];
    let mut out = Vec::new();
    let mut err = Vec::new();
    assert_eq!(
        run_cli(
            argv.iter().map(String::as_str).chain(args.iter().copied()),
            &mut out,
            &mut err
        ),
        CliExit::SUCCESS,
        "{}",
        String::from_utf8_lossy(&err)
    );
    Ok(String::from_utf8(out)?)
}
fn produce(
    host: &mut HostAdapter,
    f: &reading_fixture::Fixture,
    language: &str,
    scope: &str,
    source: SourceId,
    text: &[&str],
) -> Result<Value, Box<dyn Error>> {
    let id = f.goals["relay"];
    let base =
        json!({"project_id":f.project.to_string(),"work_item_id":id.to_string(),"scope":scope});
    let mut generate = base.clone();
    generate["action"] = json!("generate");
    generate["language"] = json!(language);
    let request = call(host, "work_explanation", generate)?;
    assert_eq!(request["generation_status"], "awaiting_host_interpretation");
    let mut args = base.clone();
    args["generation_id"] = request["generation_id"].clone();
    let mut units = match scope {
        "name" => {
            vec![json!({"question":"heading","text":text[0],"evidence_keys":["goal"],"sources":[]})]
        }
        "summary" => vec![
            json!({"question":"synopsis","text":text[1],"evidence_keys":request["plan"]["evidence"].as_array().ok_or("evidence")?.iter().map(|e| e["key"].clone()).collect::<Vec<_>>(),"sources":[]}),
        ],
        _ => vec![
            json!({"question":"heading","text":if language=="ko" {"관측한 쿼리 반환 구조"}else{"Observed query return mechanism"},"evidence_keys":["goal"],"sources":[]}),
            json!({"question":"synopsis","text":text[1],"evidence_keys":["goal","result"],"sources":[]}),
        ],
    };
    if scope == "article" {
        let mut read = args.clone();
        read["action"] = json!("read_source");
        read["source_id"] = json!(source.to_string());
        let observed = call(host, "work_explanation", read)?;
        assert_eq!(
            observed["observation"]["detail"]["body"],
            "export function readQuery(value: unknown) { return value; }\n"
        );
        units.push(json!({"question":"observation","text":text[2],"evidence_keys":["goal","result"],"sources":[{"source_id":source.to_string(),"field":"body","use_kind":"current_code","start_byte":0,"end_byte":57,"claim":null}]}));
    }
    args["action"] = json!("compose");
    args["draft"] = json!({"plan_fingerprint":request["plan"]["fingerprint"],"language":language,"generator":{"host":"authored-public-consumer-control","session":"scope-isolation","agent":null,"model":null},"paragraphs":units});
    let composed = call(host, "work_explanation", args.clone())?;
    args.as_object_mut().ok_or("args")?.remove("draft");
    args["action"] = json!("record");
    args["realization"] = composed["realization"].clone();
    // A current request cannot silently become a different publication.
    let mut wrong = args.clone();
    wrong["scope"] = json!(if scope == "article" {
        "summary"
    } else {
        "article"
    });
    let denied=host.handle(json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"work_explanation","arguments":wrong}})).ok_or("denial")?;
    assert_eq!(denied["result"]["isError"], true);
    call(host, "work_explanation", args)
}

#[test]
fn same_work_independent_publications_reach_cli_mcp_http_documents_and_offline(
) -> Result<(), Box<dyn Error>> {
    let f = fixture()?;
    let id = f.goals["relay"];
    let analysis = f
        .operations
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    let source = f
        .operations
        .observe_work_file(FileObservationRequest {
            project_id: f.project,
            work_item_id: id,
            analysis_snapshot_id: analysis,
            path: "runtime/query_boundary.ts".into(),
            byte_range: None,
            before_source_id: None,
            retain_seconds: 3600,
        })?
        .source_id;
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let cases=[("en",ViewerLocale::English,["Investigate query value preservation","The investigation reports that readQuery preserves its input; no patch was made and automated verification was not run.","The observed implementation returns the input value directly."]),
        ("ko",ViewerLocale::Korean,["쿼리 입력값 보존 조사","조사 기록에 따르면 readQuery는 입력값을 그대로 반환합니다. 코드는 바꾸지 않았고 자동 검증은 실행하지 않았습니다.","관측한 구현은 입력값을 직접 반환합니다."])];
    for (language, _, text) in &cases {
        for scope in ["name", "summary", "article"] {
            produce(&mut host, &f, language, scope, source, text)?;
        }
    }
    let canonical = f.operations.canonical_basis(f.project)?;
    let privacy = f.operations.privacy_status(f.project)?;
    let editions: Value = serde_json::from_str(&cli(
        &f,
        &[
            "--json",
            "work",
            "explain",
            "editions",
            "--work",
            &id.to_string(),
            "--scope",
            "summary",
            "--after-language",
            "en",
        ],
    )?)?;
    assert_eq!(editions["published_languages"], json!(["ko"]));
    assert_eq!(editions["next_after_language"], Value::Null);
    assert_eq!(privacy, f.operations.privacy_status(f.project)?);
    let adapter = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let mut normal_snapshots = Vec::new();
    for (language, locale, text) in &cases {
        let status: Value =
            serde_json::from_str(&cli(&f, &["--json", "status", "--language", language])?)?;
        let selected = &status["selected_work"];
        assert_eq!(selected["work_item_id"], id.to_string(), "{selected}");
        assert_eq!(selected["reading_title"], text[0], "{selected}");
        assert_eq!(
            selected["answers"]["work_summary"]["prose"][0]["text"],
            text[1]
        );
        assert_eq!(selected["answers"]["prose"][2]["text"], text[2]);
        assert_ne!(
            selected["creation_event"],
            selected["latest_work_record_event"]
        );
        assert!(cli(&f, &["status", "--language", language])?.contains(text[1]));
        for tool in ["recall", "repository_understanding"] {
            let read = call(
                &mut host,
                tool,
                json!({"project_id":f.project.to_string(),"requested_language":language,"fixed_locale":language}),
            )?;
            assert!(
                read.to_string().contains(text[0]) && read.to_string().contains(text[1]),
                "{tool}"
            );
        }
        for path in [
            format!("/?view=overview&language={language}&locale={language}"),
            format!("/?view=work&language={language}&locale={language}"),
            format!("/?view=work&work={id}&language={language}&locale={language}"),
        ] {
            let live = get(&f, &path)?;
            assert_fragments(&live);
            assert!(live.contains(text[0]) && live.contains(text[1]), "{path}");
            if path.contains("view=overview") && live.contains(&format!("id=\"row-{id}\"")) {
                let featured = live
                    .split("class=\"continue-card\"")
                    .nth(1)
                    .ok_or("featured Work")?;
                if featured
                    .split("</section>")
                    .next()
                    .unwrap_or("")
                    .contains(text[1])
                {
                    let recent = live
                        .split("class=\"work-list recent\"")
                        .nth(1)
                        .ok_or("recent Work")?;
                    let row_id = format!("id=\"row-{id}\"");
                    let row = recent
                        .split_once(&row_id)
                        .and_then(|(_, row)| row.split("</a>").next())
                        .ok_or("featured Recent Work row")?;
                    assert!(
                        row.contains(text[1]),
                        "the Recent Work row retains its synopsis even when a featured card is present"
                    );
                }
            }
            if path.contains("&work=") {
                assert!(live.contains(&f.decisions["explicit"].to_string()));
                let decision = get(
                    &f,
                    &format!("/?view=work&work={id}&locale={language}&language={language}",),
                )?;
                assert!(decision.contains("Keep the observed boundary local"));
            }
        }
        let request = ViewerRequest {
            project_id: f.project,
            locale: *locale,
            view: ViewerView::Work { work: Some(id) },
            requested_language: language.to_string(),
            guarded_request: None,
        };
        let snapshot = adapter.render_snapshot(&request, TimestampMicros::from_unix_micros(123))?;
        assert_fragments(&snapshot.html);
        assert!(
            snapshot.html.contains(text[0])
                && snapshot.html.contains(text[1])
                && snapshot.html.contains(text[2])
        );
        assert!(!snapshot.html.contains("<script"));
        assert!(snapshot
            .explanations
            .iter()
            .any(|p| p.subject == ExplanationSubject::WorkName(id)));
        normal_snapshots.push((request, snapshot, selected.clone()));
    }
    assert_eq!(canonical, f.operations.canonical_basis(f.project)?);
    assert_eq!(privacy, f.operations.privacy_status(f.project)?);
    f.operations
        .delete_work_source_observation(f.project, id, source)?;
    for ((language, _, text), (request, normal, original)) in cases.iter().zip(normal_snapshots) {
        let destination = f
            ._temporary
            .path()
            .join(format!("obsolete-{language}.html"));
        assert!(f
            .operations
            .publish_viewer_snapshot(
                &normal.html,
                &destination,
                f.project,
                &normal.canonical_read_fingerprint,
                &normal.explanations,
                &normal.verification_basis
            )
            .is_err());
        assert!(!destination.exists());
        let status: Value =
            serde_json::from_str(&cli(&f, &["--json", "status", "--language", language])?)?;
        let selected = &status["selected_work"];
        assert_eq!(selected["work_item_id"], id.to_string(), "{selected}");
        assert_eq!(selected["reading_title"], text[0], "{selected}");
        assert_eq!(
            selected["answers"]["work_name"],
            original["answers"]["work_name"]
        );
        assert_eq!(
            selected["answers"]["work_summary"],
            original["answers"]["work_summary"]
        );
        assert_eq!(selected["answers"]["explanation_state"], "deleted");
        assert!(!selected["answers"]["prose"].to_string().contains(text[2]));
        for field in [
            "state",
            "creation_event",
            "latest_work_record_event",
            "verification_report",
            "decision_ids",
        ] {
            assert_eq!(selected[field], original[field], "{field}");
        }
        let live = get(
            &f,
            &format!("/?view=work&work={id}&language={language}&locale={language}"),
        )?;
        assert!(live.contains(text[0]) && live.contains(text[1]));
        assert!(!live.contains(text[2]));
        assert!(live.contains(&f.decisions["explicit"].to_string()));
        let decision = get(
            &f,
            &format!("/?view=work&work={id}&locale={language}&language={language}",),
        )?;
        assert!(decision.contains("Keep the observed boundary local"));
        let snapshot = adapter.render_snapshot(&request, TimestampMicros::from_unix_micros(124))?;
        assert_fragments(&live);
        assert_fragments(&snapshot.html);
        assert!(snapshot.html.contains(text[0]) && snapshot.html.contains(text[1]));
        assert!(!snapshot.html.contains(text[2]));
        let projection = f
            .operations
            .project_projection_selected(f.project, WorkSelector::exact(&id.to_string())?)?;
        let documents = f.operations.documents_from_projection(
            &projection,
            &DocumentRequest {
                requested_language: language.to_string(),
                fixed_locale: if *language == "ko" {
                    FixedLocale::Korean
                } else {
                    FixedLocale::English
                },
                generated_at: TimestampMicros::from_unix_micros(125),
                generator: GeneratorIdentity {
                    generator: "authored-consumer-test".into(),
                    agent: None,
                    model: None,
                },
                requested_destinations: vec![],
            },
        )?;
        for document in [
            &documents.project_architecture_guide,
            &documents.decision_report,
            &documents.implementation_plan,
            &documents.handoff_resume,
        ] {
            let rendered = &document.markdown.content;
            if document.metadata.document_kind != DocumentKind::DecisionReport {
                assert!(rendered.contains(text[0]) && rendered.contains(text[1]));
            }
            assert!(!rendered.contains(text[2]));
            assert!(document
                .metadata
                .explanations
                .iter()
                .all(|p| p.subject != ExplanationSubject::Work(id)));
        }
    }
    Ok(())
}

#[test]
fn cited_summary_has_its_own_exact_http_authority_and_cannot_borrow_article_identity(
) -> Result<(), Box<dyn Error>> {
    let f = fixture()?;
    let id = f.goals["relay"];
    let analysis = f
        .operations
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    let source = f
        .operations
        .observe_work_file(FileObservationRequest {
            project_id: f.project,
            work_item_id: id,
            analysis_snapshot_id: analysis,
            path: "runtime/query_boundary.ts".into(),
            byte_range: None,
            before_source_id: None,
            retain_seconds: 3600,
        })?
        .source_id;
    let plan =
        f.operations
            .prepare_explanation(f.project, ExplanationSubject::WorkSummary(id), "en")?;
    let response=f.operations.compose_subject_explanation(f.project,plan.subject,WorkExplanationDraft {
        diagrams: Vec::new(),
        plan_fingerprint:plan.fingerprint,language:"en".into(),generator:ExplanationGenerator {host:"authored-control".into(),session:"summary-citation".into(),agent:None,model:None},
        paragraphs:vec![WorkReaderUnit {question:ExplanationQuestion::Synopsis,text:"The report describes an unchanged input return; the observed implementation directly returns value.".into(),evidence_keys:plan.evidence.iter().map(|e|e.key.clone()).collect(),sources:vec![WorkClaimRange {source_id:source.to_string(),field:"body".into(),use_kind:ExplanationSourceUse::CurrentCode,start_byte:0,end_byte:57,claim:None}]}]})?;
    let retained = f.operations.record_explanation(
        f.project,
        ExplanationSubject::WorkSummary(id),
        "en",
        response,
    )?;
    let provenance = ExplanationProvenance::from(&retained);
    let server = ViewerServer::new(
        ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone())),
        f.project,
        ViewerLocale::English,
        ViewerView::Overview,
        "en".into(),
        "127.0.0.1:3219".parse()?,
    )?;
    let request = |subject: &str| {
        format!("GET /citation?subject={subject}%3A{id}&language=en&publication={}&realization={}&unit=0&citation=0&offset=0 HTTP/1.1\r\nHost: 127.0.0.1:3219\r\nOrigin: http://127.0.0.1:3219\r\nSec-Fetch-Site: same-origin\r\n\r\n",provenance.publication_id.as_deref().unwrap_or(""),provenance.realization_fingerprint)
    };
    let read = |subject: &str| -> Result<String, Box<dyn Error>> {
        let mut output = Vec::new();
        server.serve_connection(&mut request(subject).as_bytes(), &mut output)?;
        Ok(String::from_utf8(output)?)
    };
    let canonical = f.operations.canonical_basis(f.project)?;
    let privacy = f.operations.privacy_status(f.project)?;
    let current = read("work_summary")?;
    assert!(current.starts_with("HTTP/1.1 200"));
    assert!(current.contains("return value"));
    let foreign = read("work")?;
    assert!(!foreign.starts_with("HTTP/1.1 200"));
    assert!(!foreign.contains("return value"));
    // A summary can remain readable independently of article availability.
    // Its Source pane must escape the article that becomes inert on narrow
    // screens; a focused descendant of an inert article is not interactive.
    let viewer = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let request = ViewerRequest {
        project_id: f.project,
        locale: ViewerLocale::English,
        view: ViewerView::Work { work: Some(id) },
        requested_language: "en".into(),
        guarded_request: None,
    };
    let generated_at = TimestampMicros::from_unix_micros(123);
    let before_delete = viewer.render_snapshot(&request, generated_at)?;
    let directory = tempfile::tempdir()?;
    {
        let snapshot = directory.path().join("cited-summary.html");
        viewer.export_snapshot_at(&request, generated_at, &snapshot)?;
        for html in [
            get(&f, &format!("/?view=work&work={id}&language=en&locale=en"))?,
            std::fs::read_to_string(snapshot)?,
        ] {
            let selected = html
                .split(&format!(
                    "<article class=\"doc\" data-reading-layout=\"grouped\" data-work-layout=\"grouped\" data-work-id=\"{id}\""
                ))
                .nth(1)
                .ok_or("selected Work article")?;
            let (document, sources) = selected.split_once("</article>").ok_or("article end")?;
            assert!(
                !document.contains("class=\"source-point\""),
                "Source dialog inherits article inertness"
            );
            assert!(sources.contains("class=\"source-point\""));
        }
    }
    assert_eq!(canonical, f.operations.canonical_basis(f.project)?);
    assert_eq!(privacy, f.operations.privacy_status(f.project)?);
    let unsupported = get(&f, &format!("/?view=work&work={id}&language=fr&locale=en"))?;
    assert!(!unsupported.contains("The report describes an unchanged input return"));
    f.operations
        .delete_work_source_observation(f.project, id, source)?;
    let stale = directory.path().join("stale-render.html");
    assert!(f
        .operations
        .publish_viewer_snapshot(
            &before_delete.html,
            &stale,
            f.project,
            &before_delete.canonical_read_fingerprint,
            &before_delete.explanations,
            &before_delete.verification_basis,
        )
        .is_err());
    assert!(!stale.exists());
    let after = directory.path().join("after-delete.html");
    viewer.export_snapshot_at(&request, generated_at, &after)?;
    assert!(
        !std::fs::read_to_string(after)?.contains("The report describes an unchanged input return")
    );
    let denied = read("work_summary")?;
    assert!(!denied.starts_with("HTTP/1.1 200"));
    assert!(!denied.contains("return value"));
    let projection = f
        .operations
        .project_projection_selected(f.project, WorkSelector::ExactWork(id))?;
    let answers = work_answers(
        projection.selected_work.as_ref().ok_or("Work")?,
        "en",
        FixedLocale::English,
    );
    assert!(answers.card_summary().is_none());
    assert_eq!(
        answers
            .work_summary
            .as_ref()
            .ok_or("summary")?
            .explanation_state,
        ExplanationState::Deleted
    );
    assert_eq!(
        answers.explanation_state,
        ExplanationState::Missing,
        "an absent article cannot hide a stale summary"
    );
    Ok(())
}

#[test]
fn malformed_scope_cannot_default_to_article_or_consume_a_valid_host_request(
) -> Result<(), Box<dyn Error>> {
    let f = fixture()?;
    let id = f.goals["relay"];
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let before = f.operations.privacy_status(f.project)?;
    for scope in [json!(4), json!(null), json!("foreign"), json!(["name"])] {
        let result=host.handle(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"work_explanation","arguments":{"action":"generate","project_id":f.project.to_string(),"work_item_id":id.to_string(),"language":"en","scope":scope}}})).ok_or("response")?;
        assert_eq!(result["result"]["isError"], true, "{result}");
    }
    assert_eq!(before, f.operations.privacy_status(f.project)?);
    // Rejections create no retained state and do not prevent a valid explicit request.
    let result = call(
        &mut host,
        "work_explanation",
        json!({"action":"generate","project_id":f.project.to_string(),"work_item_id":id.to_string(),"language":"en","scope":"name"}),
    )?;
    assert_eq!(result["generation_status"], "awaiting_host_interpretation");
    Ok(())
}

/// Small current Product output for review; authored support, no human verdict.
#[test]
fn seed_reader_scope_review() -> Result<(), Box<dyn Error>> {
    let Some(root) = std::env::var_os("VOLICORD_READER_SCOPE_REVIEW") else {
        return Ok(());
    };
    let output = std::path::Path::new(&root);
    std::fs::create_dir_all(output)?;
    let f = fixture()?;
    for statement in [
        "Inspect missing error coverage before changing query handling.",
        "Document the boundary between query input and native execution.",
    ] {
        f.operations.transition_work(
            f.project,
            WorkTransition::StartNew {
                host: "authored-review-control".into(),
                session: "reader-scope".into(),
                user_turn: statement.into(),
                statement: statement.into(),
            },
        )?;
    }
    let analysis = f
        .operations
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    let source = f
        .operations
        .observe_work_file(FileObservationRequest {
            project_id: f.project,
            work_item_id: f.goals["relay"],
            analysis_snapshot_id: analysis,
            path: "runtime/query_boundary.ts".into(),
            byte_range: None,
            before_source_id: None,
            retain_seconds: 3600,
        })?
        .source_id;
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let texts=[("en",["Investigate query value preservation","The investigation reports that readQuery preserves its input; no patch was made and automated verification was not run.","The observed implementation returns the input value directly."]),
        ("ko",["쿼리 입력값 보존 조사","조사 기록에 따르면 readQuery는 입력값을 그대로 반환합니다. 코드는 바꾸지 않았고 자동 검증은 실행하지 않았습니다.","관측한 구현은 입력값을 직접 반환합니다."])];
    for (language, text) in texts {
        for scope in ["name", "summary", "article"] {
            produce(&mut host, &f, language, scope, source, &text)?;
        }
    }
    let workless_repository = output.join("workless-repository");
    std::fs::create_dir_all(workless_repository.join("runtime"))?;
    std::fs::copy(
        f.repository.join("runtime/query_boundary.ts"),
        workless_repository.join("runtime/query_boundary.ts"),
    )?;
    let name = f
        .operations
        .canonical_basis(f.project)?
        .project
        .display_name;
    let workless = f
        .operations
        .initialize_project(&name, Some(&workless_repository))?
        .project
        .id;
    let mut cases = Vec::new();
    for (key, project) in [("populated", f.project), ("workless", workless)] {
        let analysis = f
            .operations
            .analyze(project, vec![])?
            .value
            .ok_or("analysis")?
            .analysis
            .identity;
        let retained = f
            .operations
            .observe_repository_file(RepositoryFileObservationRequest {
                project_id: project,
                analysis_snapshot_id: analysis,
                path: "runtime/query_boundary.ts".into(),
                byte_range: None,
                retain_seconds: 3600,
            })?;
        let source = source_id_from_hex(retained["source_id"].as_str().ok_or("Source")?)?;
        for language in ["en", "ko"] {
            let subject = ExplanationSubject::Repository(analysis);
            let plan = f
                .operations
                .prepare_explanation(project, subject, language)?;
            let realization=f.operations.compose_repository_explanation(project,analysis,RepositoryExplanationDraft {
                diagrams: Vec::new(),
                plan_fingerprint:plan.fingerprint,language:language.into(),generator:ExplanationGenerator {host:"authored-review-control".into(),session:"reader-scope".into(),agent:None,model:None},
                paragraphs:vec![RepositoryReaderUnit {question:ExplanationQuestion::Observation,text:if language=="ko" {"쿼리 경계는 입력값을 그대로 반환합니다. 이 관측은 TypeScript 진입점의 반환 동작만 설명하며 native 실행이나 전체 저장소 검증을 입증하지 않습니다."}else{"The query boundary returns its input unchanged. This observation explains the TypeScript entry point; it does not establish native execution or whole-repository verification."}.into(),evidence_keys:vec!["repository_basis".into()],sources:vec![RepositoryClaimRange {source_id:source,start_byte:0,end_byte:57,claim:None}]}],
            })?;
            f.operations
                .record_explanation(project, subject, language, realization)?;
        }
        let name = f.operations.canonical_basis(project)?.project.display_name;
        cases.push(json!({"key":key,"runtime":f.operations.layout().root(),"project":project.to_string(),"project_name":name,"purpose_count":if key=="populated" {1}else{0},"locale":"en","language":"en","evidence_class":"authored technical control; human acceptance unassessed","origin":"fresh Product fixture and current renderer","source_root":if key=="populated" {&f.repository}else{&workless_repository},"decision":if key=="populated" {Some(f.decisions["explicit"].to_string())}else{None},"work":if key=="populated" {Some(f.goals["relay"].to_string())}else{None},"normal_work":if key=="populated" {Some(f.goals["relay"].to_string())}else{None}}));
    }
    std::fs::write(
        output.join("cases.json"),
        serde_json::to_vec_pretty(&cases)?,
    )?;
    let _retained = f._temporary.keep();
    Ok(())
}
fn source_id_from_hex(value: &str) -> Result<SourceId, Box<dyn Error>> {
    let mut bytes = [0; 16];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16)?;
    }
    Ok(SourceId::from_bytes(bytes))
}

#[test]
fn unfinished_blank_report_progress_reaches_public_preparation_and_readers(
) -> Result<(), Box<dyn Error>> {
    let mut input: Value = serde_json::from_str(reading_fixture::SCENARIO)?;
    input["prior_checkpoint_count"] = json!(0);
    input["later_checkpoint_count"] = json!(0);
    input["unassociated_checkpoint"] = json!(false);
    input["decisions"] = json!([]);
    input["works"] = json!([{"key":"relay","title":"Investigate relay cancellation before changing it.","paths":[],"checkpoints":[{
        "key":"unfinished","work":"Paused","verification":"Failed","review":"NotRequested","acceptance":"Rejected",
        "state_change":null,"next_step":"Inspect cancellation propagation","limits":["Cancellation propagation remains uninvestigated"]}]}]);
    let f = reading_fixture::fixture_scenario(input)?;
    let id = f.goals["relay"];
    let prepared: Value = serde_json::from_str(&cli(
        &f,
        &[
            "--json",
            "work",
            "explain",
            "prepare",
            "--work",
            &id.to_string(),
            "--scope",
            "summary",
        ],
    )?)?;
    let keys: Vec<_> = prepared["plan"]["evidence"]
        .as_array()
        .ok_or("evidence")?
        .iter()
        .map(|e| e["key"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(
        keys,
        [
            "goal",
            "latest_state",
            "review",
            "acceptance",
            "limits",
            "next_step",
            "verification"
        ]
    );
    assert_eq!(
        prepared["plan"]["evidence"][1]["content"]["work_state"],
        "Paused"
    );
    assert_eq!(
        prepared["plan"]["evidence"][6]["content"]["facts"][0]["state"],
        "Failed"
    );
    let text = ["Investigate relay cancellation", "Relay investigation is paused without a reported result. Verification failed and acceptance was rejected; review is not requested. Cancellation propagation remains uninvestigated and is the next direction.", ""];
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    for scope in ["name", "summary"] {
        produce(
            &mut host,
            &f,
            "en",
            scope,
            SourceId::from_bytes([0; 16]),
            &text,
        )?;
    }
    let canonical = f.operations.canonical_basis(f.project)?;
    let privacy = f.operations.privacy_status(f.project)?;
    let status: Value = serde_json::from_str(&cli(&f, &["--json", "status"])?)?;
    assert_eq!(
        status["selected_work"]["answers"]["work_summary"]["prose"][0]["text"],
        text[1]
    );
    assert_eq!(
        status["selected_work"]["answers"]["explanation_state"],
        "missing"
    );
    assert!(cli(&f, &["status"])?.contains(text[1]));
    for tool in ["recall", "repository_understanding"] {
        let read = call(
            &mut host,
            tool,
            json!({"project_id":f.project.to_string(),"requested_language":"en","fixed_locale":"en"}),
        )?;
        assert!(read.to_string().contains(text[1]), "{tool}");
    }
    for path in [
        "/?view=overview&language=en&locale=en".to_owned(),
        format!("/?view=work&work={id}&language=en&locale=en"),
    ] {
        assert!(get(&f, &path)?.contains(text[1]));
    }
    let adapter = ViewerAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let snapshot = adapter.render_snapshot(
        &ViewerRequest {
            project_id: f.project,
            locale: ViewerLocale::English,
            view: ViewerView::Work { work: Some(id) },
            requested_language: "en".into(),
            guarded_request: None,
        },
        TimestampMicros::from_unix_micros(1),
    )?;
    assert!(snapshot.html.contains(text[1]));
    assert!(!snapshot.html.contains("<script"));
    let destination = f._temporary.path().join("unfinished.html");
    f.operations.publish_viewer_snapshot(
        &snapshot.html,
        &destination,
        f.project,
        &snapshot.canonical_read_fingerprint,
        &snapshot.explanations,
        &snapshot.verification_basis,
    )?;
    assert!(std::fs::read_to_string(destination)?.contains(text[1]));
    assert_eq!(canonical, f.operations.canonical_basis(f.project)?);
    assert_eq!(privacy, f.operations.privacy_status(f.project)?);
    Ok(())
}

#[test]
fn large_source_history_uses_scope_only_preparation_and_consistent_inspector_pages(
) -> Result<(), Box<dyn Error>> {
    let f = fixture()?;
    let id = f.goals["relay"];
    let analysis = f
        .operations
        .analyze(f.project, vec![])?
        .value
        .ok_or("analysis")?
        .analysis
        .identity;
    let name_before =
        f.operations
            .prepare_explanation(f.project, ExplanationSubject::WorkName(id), "en")?;
    let summary_before =
        f.operations
            .prepare_explanation(f.project, ExplanationSubject::WorkSummary(id), "en")?;
    let observe = |seconds| {
        f.operations.observe_work_file(FileObservationRequest {
            project_id: f.project,
            work_item_id: id,
            analysis_snapshot_id: analysis,
            path: "runtime/query_boundary.ts".into(),
            byte_range: None,
            before_source_id: None,
            retain_seconds: seconds,
        })
    };
    let mut expected = std::collections::BTreeSet::new();
    for _ in 0..640 {
        expected.insert(observe(3600)?.source_id.to_string());
    }
    let canonical = f.operations.canonical_basis(f.project)?;
    let privacy = f.operations.privacy_status(f.project)?;
    let mut host = HostAdapter::new(LocalOperations::new(f.operations.layout().clone()));
    let mut discovery = Value::Null;
    for scope in ["name", "summary", "article"] {
        let prepared = call(
            &mut host,
            "work_explanation",
            json!({"project_id":f.project.to_string(),"work_item_id":id.to_string(),"scope":scope,"action":"prepare","language":"en"}),
        )?;
        println!(
            "source-discovery preparation: scope={scope} bytes={}",
            prepared.to_string().len()
        );
        assert!(prepared.to_string().len() < 32768, "{scope}");
        assert!(prepared["source_inventory"].get("observations").is_none());
        if scope == "name" {
            assert_eq!(prepared["source_inventory"]["scope"], "goal_only");
            assert!(prepared["source_inventory"].get("discovery").is_none());
            assert_eq!(prepared["plan"]["fingerprint"], name_before.fingerprint);
        } else {
            discovery = prepared["source_inventory"]["discovery"].clone();
            assert_eq!(discovery["tool"], "canonical_inspect");
            assert_eq!(discovery["record_id"], id.to_string());
            if scope == "summary" {
                assert_eq!(prepared["plan"]["fingerprint"], summary_before.fingerprint);
            }
        }
    }
    discovery.as_object_mut().ok_or("selector")?.remove("tool");
    let first = call(&mut host, "canonical_inspect", discovery.clone())?;
    let fingerprint = first["fingerprint"]
        .as_str()
        .ok_or("fingerprint")?
        .to_owned();
    let mut page = first.clone();
    let mut encoded = String::new();
    let mut page_count = 0;
    loop {
        assert_eq!(page["offset"], encoded.len());
        assert_eq!(page["fingerprint"], fingerprint);
        let chunk = page["chunk"].as_str().ok_or("chunk")?;
        assert!(chunk.len() <= 2048);
        encoded.push_str(chunk);
        page_count += 1;
        let Some(offset) = page["next_offset"].as_u64() else {
            break;
        };
        discovery["offset"] = json!(offset);
        discovery["expected_fingerprint"] = json!(fingerprint);
        page = call(&mut host, "canonical_inspect", discovery.clone())?;
    }
    let manifest: Value = serde_json::from_str(&encoded)?;
    let rows = manifest["observations"].as_array().ok_or("observations")?;
    let actual: std::collections::BTreeSet<_> = rows
        .iter()
        .map(|e| e["source_id"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(rows.len(), 640);
    assert_eq!(actual, expected, "no omitted or duplicate observations");
    assert_eq!(
        encoded.len(),
        first["total_utf8_bytes"].as_u64().ok_or("total")? as usize
    );
    // Reproduce the reviewed unpaged payload shape and measure it. This is a
    // scaling counterexample, not a claim of an observed historic host failure.
    let old_payload = json!({"plan":name_before,"source_inventory":manifest});
    let old_bytes = serde_json::to_vec(&old_payload)?.len();
    assert!(old_bytes > 262144, "old payload size {old_bytes}");
    println!("source-discovery: records=640 pages={page_count} full_manifest_bytes={} old_name_payload_bytes={old_bytes}",encoded.len());
    let listed: Value = serde_json::from_str(&cli(
        &f,
        &[
            "--json",
            "work",
            "source",
            "list",
            "--work",
            &id.to_string(),
        ],
    )?)?;
    assert_eq!(listed["chunk"], first["chunk"]);
    let cli_second: Value = serde_json::from_str(&cli(
        &f,
        &[
            "--json",
            "work",
            "source",
            "list",
            "--work",
            &id.to_string(),
            "--offset",
            &first["next_offset"].to_string(),
            "--expected-fingerprint",
            &fingerprint,
        ],
    )?)?;
    assert_eq!(cli_second["offset"], first["next_offset"]);
    let mut request = EvidenceDetailRequest {
        record_kind: "context_item".into(),
        record_id: id.to_string(),
        revision: 1,
        field: "source_observations".into(),
        work_item_id: Some(id),
        offset: first["next_offset"].as_u64().ok_or("next")? as usize,
        expected_fingerprint: Some(fingerprint.clone()),
    };
    let mut missing = request.clone();
    missing.expected_fingerprint = None;
    assert!(f
        .operations
        .canonical_evidence_detail(f.project, &missing)
        .is_err());
    let other = f
        .operations
        .record_current_host_user_context(
            f.project,
            "control".into(),
            "foreign-work".into(),
            "Investigate whether readQuery changes the supplied value.".into(),
            ContextItemRole::Goal,
            "Investigate whether readQuery changes the supplied value.".into(),
        )?
        .context_item_id;
    let mut foreign = request.clone();
    foreign.record_id = other.to_string();
    foreign.work_item_id = Some(other);
    assert!(f
        .operations
        .canonical_evidence_detail(f.project, &foreign)
        .is_err());
    let other_project = f
        .operations
        .initialize_project("foreign discovery", None)?
        .project
        .id;
    assert!(f
        .operations
        .canonical_evidence_detail(other_project, &request)
        .is_err());
    // Unrelated Work/Project insertion does not change this exact list.
    assert!(f
        .operations
        .canonical_evidence_detail(f.project, &request)
        .is_ok());
    assert_eq!(
        canonical.checkpoint_history,
        f.operations.canonical_basis(f.project)?.checkpoint_history
    );
    assert_eq!(privacy, f.operations.privacy_status(f.project)?);
    let added = observe(3600)?;
    assert!(f
        .operations
        .canonical_evidence_detail(f.project, &request)
        .is_err());
    let fresh = f
        .operations
        .explanation_source_manifest(f.project, id, 0, None)?;
    request.expected_fingerprint = Some(
        fresh["fingerprint"]
            .as_str()
            .ok_or("fresh fingerprint")?
            .into(),
    );
    f.operations
        .delete_work_source_observation(f.project, id, added.source_id)?;
    assert!(f
        .operations
        .canonical_evidence_detail(f.project, &request)
        .is_err());
    let expires = observe(5)?;
    let fresh = f
        .operations
        .explanation_source_manifest(f.project, id, 0, None)?;
    request.expected_fingerprint = Some(
        fresh["fingerprint"]
            .as_str()
            .ok_or("expiry fingerprint")?
            .into(),
    );
    // A monotonic sleep does not establish expiry on the owner's wall clock:
    // clock correction can move it back while this real-lifetime test runs.
    // Establish the before state, then wait for the public typed expiry result.
    f.operations
        .read_explanation_source(f.project, id, expires.source_id)?;
    let wait_started = std::time::Instant::now();
    loop {
        match f
            .operations
            .read_explanation_source(f.project, id, expires.source_id)
        {
            Err(error) if error.reading_failure() == Some(ExplanationFailureReason::Expired) => {
                break
            }
            Err(error) => return Err(error.into()),
            Ok(_) => {}
        }
        assert!(
            wait_started.elapsed() < std::time::Duration::from_secs(15),
            "owner clock did not reach Source expiry within the bounded wait"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert!(f
        .operations
        .canonical_evidence_detail(f.project, &request)
        .is_err());
    assert!(f
        .operations
        .read_explanation_source(f.project, id, expires.source_id)
        .is_err());
    let fresh = f
        .operations
        .explanation_source_manifest(f.project, id, 0, None)?;
    request.expected_fingerprint = Some(
        fresh["fingerprint"]
            .as_str()
            .ok_or("revision fingerprint")?
            .into(),
    );
    let goal = canonical
        .context_items
        .iter()
        .find(|c| c.id == id)
        .ok_or("Goal")?;
    f.operations.correct_context_item(
        f.project,
        id,
        ContextItemCorrectionDraft {
            expected_revision: goal.revision,
            corrected_statement: format!("{}.", goal.statement),
            user_authorization_source_id: goal.source_basis[0],
            kind: CorrectionKind::Expression,
        },
    )?;
    assert!(f
        .operations
        .canonical_evidence_detail(f.project, &request)
        .is_err());
    let refreshed =
        f.operations
            .prepare_explanation(f.project, ExplanationSubject::WorkName(id), "en")?;
    assert_eq!(refreshed.evidence[0].revision, 2);
    assert_eq!(
        f.operations.explanation_source_discovery(&refreshed)["scope"],
        "goal_only"
    );
    Ok(())
}
