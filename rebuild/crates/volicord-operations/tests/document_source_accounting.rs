//! A display catalogue bound is not the membership of exact Work proof.
#[path = "support/reading_fixture.rs"]
#[allow(dead_code)]
mod reading_fixture;
use volicord_context::{Availability, SourceFreshness, SourceId, TimestampMicros};
use volicord_projections::{
    generate_documents, DocumentRequest, FixedLocale, GeneratorIdentity, ProjectProjection,
    WorkSelector,
};

#[test]
fn handoff_keeps_unfinished_work_directions_separate_from_completed_history(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut scenario: serde_json::Value = serde_json::from_str(reading_fixture::SCENARIO)?;
    scenario["prior_checkpoint_count"] = 0.into();
    scenario["later_checkpoint_count"] = 0.into();
    scenario["unassociated_checkpoint"] = false.into();
    scenario["works"][0]["checkpoints"][2]["work"] = "Paused".into();
    let original_limit = "This exact limit describes a partial run. The final sentence preserves the comparison boundary and its scope.";
    scenario["works"][0]["checkpoints"][2]["limits"] = serde_json::json!([original_limit]);
    scenario["works"][1]["checkpoints"][0]["work"] = "Completed".into();
    scenario["works"][1]["checkpoints"][0]["next_step"] = "Finish publishing this handoff".into();
    let f = reading_fixture::fixture_scenario(scenario)?;
    let projection = f.operations.project_projection(f.project)?;
    assert_eq!(
        projection.selection.work_item_id,
        Some(f.goals["same_title"])
    );
    for (language, locale, heading) in [
        (
            "en",
            FixedLocale::English,
            "Recorded directions for unfinished Work",
        ),
        ("ko", FixedLocale::Korean, "미완료 작업의 기록된 방향"),
    ] {
        let documents = f.operations.documents(
            f.project,
            &DocumentRequest {
                requested_language: language.into(),
                fixed_locale: locale,
                generated_at: TimestampMicros::from_unix_micros(1),
                generator: GeneratorIdentity {
                    generator: "handoff-scope-control".into(),
                    agent: None,
                    model: None,
                },
                requested_destinations: vec![],
            },
        )?;
        let document = documents.handoff_resume;
        let originals = document
            .body
            .sections
            .iter()
            .find(|section| section.key == "work-limit-originals")
            .ok_or("limits disclosure")?;
        assert_eq!(
            originals.role,
            volicord_projections::DocumentSectionRole::Evidence
        );
        let original = originals
            .claims
            .iter()
            .find(|claim| {
                claim
                    .identity
                    .starts_with(&format!("work-limits:{}:checkpoint:", f.goals["older"]))
            })
            .ok_or("exact Work limit")?;
        assert_eq!(original.text.split("\n\n").last(), Some(original_limit));
        assert!(document
            .body
            .sections
            .iter()
            .filter(|section| section.role == volicord_projections::DocumentSectionRole::Reading)
            .flat_map(|section| &section.claims)
            .all(|claim| !claim.text.contains(original_limit)
                && !claim
                    .uncertainty
                    .iter()
                    .any(|limit| limit.contains(original_limit))));
        let work = document
            .body
            .sections
            .iter()
            .find(|section| section.key == "work-summary")
            .ok_or("Work summary")?;
        let paused_summary = work
            .claims
            .iter()
            .find(|claim| claim.identity == format!("work-summary:{}", f.goals["older"]))
            .ok_or("paused Work")?;
        assert!(paused_summary.text.contains(if language == "en" {
            "unavailable in the requested language"
        } else {
            "요청한 언어로 작성된 검증 한계 설명이 없습니다"
        }));
        let recall = document
            .body
            .sections
            .iter()
            .find(|section| section.key == "work-learning-recall")
            .ok_or("Work Recall locator")?;
        assert_eq!(
            recall.role,
            volicord_projections::DocumentSectionRole::Evidence
        );
        assert!(recall.claims.iter().any(|claim| {
            claim.identity == format!("work-learning-recall:{}", f.goals["older"])
                && claim.text.contains(&format!(
                    "\"learning_goal_context_id\":\"{}\"",
                    f.goals["older"]
                ))
                && claim.text.contains(&f.project.to_string())
        }));
        let next_steps = document
            .body
            .sections
            .iter()
            .find(|section| section.key == "next-step")
            .ok_or("missing next-step section")?;
        assert_eq!(next_steps.title, heading);
        let paused = next_steps
            .claims
            .iter()
            .find(|claim| {
                claim
                    .identity
                    .starts_with(&format!("work-nextstep:{}:checkpoint:", f.goals["older"]))
            })
            .ok_or("missing paused Work direction")?;
        assert!(paused.text.contains("Verify the later change"));
        let checkpoint = projection
            .checkpoint_timeline
            .iter()
            .find(|entry| entry.checkpoint.id == f.checkpoints["later_change"])
            .ok_or("missing paused Checkpoint witness")?;
        assert_eq!(paused.source_basis, checkpoint.checkpoint.source_basis);
        assert!(paused.identity.ends_with(&format!(
            "{}@{}",
            checkpoint.checkpoint.id, checkpoint.checkpoint.revision
        )));
        assert!(!paused.text.contains("Investigate the failed verification"));
        let goal_only = next_steps
            .claims
            .iter()
            .find(|claim| claim.identity == format!("work-nextstep:{}", f.goals["goal_only"]))
            .ok_or("missing Goal-only Work availability")?;
        assert!(goal_only.text.contains(if language == "en" {
            "has no Checkpoint"
        } else {
            "Checkpoint가 없습니다"
        }));
        assert!(!next_steps
            .claims
            .iter()
            .any(|claim| claim.text.contains("Finish publishing this handoff")));
        let timeline = document
            .body
            .sections
            .iter()
            .find(|section| section.key == "timeline")
            .ok_or("missing timeline")?;
        assert!(timeline
            .claims
            .iter()
            .any(|claim| claim.text.contains("Finish publishing this handoff")));
        for output in [document.markdown.content, document.html.content] {
            assert!(output.contains(heading));
            assert!(output.contains("Verify the later change"));
        }
    }
    Ok(())
}

#[test]
fn handoff_counts_omitted_unfinished_work_after_including_the_selected_work(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut scenario: serde_json::Value = serde_json::from_str(reading_fixture::SCENARIO)?;
    scenario["prior_checkpoint_count"] = 0.into();
    scenario["later_checkpoint_count"] = 0.into();
    scenario["unassociated_checkpoint"] = false.into();
    let works = scenario["works"].as_array_mut().ok_or("missing Works")?;
    let goal_only = works[2].clone();
    for index in 1..=10 {
        let mut extra = goal_only.clone();
        extra["key"] = format!("new-open-work-{index}").into();
        extra["title"] = format!("New open Work {index}").into();
        works.push(extra);
    }
    let f = reading_fixture::fixture_scenario(scenario)?;
    let selected = f.goals["same_title"];
    let projection = f.operations.project_projection(f.project)?;
    let remaining = &projection.work_overview.remaining;
    assert!(remaining.omitted > 1);
    assert!(projection
        .work_overview
        .current
        .items
        .iter()
        .any(|work| work.work_item_id == selected));
    let document = generate_documents(
        &projection,
        &DocumentRequest {
            requested_language: "en".into(),
            fixed_locale: FixedLocale::English,
            generated_at: TimestampMicros::from_unix_micros(1),
            generator: GeneratorIdentity {
                generator: "handoff-bound-control".into(),
                agent: None,
                model: None,
            },
            requested_destinations: vec![],
        },
    )?
    .handoff_resume;
    let claims = &document
        .body
        .sections
        .iter()
        .find(|section| section.key == "next-step")
        .ok_or("missing next-step section")?
        .claims;
    let (omission, directions) = claims.split_last().ok_or("missing Work directions")?;
    let selected_prefix = format!("work-nextstep:{selected}:checkpoint:");
    assert!(directions[0].identity.starts_with(&selected_prefix));
    assert_eq!(
        directions
            .iter()
            .filter(|claim| claim.identity.starts_with(&selected_prefix))
            .count(),
        1
    );
    assert_eq!(omission.identity, "work-nextstep-omissions");
    let omitted = remaining.omitted;
    assert_eq!(
        omission.text,
        format!("This view omits {omitted} unfinished Work Items.")
    );
    assert_eq!(
        directions.len() + omitted,
        projection.work_overview.current.total + remaining.total
    );
    Ok(())
}

fn source_state(
    p: &mut ProjectProjection,
    id: SourceId,
    availability: Option<Availability>,
    freshness: SourceFreshness,
) {
    for w in p
        .work_history
        .iter_mut()
        .chain(p.selected_work.iter_mut())
        .chain(&mut p.work_overview.current.items)
        .chain(&mut p.work_overview.completed.items)
        .chain(&mut p.work_overview.remaining.items)
        .chain(&mut p.work_overview.next_steps.items)
    {
        for s in &mut w.reading.evidence_source_status {
            if s.source_id == id {
                s.availability = availability;
                s.freshness = freshness;
            }
        }
    }
}
#[test]
fn known_work_sources_outside_catalogue_keep_documents_grounded_without_widening_it(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    let mut p = f
        .operations
        .project_projection_selected(f.project, WorkSelector::ExactWork(f.goals["older"]))?;
    let request = DocumentRequest {
        requested_language: "en".into(),
        fixed_locale: FixedLocale::English,
        generated_at: TimestampMicros::from_unix_micros(1),
        generator: GeneratorIdentity {
            generator: "authored-source-bound-control".into(),
            agent: None,
            model: None,
        },
        requested_destinations: vec![],
    };
    // Preserve all Work/history/graph data and bound only the display catalogue.
    let id = p
        .selected_work
        .as_ref()
        .ok_or("Work")?
        .reading
        .evidence_source_status
        .iter()
        .find(|s| {
            s.availability.is_some()
                && p.source_catalog.iter().any(|c| c.source.id == s.source_id)
                && !p
                    .resume
                    .decisions
                    .iter()
                    .flat_map(|d| {
                        d.question_source_status
                            .iter()
                            .chain(&d.user_source_status)
                            .chain(&d.recommendation_source_status)
                    })
                    .any(|d| d.source_id == s.source_id)
        })
        .ok_or("Work-only canonical witness")?
        .source_id;
    p.source_catalog.retain(|source| source.source.id != id);
    let catalogue_bound = p.source_catalog.len();
    for (availability, freshness) in [
        (Availability::Available, SourceFreshness::Stale),
        (Availability::Unavailable, SourceFreshness::Unavailable),
    ] {
        source_state(&mut p, id, Some(availability), freshness);
        let docs = generate_documents(&p, &request)?;
        assert_eq!(
            p.source_catalog.len(),
            catalogue_bound,
            "no bound relaxation"
        );
        let used = [
            &docs.project_architecture_guide,
            &docs.decision_report,
            &docs.implementation_plan,
            &docs.handoff_resume,
        ]
        .into_iter()
        .flat_map(|d| &d.metadata.used_sources)
        .filter(|s| s.source_id == id)
        .collect::<Vec<_>>();
        assert!(
            !used.is_empty(),
            "the actual document retains its exact Source basis"
        );
        assert!(
            used.iter().all(|s| s.freshness == freshness),
            "no invented currentness"
        );
    }
    source_state(
        &mut p,
        id,
        Some(Availability::Available),
        SourceFreshness::Current,
    );
    p.selected_work
        .as_mut()
        .ok_or("Work")?
        .reading
        .evidence_source_status
        .iter_mut()
        .find(|s| s.source_id == id)
        .ok_or("witness")?
        .freshness = SourceFreshness::Stale;
    let conflicted = generate_documents(&p, &request)?;
    assert!(
        conflicted
            .handoff_resume
            .metadata
            .used_sources
            .iter()
            .filter(|s| s.source_id == id)
            .all(|s| s.freshness == SourceFreshness::Unknown),
        "conflicting witnesses cannot establish currentness"
    );
    source_state(&mut p, id, None, SourceFreshness::Unknown);
    let error = generate_documents(&p, &request)
        .err()
        .ok_or("missing Source witness was admitted")?;
    assert!(
        error.to_string().contains(&format!("unknown Source {id}")),
        "an ID alone cannot grant membership"
    );
    Ok(())
}

#[test]
fn selected_code_sources_retain_canonical_witnesses_outside_the_display_catalogue(
) -> Result<(), Box<dyn std::error::Error>> {
    let f = reading_fixture::fixture_scenario(reading_fixture::rich_scenario()?)?;
    for selection in [
        WorkSelector::LatestWork,
        WorkSelector::ExactWork(f.goals["older"]),
    ] {
        let mut p = f
            .operations
            .project_projection_selected(f.project, selection)?;
        let work = p.selected_work.as_ref().ok_or("selected Work")?;
        let id = *work
            .reading
            .code_source_basis
            .first()
            .ok_or("selected code Source")?;
        let witness = work
            .reading
            .evidence_source_status
            .iter()
            .find(|s| s.source_id == id && s.availability.is_some())
            .ok_or("selected code lacks its canonical Source witness")?;
        let actual_freshness = witness.freshness;
        let topology = p.current_work_topology.clone();
        let history_count = p.work_history.len();
        p.source_catalog.retain(|s| s.source.id != id);
        let catalogue_count = p.source_catalog.len();
        for (language, locale) in [("en", FixedLocale::English), ("ko", FixedLocale::Korean)] {
            let request = DocumentRequest {
                requested_language: language.into(),
                fixed_locale: locale,
                generated_at: TimestampMicros::from_unix_micros(1),
                generator: GeneratorIdentity {
                    generator: "authored-code-source-control".into(),
                    agent: None,
                    model: None,
                },
                requested_destinations: vec![],
            };
            let docs = generate_documents(&p, &request)?;
            for document in [
                &docs.project_architecture_guide,
                &docs.decision_report,
                &docs.implementation_plan,
                &docs.handoff_resume,
            ] {
                let sources = document
                    .metadata
                    .used_sources
                    .iter()
                    .filter(|s| s.source_id == id)
                    .collect::<Vec<_>>();
                assert!(!sources.is_empty(), "code basis must survive export");
                assert!(sources.iter().all(|s| s.freshness == actual_freshness));
                assert!(!document.markdown.content.is_empty() && !document.html.content.is_empty());
            }
            assert_eq!(p.source_catalog.len(), catalogue_count);
            assert_eq!(p.current_work_topology, topology);
            assert_eq!(p.work_history.len(), history_count);
            source_state(&mut p, id, None, SourceFreshness::Unknown);
            let rejected = generate_documents(&p, &request)
                .err()
                .ok_or("code ID alone supplied membership")?;
            assert!(rejected
                .to_string()
                .contains(&format!("unknown Source {id}")));
            // Restore only the existing canonical witness for the next language.
            let canonical = f
                .operations
                .project_projection_selected(f.project, selection)?;
            let original = canonical
                .selected_work
                .as_ref()
                .ok_or("Work")?
                .reading
                .evidence_source_status
                .iter()
                .find(|s| s.source_id == id)
                .ok_or("original witness")?;
            source_state(&mut p, id, original.availability, original.freshness);
        }
    }
    Ok(())
}
