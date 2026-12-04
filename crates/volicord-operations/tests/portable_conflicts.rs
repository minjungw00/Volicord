use serde_json::{json, Value};
use std::{error::Error as StdError, fs, path::Path, process::Command};
use tempfile::tempdir;
use volicord_context::{
    AgentRecommendation, ApplicabilityScope, Availability, BundleConflictClass, DecisionChoice,
    DecisionSupersessionDraft, ExplicitQuestionResponse, MergeResolution, MergeResolutionMode,
    OperationId, Principal, PrincipalKind, QuestionAlternative, QuestionDraft,
    QuestionResponseDraft, SourceDraft, SourcePayload, Store, UserTurnSource,
    BUNDLE_FORMAT_VERSION, BUNDLE_KIND,
};
use volicord_operations::{CliExit, LocalOperations, RuntimeLayout};

#[test]
fn cli_import_explains_how_to_bind_the_restored_project() -> Result<(), Box<dyn StdError>> {
    let root = tempdir()?;
    let mut origin = Store::open(root.path().join("origin.sqlite3"))?;
    let base = create_base(&mut origin)?;
    let bundle = root.path().join("export.json");
    origin.export_bundle(base.project_id, &bundle)?;
    let runtime = root.path().join("new runtime");
    let repository = root.path().join("new clone");
    fs::create_dir(&repository)?;
    let project = base.project_id.to_string();
    let imported = Command::new(env!("CARGO_BIN_EXE_volicord"))
        .arg("--runtime")
        .arg(&runtime)
        .arg("--repository")
        .arg(&repository)
        .args(["context", "import", "--input"])
        .arg(&bundle)
        .output()?;
    assert!(imported.status.success(), "{:?}", imported.stderr);
    let output = String::from_utf8(imported.stdout)?;
    assert!(
        output.contains(&format!("--project {project} bind")),
        "{output}"
    );
    assert!(output.contains(runtime.to_str().ok_or("Runtime path")?));
    assert!(output.contains(repository.to_str().ok_or("repository path")?));
    assert!(!cli_command(&runtime)
        .current_dir(&repository)
        .arg("recall")
        .output()?
        .status
        .success());
    let bound = cli_command(&runtime)
        .current_dir(&repository)
        .args(["--project", &project, "bind"])
        .output()?;
    assert!(bound.status.success(), "{:?}", bound.stderr);
    let recalled = cli_command(&runtime)
        .current_dir(&repository)
        .arg("recall")
        .output()?;
    assert!(recalled.status.success(), "{:?}", recalled.stderr);
    assert_eq!(
        serde_json::from_slice::<Value>(&recalled.stdout)?["project_id"],
        project
    );

    let occupied_checkout = root.path().join("already initialized");
    fs::create_dir(&occupied_checkout)?;
    let initialized = cli_command(&runtime)
        .current_dir(&occupied_checkout)
        .args(["init", "Another Project"])
        .output()?;
    assert!(initialized.status.success(), "{:?}", initialized.stderr);
    let existing = serde_json::from_slice::<Value>(&initialized.stdout)?["project_id"].clone();
    for (locale, diagnostic) in [
        ("en", "already bound to a different Project"),
        ("ko", "이미 다른 프로젝트에 연결되어"),
    ] {
        let conflict = cli_command(&runtime)
            .current_dir(&occupied_checkout)
            .args(["--locale", locale, "--project", &project, "bind"])
            .output()?;
        assert_eq!(conflict.status.code(), Some(1));
        assert!(conflict.stdout.is_empty());
        let detail = String::from_utf8(conflict.stderr)?;
        assert!(detail.contains(diagnostic), "{detail}");
    }
    let recalled = cli_command(&runtime)
        .current_dir(&occupied_checkout)
        .arg("recall")
        .output()?;
    assert!(recalled.status.success(), "{:?}", recalled.stderr);
    assert_eq!(
        serde_json::from_slice::<Value>(&recalled.stdout)?["project_id"],
        existing
    );
    Ok(())
}

#[test]
fn cli_rejects_unsupported_bundle_inputs_before_touching_runtime() -> Result<(), Box<dyn StdError>>
{
    let root = tempdir()?;
    let mut origin = Store::open(root.path().join("origin.sqlite3"))?;
    let base = create_base(&mut origin)?;
    let current = root.path().join("current.json");
    origin.export_bundle(base.project_id, &current)?;
    let current_path = current.to_str().ok_or("current bundle path")?;
    let original: Value = serde_json::from_slice(&fs::read(&current)?)?;

    for actual in [BUNDLE_FORMAT_VERSION - 1, BUNDLE_FORMAT_VERSION + 1] {
        let mut envelope = original.clone();
        envelope["format_version"] = json!(actual);
        let unsupported = root.path().join(format!("unsupported-{actual}.json"));
        let mut bytes = serde_json::to_vec(&envelope)?;
        bytes.push(b'\n');
        fs::write(&unsupported, bytes)?;
        let unsupported_path = unsupported.to_str().ok_or("unsupported bundle path")?;
        let source = base.authorization.to_string();
        let inputs: &[&[&str]] = &[
            &["import", "--input", unsupported_path],
            &["compare", "--input", unsupported_path],
            &[
                "compare",
                "--input",
                current_path,
                "--base",
                unsupported_path,
            ],
            &["merge", "--input", unsupported_path],
            &["merge", "--input", current_path, "--base", unsupported_path],
            &[
                "resolve",
                "--input",
                current_path,
                "--conflict-set",
                "test-conflict",
                "--revision",
                "1",
                "--source",
                &source,
                "--mode",
                "explicit-merged",
                "--merged-bundle",
                unsupported_path,
            ],
        ];

        for (index, args) in inputs.iter().enumerate() {
            let runtime = root.path().join(format!("runtime-{actual}-{index}"));
            fs::create_dir(&runtime)?;
            let response = cli_command(&runtime).arg("context").args(*args).output()?;
            let diagnostic = String::from_utf8(response.stderr)?;
            assert_eq!(
                response.status.code(),
                Some(CliExit::FAILURE.code()),
                "{args:?}: {diagnostic}"
            );
            assert!(response.stdout.is_empty());
            assert!(
                fs::read_dir(&runtime)?.next().is_none(),
                "{args:?} created Runtime files"
            );
            assert!(diagnostic.contains(BUNDLE_KIND), "{diagnostic}");
            assert!(
                diagnostic.contains(&format!("format version {actual} is unsupported")),
                "{diagnostic}"
            );
            assert!(
                diagnostic.contains(&format!("current version is {BUNDLE_FORMAT_VERSION}")),
                "{diagnostic}"
            );
        }
    }
    Ok(())
}

#[test]
fn cli_import_preserves_divergence_and_recovers_through_compare_and_merge(
) -> Result<(), Box<dyn StdError>> {
    let root = tempdir()?;
    let mut origin = Store::open(root.path().join("origin.sqlite3"))?;
    let base = create_base(&mut origin)?;
    let base_bundle = root.path().join("base.json");
    origin.export_bundle(base.project_id, &base_bundle)?;
    let origin_revision = origin.get_project(base.project_id)?.revision;
    let addition = origin
        .record_source(
            operation(10),
            base.project_id,
            SourceDraft {
                expected_project_revision: origin_revision,
                payload: SourcePayload::RepositorySnapshot {
                    revision: "independent-incoming-source".into(),
                },
                actor: Principal {
                    kind: PrincipalKind::Repository,
                    identity: "fixture".into(),
                },
                observer: None,
                availability: Availability::Available,
            },
        )?
        .value;
    let incoming_bundle = root.path().join("incoming.json");
    origin.export_bundle(base.project_id, &incoming_bundle)?;
    let base_path = base_bundle.to_str().ok_or("base path")?;
    let incoming_path = incoming_bundle.to_str().ok_or("incoming path")?;
    let runtime = root.path().join("runtime");
    let operations = LocalOperations::new(RuntimeLayout::new(&runtime)?);
    assert_eq!(
        cli(&runtime, &["context", "import", "--input", base_path])?["status"],
        "imported"
    );
    let before = operations.canonical_basis(base.project_id)?;

    let missing = root.path().join("missing.json");
    let corrupt = root.path().join("corrupt.json");
    fs::write(&corrupt, b"\"incomplete bundle\"")?;
    for invalid in [&missing, &corrupt] {
        let detail = rejected_import(&runtime, invalid)?;
        assert!(detail.contains("portable import failed"));
        assert!(!detail.contains("context compare"));
    }
    let divergent = rejected_import(&runtime, &incoming_bundle)?;
    assert!(divergent.contains("bundle would merge divergent canonical state"));
    assert!(divergent.contains("context compare --input BUNDLE"));
    assert!(divergent.contains("context merge"));
    assert_eq!(before, operations.canonical_basis(base.project_id)?);

    let compare = cli(
        &runtime,
        &[
            "context",
            "compare",
            "--input",
            incoming_path,
            "--base",
            base_path,
        ],
    )?;
    assert_eq!(compare["requires_user_resolution"], false);
    let merge = cli(
        &runtime,
        &[
            "context",
            "merge",
            "--input",
            incoming_path,
            "--base",
            base_path,
        ],
    )?;
    assert_eq!(merge["status"], "merged_automatically");
    assert_eq!(
        cli(&runtime, &["context", "import", "--input", incoming_path])?["status"],
        "alreadypresent"
    );
    let local = Store::open(runtime.join("canonical.sqlite3"))?;
    assert_eq!(
        local.get_source(base.project_id, addition.id)?,
        volicord_context::Source {
            availability: Availability::Unavailable,
            ..addition
        }
    );

    let conflicted_runtime = root.path().join("conflicted-runtime");
    cli(
        &conflicted_runtime,
        &["context", "import", "--input", base_path],
    )?;
    let mut store = Store::open(conflicted_runtime.join("canonical.sqlite3"))?;
    store.rename_project(
        operation(12),
        base.project_id,
        origin_revision,
        "Local name",
    )?;
    let conflict = rejected_import(&conflicted_runtime, &incoming_bundle)?;
    assert!(conflict.contains("bundle conflicts with local projects identity"));
    assert!(conflict.contains("context compare"));
    assert_eq!(
        store.get_project(base.project_id)?.display_name,
        "Local name"
    );
    Ok(())
}

#[test]
fn public_portable_flow_preserves_conflict_revision_source_and_all_resolution_modes(
) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempdir()?;
    let origin_path = root.path().join("origin.sqlite3");
    let mut origin = Store::open(&origin_path)?;
    let base = create_base(&mut origin)?;
    let base_bundle = root.path().join("base.json");
    origin.export_bundle(base.project_id, &base_bundle)?;

    let incoming_path = root.path().join("incoming.sqlite3");
    let mut incoming = Store::open(&incoming_path)?;
    incoming.import_bundle(operation(20), &base_bundle)?;
    supersede(&mut incoming, &base, "b", operation(21))?;
    let incoming_bundle = root.path().join("incoming.json");
    incoming.export_bundle(base.project_id, &incoming_bundle)?;

    let stale_runtime = root.path().join("runtime-stale");
    prepare_local(&stale_runtime, &base_bundle, &base)?;
    let stale_operations = LocalOperations::new(RuntimeLayout::new(&stale_runtime)?);
    let comparison =
        stale_operations.compare_portable_bundle(Some(&base_bundle), &incoming_bundle)?;
    assert_eq!(comparison.conflict_revision, 1);
    assert!(comparison.requires_user_resolution());
    assert!(comparison.conflicts.iter().any(|conflict| {
        conflict.class == BundleConflictClass::SemanticDecisionConflict
            && !conflict.automatic_resolution_allowed
            && !conflict.affected_identities.is_empty()
            && !conflict.consequence.is_empty()
            && !conflict.uncertainty.is_empty()
    }));
    let before = stale_operations.canonical_basis(base.project_id)?;
    let stale_error = stale_operations
        .merge_portable_bundle(
            Some(&base_bundle),
            &incoming_bundle,
            Some(MergeResolution {
                conflict_set_identity: "0".repeat(64),
                conflict_revision: comparison.conflict_revision,
                user_turn_source_id: base.authorization,
                mode: MergeResolutionMode::ChooseIncoming,
            }),
        )
        .expect_err("mismatched conflict set must fail closed");
    assert!(stale_error.source().is_some_and(|source| source
        .to_string()
        .contains("exact current conflict set and revision")));
    let after = stale_operations.canonical_basis(base.project_id)?;
    assert_eq!(before, after);

    for (index, mode, expected_status, expected_choice) in [
        (0, "choose-local", "resolved", "a"),
        (1, "choose-incoming", "resolved", "b"),
        (2, "context-branch", "branched", "a"),
        (3, "explicit-merged", "resolved", "b"),
    ] {
        let runtime = root.path().join(format!("runtime-{index}"));
        prepare_local(&runtime, &base_bundle, &base)?;
        let compared = cli(
            &runtime,
            &[
                "context",
                "compare",
                "--input",
                incoming_bundle.to_str().ok_or("incoming path")?,
                "--base",
                base_bundle.to_str().ok_or("base path")?,
            ],
        )?;
        assert_eq!(compared["operation"], "portable_compare");
        assert_eq!(compared["requires_user_resolution"], true);
        assert_eq!(
            compared["conflicts"][0]["base_basis"],
            compared["common_base"]["history_basis"]
        );
        assert!(compared["conflicts"]
            .as_array()
            .is_some_and(|conflicts| conflicts.iter().any(|conflict| {
                conflict["class"] == "semantic_decision_conflict"
                    && conflict["automatic_resolution_allowed"] == false
                    && conflict["affected_identities"]
                        .as_array()
                        .is_some_and(|identities| !identities.is_empty())
            })));

        let revision = compared["conflict_revision"]
            .as_u64()
            .ok_or("conflict revision")?
            .to_string();
        let conflict_set = compared["conflict_set_identity"]
            .as_str()
            .ok_or("conflict-set identity")?;
        let mut args = vec![
            "context",
            "resolve",
            "--input",
            incoming_bundle.to_str().ok_or("incoming path")?,
            "--conflict-set",
            conflict_set,
            "--revision",
            &revision,
            "--source",
            &base.authorization_text,
            "--mode",
            mode,
            "--base",
            base_bundle.to_str().ok_or("base path")?,
        ];
        if mode == "explicit-merged" {
            args.extend([
                "--merged-bundle",
                incoming_bundle.to_str().ok_or("incoming path")?,
            ]);
        }
        let resolved = cli(&runtime, &args)?;
        assert_eq!(resolved["operation"], "portable_resolve");
        assert_eq!(resolved["status"], expected_status);
        assert_eq!(resolved["conflict_set_identity"], conflict_set);
        assert_eq!(resolved["conflict_revision"], compared["conflict_revision"]);
        assert_eq!(resolved["resolution_source_id"], base.authorization_text);
        if mode == "context-branch" {
            assert_eq!(resolved["status"], "branched");
            assert_eq!(
                resolved["branch_history_basis"],
                compared["incoming"]["history_basis"]
            );
        }

        let store = Store::open(runtime.join("canonical.sqlite3"))?;
        let current = store.get_current_decision(base.project_id, base.question_id)?;
        assert_eq!(
            current.decision.choice,
            DecisionChoice::Alternative {
                alternative_key: expected_choice.into(),
            }
        );
    }
    Ok(())
}

fn cli(runtime: &Path, args: &[&str]) -> Result<Value, Box<dyn std::error::Error>> {
    let result = cli_command(runtime).args(args).output()?;
    if !result.status.success() {
        return Err(format!(
            "portable CLI failed with {}: {}",
            result.status,
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(serde_json::from_slice(&result.stdout)?)
}

fn rejected_import(runtime: &Path, input: &Path) -> Result<String, Box<dyn StdError>> {
    let result = cli_command(runtime)
        .args(["context", "import", "--input"])
        .arg(input)
        .output()?;
    assert_eq!(result.status.code(), Some(CliExit::FAILURE.code()));
    assert!(result.stdout.is_empty());
    Ok(String::from_utf8(result.stderr)?)
}

fn cli_command(runtime: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_volicord"));
    command.arg("--runtime").arg(runtime).arg("--json");
    command
}

struct Base {
    project_id: volicord_context::ProjectId,
    authorization: volicord_context::SourceId,
    authorization_text: String,
    question_id: volicord_context::QuestionId,
    decision_id: volicord_context::DecisionId,
}

fn create_base(store: &mut Store) -> Result<Base, Box<dyn std::error::Error>> {
    let project = store.create_project(operation(1), "Portable CLI")?.value;
    let repository = store
        .record_source(
            operation(2),
            project.id,
            SourceDraft {
                expected_project_revision: project.revision,
                payload: SourcePayload::RepositorySnapshot {
                    revision: "portable-base".into(),
                },
                actor: Principal {
                    kind: PrincipalKind::Repository,
                    identity: "fixture".into(),
                },
                observer: Some(Principal {
                    kind: PrincipalKind::Agent,
                    identity: "codex".into(),
                }),
                availability: Availability::Available,
            },
        )?
        .value;
    let authorization = store
        .record_source(
            operation(3),
            project.id,
            SourceDraft {
                expected_project_revision: project.revision,
                payload: SourcePayload::CurrentHostUserTurn {
                    host: "codex".into(),
                    session: "portable-test".into(),
                    turn: "resolve this exact conflict".into(),
                },
                actor: Principal {
                    kind: PrincipalKind::User,
                    identity: "current-host-user".into(),
                },
                observer: Some(Principal {
                    kind: PrincipalKind::Agent,
                    identity: "codex".into(),
                }),
                availability: Availability::Available,
            },
        )?
        .value;
    let question = store
        .create_question(
            operation(4),
            project.id,
            QuestionDraft {
                expected_project_revision: project.revision,
                prompt_basis: "Which portable side is current?".into(),
                source_basis: vec![repository.id],
                dependencies: Vec::new(),
                alternatives: vec![
                    QuestionAlternative {
                        key: "a".into(),
                        label: "A".into(),
                        consequence: "retain local meaning".into(),
                    },
                    QuestionAlternative {
                        key: "b".into(),
                        label: "B".into(),
                        consequence: "retain incoming meaning".into(),
                    },
                ],
                recommendation: AgentRecommendation {
                    alternative_key: Some("a".into()),
                    rationale: "base recommendation".into(),
                    source_basis: vec![repository.id],
                },
                trade_offs: Vec::new(),
                uncertainty: Vec::new(),
                material_scope: vec!["portable".into()],
                materiality: volicord_context::QuestionMateriality::Material,
                presentation_order: 1,
                why_it_matters_now: "the clones diverged".into(),
                established_facts: Vec::new(),
                assumptions: Vec::new(),
                known_limits: Vec::new(),
                what_the_answer_unlocks: vec!["continued work".into()],
                allowed_non_choice_dispositions: volicord_context::NonUserQuestionOutcome::ALL
                    .to_vec(),
                research_state: volicord_context::QuestionResearchState::ReadyToAsk,
            },
        )?
        .value;
    let response = store
        .record_question_response(
            operation(5),
            project.id,
            QuestionResponseDraft {
                expected_project_revision: project.revision,
                question_id: question.id,
                question_revision: question.revision,
                user_turn_source: UserTurnSource::Existing(authorization.id),
                displayed_alternative_keys: vec!["a".into(), "b".into()],
                displayed_recommendation_key: Some("a".into()),
                response: ExplicitQuestionResponse::Choice {
                    alternative_key: "a".into(),
                    user_rationale: Some("base choice".into()),
                },
                work_scope: volicord_context::DecisionWorkScope::Unresolved,
                applicability: ApplicabilityScope::default(),
                assumptions: Vec::new(),
                revisit_triggers: Vec::new(),
            },
        )?
        .value;
    let decision = response.decision.ok_or("base Decision missing")?;
    Ok(Base {
        project_id: project.id,
        authorization: authorization.id,
        authorization_text: authorization.id.to_string(),
        question_id: question.id,
        decision_id: decision.id,
    })
}

fn prepare_local(
    runtime: &Path,
    base_bundle: &Path,
    base: &Base,
) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(runtime)?;
    let mut local = Store::open(runtime.join("canonical.sqlite3"))?;
    local.import_bundle(operation(30), base_bundle)?;
    supersede(&mut local, base, "a", operation(31))?;
    Ok(())
}

fn supersede(
    store: &mut Store,
    base: &Base,
    alternative: &str,
    operation_id: OperationId,
) -> Result<(), Box<dyn std::error::Error>> {
    store.supersede_decision(
        operation_id,
        base.project_id,
        DecisionSupersessionDraft {
            expected_project_revision: 1,
            previous_decision_id: base.decision_id,
            user_turn_source: UserTurnSource::Existing(base.authorization),
            choice: DecisionChoice::Alternative {
                alternative_key: alternative.into(),
            },
            user_rationale: Some(format!("{alternative} branch rationale")),
            applicability: ApplicabilityScope::default(),
            assumptions: Vec::new(),
            revisit_triggers: Vec::new(),
        },
    )?;
    Ok(())
}

fn operation(value: u8) -> OperationId {
    OperationId::from_bytes([value; 16])
}
