use rusqlite::Connection;
use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, path::Path, process::Command, sync::Barrier, thread};
use volicord_operations::{run_cli, CliExit, RuntimeLayout};

#[test]
fn non_hexadecimal_project_id_is_rejected_before_lookup() {
    let spelling = format!("+0{}", "0".repeat(30));
    let (exit, _, error) = cli(["--project", spelling.as_str(), "status"]);
    assert_eq!(exit, CliExit::FAILURE);
    assert!(error.contains("non-hexadecimal digit"), "{error}");
}

#[test]
fn help_is_hierarchical_and_obsolete_public_forms_are_rejected() {
    let (exit, output, error) = cli(["--help"]);
    assert_eq!(exit, CliExit::SUCCESS);
    assert!(error.is_empty());
    for command in [
        "status",
        "analyze",
        "recall",
        "questions",
        "decisions",
        "document",
        "viewer",
        "context",
        "privacy",
        "doctor",
        "codex",
        "advanced",
    ] {
        assert!(output.contains(command), "missing {command} in {output}");
    }
    assert!(output.contains("volicord status"));
    assert!(output.contains("--json"));

    let (exit, output, error) = cli(["document", "--help"]);
    assert_eq!(exit, CliExit::SUCCESS);
    assert!(error.is_empty());
    assert!(output.contains("preview"));
    assert!(output.contains("export"));

    for obsolete in [
        vec!["project", "init", "Old"],
        vec!["canonical", "inspect"],
        vec!["portable", "export"],
        vec!["guarded", "show"],
        vec!["documents", "preview"],
        vec!["viewer", "open", "--level", "deep"],
        vec!["viewer", "open", "--view", "invalid"],
        vec![
            "viewer", "export", "--output", "out.html", "--view", "overview",
        ],
        vec![
            "viewer", "export", "--output", "out.html", "--level", "working",
        ],
    ] {
        let (exit, _, error) = cli(obsolete);
        assert_eq!(exit, CliExit::USAGE);
        assert!(
            error.contains("Usage:") || error.contains("possible values:"),
            "{error}"
        );
        assert!(
            error.contains("tip:")
                || error.contains("unrecognized subcommand")
                || error.contains("invalid value")
                || error.contains("unexpected argument")
        );
    }
}

#[test]
fn bound_repository_journey_needs_no_project_id_and_defaults_to_human_output(
) -> Result<(), Box<dyn std::error::Error>> {
    let temporary = tempfile::tempdir()?;
    let runtime = temporary.path().join("runtime");
    let repository = temporary.path().join("repository");
    fs::create_dir_all(repository.join("src"))?;
    fs::write(
        repository.join("src/main.py"),
        "def main():\n    return 0\n",
    )?;

    let init = Command::new(env!("CARGO_BIN_EXE_volicord"))
        .current_dir(&repository)
        .arg("--runtime")
        .arg(&runtime)
        .args(["init", "CLI Fixture"])
        .output()?;
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );
    let init_text = String::from_utf8(init.stdout)?;
    assert!(init_text.starts_with("Project initialized\n"));
    assert!(!init_text.trim_start().starts_with('{'));

    let status = binary(&runtime, &repository, ["status"])?;
    assert!(
        status.status.success(),
        "{}",
        String::from_utf8_lossy(&status.stderr)
    );
    let status_text = String::from_utf8(status.stdout)?;
    assert!(status_text.starts_with("Project Understanding\n"));
    assert!(status_text.contains("project name: CLI Fixture"));
    assert!(status_text.contains("current work:"));
    assert!(status_text.contains("architecture:"));
    assert!(!status_text.trim_start().starts_with('{'));

    let status_json = binary(&runtime, &repository, ["--json", "status"])?;
    assert!(status_json.status.success());
    let status_json: Value = serde_json::from_slice(&status_json.stdout)?;
    assert_eq!(status_json["operation"], "project_status");
    assert_eq!(status_json["project_name"], "CLI Fixture");
    assert!(status_json["project_id"].is_string());
    assert!(status_json["architecture"].is_object());

    let analyzed = binary(&runtime, &repository, ["analyze"])?;
    assert!(
        analyzed.status.success(),
        "{}",
        String::from_utf8_lossy(&analyzed.stderr)
    );
    let analyzed = String::from_utf8(analyzed.stdout)?;
    assert!(analyzed.starts_with("Repository analysis\n"));
    assert!(analyzed.contains("Scope:"));
    assert!(analyzed.contains("Coverage (static evidence)"));
    assert!(!analyzed.contains("analysis snapshot:"));
    assert!(!analyzed.contains("diagnostic ids:"));

    let complete = binary(&runtime, &repository, ["--json", "analyze"])?;
    let summary = binary(&runtime, &repository, ["--json", "analyze", "--summary"])?;
    assert!(complete.status.success() && summary.status.success());
    let complete: Value = serde_json::from_slice(&complete.stdout)?;
    let summary: Value = serde_json::from_slice(&summary.stdout)?;
    assert_eq!(summary["operation"], "analyze");
    assert_eq!(summary["state"], complete["state"]);
    assert!(summary["analysis_snapshot"].is_string());
    assert!(summary["stored_at"].is_string());
    assert!(summary["partial_scopes"].is_array() && summary["failed_scopes"].is_array());
    let complete_reports = complete["capability_reports"]
        .as_array()
        .ok_or("complete reports")?;
    let summary_reports = summary["capability_reports"]
        .as_array()
        .ok_or("summary reports")?;
    assert!(!complete_reports.is_empty());
    assert_eq!(summary_reports.len(), complete_reports.len());
    for (summary, complete) in summary_reports.iter().zip(complete_reports) {
        assert_eq!(summary["coverage"], complete["coverage"]);
        assert!(complete["coverage_scopes"].is_object());
        assert!(summary.get("coverage_scopes").is_none());
    }

    for command in ["recall", "questions", "decisions"] {
        let result = binary(&runtime, &repository, [command])?;
        assert!(
            result.status.success(),
            "{command}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(!String::from_utf8(result.stdout)?
            .trim_start()
            .starts_with('{'));
    }
    Ok(())
}

#[test]
fn record_commands_preserve_records_without_materializing_or_certifying_code_graphs(
) -> Result<(), Box<dyn std::error::Error>> {
    use volicord_operations::{LocalOperations, RuntimeLayout};
    let temporary = tempfile::tempdir()?;
    let runtime = temporary.path().join("runtime");
    let repository = temporary.path().join("repository");
    fs::create_dir(&repository)?;
    for (path, body) in [
        ("main.py", "def answer():\n    return 42\n"),
        ("lib.rs", "pub fn answer() -> u32 { 42 }\n"),
        (
            "main.ts",
            "export function answer(): number { return 42; }\n",
        ),
    ] {
        fs::write(repository.join(path), body)?;
    }
    let operations = LocalOperations::new(RuntimeLayout::new(&runtime)?);
    let project = operations
        .initialize_project("Record inspection", Some(&repository))?
        .project
        .id;
    let analysis = operations
        .analyze(project, Vec::new())?
        .value
        .ok_or("analysis")?;
    let canonical = operations.canonical_basis(project)?;
    let full = operations.project_projection(project)?;
    let read = |args: Vec<&str>| -> Result<Value, Box<dyn std::error::Error>> {
        let result = Command::new(env!("CARGO_BIN_EXE_volicord"))
            .current_dir(&repository)
            .arg("--runtime")
            .arg(&runtime)
            .args(args)
            .output()?;
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        Ok(serde_json::from_slice(&result.stdout)?)
    };
    let records = read(vec!["--json", "advanced", "records", "list"])?;
    let candidates = read(vec!["--json", "advanced", "candidates"])?;
    assert_eq!(records["code_graph"], "not_requested");
    assert_eq!(candidates["code_graph"], "not_requested");
    let expected = full
        .canonical_inspection
        .iter()
        .map(|item| {
            json!({
                "kind":format!("{:?}",item.kind).to_lowercase(),
                "identity":item.identity,"revision":item.revision,
                "lifecycle_state":item.lifecycle_state,"statement_role":item.statement_role,
                "summary":item.summary,
                "source_basis":item.source_basis.iter().map(ToString::to_string).collect::<Vec<_>>()
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(records["records"], json!(expected));
    // Independently account for the complete canonical identity set in this input.
    let identities = records["records"]
        .as_array()
        .ok_or("records")?
        .iter()
        .filter_map(|r| r["identity"].as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(identities.len(), 1 + canonical.sources.len());
    assert!(identities.contains(project.to_string().as_str()));
    for source in &canonical.sources {
        assert!(identities.contains(source.source.id.to_string().as_str()));
    }

    let manifest: Value = serde_json::from_slice(&fs::read(&analysis.stored_at)?)?;
    let blobs = analysis
        .stored_at
        .parent()
        .ok_or("analysis directory")?
        .join("blobs");
    let graph = blobs.join(format!(
        "{}.values",
        manifest["values_blob"].as_str().ok_or("values")?
    ));
    let original = fs::read(&graph)?;
    fs::write(&graph, b"corrupt graph")?;
    // Neither metadata nor record reads may restore the cache's denied graph.
    assert_eq!(
        records,
        read(vec!["--json", "advanced", "records", "list"])?
    );
    assert_eq!(candidates, read(vec!["--json", "advanced", "candidates"])?);
    assert!(operations.health(Some(project)).issues.iter().any(|i| {
        i.kind == volicord_operations::HealthIssueKind::Corrupt
            && i.scope.starts_with("derived_analysis:")
    }));
    assert_eq!(fs::read(&graph)?, b"corrupt graph");
    fs::write(&graph, original)?;

    let metadata = blobs.join(format!(
        "{}.metadata",
        manifest["metadata_blob"].as_str().ok_or("metadata")?
    ));
    fs::write(&metadata, b"corrupt metadata")?;
    let unavailable = read(vec!["--json", "advanced", "records", "list"])?;
    assert_eq!(unavailable["records"], records["records"]);
    assert_eq!(unavailable["code_graph"], "not_requested");
    assert!(unavailable["issues"]
        .as_array()
        .ok_or("issues")?
        .iter()
        .any(|i| i["scope"] == "derived_analysis"));
    assert_eq!(canonical, operations.canonical_basis(project)?);
    assert_eq!(fs::read(&metadata)?, b"corrupt metadata");
    Ok(())
}

#[test]
fn task_groups_keep_portable_privacy_doctor_document_viewer_and_guarded_paths_reachable(
) -> Result<(), Box<dyn std::error::Error>> {
    let temporary = tempfile::tempdir()?;
    let runtime = temporary.path().join("runtime");
    let repository = temporary.path().join("repository");
    fs::create_dir(&repository)?;
    initialize(&runtime, &repository)?;

    for args in [
        vec!["privacy", "status"],
        vec!["doctor", "check"],
        vec!["viewer", "locate"],
        vec!["advanced", "candidates"],
        vec!["advanced", "records", "list"],
    ] {
        let (exit, output, error) = project_cli(&runtime, &repository, args);
        assert_eq!(exit, CliExit::SUCCESS, "{error}");
        assert!(!output.trim_start().starts_with('{'));
    }

    let bundle = temporary.path().join("portable.json");
    let (exit, output, error) = project_cli(
        &runtime,
        &repository,
        vec!["--json", "context", "export", "--output", text(&bundle)?],
    );
    assert_eq!(exit, CliExit::SUCCESS, "{error}");
    let exported: Value = serde_json::from_str(&output)?;
    assert_eq!(exported["operation"], "portable_export");
    assert!(bundle.is_file());

    let (exit, output, error) = project_cli(
        &runtime,
        &repository,
        vec![
            "--json",
            "document",
            "preview",
            "handoff-resume",
            "--language",
            "es",
        ],
    );
    assert_eq!(exit, CliExit::SUCCESS, "{error}");
    let preview: Value = serde_json::from_str(&output)?;
    assert_eq!(preview["outcome"], "unavailable");
    assert_eq!(preview["requested_language"], "es");
    assert!(preview.get("content").is_none());

    let korean_handoff = temporary.path().join("handoff-ko.md");
    let (exit, output, error) = project_cli(
        &runtime,
        &repository,
        vec![
            "--json",
            "--locale",
            "ko",
            "document",
            "export",
            "handoff-resume",
            "--format",
            "markdown",
            "--output",
            text(&korean_handoff)?,
            "--language",
            "ko",
        ],
    );
    assert_eq!(exit, CliExit::SUCCESS, "{error}");
    let exported: Value = serde_json::from_str(&output)?;
    assert_eq!(exported["operation"], "document_export");
    assert_eq!(exported["kind"], "handoff-resume");
    assert_eq!(exported["format"], "markdown");
    assert_eq!(exported["destination"], text(&korean_handoff)?);
    assert!(std::fs::read_to_string(&korean_handoff)?.contains("인계 / 재개 문서"));

    let audited = temporary.path().join("audited");
    let export_with_audit = || {
        project_cli(
            &runtime,
            &repository,
            vec![
                "--json",
                "--locale",
                "ko",
                "document",
                "export",
                "handoff-resume",
                "--with-audit",
                "--output",
                audited.to_str().expect("absolute UTF-8 path"),
                "--language",
                "ko",
            ],
        )
    };
    let (exit, output, error) = export_with_audit();
    assert_eq!(exit, CliExit::SUCCESS, "{error}");
    let exported: Value = serde_json::from_str(&output)?;
    let markdown_path = audited.join("handoff-resume.md");
    let audit_path = audited.join("audit.json");
    assert_eq!(exported["document_path"], text(&markdown_path)?);
    assert_eq!(exported["audit_path"], text(&audit_path)?);
    let markdown = fs::read_to_string(&markdown_path)?;
    let json_bytes = fs::read(&audit_path)?;
    let audit: Value = serde_json::from_slice(&json_bytes)?;
    assert!(markdown.contains("인계 / 재개 문서"));
    assert!(markdown.contains("Grounding 요약"));
    assert_eq!(audit["format_kind"], "volicord.generated_document_audit");
    assert_eq!(audit["format_version"], 1);
    assert_eq!(audit["document"]["file"], "handoff-resume.md");
    assert_eq!(audit["document"]["utf8_bytes"], markdown.len());
    assert_eq!(exported["bytes"], markdown.len() + json_bytes.len());
    use sha2::Digest;
    assert_eq!(
        audit["document"]["sha256"],
        format!("sha256:{:x}", sha2::Sha256::digest(markdown.as_bytes()))
    );
    assert_eq!(audit["metadata"]["project_id"], exported["project_id"]);
    assert_eq!(audit["metadata"]["requested_language"], "ko");
    assert!(audit["body"]["sections"]
        .as_array()
        .is_some_and(|sections| !sections.is_empty()));
    let (exit, _, error) = export_with_audit();
    assert_eq!(exit, CliExit::FAILURE);
    assert!(error.contains("publication destination already exists"));
    assert_eq!(fs::read_to_string(&markdown_path)?, markdown);
    assert_eq!(fs::read(&audit_path)?, json_bytes);
    assert!(!fs::read_dir(temporary.path())?.flatten().any(|entry| {
        entry
            .file_name()
            .to_string_lossy()
            .starts_with(".volicord-publish-")
    }));

    let wrong_format = temporary.path().join("wrong-format");
    let (exit, _, error) = project_cli(
        &runtime,
        &repository,
        vec![
            "document",
            "export",
            "handoff-resume",
            "--format",
            "html",
            "--with-audit",
            "--output",
            text(&wrong_format)?,
        ],
    );
    assert_eq!(exit, CliExit::FAILURE);
    assert!(error.contains("--with-audit requires Markdown output"));
    assert!(!wrong_format.exists());

    let expiration = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_micros()
        + 60_000_000)
        .to_string();
    let (exit, output, error) = project_cli(
        &runtime,
        &repository,
        vec![
            "--json",
            "advanced",
            "guarded",
            "request",
            "external-publication",
            "--action",
            "publish",
            "--target",
            "registry.example/release",
            "--effect",
            "publish release",
            "--risk",
            "external users can observe it",
            "--expires",
            &expiration,
            "--scope",
            "artifact:release",
        ],
    );
    assert_eq!(exit, CliExit::SUCCESS, "{error}");
    let request: Value = serde_json::from_str(&output)?;
    assert_eq!(request["operation"], "guarded_request");
    assert!(request["effect_fingerprint"].is_string());
    Ok(())
}

#[test]
fn korean_fixed_output_and_actionable_unbound_error_are_available(
) -> Result<(), Box<dyn std::error::Error>> {
    let temporary = tempfile::tempdir()?;
    let runtime = temporary.path().join("runtime");
    let repository = temporary.path().join("repository");
    fs::create_dir(&repository)?;
    initialize(&runtime, &repository)?;

    let (exit, output, error) =
        project_cli(&runtime, &repository, vec!["--locale", "ko", "status"]);
    assert_eq!(exit, CliExit::SUCCESS, "{error}");
    assert!(output.starts_with("프로젝트 이해\n"));
    assert!(output.contains("프로젝트 이름:"));

    let unbound = temporary.path().join("unbound");
    fs::create_dir(&unbound)?;
    let (exit, _, error) = project_cli(&runtime, &unbound, vec!["status"]);
    assert_eq!(exit, CliExit::FAILURE);
    assert!(error.contains("no Project is bound"));
    assert!(error.contains("volicord init"));
    assert!(error.contains("--project PROJECT_ID bind"));
    let (exit, output, error) = project_cli(
        &runtime,
        &unbound,
        vec!["--locale", "ko", "--json", "recall"],
    );
    assert_eq!(exit, CliExit::FAILURE);
    assert!(output.is_empty());
    assert!(error.contains("연결된 프로젝트"), "{error}");
    assert!(error.contains("--project PROJECT_ID bind"));
    for command in ["status", "recall"] {
        let (exit, help, _) = project_cli(&runtime, &unbound, vec![command, "--help"]);
        assert_eq!(exit, CliExit::SUCCESS);
        assert!(help.contains("volicord init"), "{help}");
        assert!(help.contains("bind"), "{help}");
    }
    Ok(())
}

#[test]
fn repository_selected_candidate_cli_distinguishes_healthy_empty_from_dependency_failures(
) -> Result<(), Box<dyn std::error::Error>> {
    for state in [
        "healthy",
        "older_schema",
        "newer_schema",
        "corrupt",
        "unavailable",
    ] {
        let temporary = tempfile::tempdir()?;
        let runtime = temporary.path().join("runtime");
        let repository = temporary.path().join("repository");
        fs::create_dir(&repository)?;
        let project = initialize(&runtime, &repository)?;
        let candidate_path = RuntimeLayout::new(runtime.clone())?.candidate_store();
        match state {
            "older_schema" | "newer_schema" => {
                Connection::open(&candidate_path)?.execute(
                    "UPDATE metadata SET value = ?1 WHERE key = 'schema_version'",
                    [if state == "older_schema" { "0" } else { "999" }],
                )?;
            }
            "corrupt" => {
                Connection::open(&candidate_path)?.execute("DROP TABLE candidates", [])?;
            }
            "unavailable" => {
                fs::remove_file(&candidate_path)?;
                fs::create_dir(&candidate_path)?;
            }
            _ => {}
        }

        // The current CLI exposes projection degradation, including when the
        // Candidate array is empty, through both structured and human output.
        let result = binary(&runtime, &repository, ["--json", "advanced", "candidates"])?;
        assert!(result.status.success(), "{state}: {result:?}");
        let inspected: Value = serde_json::from_slice(&result.stdout)?;
        assert_eq!(inspected["operation"], "candidate_inspection");
        assert_eq!(inspected["project_id"], project["project_id"]);
        assert_eq!(inspected["candidates"], json!([]));
        let health = if state == "healthy" {
            "complete"
        } else {
            "degraded"
        };
        assert_eq!(inspected["health"], health, "{state}: {inspected}");

        let human = binary(&runtime, &repository, ["advanced", "candidates"])?;
        assert!(human.status.success(), "{state}: {human:?}");
        let human = String::from_utf8(human.stdout)?;
        assert!(
            human.contains(&format!("health: {health}")),
            "{state}: {human}"
        );
    }
    Ok(())
}

#[test]
fn concurrent_repository_selected_cli_writers_preserve_committed_sources(
) -> Result<(), Box<dyn std::error::Error>> {
    let temporary = tempfile::tempdir()?;
    let runtime = temporary.path().join("runtime");
    let repository = temporary.path().join("repository");
    fs::create_dir(&repository)?;
    let project = initialize(&runtime, &repository)?;
    const WRITERS: usize = 12;
    let barrier = Barrier::new(WRITERS);
    let results = thread::scope(|scope| {
        let handles = (0..WRITERS)
            .map(|index| {
                let (runtime, repository, barrier) = (&runtime, &repository, &barrier);
                scope.spawn(move || {
                    let session = format!("concurrent-session-{index}");
                    let text = format!("Concurrent CLI Source {index}");
                    barrier.wait();
                    let result = binary(
                        runtime,
                        repository,
                        [
                            "--json",
                            "advanced",
                            "records",
                            "source",
                            "--host",
                            "cli-test",
                            "--session",
                            &session,
                            "--text",
                            &text,
                        ],
                    );
                    (text, result)
                })
            })
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .map(|handle| handle.join())
            .collect::<Vec<_>>()
    });
    let mut committed = Vec::new();
    for result in results {
        let (text, result) = result.map_err(|_| "CLI writer thread panicked")?;
        let result = result?;
        assert!(result.status.success(), "{text}: {result:?}");
        let recorded: Value = serde_json::from_slice(&result.stdout)?;
        assert_eq!(recorded["operation"], "canonical_user_source");
        assert_eq!(recorded["record_kind"], "source");
        assert_eq!(recorded["revision"], 1);
        assert_eq!(recorded["replayed"], false);
        let identity = recorded["identity"]
            .as_str()
            .ok_or("missing Source identity")?;
        committed.push((identity.to_owned(), text));
    }
    assert_eq!(
        committed
            .iter()
            .map(|(id, _)| id)
            .collect::<BTreeSet<_>>()
            .len(),
        WRITERS
    );

    // A fresh product process reads canonical records after all writers exit.
    let result = binary(
        &runtime,
        &repository,
        ["--json", "advanced", "records", "list"],
    )?;
    assert!(result.status.success(), "{result:?}");
    let inspected: Value = serde_json::from_slice(&result.stdout)?;
    assert_eq!(inspected["operation"], "canonical_inspect");
    assert_eq!(inspected["project_id"], project["project_id"]);
    assert_eq!(inspected["health"], "complete");
    let records = inspected["records"]
        .as_array()
        .ok_or("missing canonical records")?;
    let project_hex = project["project_id"].as_str().ok_or("Project identity")?;
    let mut project_bytes = [0; 16];
    for (index, byte) in project_bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&project_hex[index * 2..index * 2 + 2], 16)?;
    }
    for (identity, text) in committed {
        let matches = records
            .iter()
            .filter(|record| record["identity"] == identity)
            .collect::<Vec<_>>();
        assert_eq!(
            matches.len(),
            1,
            "committed Source {identity} missing or duplicated"
        );
        assert_eq!(matches[0]["kind"], "source");
        assert_eq!(matches[0]["revision"], 1);
        // User-turn bodies remain private in the safe public list. Verify the
        // concurrent commits against their exact retained canonical records.
        assert!(!matches[0]["summary"]
            .as_str()
            .is_some_and(|summary| summary.contains(&text)));
        let mut bytes = [0; 16];
        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&identity[index * 2..index * 2 + 2], 16)?;
        }
        let project_id = volicord_context::ProjectId::from_bytes(project_bytes);
        let retained =
            volicord_context::Store::open(RuntimeLayout::new(&runtime)?.canonical_store())?
                .get_source(project_id, volicord_context::SourceId::from_bytes(bytes))?;
        assert!(
            matches!(retained.payload,volicord_context::SourcePayload::CurrentHostUserTurn {turn,..} if turn==text)
        );
    }
    Ok(())
}

fn initialize(runtime: &Path, repository: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    let (exit, output, error) =
        project_cli(runtime, repository, vec!["--json", "init", "CLI Fixture"]);
    if exit != CliExit::SUCCESS {
        return Err(error.into());
    }
    Ok(serde_json::from_str(&output)?)
}

fn binary<const N: usize>(
    runtime: &Path,
    repository: &Path,
    args: [&str; N],
) -> Result<std::process::Output, std::io::Error> {
    Command::new(env!("CARGO_BIN_EXE_volicord"))
        .current_dir(repository)
        .arg("--runtime")
        .arg(runtime)
        .args(args)
        .output()
}

fn project_cli<'a>(
    runtime: &'a Path,
    repository: &'a Path,
    args: Vec<&'a str>,
) -> (CliExit, String, String) {
    let mut command = vec![
        "--runtime",
        runtime.to_str().expect("runtime UTF-8"),
        "--repository",
        repository.to_str().expect("repository UTF-8"),
    ];
    command.extend(args);
    cli(command)
}

fn cli<I, S>(args: I) -> (CliExit, String, String)
where
    I: IntoIterator<Item = S>,
    S: Into<std::ffi::OsString>,
{
    let mut output = Vec::new();
    let mut error = Vec::new();
    let exit = run_cli(args, &mut output, &mut error);
    (
        exit,
        String::from_utf8(output).expect("stdout UTF-8"),
        String::from_utf8(error).expect("stderr UTF-8"),
    )
}

fn text(path: &Path) -> Result<&str, Box<dyn std::error::Error>> {
    path.to_str().ok_or_else(|| "path is not UTF-8".into())
}

#[test]
fn analyze_human_summary_and_complete_json_keep_operation_and_failure_semantics(
) -> Result<(), Box<dyn std::error::Error>> {
    for (language, files) in [
        (
            "rust",
            vec![("src/lib.rs", "pub fn answer() -> i32 { 42 }")],
        ),
        (
            "python",
            vec![("main.py", "def answer():\n    return 42\n")],
        ),
        (
            "type_script",
            vec![
                ("src/client.ts", "export function answer() { return 42; }"),
                ("worker.py", "def worker():\n    return 42\n"),
                ("native/query.c", "int query(void) { return 42; }"),
            ],
        ),
    ] {
        let temporary = tempfile::tempdir()?;
        let root = temporary.path().join("repository");
        let runtime = temporary.path().join("runtime");
        for (path, contents) in files {
            let file = root.join(path);
            fs::create_dir_all(file.parent().ok_or("file parent")?)?;
            fs::write(file, contents)?;
        }
        initialize(&runtime, &root)?;
        let human = binary(&runtime, &root, ["analyze"])?;
        assert_eq!(human.status.code(), Some(0));
        assert!(human.stderr.is_empty());
        let text = String::from_utf8(human.stdout)?;
        for expected in [
            "Scope:",
            "Operation: partial",
            "Results:",
            "Coverage (static evidence)",
            "Affected capability scopes:",
            "Next:",
            "--json",
        ] {
            assert!(text.contains(expected), "missing {expected}: {text}");
        }
        let display_language = match language {
            "rust" => "Rust",
            "python" => "Python",
            _ => "TypeScript",
        };
        assert!(text.contains(display_language));
        for audit in [
            "operation id:",
            "analysis snapshot:",
            "diagnostic ids:",
            "adapter:",
            "agent_assisted",
        ] {
            assert!(!text.contains(audit), "ordinary audit clutter {audit}");
        }
        let machine = binary(&runtime, &root, ["--json", "analyze"])?;
        assert_eq!(machine.status.code(), Some(0));
        let value: Value = serde_json::from_slice(&machine.stdout)?;
        assert_eq!(value["state"], "partial");
        assert_eq!(value["diagnostics_omitted_count"], 0);
        assert!(value["analysis_snapshot"].is_string());
        assert!(value["operation_id"].is_string());
        assert!(value["capability_reports"]
            .as_array()
            .ok_or("reports")?
            .iter()
            .all(|r| r["coverage_scopes"].is_object()
                && r["diagnostic_ids"].as_array().is_some_and(
                    |ids| ids.len() == r["diagnostic_count"].as_u64().unwrap_or(0) as usize
                )));
        assert!(value["human_summary"]["coverage"]
            .as_array()
            .ok_or("coverage")?
            .iter()
            .any(|r| r["language"]["kind"] == language));
        let failed = binary(
            &runtime,
            &root,
            ["--json", "analyze", "--exclude", "../outside"],
        )?;
        assert_eq!(failed.status.code(), Some(1));
        assert!(!failed.stderr.is_empty());
    }
    Ok(())
}

#[test]
fn analyze_json_keeps_all_parse_diagnostics_above_host_bounds(
) -> Result<(), Box<dyn std::error::Error>> {
    let temporary = tempfile::tempdir()?;
    let root = temporary.path().join("repository");
    let runtime = temporary.path().join("runtime");
    fs::create_dir_all(root.join("src"))?;
    for i in 0..80 {
        fs::write(
            root.join(format!("src/broken_{i:02}.rs")),
            "pub fn broken( {\n",
        )?;
    }
    initialize(&runtime, &root)?;
    let machine = binary(&runtime, &root, ["--json", "analyze"])?;
    assert_eq!(machine.status.code(), Some(0)); // Existing partial-result exit.
    let value: Value = serde_json::from_slice(&machine.stdout)?;
    let diagnostics = value["diagnostics"].as_array().ok_or("diagnostics")?;
    assert!(
        diagnostics.len() > 64,
        "insufficient adversarial diagnostics: {}",
        diagnostics.len()
    );
    assert_eq!(value["diagnostics_omitted_count"], 0);
    let identities = diagnostics
        .iter()
        .map(|d| d["identity"].as_str().ok_or("diagnostic identity"))
        .collect::<Result<BTreeSet<_>, _>>()?;
    for report in value["capability_reports"].as_array().ok_or("reports")? {
        let ids = report["diagnostic_ids"].as_array().ok_or("ids")?;
        assert_eq!(
            ids.len() as u64,
            report["diagnostic_count"].as_u64().ok_or("count")?
        );
        assert!(ids
            .iter()
            .all(|id| id.as_str().is_some_and(|id| identities.contains(id))));
    }
    for i in 0..80 {
        let path = format!("src/broken_{i:02}.rs");
        assert!(
            diagnostics
                .iter()
                .any(|d| d["affected_area"]["path"] == path),
            "lost diagnostic for {path}"
        );
    }
    let human = binary(&runtime, &root, ["analyze"])?;
    assert_eq!(human.status.code(), Some(0));
    let text = String::from_utf8(human.stdout)?;
    assert!(text.contains("structural partial"));
    assert!(text.contains("Affected areas:"));
    assert!(text.contains("src/broken_"));
    Ok(())
}

#[test]
fn viewer_help_exposes_only_the_three_reader_destinations() {
    let (exit, help, error) = cli(["viewer", "open", "--help"]);
    assert_eq!(exit, CliExit::SUCCESS);
    assert!(error.is_empty());
    assert!(help.contains("overview") && help.contains("repository") && help.contains("work"));
    for retired in ["code", "decisions", "tools"] {
        let (exit, _, error) = cli(["viewer", "open", "--view", retired]);
        assert_ne!(exit, CliExit::SUCCESS);
        assert!(error.contains("invalid value"), "{error}");
    }
}

#[test]
fn viewer_help_distinguishes_reading_language_and_interface_locale() {
    for action in ["open", "export"] {
        let (exit, help, error) = cli(["viewer", action, "--help"]);
        assert_eq!(exit, CliExit::SUCCESS);
        assert!(error.is_empty());
        assert!(
            help.contains("Language of published reading content"),
            "{help}"
        );
        assert!(help.contains("--language ko --locale ko"), "{help}");
        assert!(
            help.contains("Viewer interface and HTML default language"),
            "{help}"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn codex_cli_can_use_git_without_an_env_executable() -> Result<(), Box<dyn std::error::Error>> {
    use std::{env, os::unix::fs::symlink, process::Command};

    let temporary = tempfile::tempdir()?;
    let repository = temporary.path().join("repository");
    fs::create_dir(&repository)?;
    assert!(Command::new("git")
        .args(["init", "--quiet"])
        .arg(&repository)
        .status()?
        .success());
    let tools = temporary.path().join("tools");
    fs::create_dir(&tools)?;
    let command = || {
        let mut cli = Command::new(env!("CARGO_BIN_EXE_volicord"));
        cli.current_dir(&repository)
            .env("PATH", &tools)
            .env("XDG_STATE_HOME", temporary.path().join("state"))
            .env("GIT_DIR", repository.join("incorrect-git-dir"))
            .arg("--runtime")
            .arg(temporary.path().join("runtime"))
            .arg("codex");
        cli
    };
    let missing = command().arg("enable").output()?;
    assert!(!missing.status.success());
    let detail = String::from_utf8(missing.stderr)?;
    assert!(detail.contains("git was not found on PATH"), "{detail}");
    assert!(!repository.join(".codex").exists());
    let git_entry = tools.join("git");
    fs::write(&git_entry, "unexecutable Git placeholder")?;
    let denied = command().arg("enable").output()?;
    assert!(!denied.status.success());
    let detail = String::from_utf8(denied.stderr)?;
    assert!(
        detail.contains("permission denied while starting git"),
        "{detail}"
    );
    assert!(!repository.join(".codex").exists());
    fs::remove_file(&git_entry)?;
    let git = env::split_paths(&env::var_os("PATH").ok_or("PATH")?)
        .map(|path| path.join("git"))
        .find(|path| path.is_file())
        .ok_or("git on PATH")?;
    symlink(fs::canonicalize(git)?, git_entry)?;
    for action in ["enable", "disable"] {
        let result = command().arg(action).output()?;
        assert!(
            result.status.success(),
            "{action}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    Ok(())
}
