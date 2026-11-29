use rusqlite::Connection;
use std::{fs, path::PathBuf};
use tempfile::TempDir;
use volicord_context::{
    AgentRecommendation, ApplicabilityScope, Availability, CanonicalReadBasis, CanonicalRecordKind,
    CheckpointDraft, CheckpointKind, ContextItemCorrectionDraft, ContextItemDraft, ContextItemRole,
    CorrectionKind, DecisionChoice, DecisionSupersessionDraft, ExplicitQuestionResponse,
    NonUserQuestionOutcome, OperationId, Principal, PrincipalKind, QuestionAlternative,
    QuestionDraft, QuestionMateriality, QuestionReference, QuestionResearchState,
    QuestionResponseDraft, SourceDraft, SourceId, SourcePayload, StatementProvenanceRole, Store,
    UserAcceptanceFact, UserAcceptanceState, UserReviewFact, UserReviewState, UserTurnSource,
    VerificationFact, VerificationState, WorkState,
};
use volicord_operations::{
    HealthIssueKind, HealthState, LocalOperations, OperationState, RepairKind, RuntimeLayout,
};

struct Fixture {
    _temporary: TempDir,
    operations: LocalOperations,
    repository: PathBuf,
}

fn fixture() -> Result<Fixture, Box<dyn std::error::Error>> {
    let temporary = tempfile::tempdir()?;
    let repository = temporary.path().join("repository");
    fs::create_dir_all(repository.join("src"))?;
    fs::write(
        repository.join("src/main.py"),
        "def answer():\n    return 42\n",
    )?;
    let operations = LocalOperations::new(RuntimeLayout::new(temporary.path().join("runtime"))?);
    Ok(Fixture {
        _temporary: temporary,
        operations,
        repository,
    })
}

fn export_bytes(
    operations: &LocalOperations,
    project: volicord_context::ProjectId,
    destination: &std::path::Path,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    operations.export_bundle(project, destination)?;
    Ok(fs::read(destination)?)
}

fn question_draft(repository_source: SourceId, prompt: &str) -> QuestionDraft {
    QuestionDraft {
        expected_project_revision: 1,
        prompt_basis: prompt.into(),
        source_basis: vec![repository_source],
        dependencies: Vec::new(),
        alternatives: vec![QuestionAlternative {
            key: "keep".into(),
            label: "Keep".into(),
            consequence: "Preserve the current meaning".into(),
        }],
        recommendation: AgentRecommendation {
            alternative_key: Some("keep".into()),
            rationale: "The user-owned meaning remains applicable".into(),
            source_basis: vec![repository_source],
        },
        trade_offs: vec!["Historical repository provenance remains inspectable".into()],
        uncertainty: Vec::new(),
        material_scope: vec!["analysis recovery".into()],
        materiality: QuestionMateriality::Material,
        presentation_order: 0,
        why_it_matters_now: "Recovery must preserve user judgment".into(),
        established_facts: Vec::new(),
        assumptions: Vec::new(),
        known_limits: Vec::new(),
        what_the_answer_unlocks: vec!["safe rebuild".into()],
        allowed_non_choice_dispositions: NonUserQuestionOutcome::ALL.to_vec(),
        research_state: QuestionResearchState::ReadyToAsk,
    }
}

fn add_user_owned_meaning(
    operations: &LocalOperations,
    project: volicord_context::ProjectId,
    repository_source: SourceId,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut store = Store::open(operations.layout().canonical_store())?;
    let project_revision = store.get_project(project)?.revision;
    let user = store
        .record_source(
            OperationId::from_bytes([71; 16]),
            project,
            SourceDraft {
                expected_project_revision: project_revision,
                payload: SourcePayload::CurrentHostUserTurn {
                    host: "test-host".into(),
                    session: "repair-session".into(),
                    turn: "remember the corrected constraint".into(),
                },
                actor: Principal {
                    kind: PrincipalKind::User,
                    identity: "current-user".into(),
                },
                observer: Some(Principal {
                    kind: PrincipalKind::Agent,
                    identity: "operations-test".into(),
                }),
                availability: Availability::Available,
            },
        )?
        .value;
    let item = store
        .record_context_item(
            OperationId::from_bytes([72; 16]),
            project,
            ContextItemDraft {
                expected_project_revision: project_revision,
                role: ContextItemRole::Constraint,
                statement: "keep derive state local".into(),
                provenance_role: StatementProvenanceRole::UserStatement,
                author: user.actor.clone(),
                source_basis: vec![user.id],
                applicability: ApplicabilityScope::default(),
            },
        )?
        .value;
    store.correct_context_item(
        OperationId::from_bytes([73; 16]),
        project,
        item.id,
        ContextItemCorrectionDraft {
            expected_revision: item.revision,
            corrected_statement: "keep derived state local".into(),
            kind: CorrectionKind::Typography,
            user_authorization_source_id: user.id,
        },
    )?;

    let answered = store
        .create_question(
            OperationId::from_bytes([74; 16]),
            project,
            question_draft(repository_source, "Keep recovery provenance truthful?"),
        )?
        .value;
    let original_decision = store
        .record_question_response(
            OperationId::from_bytes([75; 16]),
            project,
            QuestionResponseDraft {
                expected_project_revision: project_revision,
                question_id: answered.id,
                question_revision: answered.revision,
                user_turn_source: UserTurnSource::Create(SourceDraft {
                    expected_project_revision: project_revision,
                    payload: SourcePayload::CurrentHostUserTurn {
                        host: "test-host".into(),
                        session: "repair-session".into(),
                        turn: "Keep repository observations attributable".into(),
                    },
                    actor: Principal {
                        kind: PrincipalKind::User,
                        identity: "current-user".into(),
                    },
                    observer: Some(Principal {
                        kind: PrincipalKind::Agent,
                        identity: "operations-test".into(),
                    }),
                    availability: Availability::Available,
                }),
                displayed_alternative_keys: vec!["keep".into()],
                displayed_recommendation_key: Some("keep".into()),
                response: ExplicitQuestionResponse::Choice {
                    alternative_key: "keep".into(),
                    user_rationale: Some("Repository observations must remain attributable".into()),
                },
                work_scope: volicord_context::DecisionWorkScope::Unresolved,
                applicability: ApplicabilityScope::default(),
                assumptions: Vec::new(),
                revisit_triggers: Vec::new(),
            },
        )?
        .value
        .decision
        .ok_or("expected user Decision")?;
    let current_decision = store
        .supersede_decision(
            OperationId::from_bytes([76; 16]),
            project,
            DecisionSupersessionDraft {
                expected_project_revision: project_revision,
                previous_decision_id: original_decision.id,
                user_turn_source: UserTurnSource::Create(SourceDraft {
                    expected_project_revision: project_revision,
                    payload: SourcePayload::CurrentHostUserTurn {
                        host: "test-host".into(),
                        session: "repair-session".into(),
                        turn: "Preserve provenance across every rebuild".into(),
                    },
                    actor: Principal {
                        kind: PrincipalKind::User,
                        identity: "current-user".into(),
                    },
                    observer: Some(Principal {
                        kind: PrincipalKind::Agent,
                        identity: "operations-test".into(),
                    }),
                    availability: Availability::Available,
                }),
                choice: DecisionChoice::Alternative {
                    alternative_key: "keep".into(),
                },
                user_rationale: Some("Preserve provenance across every rebuild".into()),
                applicability: ApplicabilityScope::default(),
                assumptions: Vec::new(),
                revisit_triggers: Vec::new(),
            },
        )?
        .value;
    let open = store
        .create_question(
            OperationId::from_bytes([77; 16]),
            project,
            question_draft(repository_source, "Which analysis scope comes next?"),
        )?
        .value;
    store.record_checkpoint(
        OperationId::from_bytes([78; 16]),
        project,
        CheckpointDraft {
            expected_project_revision: project_revision,
            work_item_id: None,
            kind: CheckpointKind::Pause,
            goal: "Protect analysis recovery".into(),
            work_state: WorkState::Paused,
            state_change: Some("User-owned recovery meaning recorded".into()),
            source_basis: vec![repository_source],
            changed_source_basis: Vec::new(),
            changed_paths: Vec::new(),
            applied_decisions: vec![current_decision.id],
            verification: vec![VerificationFact {
                scoped_run: None,
                state: VerificationState::NotRun,
                source_id: None,
                outcome: None,
            }],
            user_review: UserReviewFact {
                state: UserReviewState::NotRequested,
                source_id: None,
            },
            user_acceptance: UserAcceptanceFact {
                state: UserAcceptanceState::NotRequested,
                source_id: None,
            },
            known_limits: Vec::new(),
            non_goals: Vec::new(),
            open_questions: vec![QuestionReference {
                question_id: open.id,
                revision: open.revision,
            }],
            next_step: "Repair derived analysis".into(),
            handoff_to: None,
        },
    )?;
    let disposable = store
        .record_source(
            OperationId::from_bytes([79; 16]),
            project,
            SourceDraft {
                expected_project_revision: project_revision,
                payload: SourcePayload::Url {
                    url: "https://example.invalid/forgotten".into(),
                },
                actor: Principal {
                    kind: PrincipalKind::Agent,
                    identity: "operations-test".into(),
                },
                observer: None,
                availability: Availability::Available,
            },
        )?
        .value;
    store.forget_source(
        OperationId::from_bytes([80; 16]),
        project,
        disposable.id,
        user.id,
    )?;
    Ok(())
}

fn assert_user_owned_meaning_preserved(before: &CanonicalReadBasis, after: &CanonicalReadBasis) {
    assert_eq!(before.project, after.project);
    assert_eq!(before.active_questions, after.active_questions);
    assert_eq!(
        before.terminal_question_history,
        after.terminal_question_history
    );
    assert_eq!(before.active_decisions, after.active_decisions);
    assert_eq!(before.superseded_decisions, after.superseded_decisions);
    assert_eq!(before.context_items, after.context_items);
    assert_eq!(before.latest_checkpoint, after.latest_checkpoint);
    assert_eq!(before.checkpoint_history, after.checkpoint_history);
    assert_eq!(before.forgotten, after.forgotten);
    assert_eq!(
        before.forgotten_checkpoint_sources,
        after.forgotten_checkpoint_sources
    );
    assert_eq!(before.bundle_merges, after.bundle_merges);
    assert_eq!(
        before
            .sources
            .iter()
            .filter(|source| !matches!(
                source.source.payload,
                SourcePayload::RepositorySnapshot { .. }
            ))
            .collect::<Vec<_>>(),
        after
            .sources
            .iter()
            .filter(|source| !matches!(
                source.source.payload,
                SourcePayload::RepositorySnapshot { .. }
            ))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        before
            .revisions
            .iter()
            .filter(|revision| revision.record_kind != CanonicalRecordKind::Source)
            .collect::<Vec<_>>(),
        after
            .revisions
            .iter()
            .filter(|revision| revision.record_kind != CanonicalRecordKind::Source)
            .collect::<Vec<_>>()
    );
}

#[test]
fn corrupt_and_noncurrent_analysis_keep_public_read_surfaces_usable(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let project = fixture
        .operations
        .initialize_project(
            "Canonical survives cache failure",
            Some(&fixture.repository),
        )?
        .project
        .id;
    let value = fixture
        .operations
        .analyze(project, Vec::new())?
        .value
        .ok_or("analysis")?;
    let mut unsupported = serde_json::to_value(&value.analysis)?;
    fixture.operations.record_current_host_user_context(
        project,
        "test-host".into(),
        "read-recovery".into(),
        "Canonical survives cache failure".into(),
        ContextItemRole::Goal,
        "Canonical survives cache failure".into(),
    )?;
    unsupported["format_version"] = serde_json::json!(999);
    let mut invalid_identity = serde_json::to_value(&value.analysis)?;
    invalid_identity["identity"] = serde_json::json!(format!("가{}", "0".repeat(61)));
    let before = fixture.operations.canonical_basis(project)?;
    for bytes in [
        b"{corrupt".to_vec(),
        serde_json::to_vec(&unsupported)?,
        serde_json::to_vec(&invalid_identity)?,
    ] {
        fs::write(&value.stored_at, &bytes)?;
        for command in [
            vec!["recall"],
            vec!["status"],
            vec!["document", "preview", "handoff-resume"],
        ] {
            let output = std::process::Command::new(env!("CARGO_BIN_EXE_volicord"))
                .arg("--runtime")
                .arg(fixture.operations.layout().root())
                .args(["--project", &project.to_string(), "--json"])
                .args(&command)
                .output()?;
            assert!(
                output.status.success(),
                "{command:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let text = String::from_utf8(output.stdout)?;
            assert!(
                text.contains("Stored analysis is unavailable"),
                "{command:?}: {text}"
            );
            assert!(
                text.contains("Canonical survives cache failure"),
                "{command:?}: {text}"
            );
        }
        assert_eq!(fs::read(&value.stored_at)?, bytes);
        assert_eq!(before, fixture.operations.canonical_basis(project)?);
    }
    Ok(())
}

#[test]
fn doctor_distinguishes_unsupported_analysis_formats_and_repairs_from_current_source(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let operations = &fixture.operations;
    let project = operations
        .initialize_project("Analysis format classification", Some(&fixture.repository))?
        .project
        .id;
    let path = operations
        .analyze(project, vec![])?
        .value
        .ok_or("analysis")?
        .stored_at;
    let original = fs::read(&path)?;
    let manifest: serde_json::Value = serde_json::from_slice(&original)?;
    let version = manifest["format_version"]
        .as_u64()
        .ok_or("format version")?;
    assert_eq!(operations.health(Some(project)).state, HealthState::Healthy);
    for detected in [version.checked_sub(1).ok_or("older version")?, version + 1] {
        let body = serde_json::to_vec(&serde_json::json!({
            "format_kind": manifest["format_kind"],
            "format_version": detected,
        }))?;
        fs::write(&path, &body)?;
        let health = operations.health(Some(project));
        assert!(health.issues.iter().any(|issue| {
            issue.kind == HealthIssueKind::Unsupported
                && issue
                    .detail
                    .contains(&format!("version {detected} is unsupported"))
                && issue.detail.contains(&format!("current version {version}"))
        }));
        assert_eq!(fs::read(&path)?, body);
    }

    let mut malformed = manifest.clone();
    malformed["format_version"] = serde_json::json!("invalid");
    fs::write(&path, serde_json::to_vec(&malformed)?)?;
    assert!(operations
        .health(Some(project))
        .issues
        .iter()
        .any(|issue| issue.kind == HealthIssueKind::Corrupt));

    let mut different_storage = manifest;
    different_storage["storage_format"] = serde_json::json!("different-codec");
    fs::write(&path, serde_json::to_vec(&different_storage)?)?;
    let health = operations.health(Some(project));
    assert!(health.issues.iter().any(|issue| {
        issue.kind == HealthIssueKind::Unsupported && issue.detail.contains("different-codec")
    }));
    let repair = operations.repair(project, "derived-analysis", vec![])?;
    assert!(repair
        .diagnosis
        .contains("derived analysis format is unsupported"));
    assert_eq!(repair.discarded_entries, 1);
    assert!(!path.exists());
    assert_eq!(operations.health(Some(project)).state, HealthState::Healthy);
    Ok(())
}

#[test]
fn corrupt_analysis_repair_observes_current_repository_and_preserves_user_meaning(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let initialized = fixture
        .operations
        .initialize_project("Repair fixture", Some(&fixture.repository))?;
    let analyzed = fixture
        .operations
        .analyze(initialized.project.id, Vec::new())?;
    let first = analyzed.value.ok_or("analysis result missing")?;
    let stored = first.stored_at.clone();
    add_user_owned_meaning(
        &fixture.operations,
        initialized.project.id,
        first.repository.repository_source.identity(),
    )?;
    let before_basis = fixture.operations.canonical_basis(initialized.project.id)?;
    let historical_repository_source = before_basis
        .sources
        .iter()
        .find(|source| source.source.id == first.repository.repository_source.identity())
        .cloned()
        .ok_or("initial repository Source missing from canonical history")?;

    fs::write(
        fixture.repository.join("src/repair-current.py"),
        "REPAIRED_CURRENT = True\n",
    )?;
    fs::write(&stored, b"{ corrupt derived bytes")?;
    let degraded = fixture.operations.health(Some(initialized.project.id));
    assert_eq!(degraded.state, HealthState::Degraded);
    assert!(degraded.issues.iter().any(|issue| {
        issue.kind == HealthIssueKind::Corrupt
            && issue.scope == format!("derived_analysis:{}", initialized.project.id)
    }));

    let brief = fixture.operations.recall(initialized.project.id)?;
    assert!(!brief.decisions.is_empty());
    assert!(brief.latest_meaningful_checkpoint.is_some());
    assert!(brief.snapshots.is_empty());
    assert!(brief
        .omissions
        .iter()
        .any(|issue| issue.kind == "derived_analysis"));
    assert!(brief
        .known_limits
        .iter()
        .any(|reason| reason.contains("volicord doctor repair")));
    let projection = fixture
        .operations
        .project_projection(initialized.project.id)?;
    assert_eq!(
        projection.health,
        volicord_projections::ProjectionHealth::Degraded
    );
    assert!(!projection.canonical_inspection.is_empty());
    assert!(projection.repository_map.entities.is_empty());
    assert_eq!(
        before_basis,
        fixture.operations.canonical_basis(initialized.project.id)?
    );
    assert_eq!(fs::read(&stored)?, b"{ corrupt derived bytes");

    let repaired =
        fixture
            .operations
            .repair(initialized.project.id, "derived-analysis", Vec::new())?;
    assert_eq!(repaired.kind, RepairKind::DerivedAnalysisRepair);
    assert_eq!(repaired.discarded_entries, 1);
    assert!(repaired.diagnosis.contains("corrupt"));
    assert!(matches!(
        repaired.operation.state,
        OperationState::Succeeded | OperationState::Partial
    ));
    let repaired_value = repaired
        .operation
        .value
        .ok_or("repaired analysis missing")?;
    assert_ne!(
        repaired_value.repository.identity,
        first.repository.identity
    );
    assert_ne!(
        repaired_value.repository.repository_source,
        first.repository.repository_source
    );
    assert_eq!(
        repaired_value.repository.repository_source,
        repaired_value.analysis.repository_source
    );
    assert!(repaired_value
        .analysis
        .inventory
        .entries
        .iter()
        .any(|entry| entry.area.path == "src/repair-current.py"));
    assert!(!fixture
        .operations
        .recall(initialized.project.id)?
        .snapshots
        .is_empty());
    assert_eq!(
        fixture
            .operations
            .health(Some(initialized.project.id))
            .state,
        HealthState::Healthy
    );

    let after_basis = fixture.operations.canonical_basis(initialized.project.id)?;
    assert_user_owned_meaning_preserved(&before_basis, &after_basis);
    assert_eq!(
        after_basis
            .sources
            .iter()
            .find(|source| source.source.id == first.repository.repository_source.identity())
            .ok_or("historical repository Source disappeared during repair")?,
        &historical_repository_source
    );
    assert!(after_basis.sources.iter().any(|source| {
        source.source.id == repaired_value.repository.repository_source.identity()
            && matches!(
                source.source.payload,
                SourcePayload::RepositorySnapshot { .. }
            )
    }));
    let corrected = after_basis
        .context_items
        .iter()
        .find(|item| item.statement == "keep derived state local")
        .ok_or("corrected Context Item was not preserved")?;
    assert_eq!(corrected.revision, 2);
    Ok(())
}

#[test]
fn doctor_replaces_damaged_content_addressed_blob_and_preserves_restored_history(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let project = fixture
        .operations
        .initialize_project("Blob repair", Some(&fixture.repository))?
        .project
        .id;
    let first = fixture
        .operations
        .analyze(project, vec![])?
        .value
        .ok_or("analysis")?;
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(&first.stored_at)?)?;
    let parent = first.stored_at.parent().ok_or("Analysis directory")?;
    let shape = parent.join("blobs").join(format!(
        "{}.shape",
        manifest["shape_blobs"][0].as_str().ok_or("shape id")?
    ));
    let original = fs::read(&shape)?;
    fs::write(&shape, b"damaged shape fixture")?;
    assert!(fixture.operations.analyze(project, vec![]).is_err());
    assert!(fixture
        .operations
        .repository_explanation_evidence(project, first.analysis.identity)
        .is_err());
    let result = fixture
        .operations
        .repair(project, "derived-analysis", Vec::new())?;
    assert_eq!(result.discarded_entries, 0);
    let repaired = result.operation.value.ok_or("repaired analysis")?;
    assert!(repaired.stored_at.is_file());
    assert_eq!(fs::read(&shape)?, original);
    assert!(first.stored_at.is_file());
    fixture
        .operations
        .repository_explanation_evidence(project, first.analysis.identity)?;
    fixture
        .operations
        .repository_explanation_evidence(project, repaired.analysis.identity)?;
    let mut saved = fs::read_dir(parent.join("quarantine"))?;
    assert_eq!(
        fs::read(saved.next().ok_or("quarantined blob")??.path())?,
        b"damaged shape fixture"
    );
    assert!(saved.next().is_none());
    Ok(())
}

#[test]
fn analysis_publication_survives_cleanup_error_and_prunes_only_exact_cache_members(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let operations = &fixture.operations;
    let project = operations
        .initialize_project("Storage maintenance", Some(&fixture.repository))?
        .project
        .id;
    let first = operations
        .analyze(project, vec![])?
        .value
        .ok_or("analysis")?;
    let parent = first.stored_at.parent().ok_or("Analysis directory")?;
    let unrecognized = parent.join("blobs/unrecognized-directory");
    fs::create_dir(&unrecognized)?;
    let stale_cache = parent.join("cache").join(format!(
        "{}-{}.snapshot",
        first.analysis.identity,
        "1".repeat(64)
    ));
    fs::write(&stale_cache, b"unbound cache")?;
    let clean = operations
        .analyze(project, vec![])?
        .value
        .ok_or("new analysis")?;
    assert_ne!(first.analysis.identity, clean.analysis.identity);
    assert!(clean.storage_maintenance_diagnostic.is_none());
    assert!(unrecognized.is_dir());
    assert!(!stale_cache.exists());
    assert_eq!(fs::read_dir(parent.join("cache"))?.count(), 2);

    let obstructed = parent
        .join("blobs")
        .join(format!("{}.shape", "2".repeat(64)));
    fs::create_dir(&obstructed)?;
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_volicord"))
        .arg("--runtime")
        .arg(operations.layout().root())
        .args(["--project", &project.to_string(), "--json", "analyze"])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let published: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let diagnostic = published["storage_maintenance_diagnostic"]
        .as_str()
        .ok_or("maintenance diagnostic")?;
    assert!(diagnostic.contains("incomplete storage maintenance"));
    assert_eq!(fs::read_dir(parent.join("cache"))?.count(), 2);
    assert!(obstructed.is_dir());
    let id = volicord_operations::AnalysisSnapshotId::from_hex(
        published["analysis_snapshot"]
            .as_str()
            .ok_or("published identity")?,
    )?;
    operations.repository_explanation_evidence(project, id)?;
    Ok(())
}

#[test]
fn analysis_maintenance_excludes_files_outside_the_manifest_inventory(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let operations = &fixture.operations;
    let project = operations
        .initialize_project("Managed manifests", Some(&fixture.repository))?
        .project
        .id;
    let first = operations
        .analyze(project, vec![])?
        .value
        .ok_or("initial analysis")?;
    let directory = first.stored_at.parent().ok_or("analysis directory")?;
    let footprint = operations.analysis_storage_footprint(project)?;
    let notes = directory.join("user-notes.json");
    let alias = directory.join(format!(
        "{}.json",
        first.analysis.identity.to_string().to_uppercase()
    ));
    fs::write(&notes, b"user notes")?;
    let original = fs::read(&first.stored_at)?;
    fs::write(&alias, &original)?;
    fs::create_dir_all(directory.join("quarantine"))?;
    for subdirectory in ["blobs", "cache", "quarantine"] {
        fs::write(
            directory.join(subdirectory).join("user-notes.json"),
            b"local notes",
        )?;
    }
    assert_eq!(operations.analysis_storage_footprint(project)?, footprint);
    assert_eq!(operations.health(Some(project)).state, HealthState::Healthy);
    assert!(!operations.recall(project)?.snapshots.is_empty());
    let ordinary = operations
        .analyze(project, vec![])?
        .value
        .ok_or("ordinary analysis")?;
    assert!(ordinary.storage_maintenance_diagnostic.is_none());
    assert_eq!(
        operations
            .repair(project, "derived-analysis", vec![])?
            .discarded_entries,
        0
    );
    assert_eq!(operations.reindex(project, vec![])?.discarded_entries, 0);
    assert_eq!(fs::read(&notes)?, b"user notes");
    assert_eq!(fs::read(&alias)?, original);
    assert_eq!(fs::read(&first.stored_at)?, original);
    assert_eq!(operations.health(Some(project)).state, HealthState::Healthy);
    Ok(())
}

#[test]
fn analysis_maintenance_reports_successful_detachments_alongside_cleanup_failures(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let operations = &fixture.operations;
    let project = operations
        .initialize_project("Partial maintenance", Some(&fixture.repository))?
        .project
        .id;
    let first = operations
        .analyze(project, vec![])?
        .value
        .ok_or("initial analysis")?;
    let directory = first.stored_at.parent().ok_or("analysis directory")?;
    let obstructed = directory.join(format!("{}.json", "0".repeat(64)));
    let corrupt = directory.join(format!("{}.json", "f".repeat(64)));
    fs::create_dir(&obstructed)?;
    fs::copy(&first.stored_at, &corrupt)?;
    let repair = operations.repair(project, "derived-analysis", vec![])?;
    assert_eq!(repair.discarded_entries, 1);
    let analysis = repair.operation.value.ok_or("published analysis")?;
    assert!(analysis
        .storage_maintenance_diagnostic
        .as_deref()
        .is_some_and(|detail| detail.contains("not a regular file")));
    assert!(analysis.stored_at.is_file());
    assert!(obstructed.is_dir());
    assert!(!corrupt.exists());
    assert!(first.stored_at.is_file());
    Ok(())
}

#[test]
fn repair_preserves_an_analysis_when_only_read_access_is_lost(
) -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::PermissionsExt;
    let fixture = fixture()?;
    let operations = &fixture.operations;
    let project = operations
        .initialize_project("Unavailable analysis", Some(&fixture.repository))?
        .project
        .id;
    let view = operations
        .analyze(project, vec![])?
        .value
        .ok_or("analysis")?;
    let original = fs::read(&view.stored_at)?;
    assert_eq!(operations.health(Some(project)).state, HealthState::Healthy);
    let permissions = fs::metadata(&view.stored_at)?.permissions();
    fs::set_permissions(&view.stored_at, fs::Permissions::from_mode(0o000))?;
    let unreadable = fs::File::open(&view.stored_at).is_err();
    if unreadable {
        assert!(operations
            .health(Some(project))
            .issues
            .iter()
            .any(|issue| issue.kind == HealthIssueKind::Unavailable));
    }
    let result = operations.repair(project, "derived-analysis", vec![]);
    fs::set_permissions(&view.stored_at, permissions)?;
    let report = result?;
    assert_eq!(report.discarded_entries, 0);
    if unreadable {
        assert!(report.diagnosis.contains("storage is unavailable"));
    }
    assert_eq!(fs::read(&view.stored_at)?, original);
    assert_eq!(operations.health(Some(project)).state, HealthState::Healthy);
    Ok(())
}

#[test]
fn repair_detaches_a_manifest_with_a_confirmed_missing_historical_blob(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let operations = &fixture.operations;
    let project = operations
        .initialize_project("Missing historical analysis", Some(&fixture.repository))?
        .project
        .id;
    let older = operations
        .analyze(project, vec![])?
        .value
        .ok_or("older analysis")?
        .stored_at;
    fs::write(
        fixture.repository.join("src/main.py"),
        "def answer():\n    return 7\n",
    )?;
    let latest = operations
        .analyze(project, vec![])?
        .value
        .ok_or("latest analysis")?
        .stored_at;
    let old_manifest: serde_json::Value = serde_json::from_slice(&fs::read(&older)?)?;
    let latest_manifest: serde_json::Value = serde_json::from_slice(&fs::read(&latest)?)?;
    let missing = old_manifest["metadata_blob"]
        .as_str()
        .ok_or("metadata blob")?;
    assert_ne!(Some(missing), latest_manifest["metadata_blob"].as_str());
    fs::remove_file(
        older
            .parent()
            .ok_or("analysis directory")?
            .join("blobs")
            .join(format!("{missing}.metadata")),
    )?;
    assert!(operations.health(Some(project)).issues.iter().any(|issue| {
        issue.kind == HealthIssueKind::Corrupt && issue.detail.contains("Analysis blob is missing")
    }));
    let repair = operations.repair(project, "derived-analysis", vec![])?;
    assert_eq!(repair.discarded_entries, 1);
    assert!(!older.exists());
    assert!(latest.is_file());
    assert_eq!(operations.health(Some(project)).state, HealthState::Healthy);
    Ok(())
}

#[test]
fn cached_analysis_validation_observes_same_length_rewrites_with_restored_mtime(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let operations = &fixture.operations;
    let project = operations
        .initialize_project("Analysis stamp", Some(&fixture.repository))?
        .project
        .id;
    let analysis = operations
        .analyze(project, vec![])?
        .value
        .ok_or("analysis")?;
    assert_eq!(operations.health(Some(project)).state, HealthState::Healthy);
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(&analysis.stored_at)?)?;
    let shape = analysis
        .stored_at
        .parent()
        .ok_or("analysis directory")?
        .join("blobs")
        .join(format!(
            "{}.shape",
            manifest["shape_blobs"][0].as_str().ok_or("shape")?
        ));
    let stamp = fs::metadata(&shape)?.modified()?;
    let mut bytes = fs::read(&shape)?;
    bytes[0] ^= 1;
    fs::write(&shape, &bytes)?;
    fs::File::open(&shape)?.set_modified(stamp)?;
    let health = operations.health(Some(project));
    assert_eq!(health.state, HealthState::Degraded);
    assert!(health
        .issues
        .iter()
        .any(|issue| issue.kind == HealthIssueKind::Corrupt));
    Ok(())
}

#[test]
fn analysis_storage_footprint_and_health_share_project_binding(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let operations = &fixture.operations;
    let foreign_repo = fixture._temporary.path().join("foreign");
    fs::create_dir(&foreign_repo)?;
    fs::write(foreign_repo.join("fixture.py"), "FOREIGN = True\n")?;
    let first = operations
        .initialize_project("First", Some(&fixture.repository))?
        .project
        .id;
    let second = operations
        .initialize_project("Second", Some(&foreign_repo))?
        .project
        .id;
    let original = operations
        .analyze(first, vec![])?
        .value
        .ok_or("first analysis")?
        .stored_at;
    let foreign = operations
        .analyze(second, vec![])?
        .value
        .ok_or("second analysis")?
        .stored_at;
    let foreign_directory = foreign.parent().ok_or("foreign analysis directory")?;
    fs::copy(
        &original,
        foreign_directory.join(original.file_name().ok_or("analysis name")?),
    )?;
    assert_eq!(operations.health(Some(second)).state, HealthState::Degraded);
    assert!(operations
        .analysis_storage_footprint(second)
        .unwrap_err()
        .to_string()
        .contains("incompatible Project binding"));
    assert_eq!(
        operations.analysis_storage_footprint(first)?.snapshot_count,
        1
    );
    Ok(())
}

#[test]
fn forced_reindex_keeps_readable_history_and_observes_current_repository(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let initialized = fixture
        .operations
        .initialize_project("Reindex fixture", Some(&fixture.repository))?;
    let first = fixture
        .operations
        .analyze(initialized.project.id, Vec::new())?;
    let first = first.value.ok_or("first analysis missing")?;
    add_user_owned_meaning(
        &fixture.operations,
        initialized.project.id,
        first.repository.repository_source.identity(),
    )?;
    let before_basis = fixture.operations.canonical_basis(initialized.project.id)?;
    let historical_repository_source = before_basis
        .sources
        .iter()
        .find(|source| source.source.id == first.repository.repository_source.identity())
        .cloned()
        .ok_or("initial repository Source missing from canonical history")?;
    let before_bundle = export_bytes(
        &fixture.operations,
        initialized.project.id,
        &fixture._temporary.path().join("reindex-before.json"),
    )?;
    fs::write(
        fixture.repository.join("src/current.py"),
        "CURRENT = True\n",
    )?;

    let rebuilt = fixture
        .operations
        .reindex(initialized.project.id, Vec::new())?;
    assert_eq!(rebuilt.kind, RepairKind::DerivedRebuild);
    assert_eq!(rebuilt.discarded_entries, 0);
    let value = rebuilt.operation.value.ok_or("rebuilt analysis missing")?;
    assert_ne!(value.repository.identity, first.repository.identity);
    assert_ne!(
        value.repository.repository_source,
        first.repository.repository_source
    );
    assert_eq!(
        value.repository.repository_source,
        value.analysis.repository_source
    );
    assert!(first.stored_at.exists());
    assert!(value.stored_at.exists());
    assert!(value
        .analysis
        .inventory
        .entries
        .iter()
        .any(|entry| entry.area.path == "src/current.py"));
    assert_eq!(
        fs::read_dir(
            fixture
                .operations
                .layout()
                .analysis_project_dir(initialized.project.id)
        )?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().and_then(|value| value.to_str()) == Some("json"))
        .count(),
        2
    );
    let after_bundle = export_bytes(
        &fixture.operations,
        initialized.project.id,
        &fixture._temporary.path().join("reindex-after.json"),
    )?;
    assert_ne!(before_bundle, after_bundle);
    let canonical = fixture.operations.canonical_basis(initialized.project.id)?;
    assert_user_owned_meaning_preserved(&before_basis, &canonical);
    assert_eq!(
        canonical
            .sources
            .iter()
            .find(|source| source.source.id == first.repository.repository_source.identity())
            .ok_or("historical repository Source disappeared during reindex")?,
        &historical_repository_source
    );
    let current_source = canonical
        .sources
        .iter()
        .find(|source| source.source.id == value.repository.repository_source.identity())
        .ok_or("fresh repository Source missing from canonical basis")?;
    assert!(matches!(
        current_source.source.payload,
        SourcePayload::RepositorySnapshot { .. }
    ));
    assert_eq!(current_source.source.actor.kind, PrincipalKind::Repository);
    Ok(())
}

#[test]
fn project_owned_analysis_recovery_does_not_touch_another_project(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let other_repository = fixture._temporary.path().join("other-repository");
    fs::create_dir_all(&other_repository)?;
    fs::write(other_repository.join("main.go"), "package main\n")?;
    let first = fixture
        .operations
        .initialize_project("First", Some(&fixture.repository))?;
    let second = fixture
        .operations
        .initialize_project("Second", Some(&other_repository))?;
    let first_analysis = fixture
        .operations
        .analyze(first.project.id, Vec::new())?
        .value
        .ok_or("first analysis missing")?;
    let second_analysis = fixture
        .operations
        .analyze(second.project.id, Vec::new())?
        .value
        .ok_or("second analysis missing")?;
    let second_path = second_analysis.stored_at.clone();
    let second_bytes = fs::read(&second_path)?;
    let second_canonical = fixture.operations.canonical_basis(second.project.id)?;

    fs::write(&first_analysis.stored_at, b"not-json")?;
    assert_eq!(
        fixture.operations.health(Some(second.project.id)).state,
        HealthState::Healthy
    );
    assert!(!fixture
        .operations
        .recall(second.project.id)?
        .snapshots
        .is_empty());
    fixture
        .operations
        .repair(first.project.id, "derived-analysis", Vec::new())?;

    assert_eq!(fs::read(&second_path)?, second_bytes);
    assert_eq!(
        fixture.operations.canonical_basis(second.project.id)?,
        second_canonical
    );
    assert_eq!(
        fixture.operations.health(Some(second.project.id)).state,
        HealthState::Healthy
    );
    assert!(!fixture
        .operations
        .recall(second.project.id)?
        .snapshots
        .is_empty());
    Ok(())
}

#[test]
fn failed_repository_source_recording_does_not_publish_rebuilt_analysis(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let initialized = fixture
        .operations
        .initialize_project("Observation failure", Some(&fixture.repository))?;
    let first = fixture
        .operations
        .analyze(initialized.project.id, Vec::new())?
        .value
        .ok_or("initial analysis missing")?;
    let before_bytes = fs::read(&first.stored_at)?;
    let connection = Connection::open(fixture.operations.layout().canonical_store())?;
    connection.execute_batch(
        "CREATE TRIGGER reject_repository_observation BEFORE INSERT ON sources
         BEGIN SELECT RAISE(ABORT, 'repository observation fault'); END;",
    )?;
    drop(connection);
    fs::write(
        fixture.repository.join("src/unpublished.py"),
        "UNPUBLISHED = True\n",
    )?;

    let error = fixture
        .operations
        .reindex(initialized.project.id, Vec::new())
        .expect_err("reindex must fail before derived publication");
    assert!(error
        .message()
        .contains("cannot record repository observation Source"));
    assert_eq!(fs::read(&first.stored_at)?, before_bytes);
    assert_eq!(
        fs::read_dir(
            fixture
                .operations
                .layout()
                .analysis_project_dir(initialized.project.id)
        )?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().and_then(|value| value.to_str()) == Some("json"))
        .count(),
        1
    );
    let canonical = fixture.operations.canonical_basis(initialized.project.id)?;
    assert_eq!(
        canonical
            .sources
            .iter()
            .filter(|source| matches!(
                source.source.payload,
                SourcePayload::RepositorySnapshot { .. }
            ))
            .count(),
        1
    );
    Ok(())
}

#[test]
fn unsupported_analysis_bodies_participate_only_in_verified_snapshot_ordering(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let operations = &fixture.operations;
    let project = operations
        .initialize_project("Analysis ordering envelope", Some(&fixture.repository))?
        .project
        .id;
    let old = operations
        .analyze(project, vec![])?
        .value
        .ok_or("older analysis")?;
    let old_bytes = fs::read(&old.stored_at)?;
    let mut older: serde_json::Value = serde_json::from_slice(&old_bytes)?;
    let version = older["format_version"].as_u64().ok_or("manifest version")?;
    older["format_version"] = serde_json::json!(version.checked_sub(1).ok_or("older version")?);
    fs::write(&old.stored_at, serde_json::to_vec(&older)?)?;

    let directory = old.stored_at.parent().ok_or("Analysis directory")?;
    let unclassified_blob = directory
        .join("blobs")
        .join(format!("{}.shape", "a".repeat(64)));
    fs::write(
        &unclassified_blob,
        b"retain until durable reachability is known",
    )?;
    let intermediate = operations
        .analyze(project, vec![])?
        .value
        .ok_or("intermediate analysis")?;
    let latest = operations
        .analyze(project, vec![])?
        .value
        .ok_or("latest analysis")?;
    let caches = fs::read_dir(directory.join("cache"))?
        .map(|entry| entry.map(|entry| entry.file_name().into_string().unwrap_or_default()))
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(caches.len(), 2);
    for analysis in [&old.analysis, &latest.analysis] {
        assert!(caches
            .iter()
            .any(|name| name.starts_with(&analysis.identity.to_string())));
    }
    assert!(!caches
        .iter()
        .any(|name| name.starts_with(&intermediate.analysis.identity.to_string())));
    assert!(unclassified_blob.is_file());
    let recall = operations.recall(project)?;
    assert_eq!(recall.snapshots.len(), 1);
    assert_eq!(
        recall.snapshots[0].analysis_snapshot,
        latest.analysis.identity
    );
    assert!(operations
        .health(Some(project))
        .issues
        .iter()
        .any(|issue| issue.kind == HealthIssueKind::Unsupported));

    let latest_bytes = fs::read(&latest.stored_at)?;
    let mut newest: serde_json::Value = serde_json::from_slice(&latest_bytes)?;
    newest["format_version"] = serde_json::json!(version + 1);
    fs::write(&old.stored_at, &old_bytes)?;
    fs::write(&latest.stored_at, serde_json::to_vec(&newest)?)?;
    assert!(operations.recall(project)?.snapshots.is_empty());

    fs::write(&latest.stored_at, &latest_bytes)?;
    older
        .as_object_mut()
        .ok_or("manifest object")?
        .remove("generated_at_unix_micros");
    fs::write(&old.stored_at, serde_json::to_vec(&older)?)?;
    assert!(operations.recall(project)?.snapshots.is_empty());
    Ok(())
}

#[test]
fn analysis_publication_reports_both_blob_and_cache_maintenance_failures(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let operations = &fixture.operations;
    let project = operations
        .initialize_project("Independent storage maintenance", Some(&fixture.repository))?
        .project
        .id;
    let old = operations
        .analyze(project, vec![])?
        .value
        .ok_or("old Analysis")?;
    let directory = old.stored_at.parent().ok_or("Analysis directory")?;
    let cache_entry =
        directory
            .join("cache")
            .join(format!("{}-{}.snapshot", "b".repeat(64), "c".repeat(64)));
    fs::create_dir(&cache_entry)?;
    let mut manifest: serde_json::Value = serde_json::from_slice(&fs::read(&old.stored_at)?)?;
    manifest["format_version"] = serde_json::json!(999);
    fs::write(&old.stored_at, serde_json::to_vec(&manifest)?)?;

    let published = operations
        .analyze(project, vec![])?
        .value
        .ok_or("new Analysis")?;
    let warning = published
        .storage_maintenance_diagnostic
        .ok_or("maintenance diagnostic")?;
    assert!(warning.contains("cannot establish Analysis blob reachability"));
    assert!(warning.contains("cannot collect Analysis files") && warning.contains("/cache"));
    assert!(cache_entry.is_dir());
    assert_eq!(
        operations.recall(project)?.snapshots[0].analysis_snapshot,
        published.analysis.identity
    );
    Ok(())
}

#[test]
fn latest_snapshot_selection_is_bounded_and_health_still_audits_history(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let project = fixture
        .operations
        .initialize_project("Snapshot selection", Some(&fixture.repository))?
        .project
        .id;
    let first = fixture
        .operations
        .analyze(project, Vec::new())?
        .value
        .ok_or("first")?;
    let second = fixture
        .operations
        .analyze(project, Vec::new())?
        .value
        .ok_or("second")?;
    let canonical = fixture.operations.canonical_basis(project)?;
    assert_ne!(first.analysis.identity, second.analysis.identity);
    for _ in 0..2 {
        let recall = fixture.operations.recall(project)?;
        assert_eq!(recall.snapshots.len(), 1);
        assert_eq!(
            recall.snapshots[0].analysis_snapshot,
            second.analysis.identity
        );
    }
    let old_bytes = fs::read(&first.stored_at)?;
    let mut unsupported: serde_json::Value = serde_json::from_slice(&old_bytes)?;
    unsupported["storage_format"] = serde_json::json!("unsupported-historical-codec");
    fs::write(&first.stored_at, serde_json::to_vec(&unsupported)?)?;
    let recall = fixture.operations.recall(project)?;
    assert_eq!(recall.snapshots.len(), 1);
    assert_eq!(
        recall.snapshots[0].analysis_snapshot,
        second.analysis.identity
    );
    assert!(fixture
        .operations
        .health(Some(project))
        .issues
        .iter()
        .any(|issue| issue.kind == HealthIssueKind::Unsupported));
    fs::write(&first.stored_at, &old_bytes)?;
    let latest_bytes = fs::read(&second.stored_at)?;
    let mut unsupported: serde_json::Value = serde_json::from_slice(&latest_bytes)?;
    unsupported["storage_format"] = serde_json::json!("unsupported-selected-codec");
    fs::write(&second.stored_at, serde_json::to_vec(&unsupported)?)?;
    assert!(fixture.operations.recall(project)?.snapshots.is_empty());
    fs::write(&second.stored_at, latest_bytes)?;

    // An older graph is not decoded to select the latest graph. Explicit health
    // inspection must still discover corruption in that historical payload.
    let mut historical: serde_json::Value = serde_json::from_slice(&fs::read(&first.stored_at)?)?;
    historical["logical_json_bytes"] = serde_json::json!(0);
    fs::write(&first.stored_at, serde_json::to_vec(&historical)?)?;
    let recall = fixture.operations.recall(project)?;
    assert_eq!(recall.snapshots.len(), 1);
    assert_eq!(
        recall.snapshots[0].analysis_snapshot,
        second.analysis.identity
    );
    let health = fixture.operations.health(Some(project));
    assert_eq!(health.state, HealthState::Degraded);
    assert!(health
        .issues
        .iter()
        .any(|issue| issue.kind == HealthIssueKind::Corrupt));
    // Replacing a selected payload invalidates any cached header and never
    // silently falls back to the historical graph as if it were current.
    fs::write(&second.stored_at, b"{corrupt")?;
    assert!(fixture.operations.recall(project)?.snapshots.is_empty());
    assert_eq!(fixture.operations.canonical_basis(project)?, canonical);
    Ok(())
}

#[test]
fn snapshot_header_rejects_filename_and_project_substitution(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let project = fixture
        .operations
        .initialize_project("Snapshot binding", Some(&fixture.repository))?
        .project
        .id;
    let analysis = fixture
        .operations
        .analyze(project, Vec::new())?
        .value
        .ok_or("analysis")?;
    let substituted = analysis
        .stored_at
        .with_file_name(format!("{}.json", "0".repeat(64)));
    fs::rename(&analysis.stored_at, &substituted)?;
    assert!(fixture.operations.recall(project)?.snapshots.is_empty());
    assert_eq!(
        fixture.operations.health(Some(project)).state,
        HealthState::Degraded
    );
    fs::rename(&substituted, &analysis.stored_at)?;
    let mut payload = serde_json::to_value(&analysis.analysis)?;
    payload["project"]["identity"] = serde_json::json!("0".repeat(32));
    fs::write(&analysis.stored_at, serde_json::to_vec(&payload)?)?;
    assert!(fixture.operations.recall(project)?.snapshots.is_empty());
    Ok(())
}

#[test]
fn metadata_recall_equals_full_projection_without_decoding_graph_payloads(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let project = fixture
        .operations
        .initialize_project("Metadata Recall", Some(&fixture.repository))?
        .project
        .id;
    fixture.operations.record_current_host_user_context(
        project,
        "test".into(),
        "metadata".into(),
        "Preserve the goal".into(),
        ContextItemRole::Goal,
        "Preserve the goal".into(),
    )?;
    let analysis = fixture
        .operations
        .analyze(project, Vec::new())?
        .value
        .ok_or("analysis")?;
    let expected = fixture.operations.project_projection(project)?.resume;
    assert_eq!(fixture.operations.recall(project)?, expected);
    // Graph schema corruption is deliberately outside the metadata read: Recall
    // still reports its actual snapshot metadata, while graph consumers degrade.
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(&analysis.stored_at)?)?;
    let values = manifest["values_blob"].as_str().ok_or("values blob")?;
    let values_path = analysis
        .stored_at
        .parent()
        .ok_or("analysis parent")?
        .join("blobs")
        .join(format!("{values}.values"));
    fs::write(values_path, b"corrupt graph values")?;
    assert_eq!(fixture.operations.recall(project)?, expected);
    assert!(fixture
        .operations
        .project_projection(project)?
        .repository_map
        .entities
        .is_empty());
    assert_eq!(
        fixture.operations.health(Some(project)).state,
        HealthState::Degraded
    );
    Ok(())
}
