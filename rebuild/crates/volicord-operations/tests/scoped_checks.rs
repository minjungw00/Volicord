#[path = "support/scoped_check_fixture.rs"]
#[allow(dead_code)]
mod fixture;
use fixture::*;
use std::{error::Error, fs};
use volicord_context::*;

#[test]
fn captured_checkpoints_preserve_actual_assertions_targets_and_retest_across_restart_and_bundle(
) -> Result<(), Box<dyn Error>> {
    let f = fixture()?;
    let basis = f.ops.canonical_basis(f.project)?;
    assert_eq!(basis.checkpoint_history.len(), 2);
    let first = &basis.checkpoint_history[0];
    let second = &basis.checkpoint_history[1];
    assert_eq!(first.id, f.failed.checkpoint_id);
    assert_eq!(second.id, f.passed.checkpoint_id);
    assert_eq!(first.verification[0].state, VerificationState::Failed);
    assert_eq!(second.verification[0].state, VerificationState::Passed);
    let failed = first.verification[0]
        .scoped_run
        .as_ref()
        .ok_or("first run")?;
    let passed = second.verification[0].scoped_run.as_ref().ok_or("repeat")?;
    assert_eq!(failed.assertion_state, AssertionState::Failed);
    assert_eq!(passed.assertion_state, AssertionState::Passed);
    assert_ne!(failed.artifacts[0].sha256, passed.artifacts[0].sha256);
    assert_eq!(failed.artifacts[1], passed.artifacts[1]);
    assert_eq!(failed.invocation_fingerprint, passed.invocation_fingerprint);
    assert_ne!(failed.operation_id, passed.operation_id);
    assert!(failed.target_unchanged_during_run && passed.target_unchanged_during_run);
    assert!(failed.ended_at_unix_micros < passed.started_at_unix_micros);
    for subject in [
        volicord_projections::ExplanationSubject::Work(f.work),
        volicord_projections::ExplanationSubject::WorkSummary(f.work),
    ] {
        use volicord_projections::{
            explanation_basis, explanation_basis_at_publication, prepare_explanation,
            retain_explanation, ExplanationGenerator, ExplanationRealization,
        };
        let mut original = basis.clone();
        original.checkpoint_history.pop();
        original.latest_checkpoint = Some(first.clone());
        let plan = prepare_explanation(&original, subject, "en")?;
        let retained = retain_explanation(
            &plan,
            ExplanationRealization {
                format_kind: String::new(),
                format_version: 1,
                plan_fingerprint: plan.fingerprint.clone(),
                language: "en".into(),
                generator: ExplanationGenerator {
                    host: "test-host".into(),
                    session: "test-session".into(),
                    agent: None,
                    model: None,
                },
                paragraphs: Vec::new(),
                diagrams: Vec::new(),
            },
            first.recorded_at.as_unix_micros(),
        );
        let selected = explanation_basis_at_publication(&basis, &retained)?;
        assert_eq!(
            selected.evidence,
            explanation_basis(&original, subject, "en")?.evidence
        );
        assert_ne!(
            explanation_basis(&basis, subject, "en")?.evidence,
            selected.evidence
        );
        let mut changed = basis.clone();
        let later = changed
            .checkpoint_history
            .last_mut()
            .ok_or("later checkpoint")?;
        later.changed_paths.push("src/material-change".into());
        changed.latest_checkpoint = Some(later.clone());
        assert_ne!(
            explanation_basis_at_publication(&changed, &retained)?.evidence,
            selected.evidence
        );
    }
    for (receipt, code, stdout) in [
        (&f.failed, 1, "actual=3; expected=7\n"),
        (&f.passed, 0, "actual=7; expected=7\n"),
    ] {
        assert_eq!(receipt.process_outcome.exit_code, Some(code));
        assert_eq!(receipt.process_outcome.termination, "exited");
        let read = f
            .ops
            .read_explanation_source(f.project, f.work, receipt.source_id)?;
        assert_eq!(read["observation"]["detail"]["exit_code"], code);
        assert_eq!(read["observation"]["detail"]["stdout"]["body"], stdout);
        assert!(
            matches!(basis.sources.iter().find(|s|s.source.id==receipt.source_id).map(|s| &s.source.payload),Some(SourcePayload::CommandExecution{outcome,..}) if outcome.exit_code==Some(code))
        );
    }
    let restarted = volicord_operations::LocalOperations::new(f.ops.layout().clone());
    assert_eq!(basis, restarted.canonical_basis(f.project)?);
    let path = f.temp.path().join("bundle.json");
    f.ops.export_bundle(f.project, &path)?;
    let imported = volicord_operations::LocalOperations::new(
        volicord_operations::RuntimeLayout::new(f.temp.path().join("imported"))?,
    );
    imported.import_bundle(&path)?;
    assert_eq!(
        imported.canonical_basis(f.project)?.checkpoint_history,
        basis.checkpoint_history
    );
    let mut old: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
    old["format_version"] = serde_json::json!(BUNDLE_FORMAT_VERSION - 1);
    let bad = f.temp.path().join("old.json");
    fs::write(&bad, serde_json::to_vec(&old)?)?;
    assert!(imported.import_bundle(&bad).is_err());
    // Optional retained local evidence is never a claim of ordinary-user capture.
    if let Some(root) = std::env::var_os("VOLICORD_SCOPED_CHECK_CAPTURE") {
        let root = std::path::PathBuf::from(root);
        assert!(root.is_absolute());
        fs::create_dir(&root)?;
        fs::write(root.join("classification.txt"),"Task-owned controlled execution with actual Python assertions. Explicit local authorization; trusted SessionStart capture Blocked (absent). Ordinary-user capture, human review and acceptance not observed.\n")?;
        fs::write(
            root.join("original-checkpoints.txt"),
            format!("{:#?}", basis.checkpoint_history),
        )?;
        fs::write(
            root.join("verification-report.json"),
            serde_json::to_vec_pretty(&f.ops.read_work_verification(f.project, f.work)?)?,
        )?;
        for (name, receipt) in [("failed", &f.failed), ("passed", &f.passed)] {
            fs::write(
                root.join(format!("original-{name}-source.json")),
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

#[test]
fn repeated_reports_keep_one_execution_and_the_original_checkpoint_order(
) -> Result<(), Box<dyn Error>> {
    let f = fixture()?;
    let repeated = f
        .ops
        .record_work_check(f.project, recording(f.work, f.passed.source_id, true))?;
    let report = f.ops.read_work_verification(f.project, f.work)?;
    let source = f.passed.source_id.to_string();
    let mut executions = report
        .executions
        .iter()
        .filter(|run| run.source_id == source);
    let run = executions.next().ok_or("command execution")?;
    assert!(executions.next().is_none());
    assert_eq!(
        run.checkpoint_reports
            .iter()
            .map(|row| row.checkpoint_id.clone())
            .collect::<Vec<_>>(),
        [
            f.passed.checkpoint_id.to_string(),
            repeated.checkpoint_id.to_string()
        ]
    );
    let basis = f.ops.canonical_basis(f.project)?;
    let work = f
        .ops
        .project_projection_selected(
            f.project,
            volicord_projections::WorkSelector::ExactWork(f.work),
        )?
        .selected_work
        .ok_or("selected Work")?;
    assert_eq!(
        work.reading
            .evidence_source_status
            .iter()
            .map(|status| status.source_id)
            .collect::<Vec<_>>(),
        work.source_basis,
    );
    for status in &work.reading.evidence_source_status {
        let original = basis
            .sources
            .iter()
            .find(|source| source.source.id == status.source_id)
            .ok_or("canonical Source")?;
        assert_eq!(status.availability, Some(original.availability));
        assert_eq!(status.freshness, original.freshness);
        assert_eq!(status.recorded_at, Some(original.source.recorded_at));
    }
    Ok(())
}

#[test]
fn comparable_partial_retest_preserves_detail_and_catalogue_failure_warning(
) -> Result<(), Box<dyn Error>> {
    use volicord_projections::{ReportedCheckState, RetestComparison, WorkCatalogueQuery};
    let f = fixture()?;
    let repo = f.temp.path().join("repo");
    fs::write(
        repo.join("check.py"),
        r#"from main import value
import subprocess
actual = value()
print(f"actual={actual}; expected=7", flush=True)
if actual == 7:
    subprocess.Popen(["sleep", "5"])
else:
    raise SystemExit(1)
"#,
    )?;
    let mut definition = declaration();
    definition.key = "completion-boundary-regression".into();
    fs::write(repo.join("main.py"), "def value():\n    return 3\n")?;
    let run = f
        .ops
        .run_work_check(command(&f.ops, f.project, f.work)?, definition.clone())?;
    let failed = f
        .ops
        .record_work_check(f.project, recording(f.work, run.source_id, false))?;
    let prior = f.ops.read_work_verification(f.project, f.work)?;
    assert!(prior
        .warnings()
        .unresolved_failures()
        .any(|(_, row)| row.source_id.as_deref() == Some(&failed.source_id.to_string())));
    fs::write(repo.join("main.py"), "def value():\n    return 7\n")?;
    let run = f
        .ops
        .run_work_check(command(&f.ops, f.project, f.work)?, definition)?;
    let source = f
        .ops
        .read_explanation_source(f.project, f.work, run.source_id)?;
    assert_eq!(
        source["observation"]["detail"]["operation_state"],
        "indeterminate"
    );
    assert_eq!(source["observation"]["detail"]["exit_code"], 0);
    let mut report = recording(f.work, run.source_id, true);
    report.retest = Some(CheckRetestBasis {
        checkpoint_id: failed.checkpoint_id,
        checkpoint_revision: failed.checkpoint_revision,
        verification_index: 0,
        source_id: failed.source_id,
        target_relation: CheckTargetRelation::ChangedArtifacts,
        rationale: "Re-run the same assertion after correcting the return value".into(),
    });
    let receipt = f.ops.record_work_check(f.project, report)?;
    let basis = f.ops.canonical_basis(f.project)?;
    let fact = &basis
        .checkpoint_history
        .iter()
        .find(|row| row.id == receipt.checkpoint_id)
        .ok_or("recorded checkpoint")?
        .verification[0];
    assert_eq!(fact.state, VerificationState::Partial);
    assert_eq!(
        fact.scoped_run.as_ref().ok_or("scope")?.assertion_state,
        AssertionState::Passed
    );
    let detail = f.ops.read_work_verification(f.project, f.work)?;
    let check = detail
        .checks
        .iter()
        .find(|row| row.source_id.as_deref() == Some(&run.source_id.to_string()))
        .ok_or("partial reading")?;
    assert_eq!(check.reported_state, ReportedCheckState::Partial);
    assert!(matches!(
        check.retest_comparison,
        RetestComparison::Comparable {
            later_assertion: AssertionState::Passed,
            ..
        }
    ));
    let initial = detail
        .checks
        .iter()
        .find(|row| row.source_id.as_deref() == Some(&failed.source_id.to_string()))
        .ok_or("failed reading")?;
    assert!(!detail.warnings().historical(initial));
    assert_eq!(detail.warnings().unresolved_failures().count(), 1);
    let catalogue = f
        .ops
        .query_work_catalogue(f.project, &WorkCatalogueQuery::default(), "en")?;
    assert_eq!(
        catalogue
            .entries
            .iter()
            .find(|row| row.id == f.work)
            .ok_or("catalogue entry")?
            .unresolved_failed_reports,
        1
    );
    Ok(())
}

#[test]
fn scoped_assertion_readback_keeps_command_completion_distinct() -> Result<(), Box<dyn Error>> {
    use volicord_operations::{
        CommandVerificationDraft, GroundedCheckpointDraft, LocalOperations, RuntimeLayout,
    };
    let f = fixture()?;
    let mut request = command(&f.ops, f.project, f.work)?;
    request.program = "/bin/sh".into();
    request.arguments = vec![
        "-c".into(),
        "sleep 10 & printf 'actual=7; expected=7\\n'".into(),
    ];
    let invocation =
        serde_json::json!({"program":request.program,"args":request.arguments}).to_string();
    let baseline = request.analysis_snapshot_id;
    let execution = f.ops.run_work_check(request, declaration())?;
    let receipt = f
        .ops
        .record_work_check(f.project, recording(f.work, execution.source_id, true))?;
    assert_eq!(receipt.process_outcome.exit_code, Some(0));
    assert_eq!(
        receipt.process_outcome.process_tree_cleanup.as_deref(),
        Some("Confirmed")
    );
    assert_eq!(receipt.process_outcome.operation_state, "indeterminate");
    let before = f.ops.canonical_basis(f.project)?;
    let checkpoint = before
        .checkpoint_history
        .iter()
        .find(|row| row.id == receipt.checkpoint_id)
        .ok_or("check")?;
    let fact = &checkpoint.verification[0];
    assert_eq!(fact.state, VerificationState::Partial);
    assert_eq!(
        fact.scoped_run.as_ref().ok_or("assertion")?.assertion_state,
        AssertionState::Passed
    );
    let draft = GroundedCheckpointDraft {
        project_id: f.project,
        goal_context_id: f.work,
        baseline_analysis_snapshot_id: baseline,
        kind: CheckpointKind::Completion,
        work_state: WorkState::Completed,
        state_change: None,
        applied_decisions: vec![],
        decision_components: vec![],
        work_contexts: vec![],
        met_revisit_triggers: vec![],
        verification_basis: volicord_inquiry::CheckpointVerificationBasis::OrdinaryChange,
        verification: vec![CommandVerificationDraft {
            captured_source_id: Some(execution.source_id),
            state: VerificationState::Passed,
            command_label: Some("value assertion".into()),
            command_invocation: Some(invocation),
            exit_code: Some(0),
            termination: Some(CommandTermination::Exited),
            outcome: Some("Attempted promotion of the recorded assertion".into()),
        }],
        known_limits: vec![],
        non_goals: vec![],
        next_step: "Review execution".into(),
        handoff_to: None,
    };
    let error = f
        .ops
        .record_grounded_checkpoint(draft)
        .expect_err("partial execution cannot be promoted");
    assert!(error.message().contains("recorded as Passed"), "{error}");
    assert_eq!(f.ops.canonical_basis(f.project)?, before);
    let bundle = f.temp.path().join("partial-check.json");
    f.ops.export_bundle(f.project, &bundle)?;
    let imported = LocalOperations::new(RuntimeLayout::new(f.temp.path().join("imported"))?);
    imported.import_bundle(&bundle)?;
    assert_eq!(
        imported.canonical_basis(f.project)?.checkpoint_history,
        before.checkpoint_history
    );
    Ok(())
}

#[test]
fn terminal_checkpoint_cannot_replace_the_numeric_outcome_of_its_scoped_source(
) -> Result<(), Box<dyn Error>> {
    use volicord_operations::{CommandVerificationDraft, GroundedCheckpointDraft};
    let f = fixture()?;
    let baseline = command(&f.ops, f.project, f.work)?.analysis_snapshot_id;
    let before = f.ops.canonical_basis(f.project)?;
    let draft = GroundedCheckpointDraft {
        project_id: f.project,
        goal_context_id: f.work,
        baseline_analysis_snapshot_id: baseline,
        kind: CheckpointKind::Completion,
        work_state: WorkState::Completed,
        state_change: None,
        applied_decisions: vec![],
        decision_components: vec![],
        work_contexts: vec![],
        met_revisit_triggers: vec![],
        verification_basis: volicord_inquiry::CheckpointVerificationBasis::OrdinaryChange,
        verification: vec![CommandVerificationDraft {
            captured_source_id: Some(f.failed.source_id),
            state: VerificationState::Partial,
            command_label: Some("value assertion".into()),
            command_invocation: Some(r#"{"program":"python3","args":["-B","check.py"]}"#.into()),
            exit_code: None,
            termination: Some(CommandTermination::Indeterminate),
            outcome: Some("Cleanup could not be confirmed".into()),
        }],
        known_limits: vec![],
        non_goals: vec![],
        next_step: "Read the exact outcome for the failed assertion".into(),
        handoff_to: None,
    };
    let error = f
        .ops
        .record_grounded_checkpoint(draft.clone())
        .expect_err("keep numeric exit");
    assert!(error.message().contains("observed exit and termination"));
    assert_eq!(before, f.ops.canonical_basis(f.project)?);
    let mut exact = draft;
    exact.verification[0].state = VerificationState::Failed;
    exact.verification[0].exit_code = Some(1);
    exact.verification[0].termination = Some(CommandTermination::Exited);
    let error = f
        .ops
        .record_grounded_checkpoint(exact)
        .expect_err("fixture has no Work authority review");
    assert!(error.message().contains("work authority is not resolved"));
    Ok(())
}
#[test]
fn attachment_rejects_wrong_scope_missing_bytes_and_forged_assertion_without_changing_history(
) -> Result<(), Box<dyn Error>> {
    let f = fixture()?;
    let before = f.ops.canonical_basis(f.project)?;
    let mut wrong = recording(f.other, f.passed.source_id, true);
    assert!(f.ops.record_work_check(f.project, wrong.clone()).is_err());
    wrong.work_item_id = f.work;
    wrong.assertion_evidence.as_mut().ok_or("evidence")?.sha256 = "0".repeat(64);
    assert!(f.ops.record_work_check(f.project, wrong).is_err());
    assert!(f
        .ops
        .record_work_check(f.project, recording(f.work, f.failed.source_id, true))
        .is_err());
    let project = f.ops.initialize_project("Foreign", None)?.project.id;
    assert!(f
        .ops
        .record_work_check(project, recording(f.work, f.passed.source_id, true))
        .is_err());
    f.ops
        .delete_work_source_observation(f.project, f.work, f.passed.source_id)?;
    assert!(f
        .ops
        .record_work_check(f.project, recording(f.work, f.passed.source_id, true))
        .is_err());
    assert_eq!(before, f.ops.canonical_basis(f.project)?);
    Ok(())
}

#[test]
fn explicit_cli_capture_and_attachment_preserve_independent_receipts() -> Result<(), Box<dyn Error>>
{
    let f = fixture()?;
    let declaration_path = f.temp.path().join("declaration.json");
    fs::write(&declaration_path, serde_json::to_vec(&declaration())?)?;
    let command = command(&f.ops, f.project, f.work)?;
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_volicord"))
        .args([
            "--runtime",
            f.ops.layout().root().to_str().ok_or("runtime")?,
            "--project",
            &f.project.to_string(),
            "--json",
            "work",
            "source",
            "run",
            "--work",
            &f.work.to_string(),
            "--analysis",
            &command.analysis_snapshot_id.to_string(),
            "--retain-seconds",
            "3600",
            "--timeout-seconds",
            "5",
            "--label",
            "explicit value check",
            "--check-input",
            declaration_path.to_str().ok_or("input")?,
            "--",
            "python3",
            "-B",
            "check.py",
        ])
        .output()?;
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let receipt: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let source = serde_json::from_value(receipt["observation"]["source_id"].clone())?;
    let request = recording(f.work, source, true);
    let input = f.temp.path().join("recording.json");
    fs::write(&input, serde_json::to_vec(&request)?)?;
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_volicord"))
        .args([
            "--runtime",
            f.ops.layout().root().to_str().ok_or("runtime")?,
            "--project",
            &f.project.to_string(),
            "--json",
            "work",
            "check",
            "--input",
            input.to_str().ok_or("input")?,
        ])
        .output()?;
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let receipt: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let cp = f
        .ops
        .canonical_basis(f.project)?
        .latest_checkpoint
        .ok_or("checkpoint")?;
    assert_eq!(
        receipt["receipt"]["checkpoint_id"],
        serde_json::json!(cp.id.to_string())
    );
    assert_eq!(cp.verification[0].source_id, Some(source));
    Ok(())
}

#[test]
fn comparison_requires_explicit_identity_coverage_environment_and_measured_target_relation(
) -> Result<(), Box<dyn Error>> {
    use volicord_projections::{
        ComparisonLimit, EvidenceDetail, ReportedCheckState, RetestComparison,
    };
    let f = fixture()?;
    let original = f.ops.read_work_verification(f.project, f.work)?;
    assert_eq!(original.checks.len(), 2);
    assert_eq!(
        original.checks[0].reported_state,
        ReportedCheckState::Failed
    );
    assert_eq!(
        original.checks[0].retest_comparison,
        RetestComparison::Unresolved
    );
    assert!(matches!(
        original.checks[1].retest_comparison,
        RetestComparison::Comparable {
            target_relation: CheckTargetRelation::ChangedArtifacts,
            earlier_assertion: AssertionState::Failed,
            later_assertion: AssertionState::Passed,
            ..
        }
    ));
    let EvidenceDetail::Observed(first_run) = &original.checks[0].scoped_run else {
        return Err("missing scoped failure".into());
    };
    let (index, later, run) = original
        .latest_scoped_check_after(first_run.ended_at_unix_micros)
        .ok_or("missing post-publication check")?;
    assert_eq!(index, 1);
    assert_eq!(later, &original.checks[1]);
    assert!(original
        .latest_scoped_check_after(run.started_at_unix_micros)
        .is_none());
    let catalogue = f.ops.query_work_catalogue(
        f.project,
        &volicord_projections::WorkCatalogueQuery::default(),
        "en",
    )?;
    assert_eq!(
        catalogue
            .entries
            .iter()
            .find(|e| e.id == f.work)
            .ok_or("Work catalogue entry")?
            .unresolved_failed_reports,
        0,
        "the exact comparable passing retest resolves the same failure in list and detail"
    );
    assert!(f
        .ops
        .read_work_verification(f.project, f.other)?
        .checks
        .is_empty());
    let before = f.ops.canonical_basis(f.project)?;
    assert_eq!(before, f.ops.canonical_basis(f.project)?);
    for variant in [
        "unlinked",
        "identity",
        "purpose",
        "coverage",
        "environment",
        "unknown_environment",
        "relation",
        "unknown_assertion",
    ] {
        let mut declared = declaration();
        match variant {
            "identity" => declared.key = "other.check".into(),
            "purpose" => declared.purpose = "Other unrelated purpose".into(),
            "coverage" => declared.coverage = None,
            "environment" => declared.environment = Some("Other environment".into()),
            "unknown_environment" => declared.environment = None,
            _ => {}
        }
        let source = f
            .ops
            .run_work_check(command(&f.ops, f.project, f.work)?, declared)?
            .source_id;
        let mut request = recording(f.work, source, true);
        if variant != "unlinked" {
            request.retest = Some(CheckRetestBasis {
                checkpoint_id: f.failed.checkpoint_id,
                checkpoint_revision: 1,
                verification_index: 0,
                source_id: f.failed.source_id,
                target_relation: if variant == "relation" {
                    CheckTargetRelation::SameArtifacts
                } else {
                    CheckTargetRelation::ChangedArtifacts
                },
                rationale: "Explicit comparison request; not an assertion of equivalence".into(),
            });
        }
        if variant == "unknown_assertion" {
            request.assertion_state = AssertionState::NotObserved;
            request.assertion_evidence = None;
        }
        let receipt = f.ops.record_work_check(f.project, request)?;
        let report = f.ops.read_work_verification(f.project, f.work)?;
        let check = report
            .checks
            .iter()
            .find(|c| c.original.checkpoint_id == receipt.checkpoint_id.to_string())
            .ok_or("check")?;
        let expected = match variant {
            "unlinked" => RetestComparison::Unresolved,
            _ => RetestComparison::NotComparable {
                previous: original.checks[0].original.clone(),
                reason: match variant {
                    "identity" | "purpose" => ComparisonLimit::CheckIdentityOrPurposeChanged,
                    "coverage" => ComparisonLimit::CoverageMissingOrDifferent,
                    "environment" | "unknown_environment" => {
                        ComparisonLimit::EnvironmentMissingOrDifferent
                    }
                    "relation" => ComparisonLimit::TargetRelationContradicted,
                    _ => ComparisonLimit::AssertionNotObserved,
                },
            },
        };
        assert_eq!(check.retest_comparison, expected, "{variant}");
        if variant == "unknown_assertion" {
            assert_eq!(check.assertion_result, EvidenceDetail::NotObserved);
            assert_eq!(check.reported_state, ReportedCheckState::Partial);
        }
        assert_eq!(report.checks[0], original.checks[0]);
        assert_eq!(
            report
                .executions
                .iter()
                .find(|e| e.source_id == f.failed.source_id.to_string())
                .ok_or("failure")?
                .exit_code,
            Some(1)
        );
    }
    // Canonical scoped facts and comparison survive disposal; no output revival.
    let report = f.ops.read_work_verification(f.project, f.work)?;
    f.ops
        .delete_work_source_observation(f.project, f.work, f.failed.source_id)?;
    f.ops
        .delete_work_source_observation(f.project, f.work, f.passed.source_id)?;
    let disposed = f.ops.read_work_verification(f.project, f.work)?;
    assert_eq!(report.checks, disposed.checks);
    assert!(matches!(
        disposed.checks[1].scoped_run,
        EvidenceDetail::Observed(_)
    ));
    assert_eq!(
        disposed.executions[0].observation,
        EvidenceDetail::Unavailable
    );
    assert_eq!(
        disposed.executions[1].observation,
        EvidenceDetail::Unavailable
    );
    Ok(())
}
