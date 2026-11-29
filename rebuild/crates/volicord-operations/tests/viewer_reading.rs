//! Independent synthetic counterexamples through the actual Local Operations API.
#[path = "support/reading_fixture.rs"]
mod reading_fixture;
use reading_fixture::{fixture, SCENARIO};
use serde_json::Value;
use std::{collections::BTreeSet, fs};
use volicord_context::*;
use volicord_operations::{run_cli, CliExit};
use volicord_projections::*;
use volicord_repository_intelligence::{
    AnalysisProvenance, AnalyzerIdentity, CodeEntityKind, ProvenanceClass, RelationTarget,
    SemanticAnalysisResult, SemanticProvenance, SemanticRelation, SemanticRelationKind,
};

const EXPECTED: &str = include_str!(
    "../../../validation/end-to-end/multi-repository/fixtures/viewer-reading/expected.json"
);

#[test]
fn independent_question_answers_follow_every_history_prefix(
) -> Result<(), Box<dyn std::error::Error>> {
    for prefix in 0..=3 {
        let mut input: Value = serde_json::from_str(SCENARIO)?;
        input["prior_checkpoint_count"] = serde_json::json!(0);
        input["later_checkpoint_count"] = serde_json::json!(0);
        input["works"][0]["checkpoints"]
            .as_array_mut()
            .ok_or("history")?
            .truncate(prefix);
        let f = reading_fixture::fixture_scenario(input)?;
        let p = f
            .operations
            .project_projection_selected(f.project, WorkSelector::ExactWork(f.goals["older"]))?;
        let answers = &p.selected_work.as_ref().ok_or("Work")?.reading.answers;
        let result = answers.result.as_ref().map(|r| &r.basis.record);
        let expected = match prefix {
            0 => None,
            1 | 2 => Some(ReadingRecord::Checkpoint(f.checkpoints["change"])),
            _ => Some(ReadingRecord::Checkpoint(f.checkpoints["later_change"])),
        };
        assert_eq!(result, expected.as_ref());
        assert_eq!(
            answers.latest_state.as_ref().map(|s| s.work_state),
            match prefix {
                0 => None,
                2 => Some(WorkState::Paused),
                _ => Some(WorkState::Completed),
            }
        );
        assert_eq!(
            answers
                .verification
                .as_ref()
                .map(|s| s.verification[0].state),
            match prefix {
                0 => None,
                1 => Some(VerificationState::Passed),
                2 => Some(VerificationState::Failed),
                _ => Some(VerificationState::NotRun),
            }
        );
        if prefix == 2 {
            assert_ne!(
                answers.result.as_ref().ok_or("result")?.basis.record,
                ReadingRecord::Checkpoint(
                    answers.latest_state.as_ref().ok_or("state")?.checkpoint_id
                )
            );
        }
    }
    // Empty observation is absence, while NotRun is an explicit fact. A later
    // prose-only change is enough to make earlier verification historical.
    let mut input: Value = serde_json::from_str(SCENARIO)?;
    input["works"][0]["checkpoints"][2]["verification"] = Value::Null;
    input["works"][0]["checkpoints"][2]["paths"] = serde_json::json!([]);
    let f = reading_fixture::fixture_scenario(input)?;
    let p = f
        .operations
        .project_projection_selected(f.project, WorkSelector::ExactWork(f.goals["older"]))?;
    let verification = p
        .selected_work
        .as_ref()
        .ok_or("Work")?
        .reading
        .answers
        .verification
        .as_ref()
        .ok_or("verification")?;
    assert_eq!(
        verification.checkpoint_id,
        f.checkpoints["verification_only"]
    );
    assert_eq!(
        verification.later_changed_checkpoint_ids.as_slice(),
        [f.checkpoints["later_change"]]
    );
    let report = p
        .selected_work
        .as_ref()
        .ok_or("Work")?
        .reading
        .verification_report
        .checks
        .iter()
        .find(|report| report.original.checkpoint_id == verification.checkpoint_id.to_string())
        .ok_or("original verification report")?;
    assert!(std::ptr::eq(
        report.later_changed_checkpoint_ids.as_slice(),
        verification.later_changed_checkpoint_ids.as_slice(),
    ));
    assert_eq!(
        serde_json::to_value(report)?["later_changed_checkpoint_ids"],
        serde_json::json!([f.checkpoints["later_change"].to_string()])
    );
    // The canonical writer rejects blank change text; do not loosen this
    // invariant to manufacture a supposedly supported history prefix.
    let mut blank: Value = serde_json::from_str(SCENARIO)?;
    blank["works"][0]["checkpoints"][1]["state_change"] = serde_json::json!("  \n ");
    assert!(reading_fixture::fixture_scenario(blank).is_err());
    Ok(())
}

#[test]
fn exact_work_reads_complete_history_before_all_bounds_and_keeps_independent_states(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let expected: Value = serde_json::from_str(EXPECTED)?;
    let before = fixture.operations.canonical_basis(fixture.project)?;
    let default = fixture.operations.project_projection(fixture.project)?;
    assert!(!default
        .checkpoint_timeline
        .iter()
        .any(|entry| entry.checkpoint.id == fixture.checkpoints["change"]));
    let projection = fixture.operations.project_projection_selected(
        fixture.project,
        WorkSelector::ExactWork(fixture.goals["older"]),
    )?;
    let understanding = build_project_understanding(
        &projection,
        UnderstandingBound {
            max_items_per_section: 1,
        },
    );
    let work = understanding
        .selected_work
        .as_ref()
        .ok_or("selected Work missing")?;
    assert_eq!(work.work_item_id, fixture.goals["older"]);
    assert_eq!(
        work.checkpoint_ids,
        expected["exact_older"]["checkpoint_keys"]
            .as_array()
            .ok_or("expected keys")?
            .iter()
            .map(|key| fixture.checkpoints[key.as_str().expect("key")])
            .collect::<Vec<_>>()
    );
    assert_eq!(
        work.changed_paths,
        expected["exact_older"]["paths"]
            .as_array()
            .ok_or("expected paths")?
            .iter()
            .map(|p| p.as_str().expect("path").to_owned())
            .collect::<Vec<_>>()
    );
    assert!(!work.decision_ids.contains(&fixture.decisions["other_work"]));
    for key in expected["exact_older"]["decision_keys"]
        .as_array()
        .ok_or("expected Decisions")?
    {
        assert!(work
            .decision_ids
            .contains(&fixture.decisions[key.as_str().expect("key")]));
    }
    assert_eq!(work.state, UnderstandingWorkState::Completed);
    assert_eq!(
        work.reading.states[0].verification[0].state,
        VerificationState::Passed
    );
    assert_eq!(
        work.reading.states[1].verification[0].state,
        VerificationState::Failed
    );
    assert_eq!(
        work.reading.states[2].verification[0].state,
        VerificationState::NotRun
    );
    assert_eq!(
        work.reading.states[0].user_review.state,
        UserReviewState::Pending
    );
    assert_eq!(
        work.reading.states[1].user_review.state,
        UserReviewState::Reviewed
    );
    assert_eq!(
        work.reading.states[2].user_acceptance.state,
        UserAcceptanceState::Rejected
    );
    assert_eq!(
        work.reading.states[0]
            .later_changed_checkpoint_ids
            .as_slice(),
        [fixture.checkpoints["later_change"]]
    );
    assert_eq!(
        work.reading.states[1]
            .later_changed_checkpoint_ids
            .as_slice(),
        [fixture.checkpoints["later_change"]]
    );
    let first = &work.reading.changes[0];
    assert_eq!(first.representation, ReadingRepresentation::Excerpt);
    assert!(first.display_english.starts_with("Excerpt"));
    assert!(first.display_korean.starts_with("발췌"));
    assert!(first
        .display_english
        .contains("aabbccddeeff00112233445566778899"));
    assert!(first
        .original_text
        .as_ref()
        .ok_or("original")?
        .contains("원문 근거"));
    let original = first.original_text.as_ref().ok_or("original")?;
    let prefix = first
        .display_english
        .strip_prefix("Excerpt (original language): ")
        .ok_or("excerpt label")?;
    assert_eq!(first.omitted_utf8_bytes, original.len() - prefix.len());
    assert_eq!(
        first.omitted_characters,
        original.chars().count() - prefix.chars().count()
    );
    assert_eq!(
        first.basis.record,
        ReadingRecord::Checkpoint(fixture.checkpoints["change"])
    );
    assert_eq!(first.basis.field, "state_change");
    assert_eq!(
        work.reading.changes[1].representation,
        ReadingRepresentation::Unavailable
    );
    let explicit = understanding
        .selected_work_decisions
        .iter()
        .find(|d| d.decision.decision_id == fixture.decisions["explicit"])
        .ok_or("selected Decision")?;
    assert!(explicit.decision.user_rationale.is_none());
    assert_eq!(
        explicit.reading.user_rationale.availability,
        ReadingAvailability::Unavailable
    );
    assert_eq!(
        explicit.decision.chosen_alternative_key.as_deref(),
        Some("local")
    );
    assert_eq!(
        explicit.decision.recommended_alternative_key.as_deref(),
        Some("remote")
    );
    assert_ne!(
        explicit.reading.user_rationale.basis.source_basis,
        explicit.reading.recommendation_rationale.basis.source_basis
    );
    assert_eq!(explicit.decision.state, BriefDecisionState::ReviewRequired);
    assert!(understanding
        .selected_work_decisions
        .iter()
        .any(|d| d.decision.work_scope == DecisionWorkScope::ProjectWide));
    assert!(understanding
        .selected_work_decisions
        .iter()
        .any(|d| d.decision.work_scope == DecisionWorkScope::Unresolved));
    assert!(understanding
        .selected_work_decisions
        .iter()
        .any(|d| d.decision.state == BriefDecisionState::Superseded));
    assert!(understanding
        .unresolved_work_grouping
        .iter()
        .any(|g| g.identity == fixture.decisions["unresolved"].to_string()));
    assert!(understanding
        .architecture
        .components
        .iter()
        .all(|entity| !entity.locator.contains("unrelated")));
    assert!(projection.current_work_code.iter().any(|link| link
        .changed_path_basis
        .iter()
        .any(|basis| basis.checkpoint_id == fixture.checkpoints["change"]
            && basis.path == "python/worker.py")));
    assert!(projection.current_work_code.iter().all(|link| link
        .changed_path_basis
        .iter()
        .all(|basis| basis.checkpoint_id != fixture.checkpoints["verification_only"])));
    for locale in [FixedLocale::English, FixedLocale::Korean] {
        let documents = generate_documents(
            &projection,
            &DocumentRequest {
                requested_language: if locale == FixedLocale::English {
                    "en"
                } else {
                    "ko"
                }
                .into(),
                fixed_locale: locale,
                generated_at: TimestampMicros::from_unix_micros(1),
                generator: GeneratorIdentity {
                    generator: "fixture".into(),
                    agent: None,
                    model: None,
                },
                requested_destinations: Vec::new(),
            },
        )?;
        for document in [
            &documents.project_architecture_guide,
            &documents.decision_report,
            &documents.implementation_plan,
            &documents.handoff_resume,
        ] {
            let claim = document
                .body
                .sections
                .iter()
                .flat_map(|s| &s.claims)
                .find(|claim| claim.identity == format!("work-summary:{}", work.work_item_id))
                .ok_or("Work summary")?;
            assert_eq!(claim.class, ClaimClass::DeterministicDerived);
            assert_eq!(claim.analysis_basis, work.reading.analysis_snapshot_basis);
            assert!(!claim.analysis_basis.is_empty());
            assert!(claim.text.contains(if locale == FixedLocale::English {
                "rejected"
            } else {
                "거부됨"
            }));
            assert!(claim.text.contains(if locale == FixedLocale::English {
                "coverage of later changes is not established"
            } else {
                "이후 변경의 검증 범위는 확인되지 않았습니다"
            }));
            assert!(claim.text.contains(if locale == FixedLocale::English {
                "not run"
            } else {
                "실행하지 않음"
            }));
        }
    }
    assert_eq!(before, fixture.operations.canonical_basis(fixture.project)?);
    Ok(())
}

#[test]
fn selection_rejects_invalid_identity_and_goal_only_work_preserves_code_gap(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    assert_eq!(
        WorkSelector::exact("bad"),
        Err(WorkSelectionError::InvalidIdentity)
    );
    assert_eq!(
        WorkSelector::exact(&"한".repeat(32)),
        Err(WorkSelectionError::InvalidIdentity)
    );
    for id in [ContextItemId::from_bytes([0; 16]), fixture.purpose] {
        let error = fixture
            .operations
            .project_projection_selected(fixture.project, WorkSelector::ExactWork(id))
            .expect_err("not a Work");
        assert_eq!(
            error.work_selection_cause(),
            Some(&WorkSelectionError::WorkNotFound {
                project_id: fixture.project,
                work_item_id: id
            })
        );
    }
    let foreign = fixture
        .operations
        .initialize_project("Foreign Project", None)?
        .project
        .id;
    let error = fixture
        .operations
        .project_projection_selected(foreign, WorkSelector::ExactWork(fixture.goals["older"]))
        .expect_err("foreign Work");
    assert!(matches!(
        error.work_selection_cause(),
        Some(WorkSelectionError::WorkNotFound { .. })
    ));
    let projection = fixture.operations.project_projection_selected(
        fixture.project,
        WorkSelector::ExactWork(fixture.goals["goal_only"]),
    )?;
    assert!(projection.checkpoint_timeline.is_empty());
    assert!(projection.current_work_topology.entities.is_empty());
    assert!(projection.current_work_topology.relations.is_empty());
    let work = projection.selected_work.as_ref().ok_or("Goal-only Work")?;
    assert_eq!(work.state, UnderstandingWorkState::Open);
    assert!(work.reading.code_gap.is_some());
    assert_eq!(
        work.reading.next_step.availability,
        ReadingAvailability::Unavailable
    );
    assert!(work.decision_ids.is_empty());
    let latest = fixture.operations.project_projection(fixture.project)?;
    assert!(latest.selected_work.is_none());
    assert!(matches!(
        latest.selection.basis,
        WorkSelectionBasis::UnassociatedCheckpoint { .. }
    ));
    let understanding = build_project_understanding(&latest, UnderstandingBound::default());
    assert!(understanding
        .unresolved_work_grouping
        .iter()
        .any(|g| g.identity == fixture.checkpoints["unassociated"].to_string()));
    let older = fixture.operations.project_projection_selected(
        fixture.project,
        WorkSelector::ExactWork(fixture.goals["older"]),
    )?;
    let other = fixture.operations.project_projection_selected(
        fixture.project,
        WorkSelector::ExactWork(fixture.goals["same_title"]),
    )?;
    assert_eq!(
        older.selected_work.as_ref().ok_or("older")?.title,
        other.selected_work.as_ref().ok_or("other")?.title
    );
    assert_ne!(
        older.selected_work.as_ref().ok_or("older")?.work_item_id,
        other.selected_work.as_ref().ok_or("other")?.work_item_id
    );
    assert_eq!(
        other.selected_work.as_ref().ok_or("other")?.checkpoint_ids,
        [fixture.checkpoints["other"]]
    );
    let repository = fixture
        .operations
        .project_projection_selected(fixture.project, WorkSelector::Repository)?;
    assert!(repository.selected_work.is_none());
    assert_eq!(repository.selection.basis, WorkSelectionBasis::Repository);
    assert!(
        !build_project_understanding(&repository, UnderstandingBound::default())
            .architecture
            .components
            .is_empty()
    );
    Ok(())
}

#[test]
fn source_and_analysis_gaps_do_not_rewrite_selected_work_and_json_retains_basis(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let before = fixture.operations.canonical_basis(fixture.project)?;
    let select = || {
        fixture.operations.project_projection_selected(
            fixture.project,
            WorkSelector::ExactWork(fixture.goals["older"]),
        )
    };
    let initial = select()?;
    fs::write(
        fixture.repository.join("native/query.c"),
        "void changed(void) {}\n",
    )?;
    let stale = select()?;
    assert_eq!(
        initial
            .selected_work
            .as_ref()
            .ok_or("initial")?
            .reading
            .states,
        stale.selected_work.as_ref().ok_or("stale")?.reading.states
    );
    assert_eq!(
        stale
            .selected_work
            .as_ref()
            .ok_or("stale")?
            .reading
            .code_availability,
        ReadingAvailability::Degraded
    );
    assert!(stale
        .resume
        .snapshots
        .iter()
        .any(|s| s.freshness.state == volicord_repository_intelligence::FreshnessState::Stale));
    fs::remove_dir_all(&fixture.repository)?;
    let unavailable = select()?;
    let action = volicord_projections::work_answers(
        unavailable.selected_work.as_ref().ok_or("Work")?,
        "en",
        volicord_projections::FixedLocale::English,
    );
    assert_eq!(
        action
            .recorded_next_action()
            .ok_or("recorded action")?
            .recorded_text,
        "Verify the later change"
    );
    assert!(unavailable
        .resume
        .snapshots
        .iter()
        .any(|s| s.freshness.state == volicord_repository_intelligence::FreshnessState::Unknown));
    assert_eq!(before, fixture.operations.canonical_basis(fixture.project)?);
    let mut raw = fixture.operations.canonical_basis(fixture.project)?;
    raw.context_items
        .retain(|item| item.role != ContextItemRole::ProjectPurpose);
    let candidates = fixture.operations.candidate_basis(fixture.project)?;
    let projection = build_project_projection(ProjectProjectionInputs {
        requirements: volicord_projections::ProjectionReadRequirements::default(),
        metadata: &[],
        detail: volicord_projections::ProjectionDetail::default(),
        selection: WorkSelector::ExactWork(fixture.goals["older"]),
        canonical: &raw,
        analyses: &[],
        analysis_issues: &[],
        applicability: volicord_inquiry::ApplicabilityQuery {
            project_id: fixture.project,
            paths: Vec::new(),
            components: Vec::new(),
            work_contexts: Vec::new(),
            current_assumptions: Vec::new(),
            met_revisit_triggers: Vec::new(),
        },
        candidates: CandidateProjectionInput::Available(&candidates),
        candidate_content_access: CandidateContentAccess::PolicyWithheld,
        observed_at: raw.project.updated_at,
        bound: ProjectionBound {
            max_items_per_section: 1,
        },
    })?;
    assert!(projection.resume.project_purpose.is_empty());
    assert!(projection
        .selected_work
        .as_ref()
        .ok_or("canonical Work")?
        .reading
        .code_gap
        .as_ref()
        .is_some_and(|gap| *gap == WorkCodeGap::AnalysisUnavailable));
    assert_eq!(
        projection
            .selected_work_decisions
            .iter()
            .map(|d| d.decision.decision_id)
            .collect::<BTreeSet<_>>(),
        initial
            .selected_work_decisions
            .iter()
            .map(|d| d.decision.decision_id)
            .collect::<BTreeSet<_>>()
    );
    assert_eq!(
        projection
            .selected_work
            .as_ref()
            .ok_or("selected")?
            .checkpoint_ids
            .len(),
        3
    );
    assert_eq!(projection.checkpoint_timeline.len(), 1);
    assert!(projection
        .issues
        .iter()
        .any(|i| i.affected_scope == "checkpoint_timeline" && i.omitted_count == 2));
    let args = vec![
        "--runtime".into(),
        fixture
            .operations
            .layout()
            .root()
            .to_string_lossy()
            .into_owned(),
        "--json".into(),
        "--project".into(),
        fixture.project.to_string(),
        "status".into(),
    ];
    let mut output = Vec::new();
    let mut errors = Vec::new();
    let result = run_cli(args, &mut output, &mut errors);
    assert_eq!(
        result,
        CliExit::SUCCESS,
        "{}",
        String::from_utf8_lossy(&errors)
    );
    let json: Value = serde_json::from_slice(&output)?;
    let work = json["work_history"]
        .as_array()
        .ok_or("JSON Work list")?
        .iter()
        .find(|work| work["work_item_id"] == fixture.goals["older"].to_string())
        .ok_or("JSON older")?;
    assert_eq!(
        work["evidence"]["states"][0]["checkpoint_id"],
        fixture.checkpoints["change"].to_string()
    );
    assert_eq!(
        work["evidence"]["states"][2]["verification"][0]["state"],
        "not_run"
    );
    assert!(work["evidence"]["original_changes"][0]["original_text"]
        .as_str()
        .is_some_and(|text| text.contains("aabbccddeeff00112233445566778899")));
    Ok(())
}

#[test]
fn source_seeds_and_verification_only_latest_are_selected_before_timeline_truncation(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let mut canonical = fixture.operations.canonical_basis(fixture.project)?;
    let candidates = fixture.operations.candidate_basis(fixture.project)?;
    let mut checkpoints = canonical
        .checkpoint_history
        .iter()
        .filter(|cp| {
            cp.work_item_id == Some(fixture.goals["older"])
                && cp.id != fixture.checkpoints["later_change"]
        })
        .cloned()
        .collect::<Vec<_>>();
    checkpoints.sort_by_key(|cp| (cp.recorded_at, cp.id));
    canonical.latest_checkpoint = checkpoints.last().cloned();
    canonical.checkpoint_history = checkpoints;
    let repository_source = canonical
        .sources
        .iter()
        .find(|s| matches!(s.source.payload, SourcePayload::RepositorySnapshot { .. }))
        .ok_or("repository Source")?
        .source
        .id;
    let grounding =
        volicord_repository_intelligence::CanonicalGrounding::from_read_basis(&canonical)?;
    let (_, analysis) = volicord_repository_intelligence::analyze_repository(
        volicord_repository_intelligence::StructuralAnalysisRequest::new(
            volicord_repository_intelligence::InventoryRequest::new(
                &fixture.repository,
                &grounding,
                repository_source,
                1,
            )?,
        ),
    )?;
    let project = |canonical: &CanonicalReadBasis, selector| {
        build_project_projection(ProjectProjectionInputs {
            requirements: volicord_projections::ProjectionReadRequirements::default(),
            metadata: &[],
            detail: volicord_projections::ProjectionDetail::default(),
            selection: selector,
            canonical,
            analyses: &[&analysis],
            analysis_issues: &[],
            applicability: volicord_inquiry::ApplicabilityQuery {
                project_id: fixture.project,
                paths: Vec::new(),
                components: Vec::new(),
                work_contexts: Vec::new(),
                current_assumptions: Vec::new(),
                met_revisit_triggers: Vec::new(),
            },
            candidates: CandidateProjectionInput::Available(&candidates),
            candidate_content_access: CandidateContentAccess::PolicyWithheld,
            observed_at: canonical.project.updated_at,
            bound: ProjectionBound {
                max_items_per_section: 2,
            },
        })
    };
    let selected = project(&canonical, WorkSelector::ExactWork(fixture.goals["older"]))?;
    assert_eq!(
        selected
            .selected_work
            .as_ref()
            .ok_or("Work")?
            .reading
            .states
            .last()
            .ok_or("latest state")?
            .checkpoint_id,
        fixture.checkpoints["verification_only"]
    );
    assert!(selected.current_work_code.iter().any(|link| link
        .changed_path_basis
        .iter()
        .any(|p| p.checkpoint_id == fixture.checkpoints["change"])));
    assert!(selected.current_work_code.iter().all(|link| link
        .changed_path_basis
        .iter()
        .all(|p| p.checkpoint_id != fixture.checkpoints["verification_only"])));
    // Explicit Source locator is a seed even without Goal path scope or Checkpoints.
    canonical.checkpoint_history.clear();
    canonical.latest_checkpoint = None;
    let file_source = SourceId::from_bytes([0x77; 16]);
    let mut source = canonical.sources[0].clone();
    source.source.id = file_source;
    source.source.payload = SourcePayload::File {
        locator: "python/worker.py".into(),
        snapshot: "fixture-source".into(),
    };
    canonical.sources.push(source);
    let goal = canonical
        .context_items
        .iter_mut()
        .find(|g| g.id == fixture.goals["goal_only"])
        .ok_or("Goal")?;
    goal.source_basis.push(file_source);
    let source_selected = project(
        &canonical,
        WorkSelector::ExactWork(fixture.goals["goal_only"]),
    )?;
    assert!(!source_selected.current_work_topology.entities.is_empty());
    assert!(source_selected
        .current_work_code
        .iter()
        .any(|link| link.goal_context_basis == [fixture.goals["goal_only"]]));
    assert!(!build_project_understanding(
        &source_selected,
        UnderstandingBound {
            max_items_per_section: 2
        }
    )
    .architecture
    .components
    .is_empty());
    // No Checkpoint: latest Goal uses its own recorded time/identity, never title ordering.
    let latest = WorkSelector::LatestWork.resolve(&canonical)?;
    let expected = canonical
        .context_items
        .iter()
        .filter(|g| g.role == ContextItemRole::Goal)
        .max_by_key(|g| (g.recorded_at, g.id))
        .ok_or("latest Goal")?;
    assert_eq!(latest.work_item_id, Some(expected.id));
    assert!(matches!(
        latest.basis,
        WorkSelectionBasis::LatestGoal { .. }
    ));
    // Available revision history survives even if parent inspection has a small bound.
    canonical
        .context_items
        .iter_mut()
        .find(|g| g.id == fixture.goals["goal_only"])
        .ok_or("Goal")?
        .revision = 2;
    canonical
        .revisions
        .iter_mut()
        .find(|r| {
            r.record_kind == CanonicalRecordKind::ContextItem
                && r.record_identity == fixture.goals["goal_only"].to_string()
        })
        .ok_or("revisions")?
        .revisions = vec![1, 2];
    let revised = project(
        &canonical,
        WorkSelector::ExactWork(fixture.goals["goal_only"]),
    )?;
    let goal_basis = &revised
        .selected_work
        .as_ref()
        .ok_or("revised Work")?
        .reading
        .goal
        .basis;
    assert_eq!(goal_basis.revision, 2);
    assert_eq!(goal_basis.available_revisions, [1, 2]);
    // Source availability remains independent even when a caller supplies current freshness.
    let source_id = goal_basis.source_basis[0];
    let source = canonical
        .sources
        .iter_mut()
        .find(|s| s.source.id == source_id)
        .ok_or("Goal Source")?;
    source.availability = Availability::Unavailable;
    source.freshness = SourceFreshness::Current;
    let unavailable = project(
        &canonical,
        WorkSelector::ExactWork(fixture.goals["goal_only"]),
    )?;
    let reading = &unavailable
        .selected_work
        .as_ref()
        .ok_or("unavailable Work")?
        .reading;
    assert_eq!(reading.goal.availability, ReadingAvailability::Degraded);
    assert_eq!(
        reading.goal.original_text.as_deref(),
        Some("Understand without code seeds / 코드 근거 없이 이해")
    );
    assert!(volicord_projections::work_answers(
        unavailable.selected_work.as_ref().ok_or("Work")?,
        "en",
        volicord_projections::FixedLocale::English
    )
    .facts
    .iter()
    .any(|a| a.question == "WorkState" && a.text.contains("open")));
    for locale in [FixedLocale::English, FixedLocale::Korean] {
        let answers = work_answers(
            unavailable.selected_work.as_ref().ok_or("Work")?,
            "en",
            locale,
        );
        assert!(answers
            .facts
            .iter()
            .any(|a| a.question == "SourceEvidenceGap"
                && a.text.contains(if locale == FixedLocale::English {
                    "unavailable or unknown: 1"
                } else {
                    "이용 불가 또는 미확인: 1"
                })));
        assert_eq!(
            reading.evidence_source_status[0].freshness,
            SourceFreshness::Current
        );
    }
    assert!(reading.states.is_empty());
    Ok(())
}

#[test]
fn selected_polyglot_flow_retains_declared_endpoints_and_snapshot_basis(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let canonical = fixture.operations.canonical_basis(fixture.project)?;
    let candidates = fixture.operations.candidate_basis(fixture.project)?;
    let repository_source = canonical
        .sources
        .iter()
        .find(|s| matches!(s.source.payload, SourcePayload::RepositorySnapshot { .. }))
        .ok_or("repository Source")?
        .source
        .id;
    let grounding =
        volicord_repository_intelligence::CanonicalGrounding::from_read_basis(&canonical)?;
    let (_, mut analysis) = volicord_repository_intelligence::analyze_repository(
        volicord_repository_intelligence::StructuralAnalysisRequest::new(
            volicord_repository_intelligence::InventoryRequest::new(
                &fixture.repository,
                &grounding,
                repository_source,
                1,
            )?,
        ),
    )?;
    // Structural analysis supplies no cross-language semantic claim. The declared
    // binding below is synthetic evidence, not an inferred analyzer capability.
    assert!(analysis.semantic_results.is_empty());
    assert!(analysis
        .structural_facts
        .iter()
        .flat_map(|f| &f.relations)
        .any(|r| { matches!(r.target, RelationTarget::Unresolved { .. }) }));
    let scenario: Value = serde_json::from_str(SCENARIO)?;
    let edge = &scenario["graph_cases"]["semantic_relation"];
    let source = analysis
        .structural_facts
        .iter()
        .find(|f| {
            f.entity.area.path == edge["source_path"].as_str().unwrap_or_default()
                && f.entity.kind == CodeEntityKind::File
        })
        .ok_or("native file")?
        .entity
        .clone();
    let target = analysis
        .structural_facts
        .iter()
        .find(|f| {
            f.entity.area.path == edge["target_path"].as_str().unwrap_or_default()
                && f.entity.kind == CodeEntityKind::File
        })
        .ok_or("runtime file")?
        .entity
        .identity
        .clone();
    let adapter = source
        .source_range
        .as_ref()
        .ok_or("Source range")?
        .adapter
        .clone();
    let analyzer = AnalyzerIdentity {
        name: "viewer-reading-fixture".into(),
        version: "1".into(),
    };
    analysis.semantic_results.push(SemanticAnalysisResult {
        relation: SemanticRelation {
            identity: edge["identity"].as_str().ok_or("edge identity")?.into(),
            repository_snapshot: analysis.repository_snapshot,
            analysis_snapshot: analysis.identity,
            source_entity: source.identity,
            target: RelationTarget::ResolvedEntity(target),
            kind: SemanticRelationKind::References,
            supporting_range: source.source_range,
            diagnostics: Vec::new(),
            uncertainty: source.uncertainty,
            freshness: source.freshness,
            extensions: Vec::new(),
        },
        provenance: SemanticProvenance {
            adapter: adapter.clone(),
            analyzer: analyzer.clone(),
            build_context: Some("declared synthetic polyglot binding".into()),
            resolution_basis: edge["basis"].as_str().ok_or("edge basis")?.into(),
            analysis: AnalysisProvenance {
                class: ProvenanceClass::SemanticResult,
                repository_snapshot: analysis.repository_snapshot,
                analysis_snapshot: analysis.identity,
                adapter: Some(adapter),
                analyzer: Some(analyzer),
                source_basis: vec![source.source],
                observed_or_generated_at_unix_micros: analysis.generated_at_unix_micros,
            },
        },
    });
    let projection = build_project_projection(ProjectProjectionInputs {
        requirements: volicord_projections::ProjectionReadRequirements::default(),
        metadata: &[],
        detail: volicord_projections::ProjectionDetail::default(),
        selection: WorkSelector::ExactWork(fixture.goals["older"]),
        canonical: &canonical,
        analyses: &[&analysis],
        analysis_issues: &[],
        applicability: volicord_inquiry::ApplicabilityQuery {
            project_id: fixture.project,
            paths: Vec::new(),
            components: Vec::new(),
            work_contexts: Vec::new(),
            current_assumptions: Vec::new(),
            met_revisit_triggers: Vec::new(),
        },
        candidates: CandidateProjectionInput::Available(&candidates),
        candidate_content_access: CandidateContentAccess::PolicyWithheld,
        observed_at: canonical.project.updated_at,
        bound: ProjectionBound {
            max_items_per_section: 2,
        },
    })?;
    let expected: Value = serde_json::from_str(EXPECTED)?;
    let expected = &expected["semantic_edge"];
    let relation = projection
        .current_work_topology
        .relations
        .iter()
        .find(|r| r.identity == expected["identity"].as_str().unwrap_or_default())
        .ok_or("declared flow omitted")?;
    assert_eq!(relation.kind, expected["kind"]);
    assert_eq!(relation.analysis_snapshot, analysis.identity);
    assert_eq!(relation.repository_snapshot, analysis.repository_snapshot);
    let from = projection
        .current_work_topology
        .entities
        .iter()
        .find(|e| e.identity == relation.source_entity)
        .ok_or("from")?;
    let to = projection
        .current_work_topology
        .entities
        .iter()
        .find(|e| Some(&e.identity) == relation.target_entity.as_ref())
        .ok_or("to")?;
    assert_eq!(from.locator, expected["source_locator"]);
    assert_eq!(to.locator, expected["target_locator"]);
    assert!(projection.current_work_topology.omitted_entity_count > 0);
    assert!(projection
        .current_work_topology
        .relations
        .iter()
        .all(|r| r.kind != "References" || r.identity == relation.identity));
    Ok(())
}

#[test]
fn large_history_materializes_only_required_subjects_before_evidence_copying(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = fixture()?;
    let mut canonical = fixture.operations.canonical_basis(fixture.project)?;
    // The ephemeral token binds the complete Eq basis, independently of display.
    assert_eq!(
        canonical_read_fingerprint(&canonical),
        canonical_read_fingerprint(&canonical.clone())
    );
    let goal = canonical
        .context_items
        .iter()
        .find(|g| g.id == fixture.goals["older"])
        .ok_or("Goal")?
        .clone();
    let checkpoint = canonical
        .checkpoint_history
        .iter()
        .find(|cp| cp.id == fixture.checkpoints["later_change"])
        .ok_or("Checkpoint")?
        .clone();
    canonical
        .context_items
        .retain(|g| g.role != ContextItemRole::Goal);
    canonical.checkpoint_history.clear();
    canonical.latest_checkpoint = None;
    // A large, mixed-state complete canonical input; each Work has full prose
    // history, including a verification-only final observation. No provider.
    let prose = "Long reported change with inspectable original evidence. ".repeat(128);
    for n in 0_u128..512 {
        let mut item = goal.clone();
        item.id = ContextItemId::from_bytes((100_000 + n).to_le_bytes());
        item.statement = format!("Work {n}");
        canonical.context_items.push(item.clone());
        for observation in 0_u128..16 {
            let mut cp = checkpoint.clone();
            cp.id = CheckpointId::from_bytes((200_000 + n * 16 + observation).to_le_bytes());
            cp.work_item_id = Some(item.id);
            cp.recorded_at =
                TimestampMicros::from_unix_micros((n * 16 + observation + 100_000) as i64);
            cp.work_state = match n % 3 {
                0 => WorkState::InProgress,
                1 => WorkState::Completed,
                _ => WorkState::Paused,
            };
            cp.state_change = (observation < 15).then(|| prose.clone());
            canonical.checkpoint_history.push(cp);
        }
    }
    canonical.latest_checkpoint = canonical.checkpoint_history.last().cloned();
    let input_bytes = canonical
        .checkpoint_history
        .iter()
        .filter_map(|cp| cp.state_change.as_ref())
        .map(String::len)
        .sum::<usize>();
    let build = |page| {
        build_project_projection(ProjectProjectionInputs {
            canonical: &canonical,
            analyses: &[],
            metadata: &[],
            analysis_issues: &[],
            selection: WorkSelector::Repository,
            detail: ProjectionDetail {
                work_page: page,
                ..ProjectionDetail::default()
            },
            requirements: ProjectionReadRequirements {
                code: false,
                inspection: false,
            },
            applicability: volicord_inquiry::ApplicabilityQuery {
                project_id: fixture.project,
                paths: Vec::new(),
                components: Vec::new(),
                work_contexts: Vec::new(),
                current_assumptions: Vec::new(),
                met_revisit_triggers: Vec::new(),
            },
            candidates: CandidateProjectionInput::Degraded {
                usable_basis: None,
                failure: CandidateDependencyFailure {
                    kind: CandidateDependencyFailureKind::Unavailable,
                    affected_scope: "not requested".into(),
                    reason: "not requested".into(),
                },
            },
            candidate_content_access: CandidateContentAccess::PolicyWithheld,
            observed_at: TimestampMicros::from_unix_micros(200_000),
            bound: ProjectionBound {
                max_items_per_section: 4,
            },
        })
    };
    let mut counts = None;
    for page in [0, 64, 127, 128] {
        let started = std::time::Instant::now();
        let projection = build(page)?;
        let cost = projection.work_read_cost;
        assert_eq!(cost.classified_works, 512);
        assert_eq!(cost.indexed_checkpoints, 8192);
        assert!(cost.materialized_works <= 4 + 4 * 8 + 1, "{cost:?}");
        assert_eq!(cost.materialized_checkpoints, cost.materialized_works * 16);
        assert!(cost.evidence_input_bytes < input_bytes / 8, "{cost:?}");
        let overview = &projection.work_overview;
        let totals = [
            overview.current.total,
            overview.completed.total,
            overview.remaining.total,
            overview.next_steps.total,
        ];
        assert_eq!(totals, [171, 171, 170, 512]);
        if let Some(previous) = counts {
            assert_eq!(totals, previous);
        } else {
            counts = Some(totals);
        }
        assert!(
            overview.current.complete
                && overview.completed.complete
                && overview.remaining.complete
                && overview.next_steps.complete
        );
        for work in overview
            .current
            .items
            .iter()
            .chain(&overview.completed.items)
            .chain(&overview.remaining.items)
        {
            assert_eq!(work.reading.states.len(), 16);
            assert!(work.reading.changes[14]
                .original_text
                .as_deref()
                .is_some_and(|s| s == prose));
            assert!(work.reading.changes[15].original_text.is_none());
            assert_eq!(
                work.reading
                    .answers
                    .result
                    .as_ref()
                    .ok_or("result")?
                    .original_text
                    .as_deref(),
                Some(prose.as_str())
            );
            assert_ne!(
                work.reading
                    .answers
                    .result
                    .as_ref()
                    .ok_or("result")?
                    .basis
                    .record,
                ReadingRecord::Checkpoint(
                    work.reading
                        .answers
                        .latest_state
                        .as_ref()
                        .ok_or("state")?
                        .checkpoint_id
                )
            );
        }
        assert_eq!(projection.sections.code, ReadSectionState::NotRequested);
        assert_eq!(
            projection.sections.inspection,
            ReadSectionState::NotRequested
        );
        assert!(generate_documents(
            &projection,
            &DocumentRequest {
                requested_language: "en".into(),
                fixed_locale: FixedLocale::English,
                generated_at: TimestampMicros::from_unix_micros(1),
                generator: GeneratorIdentity {
                    generator: "cost fixture".into(),
                    agent: None,
                    model: None
                },
                requested_destinations: Vec::new()
            }
        )
        .is_err());
        println!("WORK_HISTORY_SAMPLE page={page} elapsed_us={} total_input_bytes={input_bytes} cost={cost:?}", started.elapsed().as_micros());
    }
    Ok(())
}

#[test]
fn canonical_equality_binding_detects_content_status_history_and_scope_changes(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = fixture()?;
    let mut canonical = f.operations.canonical_basis(f.project)?;
    canonical.active_questions.push(
        canonical
            .terminal_question_history
            .first()
            .ok_or("historical Question")?
            .clone(),
    );
    let expected = canonical_read_fingerprint(&canonical);
    let check = |label: &str, change: fn(&mut CanonicalReadBasis)| {
        let mut changed = canonical.clone();
        change(&mut changed);
        assert_ne!(changed, canonical, "{label} must change the basis");
        assert_ne!(canonical_read_fingerprint(&changed), expected, "{label}");
    };
    check("project", |c| c.project.display_name.push('!'));
    check("question", |c| c.active_questions[0].prompt_basis.push('!'));
    check("terminal history", |c| c.terminal_question_history.clear());
    check("decision", |c| {
        c.active_decisions[0]
            .decision
            .displayed_recommendation
            .rationale
            .push('!')
    });
    check("superseded history", |c| c.superseded_decisions.clear());
    check("Goal", |c| c.context_items[0].statement.push('!'));
    check("latest action", |c| {
        c.latest_checkpoint.as_mut().unwrap().next_step.push('!')
    });
    check("old checkpoint", |c| {
        c.checkpoint_history[0].next_step.push('!')
    });
    check("source availability", |c| {
        c.sources[0].availability = if c.sources[0].availability == Availability::Unknown {
            Availability::Available
        } else {
            Availability::Unknown
        }
    });
    check("source freshness", |c| {
        c.sources[0].freshness = if c.sources[0].freshness == SourceFreshness::Unknown {
            SourceFreshness::Current
        } else {
            SourceFreshness::Unknown
        }
    });
    check("source snapshot", |c| {
        c.sources[0].snapshot_basis = Some("changed".into())
    });
    check("source actor", |c| {
        c.sources[0].source.actor.identity.push('!')
    });
    check("revision catalog", |c| c.revisions[0].revisions.push(900));
    check("relations", |c| {
        c.relations.push(ReadRelationBasis {
            from_kind: "checkpoint".into(),
            from_identity: "a".into(),
            relation_kind: "supported_by".into(),
            to_kind: "source".into(),
            to_identity: "b".into(),
            recorded_at: TimestampMicros::from_unix_micros(5),
        })
    });
    check("forgotten records", |c| {
        c.forgotten.push(ForgottenRecordBasis {
            record_kind: CanonicalRecordKind::Checkpoint,
            record_identity: "gone".into(),
            forgotten_at: TimestampMicros::from_unix_micros(5),
        })
    });
    check("forgotten Source use", |c| {
        c.forgotten_checkpoint_sources
            .push(ForgottenCheckpointSourceBasis {
                checkpoint_identity: "gone".into(),
                source_identity: "support".into(),
                semantic_use: "verification".into(),
                position: 1,
            })
    });
    check("merge history", |c| {
        c.bundle_merges.push(MergeReadBasis {
            operation_identity: "merge".into(),
            conflict_set_identity: "conflict".into(),
            conflict_revision: 1,
            common_base_basis: None,
            local_history_basis: "local".into(),
            incoming_history_basis: "incoming".into(),
            result_history_basis: "result".into(),
            resolution_kind: "unresolved".into(),
            resolution_source_identity: None,
            conflict_classes: vec!["modify".into()],
            affected_identities: vec!["a".into()],
            unresolved: true,
            branch_history_basis: None,
            committed_at: TimestampMicros::from_unix_micros(5),
        })
    });
    check("ordering", |c| {
        c.stable_ordering_identity.push("extra".into())
    });
    // Field/sequence boundaries must survive without Debug punctuation.
    let mut left = canonical.clone();
    let mut right = canonical.clone();
    left.stable_ordering_identity = vec!["ab".into(), "c".into()];
    right.stable_ordering_identity = vec!["a".into(), "bc".into()];
    assert_ne!(
        canonical_read_fingerprint(&left),
        canonical_read_fingerprint(&right)
    );
    Ok(())
}

#[test]
fn every_observation_keeps_later_path_source_and_prose_changes_in_order(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = fixture()?;
    let mut canonical = f.operations.canonical_basis(f.project)?;
    let template = canonical
        .checkpoint_history
        .iter()
        .find(|cp| cp.id == f.checkpoints["change"])
        .ok_or("Checkpoint")?
        .clone();
    canonical.checkpoint_history.clear();
    canonical.latest_checkpoint = None;
    let ids: Vec<_> = (0_u128..5)
        .map(|index| CheckpointId::from_bytes((900_000 + index).to_le_bytes()))
        .collect();
    for (index, id) in ids.iter().enumerate() {
        let mut cp = template.clone();
        cp.id = *id;
        cp.recorded_at = TimestampMicros::from_unix_micros(100 + index as i64);
        cp.state_change = match index {
            0 => Some("Initial implementation".into()),
            4 => Some("Later prose-only change".into()),
            _ => None,
        };
        cp.changed_paths = if index == 2 {
            vec!["native/query.c".into()]
        } else {
            Vec::new()
        };
        cp.changed_source_basis = if index == 3 {
            template.source_basis.clone()
        } else {
            Vec::new()
        };
        canonical.checkpoint_history.push(cp);
    }
    let projection = build_project_projection(ProjectProjectionInputs {
        canonical: &canonical,
        analyses: &[],
        metadata: &[],
        analysis_issues: &[],
        selection: WorkSelector::ExactWork(f.goals["older"]),
        detail: ProjectionDetail::default(),
        requirements: ProjectionReadRequirements {
            code: false,
            inspection: false,
        },
        applicability: volicord_inquiry::ApplicabilityQuery {
            project_id: f.project,
            paths: Vec::new(),
            components: Vec::new(),
            work_contexts: Vec::new(),
            current_assumptions: Vec::new(),
            met_revisit_triggers: Vec::new(),
        },
        candidates: CandidateProjectionInput::Degraded {
            usable_basis: None,
            failure: CandidateDependencyFailure {
                kind: CandidateDependencyFailureKind::Unavailable,
                affected_scope: "not requested".into(),
                reason: "not requested".into(),
            },
        },
        candidate_content_access: CandidateContentAccess::PolicyWithheld,
        observed_at: TimestampMicros::from_unix_micros(200),
        bound: ProjectionBound::default(),
    })?;
    let selected = projection.selected_work.as_ref().ok_or("selected Work")?;
    assert_eq!(selected.checkpoint_ids, ids);
    let expected = [
        vec![ids[2], ids[3], ids[4]],
        vec![ids[2], ids[3], ids[4]],
        vec![ids[3], ids[4]],
        vec![ids[4]],
        vec![],
    ];
    for (state, later) in selected.reading.states.iter().zip(expected) {
        assert_eq!(state.later_changed_checkpoint_ids.as_slice(), later);
    }
    let chronology = &selected.reading.states[0].later_changed_checkpoint_ids;
    assert!(std::ptr::eq(
        &chronology[1..],
        selected.reading.states[2]
            .later_changed_checkpoint_ids
            .as_slice(),
    ));
    assert_eq!(selected.reading.states.len(), 5);
    assert_eq!(projection.work_history[0], *selected);
    Ok(())
}
