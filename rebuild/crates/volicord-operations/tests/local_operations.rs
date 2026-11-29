use rusqlite::Connection;
use std::{ffi::OsString, fs, path::Path, process::Command, time::Duration};
use tempfile::TempDir;
use volicord_context::{
    ApplicabilityScope, CheckpointKind, ContextItemId, ContextItemRole, PrincipalKind, ProjectId,
    SourcePayload, VerificationState, WorkState,
};
use volicord_local_platform::{CancellationFlag, ProcessTermination, ProcessTreeCleanup};
use volicord_operations::{
    CommandVerificationDraft, CoupledArtifactAssessment, CoupledArtifactCategory,
    CoupledArtifactDisposition, CoupledArtifactReview, DiscoveredAlternativeAccounting,
    DiscoveredAlternativeResolution, EngineeringAlternative, EngineeringChoice,
    EngineeringChoiceDiscoveryDraft, EngineeringChoiceEvidenceState, EngineeringChoiceRelationship,
    EngineeringEffectCategory, GroundedCheckpointDraft, HealthState, LocalOperations,
    MaterialBoundaryConclusion, MaterialBoundaryReview, MaterialOutcomeOwnershipAssessment,
    MaterialityDimension, MaterialityDisposition, MaterialityReviewDraft, OperationState,
    ProjectResolution, RuntimeLayout, WorkAuthorityBasis, WorkAuthorityBasisKind,
};
use volicord_projections::{CandidateDependencyState, ProjectionHealth, ProjectionIssueKind};
use volicord_repository_intelligence::{
    AnalysisSnapshot, AnalysisSnapshotId, Capability, CapabilityState, Language,
};

#[cfg(target_os = "linux")]
use std::os::unix::fs::{symlink, PermissionsExt};

fn coupled_artifact_review(paths: &[&str]) -> CoupledArtifactReview {
    let categories = [
        CoupledArtifactCategory::Implementation,
        CoupledArtifactCategory::FocusedTests,
        CoupledArtifactCategory::PublicOrInternalDocumentation,
        CoupledArtifactCategory::ChangelogOrReleaseNotes,
        CoupledArtifactCategory::SchemaSnapshotOrGeneratedArtifact,
        CoupledArtifactCategory::OtherRepositoryOwnedArtifact,
    ];
    CoupledArtifactReview {
        assessments: categories
            .into_iter()
            .map(|category| CoupledArtifactAssessment {
                category,
                disposition: if category == CoupledArtifactCategory::Implementation {
                    CoupledArtifactDisposition::Included {
                        repository_paths: paths.iter().map(|path| (*path).to_owned()).collect(),
                    }
                } else {
                    CoupledArtifactDisposition::NoCoupledArtifact
                },
                basis_summary: "fixture repository inspection accounts for this category".into(),
            })
            .collect(),
        materiality_closure: volicord_inquiry::PreWriteMaterialityClosure::NoNewMaterialOutcome {
            commitments: vec![volicord_inquiry::PlannedCommitment {
                temporal_effect: volicord_inquiry::PlannedTemporalEffect::NoTemporalChange { outcome_id: "fixture-TemporalAndLifetime".into(), result_id: "unchanged".into(), rationale: "This fixture commitment preserves temporal behavior and makes no timestamp or lifetime selection.".into() },
                commitment_id: "fixture-private-preservation".into(),
                description: "Private fixture change preserves every current reviewed material outcome".into(),
                repository_paths: paths.iter().map(|path| (*path).to_owned()).collect(),
                outcome_binding: volicord_inquiry::PlannedOutcomeBinding::PrivateEquivalent {
                    equivalence_rationale: "The fixture changes implementation privately while preserving the complete current server-bound outcome and authority graph".into(),
                },
            }],
            rationale: "fixture scope introduces no material outcome beyond the current dimensions"
                .into(),
        },
    }
}

fn fixture() -> Result<(TempDir, LocalOperations, std::path::PathBuf), Box<dyn std::error::Error>> {
    let temporary = tempfile::tempdir()?;
    let repository = temporary.path().join("repository");
    fs::create_dir_all(repository.join("src"))?;
    fs::write(
        repository.join("Cargo.toml"),
        "[package]\nname='fixture'\nversion='0.1.0'\n",
    )?;
    fs::write(
        repository.join("src/lib.rs"),
        "pub fn answer() -> u32 { 42 }\n",
    )?;
    let runtime = temporary.path().join("runtime");
    let operations = LocalOperations::new(RuntimeLayout::new(runtime)?);
    Ok((temporary, operations, repository))
}

fn clone_from_local_alias(
    root: &Path,
    alias: &str,
    upstream: Option<&str>,
    cycle: &str,
) -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    let source = root.join(alias);
    fs::create_dir(&source)?;
    assert!(Command::new("git")
        .arg("-C")
        .arg(&source)
        .args(["init", "-q"])
        .status()?
        .success());
    if let Some(upstream) = upstream {
        assert!(Command::new("git")
            .arg("-C")
            .arg(&source)
            .args(["remote", "add", "origin", upstream])
            .status()?
            .success());
    }
    let repository = root.join(cycle).join("repository");
    fs::create_dir_all(repository.parent().ok_or("clone parent")?)?;
    assert!(Command::new("git")
        .args(["clone", "-q"])
        .arg(&source)
        .arg(&repository)
        .status()?
        .success());
    Ok(repository)
}

#[test]
fn repository_initialization_prefers_local_git_identity_then_falls_back_and_preserves_explicit_names(
) -> Result<(), Box<dyn std::error::Error>> {
    let temporary = tempfile::tempdir()?;
    let tree_sitter_repository = clone_from_local_alias(
        temporary.path(),
        "polyglot-medium",
        Some("https://github.com/tree-sitter/tree-sitter.git"),
        "tree-cycle",
    )?;
    let small_python_repository = clone_from_local_alias(
        temporary.path(),
        "small-python",
        Some("git@github.com:pallets/itsdangerous.git"),
        "small-cycle",
    )?;
    let fallback_repository =
        clone_from_local_alias(temporary.path(), "campaign-alias", None, "fallback-cycle")?;
    let canonical_fallback_repository = temporary.path().join("canonical-fallback");
    fs::create_dir(&canonical_fallback_repository)?;
    let explicit_repository = clone_from_local_alias(
        temporary.path(),
        "explicit-alias",
        Some("https://github.com/example/derived-looking-name.git"),
        "explicit-cycle",
    )?;
    let operations = LocalOperations::new(RuntimeLayout::new(temporary.path().join("runtime"))?);

    let tree_sitter = operations.initialize_project_from_repository(&tree_sitter_repository)?;
    assert_eq!(tree_sitter.project.display_name, "tree-sitter");
    assert_eq!(
        tree_sitter
            .binding
            .ok_or("Tree-sitter Project was not bound")?
            .binding
            .absolute_path,
        fs::canonicalize(&tree_sitter_repository)?,
    );

    let small_python = operations.initialize_project_from_repository(&small_python_repository)?;
    assert_eq!(small_python.project.display_name, "itsdangerous");
    assert_eq!(
        small_python
            .binding
            .ok_or("Small-Python Project was not bound")?
            .binding
            .absolute_path,
        fs::canonicalize(&small_python_repository)?,
    );

    let fallback = operations.initialize_project_from_repository(&fallback_repository)?;
    assert_eq!(fallback.project.display_name, "campaign-alias");

    let canonical_fallback =
        operations.initialize_project_from_repository(&canonical_fallback_repository)?;
    assert_eq!(
        canonical_fallback.project.display_name,
        "canonical-fallback"
    );

    let explicit = operations.initialize_project("User Chosen Name", Some(&explicit_repository))?;
    assert_eq!(explicit.project.display_name, "User Chosen Name");
    assert_eq!(
        explicit
            .binding
            .ok_or("explicit Project was not bound")?
            .binding
            .absolute_path,
        fs::canonicalize(&explicit_repository)?,
    );
    Ok(())
}

#[test]
fn candidate_store_states_remain_typed_in_partial_project_projections(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_healthy_root, healthy, healthy_repository) = fixture()?;
    let healthy_project = healthy
        .initialize_project("Healthy empty Candidates", Some(&healthy_repository))?
        .project
        .id;
    assert!(healthy
        .candidate_basis(healthy_project)?
        .candidates
        .is_empty());
    let healthy_projection = healthy.project_projection(healthy_project)?;
    assert_eq!(
        healthy_projection.candidate_dependency,
        CandidateDependencyState::Available
    );
    assert_eq!(healthy_projection.health, ProjectionHealth::Complete);
    assert!(healthy_projection.candidate_inspection.is_empty());

    for detected in ["0", "999"] {
        let (_unsupported_root, unsupported, unsupported_repository) = fixture()?;
        let unsupported_project = unsupported
            .initialize_project("Unsupported Candidates", Some(&unsupported_repository))?
            .project
            .id;
        Connection::open(unsupported.layout().candidate_store())?.execute(
            "UPDATE metadata SET value = ?1 WHERE key = 'schema_version'",
            [detected],
        )?;
        assert!(unsupported.candidate_basis(unsupported_project).is_err());
        assert_candidate_dependency(
            &unsupported.project_projection(unsupported_project)?,
            CandidateDependencyState::Unsupported,
            ProjectionIssueKind::CandidateUnsupported,
        );
    }

    let (_corrupt_root, corrupt, corrupt_repository) = fixture()?;
    let corrupt_project = corrupt
        .initialize_project("Corrupt Candidates", Some(&corrupt_repository))?
        .project
        .id;
    Connection::open(corrupt.layout().candidate_store())?.execute("DROP TABLE candidates", [])?;
    assert!(corrupt.candidate_basis(corrupt_project).is_err());
    assert_candidate_dependency(
        &corrupt.project_projection(corrupt_project)?,
        CandidateDependencyState::Corrupt,
        ProjectionIssueKind::CandidateCorrupt,
    );

    let (_unavailable_root, unavailable, unavailable_repository) = fixture()?;
    let unavailable_project = unavailable
        .initialize_project("Unavailable Candidates", Some(&unavailable_repository))?
        .project
        .id;
    let candidate_path = unavailable.layout().candidate_store();
    fs::remove_file(&candidate_path)?;
    fs::create_dir(&candidate_path)?;
    assert!(unavailable.candidate_basis(unavailable_project).is_err());
    assert_candidate_dependency(
        &unavailable.project_projection(unavailable_project)?,
        CandidateDependencyState::Unavailable,
        ProjectionIssueKind::CandidateUnavailable,
    );
    Ok(())
}

fn assert_candidate_dependency(
    projection: &volicord_projections::ProjectProjection,
    state: CandidateDependencyState,
    issue_kind: ProjectionIssueKind,
) {
    assert_eq!(projection.candidate_dependency, state);
    assert_eq!(projection.health, ProjectionHealth::Degraded);
    assert!(projection.candidate_inspection.is_empty());
    assert!(!projection.canonical_inspection.is_empty());
    assert!(projection.issues.iter().any(|issue| {
        issue.kind == issue_kind && issue.affected_scope == "candidate_inspection"
    }));
}

#[cfg(target_os = "linux")]
#[test]
fn runtime_initialization_enforces_private_managed_paths() -> Result<(), Box<dyn std::error::Error>>
{
    let (temporary, operations, _repository) = fixture()?;
    fs::create_dir(operations.layout().root())?;
    fs::set_permissions(
        operations.layout().root(),
        fs::Permissions::from_mode(0o777),
    )?;
    operations.initialize_runtime()?;

    for directory in [
        operations.layout().root().to_path_buf(),
        operations.layout().derived_dir(),
        operations.layout().analysis_dir(),
        operations.layout().artifacts_dir(),
    ] {
        assert_eq!(
            fs::symlink_metadata(&directory)?.permissions().mode() & 0o7777,
            0o700,
            "{}",
            directory.display()
        );
    }
    for file in [
        operations.layout().canonical_store(),
        operations.layout().candidate_store(),
        operations.layout().privacy_store(),
        operations.layout().guarded_store(),
        operations.layout().forgetting_store(),
        operations.layout().mutation_lock(),
    ] {
        assert_eq!(
            fs::symlink_metadata(&file)?.permissions().mode() & 0o7777,
            0o600,
            "{}",
            file.display()
        );
    }

    let unsafe_runtime = temporary.path().join("unsafe-runtime");
    let target = temporary.path().join("unsafe-target");
    fs::create_dir(&target)?;
    symlink(&target, &unsafe_runtime)?;
    let unsafe_operations = LocalOperations::new(RuntimeLayout::new(&unsafe_runtime)?);
    assert_eq!(unsafe_operations.health(None).state, HealthState::Failed);
    assert!(!target.join("canonical.sqlite3").exists());
    Ok(())
}

fn grounded_draft(
    project_id: ProjectId,
    goal_context_id: ContextItemId,
    baseline_analysis_snapshot_id: AnalysisSnapshotId,
) -> GroundedCheckpointDraft {
    GroundedCheckpointDraft {
        verification_basis: volicord_inquiry::CheckpointVerificationBasis::OrdinaryChange,
        project_id,
        goal_context_id,
        baseline_analysis_snapshot_id,
        kind: CheckpointKind::Handoff,
        work_state: WorkState::Paused,
        state_change: Some("Recorded the bounded repository work".into()),
        applied_decisions: Vec::new(),
        decision_components: Vec::new(),
        work_contexts: Vec::new(),
        met_revisit_triggers: Vec::new(),
        verification: vec![CommandVerificationDraft {
            captured_source_id: None,
            state: VerificationState::NotRun,
            command_label: None,
            command_invocation: None,
            exit_code: None,
            termination: None,
            outcome: None,
        }],
        known_limits: Vec::new(),
        non_goals: Vec::new(),
        next_step: "Continue from the grounded Checkpoint".into(),
        handoff_to: Some("next Codex session".into()),
    }
}

fn goal_and_baseline(
    operations: &LocalOperations,
    project_id: ProjectId,
) -> Result<(ContextItemId, AnalysisSnapshotId), Box<dyn std::error::Error>> {
    let goal = operations.record_current_host_user_context(
        project_id,
        "codex".into(),
        "baseline-dirty-regression".into(),
        "Record the bounded repository work".into(),
        ContextItemRole::Goal,
        "Record the bounded repository work".into(),
    )?;
    let baseline = operations
        .analyze(project_id, Vec::new())?
        .value
        .ok_or("baseline analysis has no value")?
        .analysis;
    record_ready_review(operations, project_id, goal.context_item_id, &baseline)?;
    Ok((goal.context_item_id, baseline.identity))
}

fn record_ready_review(
    operations: &LocalOperations,
    project_id: ProjectId,
    goal_context_id: ContextItemId,
    baseline: &AnalysisSnapshot,
) -> Result<(), Box<dyn std::error::Error>> {
    let choices = vec![EngineeringChoice {
        choice_id: "bounded-repository-outcome".into(),
        summary: "bounded repository behavior".into(),
        affected_scope: vec!["repository".into()],
        alternatives: vec![
            EngineeringAlternative {
                    material_decomposition: volicord_inquiry::MaterialDecomposition::MateriallyAtomic { rationale: "The fixture Source bounds this alternative to its stated outcome; no further product choice remains.".into(), residual_fork_closure: volicord_inquiry::ResidualForkClosure { interaction_comparisons: vec![], fixed_outcome: "The fixture alternative's stated observable consequence".into(), credible_implementations: vec!["Direct implementation preserving the stated consequence".into(), "Private helper implementation preserving the same consequence".into()], remaining_material_outcomes: vec![], source_basis: vec![baseline.repository_source.identity()] } },
                alternative_id: "record".into(),
                summary: "record the bounded delta".into(),
                technical_consequences: vec!["preserves changed-path basis".into()],
            },
            EngineeringAlternative {
                    material_decomposition: volicord_inquiry::MaterialDecomposition::MateriallyAtomic { rationale: "The fixture Source bounds this alternative to its stated outcome; no further product choice remains.".into(), residual_fork_closure: volicord_inquiry::ResidualForkClosure { interaction_comparisons: vec![], fixed_outcome: "The fixture alternative's stated observable consequence".into(), credible_implementations: vec!["Direct implementation preserving the stated consequence".into(), "Private helper implementation preserving the same consequence".into()], remaining_material_outcomes: vec![], source_basis: vec![baseline.repository_source.identity()] } },
                alternative_id: "omit".into(),
                summary: "omit the bounded delta".into(),
                technical_consequences: vec!["loses changed-path basis".into()],
            },
        ],
        technical_consequences: vec!["records the attributed repository delta".into()],
        source_basis: vec![baseline.repository_source.identity()],
        effect_categories: vec![EngineeringEffectCategory::ImplementationInternal],
        relationship: EngineeringChoiceRelationship::Independent,
        evidence_state: EngineeringChoiceEvidenceState::Sufficient,
    }];
    let material_boundary_review = EngineeringEffectCategory::ALL
        .into_iter()
        .map(|effect_category| MaterialBoundaryReview {
            reviewed_outcomes: vec![format!(
                "Fixture observable behavior within {effect_category:?}"
            )],
            effect_category,
            conclusion: if effect_category == EngineeringEffectCategory::ImplementationInternal {
                MaterialBoundaryConclusion::RepresentedByChoices {
                    choice_ids: vec!["bounded-repository-outcome".into()],
                }
            } else {
                MaterialBoundaryConclusion::NoIndependentFork {
                    basis: volicord_inquiry::NoIndependentForkBasis::OutsideAffectedScope,
                    rationale: "the fixture has no separate outcome in this category".into(),
                }
            },
            source_basis: vec![baseline.repository_source.identity()],
        })
        .collect();
    let discovery =
        operations.record_engineering_choice_discovery(EngineeringChoiceDiscoveryDraft {
            interaction_review: outside_interactions(baseline.repository_source.identity()),
            project_id,
            goal_context_id,
            baseline_analysis_snapshot_id: baseline.identity,
            session: "grounded-checkpoint-fixture".into(),
            source_operation: "engineering-choice-discovery".into(),
            summary: "one bounded repository choice".into(),
            choices,
            material_boundary_review,
        })?;
    let review = operations.record_materiality_review(MaterialityReviewDraft {
        project_id,
        goal_context_id,
        baseline_analysis_snapshot_id: baseline.identity,
        session: "grounded-checkpoint-fixture".into(),
        source_operation: "pre-work-review".into(),
        rationale: "repository-scoped fixture has no unresolved user-owned outcome".into(),
        behavioral_context_basis: volicord_operations::BehavioralContextBasis {
            context_item_ids: Vec::new(),
            completeness_rationale: "this fixture uses no consequential non-Goal Context".into(),
        },
        learning_participation: volicord_operations::LearningParticipation::Inactive,
        engineering_choice_discovery_candidate_id: discovery.discovery_candidate_id,
        dimensions: vec![MaterialityDimension {
            learning_authority: volicord_inquiry::LearningAuthorityAssessment::Inactive,
            dimension_id: "bounded-repository-outcome".into(),
            discovered_choice_ids: vec!["bounded-repository-outcome".into()],
            summary: "bounded repository behavior".into(),
            affected_scope: vec!["repository".into()],
            material_consequences: vec!["records the attributed repository delta".into()],
            observable_signals: Vec::new(),
            ownership: MaterialOutcomeOwnershipAssessment {
                discretion_counterfactuals: ["record", "omit"].into_iter().map(|alternative| volicord_operations::ImplementationDiscretionCounterfactual {
                    choice_id: "bounded-repository-outcome".into(), alternative_id: alternative.into(), externally_observable: false,
                    observation_rationale: "Repository observation mechanically determines the attributed delta.".into(),
                    source_id: baseline.repository_source.identity(),
                    source_supported_boundary: "Current repository delta leaves no discretionary product behavior.".into(),
                }).collect(),
                materially_varying_outcomes: vec!["the repository-observed bounded delta".into()],
                contains_user_owned_outcome: false,
                user_owned_outcomes: Vec::new(),
                rationale: "the outcome is mechanically established by repository evidence".into(),
                bounded_implementation_discretion_rationale: Some(
                    "no product-policy selection remains after the repository fact".into(),
                ),
                source_basis: vec![baseline.repository_source.identity()],
            },
            alternative_accounting: vec![
                DiscoveredAlternativeAccounting {
                    choice_id: "bounded-repository-outcome".into(),
                    alternative_id: "record".into(),
                    resolution: DiscoveredAlternativeResolution::Selected,
                    rationale: "repository evidence requires recording the attributed delta".into(),
                    source_basis: vec![baseline.repository_source.identity()],
                },
                DiscoveredAlternativeAccounting {
                    choice_id: "bounded-repository-outcome".into(),
                    alternative_id: "omit".into(),
                    resolution:
                        DiscoveredAlternativeResolution::EliminatedByRepositoryOrEnvironmentFact,
                    rationale: "the observed delta makes omission mechanically incorrect".into(),
                    source_basis: vec![baseline.repository_source.identity()],
                },
            ],
            disposition: MaterialityDisposition::RepositoryOrEnvironmentFact,
            basis: WorkAuthorityBasis {
                kinds: vec![WorkAuthorityBasisKind::RepositoryOrEnvironmentFact],
                summary: "retained pre-work repository observation".into(),
                authority_counterfactual:
                    "The repository fact selects the only supported bounded outcome.".into(),
                exact_authority: Some(volicord_operations::ExactAuthoritySufficiency {
                    source_evidence: vec![volicord_operations::AuthoritySourceEvidence {
                        source_id: baseline.repository_source.identity(), role: volicord_operations::AuthoritySourceRole::UniqueMechanicalFact,
                        rationale: "The observed current repository delta mechanically fixes the attributed paths.".into(),
                    }],
                    covered_outcome: "the complete bounded repository outcome".into(),
                    unique_outcome_rationale:
                        "the observed repository shape makes only this outcome mechanically valid"
                            .into(),
                }),
                source_basis: vec![baseline.repository_source.identity()],
                contract_basis: Vec::new(),
                decision_basis: Vec::new(),
                research_basis: Vec::new(),
                explicit_delegation: None,
            },
            learning_value: volicord_operations::LearningValueAssessment::Routine {
                rationale: "the repository fact has no learning fork".into(),
            },
        }],
    })?;
    operations.bind_executable_work_scope(
        project_id,
        goal_context_id,
        baseline.identity,
        review.review_candidate_id,
        ApplicabilityScope {
            paths: vec![
                "src".into(),
                "README.md".into(),
                "pyproject.toml".into(),
                "draft.rs".into(),
            ],
            components: Vec::new(),
            work_contexts: Vec::new(),
        },
        coupled_artifact_review(&["src", "README.md", "pyproject.toml", "draft.rs"]),
    )?;
    Ok(())
}

#[cfg(unix)]
#[test]
fn repository_bound_project_resolution_is_normalized_explicit_and_read_only(
) -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::symlink;

    let (temporary, operations, repository) = fixture()?;
    let runtime_root = operations.layout().root().to_path_buf();
    let canonical_store = operations.layout().canonical_store();

    assert!(!runtime_root.exists());
    assert_eq!(
        operations.resolve_project(&repository)?,
        ProjectResolution::NotFound {
            canonical_repository_path: fs::canonicalize(&repository)?,
        }
    );
    assert!(!runtime_root.exists());
    for runtime_state in [
        canonical_store.clone(),
        operations.layout().candidate_store(),
        operations.layout().privacy_store(),
        operations.layout().guarded_store(),
        operations.layout().forgetting_store(),
        operations.layout().derived_dir(),
        operations.layout().artifacts_dir(),
    ] {
        assert!(
            !runtime_state.exists(),
            "{} was created",
            runtime_state.display()
        );
    }

    let initialized = operations.initialize_project("Bound", Some(&repository))?;
    let bound = initialized.binding.ok_or("Project was not bound")?;
    let before_resolution = operations.canonical_basis(initialized.project.id)?;
    let store_bytes_before_resolution = fs::read(&canonical_store)?;

    let unbound_repository = temporary.path().join("unbound-repository");
    fs::create_dir(&unbound_repository)?;
    assert_eq!(
        operations.resolve_project(&unbound_repository)?,
        ProjectResolution::NotFound {
            canonical_repository_path: fs::canonicalize(&unbound_repository)?,
        }
    );
    assert_eq!(store_bytes_before_resolution, fs::read(&canonical_store)?);

    let alias = temporary.path().join("repository-alias");
    symlink(&repository, &alias)?;
    let resolved = operations.resolve_project(&alias)?;
    let ProjectResolution::Found { project, binding } = resolved else {
        return Err("bound repository was not resolved".into());
    };
    assert_eq!(project, initialized.project);
    assert_eq!(binding, bound);
    assert_eq!(
        binding.binding.absolute_path,
        fs::canonicalize(&repository)?
    );

    let after_resolution = operations.canonical_basis(initialized.project.id)?;
    assert_eq!(before_resolution, after_resolution);
    assert_eq!(store_bytes_before_resolution, fs::read(&canonical_store)?);
    Ok(())
}

#[cfg(target_os = "linux")]
fn initialize_git(repository: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    for arguments in [
        vec!["init", "--quiet"],
        vec!["config", "user.email", "fixture@example.invalid"],
        vec!["config", "user.name", "Volicord Fixture"],
        vec!["add", "."],
        vec!["commit", "--quiet", "-m", "fixture baseline"],
    ] {
        if !Command::new("git")
            .arg("-C")
            .arg(repository)
            .args(arguments)
            .status()?
            .success()
        {
            return Err("Git fixture setup failed".into());
        }
    }
    Ok(())
}

#[test]
fn project_analysis_recall_and_portable_io_use_current_owners(
) -> Result<(), Box<dyn std::error::Error>> {
    let (temporary, operations, repository) = fixture()?;
    let initialized = operations.initialize_project("Fixture", Some(&repository))?;
    assert!(initialized.binding.is_some());

    let analysis = operations.analyze(initialized.project.id, Vec::new())?;
    assert!(matches!(
        analysis.state,
        OperationState::Succeeded | OperationState::Partial
    ));
    let analysis_value = analysis.value.as_ref().ok_or("missing analysis value")?;
    assert!(analysis_value
        .stored_at
        .starts_with(operations.layout().analysis_dir()));
    assert!(!analysis_value.analysis.inventory.entries.is_empty());
    let rust_structural = analysis_value.analysis.capabilities.iter().find(|report| {
        report.language == Some(Language::Rust) && report.capability == Capability::Structural
    });
    assert!(rust_structural.is_some_and(|report| {
        matches!(
            report.state,
            CapabilityState::Available | CapabilityState::Partial
        ) && report.coverage.covered_entity_count > 0
            && report.adapter.is_some()
            && report.analyzer.is_some()
    }));
    let cargo_ecosystem = analysis_value.analysis.capabilities.iter().find(|report| {
        report.language == Some(Language::Rust) && report.capability == Capability::Ecosystem
    });
    assert!(cargo_ecosystem.is_some_and(|report| {
        matches!(
            report.state,
            CapabilityState::Available | CapabilityState::Partial
        ) && !report.coverage.included.is_empty()
            && report.usable_remainder.is_some()
    }));
    let rust_semantic = analysis_value.analysis.capabilities.iter().find(|report| {
        report.language == Some(Language::Rust) && report.capability == Capability::Semantic
    });
    assert!(rust_semantic.is_some_and(|report| {
        matches!(
            report.state,
            CapabilityState::Available | CapabilityState::Partial
        ) && report.coverage.covered_relation_count > 0
            && report.analyzer.as_ref().is_some_and(|analyzer| {
                analyzer.name == "volicord-source-semantic-index" && analyzer.version == "8"
            })
    }));
    assert!(!analysis_value.analysis.semantic_results.is_empty());

    let before = operations.canonical_basis(initialized.project.id)?;
    let recall = operations.recall(initialized.project.id)?;
    assert_eq!(recall.project_id, initialized.project.id);
    let after = operations.canonical_basis(initialized.project.id)?;
    assert_eq!(
        before.stable_ordering_identity,
        after.stable_ordering_identity
    );

    let bundle = temporary.path().join("fixture.volicord.json");
    let exported = operations.export_bundle(initialized.project.id, &bundle)?;
    assert_eq!(exported.project_id, initialized.project.id);
    assert!(bundle.is_file());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn clean_git_baseline_attributes_a_later_changed_file() -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    initialize_git(&repository)?;
    let project = operations
        .initialize_project("Clean Git Fixture", Some(&repository))?
        .project;
    let (goal, baseline) = goal_and_baseline(&operations, project.id)?;
    fs::write(
        repository.join("src/lib.rs"),
        "pub fn changed() -> u32 { 43 }\n",
    )?;

    let checkpoint =
        operations.record_grounded_checkpoint(grounded_draft(project.id, goal, baseline))?;
    assert_eq!(checkpoint.changed_paths, ["src/lib.rs"]);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn resumed_pre_write_baseline_attributes_source_document_and_configuration_without_python_caches(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    initialize_git(&repository)?;
    let project = operations
        .initialize_project("Resume attribution fixture", Some(&repository))?
        .project;
    let goal = operations.record_current_host_user_context(
        project.id,
        "codex".into(),
        "fresh-resume-attribution".into(),
        "Continue the bounded repository work".into(),
        ContextItemRole::Goal,
        "Continue the bounded repository work".into(),
    )?;

    let ProjectResolution::Found {
        project: resolved, ..
    } = operations.resolve_project(&repository)?
    else {
        return Err("fresh resume did not resolve the existing Project".into());
    };
    assert_eq!(resolved.id, project.id);
    assert_eq!(
        operations.recall(resolved.id)?.goals_and_why[0].statement,
        "Continue the bounded repository work"
    );
    let baseline = operations
        .analyze(resolved.id, Vec::new())?
        .value
        .ok_or("resume baseline analysis has no value")?
        .analysis;
    record_ready_review(&operations, resolved.id, goal.context_item_id, &baseline)?;

    fs::write(
        repository.join("src/lib.rs"),
        "pub fn resumed() -> u32 { 43 }\n",
    )?;
    fs::write(repository.join("README.md"), "# Resumed work\n")?;
    fs::write(
        repository.join("pyproject.toml"),
        "[tool.pytest.ini_options]\n",
    )?;
    fs::create_dir_all(repository.join(".pytest_cache/v/cache"))?;
    fs::write(repository.join(".pytest_cache/v/cache/nodeids"), "[]\n")?;
    fs::create_dir_all(repository.join(".mypy_cache/3.12"))?;
    fs::write(repository.join(".mypy_cache/3.12/module.json"), "{}\n")?;
    fs::create_dir_all(repository.join(".venv/lib/python3.12/site-packages/demo"))?;
    fs::write(
        repository.join(".venv/lib/python3.12/site-packages/demo/__init__.py"),
        "def generated_environment_code(): pass\n",
    )?;
    fs::create_dir_all(repository.join(".ruff_cache/0.9.1"))?;
    fs::write(repository.join(".ruff_cache/0.9.1/cache-key"), "cache\n")?;

    let checkpoint = operations.record_grounded_checkpoint(grounded_draft(
        resolved.id,
        goal.context_item_id,
        baseline.identity,
    ))?;
    assert_eq!(
        checkpoint.changed_paths,
        ["README.md", "pyproject.toml", "src/lib.rs"]
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn generated_python_cache_only_activity_has_no_meaningful_checkpoint_changed_path(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    initialize_git(&repository)?;
    let project = operations
        .initialize_project("Cache-only attribution fixture", Some(&repository))?
        .project;
    let (goal, baseline) = goal_and_baseline(&operations, project.id)?;

    fs::create_dir_all(repository.join(".pytest_cache/v/cache"))?;
    fs::write(repository.join(".pytest_cache/v/cache/nodeids"), "[]\n")?;
    fs::create_dir_all(repository.join(".mypy_cache/3.12"))?;
    fs::write(repository.join(".mypy_cache/3.12/module.json"), "{}\n")?;
    fs::create_dir_all(repository.join(".venv/lib/python3.12/site-packages/demo"))?;
    fs::write(
        repository.join(".venv/lib/python3.12/site-packages/demo/__init__.py"),
        "def generated_environment_code(): pass\n",
    )?;
    fs::create_dir_all(repository.join(".ruff_cache/0.9.1"))?;
    fs::write(repository.join(".ruff_cache/0.9.1/cache-key"), "cache\n")?;

    let checkpoint =
        operations.record_grounded_checkpoint(grounded_draft(project.id, goal, baseline))?;
    assert!(checkpoint.changed_paths.is_empty());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn unchanged_pre_existing_dirty_path_is_not_current_work() -> Result<(), Box<dyn std::error::Error>>
{
    let (_temporary, operations, repository) = fixture()?;
    initialize_git(&repository)?;
    let project = operations
        .initialize_project("Dirty Git Fixture", Some(&repository))?
        .project;
    fs::write(repository.join("src/lib.rs"), "pub fn dirty_before() {}\n")?;
    let (goal, baseline) = goal_and_baseline(&operations, project.id)?;

    let checkpoint =
        operations.record_grounded_checkpoint(grounded_draft(project.id, goal, baseline))?;
    assert!(checkpoint.changed_paths.is_empty());
    assert_eq!(checkpoint.pre_existing_dirty_paths, ["src/lib.rs"]);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn pre_existing_tracked_path_changed_again_is_bounded_repository_delta(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    initialize_git(&repository)?;
    let project = operations
        .initialize_project("Tracked Baseline Delta Fixture", Some(&repository))?
        .project;
    fs::write(repository.join("src/lib.rs"), "pub fn dirty_before() {}\n")?;
    let (goal, baseline) = goal_and_baseline(&operations, project.id)?;
    fs::write(repository.join("src/lib.rs"), "pub fn changed_again() {}\n")?;

    let checkpoint =
        operations.record_grounded_checkpoint(grounded_draft(project.id, goal, baseline))?;
    assert_eq!(checkpoint.pre_existing_dirty_paths, ["src/lib.rs"]);
    assert_eq!(checkpoint.changed_paths, ["src/lib.rs"]);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn pre_existing_untracked_path_changed_again_is_bounded_repository_delta(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    initialize_git(&repository)?;
    let project = operations
        .initialize_project("Untracked Baseline Delta Fixture", Some(&repository))?
        .project;
    fs::write(repository.join("draft.rs"), "fn first_untracked() {}\n")?;
    let (goal, baseline) = goal_and_baseline(&operations, project.id)?;
    fs::write(repository.join("draft.rs"), "fn changed_untracked() {}\n")?;

    let checkpoint =
        operations.record_grounded_checkpoint(grounded_draft(project.id, goal, baseline))?;
    assert_eq!(checkpoint.pre_existing_dirty_paths, ["draft.rs"]);
    assert_eq!(checkpoint.changed_paths, ["draft.rs"]);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn unrelated_clean_path_remains_attributable_with_unchanged_dirty_path(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    initialize_git(&repository)?;
    let project = operations
        .initialize_project("Mixed Dirty Fixture", Some(&repository))?
        .project;
    fs::write(repository.join("src/lib.rs"), "pub fn dirty_before() {}\n")?;
    let (goal, baseline) = goal_and_baseline(&operations, project.id)?;
    fs::write(repository.join("src/new.rs"), "pub fn bounded_work() {}\n")?;

    let checkpoint =
        operations.record_grounded_checkpoint(grounded_draft(project.id, goal, baseline))?;
    assert_eq!(checkpoint.changed_paths, ["src/new.rs"]);
    Ok(())
}

#[test]
fn non_git_repository_keeps_snapshot_delta_attribution() -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    let project = operations
        .initialize_project("Non-Git Fixture", Some(&repository))?
        .project;
    let (goal, baseline) = goal_and_baseline(&operations, project.id)?;
    fs::write(
        repository.join("src/lib.rs"),
        "pub fn non_git_change() {}\n",
    )?;

    let checkpoint =
        operations.record_grounded_checkpoint(grounded_draft(project.id, goal, baseline))?;
    assert_eq!(checkpoint.changed_paths, ["src/lib.rs"]);
    Ok(())
}

#[test]
fn exact_current_host_goal_context_round_trips_through_recall(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    let initialized = operations.initialize_project("Context Fixture", Some(&repository))?;
    let user_turn = "The current goal is to expose exact user context to Recall.";
    let statement = "expose exact user context to Recall";
    let recorded = operations.record_current_host_user_context(
        initialized.project.id,
        "codex".into(),
        "session-context-fixture".into(),
        user_turn.into(),
        ContextItemRole::Goal,
        statement.into(),
    )?;
    let canonical = operations.canonical_basis(initialized.project.id)?;
    let item = canonical
        .context_items
        .iter()
        .find(|item| item.id == recorded.context_item_id)
        .ok_or("recorded Context Item is missing")?;
    assert_eq!(item.statement, statement);
    assert_eq!(item.source_basis, vec![recorded.source_id]);
    let source = canonical
        .sources
        .iter()
        .find(|source| source.source.id == recorded.source_id)
        .ok_or("recorded user Source is missing")?;
    assert_eq!(source.source.actor.kind, PrincipalKind::User);
    assert!(matches!(
        source.source.payload,
        SourcePayload::CurrentHostUserTurn { ref turn, .. } if turn == user_turn
    ));
    assert_eq!(
        operations.recall(initialized.project.id)?.goals_and_why[0].statement,
        statement
    );

    let before = operations
        .canonical_basis(initialized.project.id)?
        .sources
        .len();
    let error = operations
        .record_current_host_user_context(
            initialized.project.id,
            "codex".into(),
            "session-context-fixture".into(),
            "The user stated only this sentence.".into(),
            ContextItemRole::Goal,
            "Agent-authored text outside the user turn".into(),
        )
        .expect_err("non-verbatim agent text must be rejected");
    assert!(error.message().contains("occur verbatim"));
    assert_eq!(
        operations
            .canonical_basis(initialized.project.id)?
            .sources
            .len(),
        before
    );
    Ok(())
}

#[test]
fn grounded_checkpoint_rejects_passed_verification_without_exact_invocation_before_mutation(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    let project = operations
        .initialize_project("Verification Fixture", Some(&repository))?
        .project;
    let before = operations.canonical_basis(project.id)?;
    let error = operations
        .record_grounded_checkpoint(GroundedCheckpointDraft {
            verification_basis: volicord_inquiry::CheckpointVerificationBasis::OrdinaryChange,
            project_id: project.id,
            goal_context_id: ContextItemId::from_bytes([91; 16]),
            baseline_analysis_snapshot_id: AnalysisSnapshotId::from_hex(&"00".repeat(32))?,
            kind: CheckpointKind::Handoff,
            work_state: WorkState::Paused,
            state_change: None,
            applied_decisions: Vec::new(),
            decision_components: Vec::new(),
            work_contexts: Vec::new(),
            met_revisit_triggers: Vec::new(),
            verification: vec![CommandVerificationDraft {
                captured_source_id: None,
                state: VerificationState::Passed,
                command_label: Some("focused verification".into()),
                command_invocation: None,
                exit_code: None,
                termination: None,
                outcome: None,
            }],
            known_limits: Vec::new(),
            non_goals: Vec::new(),
            next_step: "Run an actual verification command".into(),
            handoff_to: Some("next Codex session".into()),
        })
        .expect_err("passed verification without exact invocation must be rejected");
    assert!(error.message().contains("exact command invocation"));
    assert_eq!(operations.canonical_basis(project.id)?, before);
    Ok(())
}

#[test]
fn repository_failure_degrades_health_without_canonical_loss(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    let initialized = operations.initialize_project("Fixture", Some(&repository))?;
    fs::remove_dir_all(&repository)?;

    assert!(operations
        .analyze(initialized.project.id, Vec::new())
        .is_err());
    let canonical = operations.canonical_basis(initialized.project.id)?;
    assert_eq!(canonical.project.display_name, "Fixture");
    let health = operations.health(Some(initialized.project.id));
    assert_eq!(health.state, HealthState::Degraded);
    assert_eq!(health.repository_available, Some(false));
    Ok(())
}

#[test]
fn viewer_snapshot_publication_is_absolute_atomic_no_replace_and_noncanonical(
) -> Result<(), Box<dyn std::error::Error>> {
    let (temporary, operations, repository) = fixture()?;
    let project = operations
        .initialize_project("Snapshot publication", Some(&repository))?
        .project
        .id;
    let canonical_before = operations.canonical_basis(project)?;
    let destination = temporary.path().join("shared/viewer-snapshot.html");
    let html = "<!doctype html><html><body>read-only snapshot</body></html>";

    let published = operations.publish_viewer_snapshot(
        html,
        &destination,
        project,
        &volicord_projections::canonical_read_fingerprint(&canonical_before),
        &[],
        &[],
    )?;
    assert_eq!(published.destination, destination);
    assert_eq!(published.bytes, html.len() as u64);
    assert_eq!(fs::read_to_string(&destination)?, html);
    assert_eq!(operations.canonical_basis(project)?, canonical_before);

    let replacement = operations
        .publish_viewer_snapshot(
            "replacement",
            &destination,
            project,
            &volicord_projections::canonical_read_fingerprint(&canonical_before),
            &[],
            &[],
        )
        .expect_err("snapshot publication must not replace an existing file");
    assert!(replacement
        .message()
        .contains("publication destination already exists"));
    assert_eq!(fs::read_to_string(&destination)?, html);

    let relative = operations
        .publish_viewer_snapshot(
            html,
            Path::new("viewer-snapshot.html"),
            project,
            &volicord_projections::canonical_read_fingerprint(&canonical_before),
            &[],
            &[],
        )
        .expect_err("relative snapshot destination must be rejected");
    assert!(relative.message().contains("must be absolute"));
    assert_eq!(operations.canonical_basis(project)?, canonical_before);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn child_process_preserves_complete_streams_exit_and_duration(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, _repository) = fixture()?;
    let result = operations.run_child(
        "/bin/sh",
        [
            OsString::from("-c"),
            OsString::from("printf stdout; printf stderr >&2; exit 7"),
        ],
        None,
        vec!["fixture-command".into()],
        Duration::from_secs(2),
        CancellationFlag::default(),
    )?;
    assert_eq!(result.state, OperationState::Failed);
    assert!(result.duration_micros > 0);
    let value = result.value.as_ref().ok_or("missing child observation")?;
    assert_eq!(value.termination, ProcessTermination::ExitCode(7));
    assert_eq!(value.cleanup, ProcessTreeCleanup::NotRequired);
    assert_eq!(fs::read(value.stdout.path())?, b"stdout");
    assert_eq!(fs::read(value.stderr.path())?, b"stderr");
    assert_eq!(value.stdout.bytes(), 6);
    assert_eq!(value.stderr.bytes(), 6);
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn child_with_zero_exit_and_forced_descendant_cleanup_is_indeterminate(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, _repository) = fixture()?;
    let result = operations.run_child(
        "/bin/sh",
        [
            OsString::from("-c"),
            OsString::from("sleep 10 & printf started"),
        ],
        None,
        vec!["fixture-command".into()],
        Duration::from_secs(2),
        CancellationFlag::default(),
    )?;
    let value = result.value.ok_or("missing child observation")?;
    assert_eq!(result.state, OperationState::Indeterminate);
    assert_eq!(value.termination, ProcessTermination::ExitCode(0));
    assert_eq!(value.cleanup, ProcessTreeCleanup::Confirmed);
    assert_eq!(fs::read(value.stdout.path())?, b"started");
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn timeout_detection_remains_separate_from_confirmed_termination(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, _repository) = fixture()?;
    let result = operations.run_child(
        "/bin/sh",
        [
            OsString::from("-c"),
            OsString::from("printf partial; sleep 5"),
        ],
        None,
        vec!["timeout-fixture".into()],
        Duration::from_millis(20),
        CancellationFlag::default(),
    )?;
    assert_eq!(result.state, OperationState::TimedOut);
    let value = result.value.as_ref().ok_or("missing child observation")?;
    assert!(value.timeout_detected);
    assert_ne!(value.termination, ProcessTermination::Unknown);
    assert_eq!(fs::read(value.stdout.path())?, b"partial");
    Ok(())
}

#[test]
fn unsupported_repair_scope_fails_without_impersonating_canonical_repair(
) -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    let initialized = operations.initialize_project("Fixture", Some(&repository))?;
    let error = operations
        .repair(initialized.project.id, "canonical", Vec::new())
        .expect_err("canonical repair must not be claimed");
    assert!(error.message().contains("unsupported repair scope"));
    Ok(())
}

#[test]
fn project_ids_remain_path_independent() -> Result<(), Box<dyn std::error::Error>> {
    let (_temporary, operations, repository) = fixture()?;
    let initialized = operations.initialize_project("Fixture", Some(&repository))?;
    assert_ne!(initialized.project.id, ProjectId::from_bytes([0; 16]));
    assert!(!initialized
        .project
        .id
        .to_string()
        .contains(repository.to_string_lossy().as_ref()));
    Ok(())
}

fn outside_interactions(
    source: volicord_context::SourceId,
) -> Vec<volicord_inquiry::InteractionReview> {
    volicord_inquiry::InteractionAxis::ALL.into_iter().map(|axis| volicord_inquiry::InteractionReview {
        axis,
        outcomes: vec![volicord_inquiry::InteractionOutcome {
            outcome_id: format!("fixture-{axis:?}"),
            scenario: format!("The isolated fixture does not change {axis:?}; its tested authority dimension is bounded separately"),
            credible_outcomes: vec![volicord_inquiry::InteractionResult { result_id: "unchanged".into(), description: "Existing fixture interaction behavior is preserved".into() }],
            affected_choice_ids: vec![],
            conclusion: volicord_inquiry::InteractionConclusion::NoIndependentFork {
                result_id: "unchanged".into(),
                basis: volicord_inquiry::NoIndependentForkBasis::OutsideAffectedScope,
                rationale: "The fixture Source bounds this test to its declared isolated choice; interactions are unchanged".into(),
            },
            source_basis: vec![source],
        }],
    }).collect()
}

#[path = "support/reading_fixture.rs"]
#[allow(dead_code)]
mod evidence_fixture;

#[test]
fn retained_work_evidence_is_recoverable_in_revision_bound_parts(
) -> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{json, Value};
    use volicord_operations::EvidenceDetailRequest;
    let mut scenario: Value = serde_json::from_str(evidence_fixture::SCENARIO)?;
    let exact = "한글🙂\"\\\n".repeat(700);
    scenario["prior_checkpoint_count"] = json!(0);
    scenario["later_checkpoint_count"] = json!(0);
    scenario["unassociated_checkpoint"] = json!(false);
    scenario["works"][0]["checkpoints"] = json!([scenario["works"][0]["checkpoints"][0].clone()]);
    scenario["works"][0]["checkpoints"][0]["state_change"] = json!(exact);
    scenario["works"][0]["checkpoints"][0]["outcome"] = json!(exact);
    let works = scenario["works"].as_array_mut().ok_or("works")?;
    let large = works.remove(0);
    works.push(large);
    let f = evidence_fixture::fixture_scenario(scenario)?;
    let cp = f
        .operations
        .canonical_basis(f.project)?
        .checkpoint_history
        .into_iter()
        .find(|cp| cp.state_change.as_deref() == Some(exact.as_str()))
        .ok_or("large checkpoint")?;
    let before = f.operations.canonical_basis(f.project)?;
    let recall = volicord_operations::resume_brief_json(
        &f.operations.recall(f.project)?,
        "en",
        volicord_projections::FixedLocale::English,
    );
    assert!(recall.to_string().contains("serialized_byte_budget"));
    for (field,expected) in [("state_change",json!(exact)),("verification",json!(cp.verification.iter().map(|v|json!({"state":"passed","source_id":v.source_id.map(|s|s.to_string()),"outcome":v.outcome,"scoped_run":v.scoped_run})).collect::<Vec<_>>()))] {
        let mut r = EvidenceDetailRequest {record_kind:"checkpoint".into(),record_id:cp.id.to_string(),revision:cp.revision,field:field.into(),offset:0,expected_fingerprint:None,work_item_id:cp.work_item_id};
        let mut recovered=String::new();
        let mut reads=0;
        loop {
            // Reopen Operations for every request to prove persistence/readback.
            let page=LocalOperations::new(f.operations.layout().clone()).canonical_evidence_detail(f.project,&r)?;
            assert_eq!(page,f.operations.canonical_evidence_detail(f.project,&r)?);
            assert_eq!(page["revision"],cp.revision);
            assert_eq!(page["metadata"]["work_item_id"],json!(cp.work_item_id.map(|id|id.to_string())));
            assert!(page.to_string().len()<8*1024);
            recovered.push_str(page["chunk"].as_str().ok_or("chunk")?);
            reads+=1;
            let Some(next)=page["next_offset"].as_u64() else { assert_eq!(page["state"],"complete");break; };
            assert_eq!(page["remaining_utf8_bytes"].as_u64(),Some(page["total_utf8_bytes"].as_u64().ok_or("total")?-next));
            r.offset=usize::try_from(next)?;
            r.expected_fingerprint=page["fingerprint"].as_str().map(str::to_owned);
        }
        assert!(reads>2);
        assert_eq!(serde_json::from_str::<Value>(&recovered)?,expected);
        let foreign=f.operations.initialize_project("Foreign detail",None)?.project.id;
        assert_eq!(f.operations.canonical_evidence_detail(foreign,&r)?["state"],"unavailable");
        r.work_item_id=Some(ContextItemId::from_bytes([255;16]));
        assert!(f.operations.canonical_evidence_detail(f.project,&r).is_err());
    }
    let mut offset = 0;
    let mut fingerprint = None;
    let mut identities = std::collections::BTreeSet::new();
    loop {
        let page =
            f.operations
                .canonical_inspection_page(f.project, offset, fingerprint.as_deref())?;
        for record in page["records"].as_array().ok_or("records")? {
            assert!(identities.insert(record["identity"].as_str().ok_or("identity")?.to_owned()));
        }
        let Some(next) = page["next_offset"].as_u64() else {
            assert_eq!(
                identities.len(),
                page["total_count"].as_u64().ok_or("count")? as usize
            );
            break;
        };
        offset = next as usize;
        fingerprint = page["fingerprint"].as_str().map(str::to_owned);
    }
    assert!(identities.contains(&cp.id.to_string()));
    assert_eq!(before, f.operations.canonical_basis(f.project)?);
    Ok(())
}

#[test]
fn exact_candidate_detail_reads_recover_retained_summary_and_refuse_deleted_revisions(
) -> Result<(), Box<dyn std::error::Error>> {
    use serde_json::Value;
    use volicord_context::{Clock, Principal, PrincipalKind, SystemClock};
    use volicord_inquiry::*;
    use volicord_operations::EvidenceDetailRequest;
    let (_root, operations, _repo) = fixture()?;
    let project = operations
        .initialize_project("Candidate detail", None)?
        .project
        .id;
    let source =
        operations.record_user_source(project, "test".into(), "session".into(), "source".into())?;
    let summary = "Retained bounded observation 한글🙂 ".repeat(90);
    let draft = CandidateDraft {
        project_id: project,
        kind: CandidateKind::Observation,
        collection_mode: CandidateCollectionMode::Automatic,
        origin: CandidateOrigin {
            actor: Principal {
                kind: PrincipalKind::Agent,
                identity: "test".into(),
            },
            subsystem: "test".into(),
            session: None,
            provenance_summary: "synthetic readback".into(),
        },
        collection_scope: CandidateCollectionScope {
            project_id: project,
            session: None,
            source_operation: None,
            candidate_kind: CandidateKind::Observation,
        },
        observation_basis: CandidateObservationBasis {
            source_basis: vec![
                operations
                    .canonical_basis(project)?
                    .sources
                    .iter()
                    .find(|s| s.source.id.to_string() == source.identity)
                    .ok_or("source")?
                    .source
                    .id,
            ],
            repository_snapshot: None,
            analysis_snapshot: None,
            execution: None,
            host_turn: None,
            other: None,
        },
        observed_at: SystemClock.now()?,
        retention: CandidateRetention {
            retained_until: None,
            basis: "test retention".into(),
        },
        content: CandidateContent {
            bounded_summary: summary.clone(),
            question: None,
            engineering_choice_discovery: None,
            materiality_review: None,
            learning_deliberation: None,
        },
    };
    let SubmissionOutcome::Stored(candidate) = operations.submit_candidate(draft.clone())? else {
        return Err("candidate disabled".into());
    };
    let mut request = EvidenceDetailRequest {
        record_kind: "candidate".into(),
        record_id: candidate.id.to_string(),
        revision: candidate.revision,
        field: "summary".into(),
        offset: 0,
        expected_fingerprint: None,
        work_item_id: None,
    };
    let mut recovered = String::new();
    loop {
        let page = operations.candidate_evidence_detail(project, candidate.id, &request)?;
        recovered.push_str(page["chunk"].as_str().ok_or("chunk")?);
        let Some(next) = page["next_offset"].as_u64() else {
            break;
        };
        request.offset = next as usize;
        request.expected_fingerprint = page["fingerprint"].as_str().map(str::to_owned);
    }
    assert_eq!(serde_json::from_str::<Value>(&recovered)?, summary);
    operations.delete_candidate(project, candidate.id, "explicit test deletion")?;
    let page = operations.candidate_evidence_detail(project, candidate.id, &request)?;
    assert_eq!(page["state"], "unavailable");
    assert!(page.get("chunk").is_none());
    let cleaned = operations.inspect_workflow_candidate(project, candidate.id)?;
    request.revision = cleaned.revision;
    request.offset = 0;
    request.expected_fingerprint = None;
    let deleted = operations.candidate_evidence_detail(project, candidate.id, &request)?;
    assert_eq!(deleted["metadata"]["content_omission"], "retentioncleaned");
    let mut expired_draft = draft;
    expired_draft.observed_at = volicord_context::TimestampMicros::from_unix_micros(1);
    expired_draft.retention.retained_until =
        Some(volicord_context::TimestampMicros::from_unix_micros(2));
    let SubmissionOutcome::Stored(expired) = operations.submit_candidate(expired_draft)? else {
        return Err("expired Candidate disabled".into());
    };
    let before_expiry_read = operations.candidate_basis(project)?;
    request.record_id = expired.id.to_string();
    request.revision = expired.revision;
    let unavailable = operations.candidate_evidence_detail(project, expired.id, &request)?;
    assert_eq!(unavailable["state"], "unavailable");
    assert_eq!(
        unavailable["metadata"]["content_omission"],
        "retentionexpired"
    );
    assert!(unavailable.get("chunk").is_none());
    assert_eq!(before_expiry_read, operations.candidate_basis(project)?);
    Ok(())
}

#[test]
fn evidence_detail_preserves_source_failure_forgetting_and_unretained_body_states(
) -> Result<(), Box<dyn std::error::Error>> {
    use serde_json::{json, Value};
    use volicord_context::CanonicalRecordId;
    use volicord_operations::EvidenceDetailRequest;
    let f = evidence_fixture::fixture()?;
    let before = f.operations.canonical_basis(f.project)?;
    let cp = before
        .checkpoint_history
        .iter()
        .find(|cp| cp.verification.iter().any(|v| v.source_id.is_some()))
        .ok_or("verification checkpoint")?;
    let source = cp.verification[0].source_id.ok_or("command Source")?;
    let mut request = EvidenceDetailRequest {
        record_kind: "checkpoint".into(),
        record_id: cp.id.to_string(),
        revision: cp.revision,
        field: "verification".into(),
        offset: 0,
        expected_fingerprint: None,
        work_item_id: cp.work_item_id,
    };
    let original = f
        .operations
        .canonical_evidence_detail(f.project, &request)?;
    assert_eq!(original["metadata"]["retained_state"], "retained");
    let expected_chunk = original["chunk"].clone();
    for state in ["unavailable", "stale", "unknown", "available"] {
        Connection::open(f.operations.layout().canonical_store())?.execute(
            "UPDATE sources SET availability=?1 WHERE id=?2",
            rusqlite::params![state, source.as_bytes().as_slice()],
        )?;
        let reopened = LocalOperations::new(f.operations.layout().clone());
        let page = reopened.canonical_evidence_detail(f.project, &request)?;
        assert_eq!(page["metadata"]["source_status"][0]["availability"], state);
        assert_eq!(page["chunk"], expected_chunk);
        assert_eq!(
            page["metadata"]["original_source_truncation"],
            "unobservable"
        );
        assert_eq!(page["state"], "complete");
        if state != "available" {
            request.expected_fingerprint = original["fingerprint"].as_str().map(str::to_owned);
            assert!(reopened
                .canonical_evidence_detail(f.project, &request)
                .is_err());
            request.expected_fingerprint = None;
        }
    }
    let body = EvidenceDetailRequest {
        record_kind: "source".into(),
        record_id: source.to_string(),
        revision: 1,
        field: "body".into(),
        offset: 0,
        expected_fingerprint: None,
        work_item_id: None,
    };
    let page = f.operations.canonical_evidence_detail(f.project, &body)?;
    assert_eq!(page["reason"], "historical_body_not_retained");
    assert_eq!(page["metadata"]["retained_state"], "not_retained");
    assert!(page.get("chunk").is_none());
    let mut observation = body.clone();
    observation.field = "observation".into();
    let page = f
        .operations
        .canonical_evidence_detail(f.project, &observation)?;
    let value: Value = serde_json::from_str(page["chunk"].as_str().ok_or("observation chunk")?)?;
    assert_eq!(value["payload"]["body_retention"], "not_retained");
    assert!(value["payload"]["exit_code"].is_number());
    let authorization = before
        .sources
        .iter()
        .find(|s| {
            matches!(
                s.source.payload,
                volicord_context::SourcePayload::CurrentHostUserTurn { .. }
            )
        })
        .ok_or("authorization")?
        .source
        .id;
    f.operations
        .forget_record(f.project, CanonicalRecordId::Source(source), authorization)?;
    request.expected_fingerprint = original["fingerprint"].as_str().map(str::to_owned);
    assert!(f
        .operations
        .canonical_evidence_detail(f.project, &request)
        .is_err());
    request.expected_fingerprint = None;
    let surviving = f
        .operations
        .canonical_evidence_detail(f.project, &request)?;
    assert_eq!(surviving["state"], "complete");
    assert_eq!(
        surviving["metadata"]["retained_state"],
        "partially_retained"
    );
    assert_eq!(surviving["metadata"]["forgotten_source_count"], 1);
    assert_eq!(
        surviving["metadata"]["source_status"][0]["state"],
        "forgotten"
    );
    let value: Value = serde_json::from_str(surviving["chunk"].as_str().ok_or("surviving chunk")?)?;
    assert!(value[0]["source_id"].is_null());
    assert_eq!(value[0]["outcome"], json!(cp.verification[0].outcome));
    request.field = "source_status".into();
    let status = f
        .operations
        .canonical_evidence_detail(f.project, &request)?;
    assert!(
        serde_json::from_str::<Value>(status["chunk"].as_str().ok_or("source status")?)?
            .as_array()
            .ok_or("statuses")?
            .iter()
            .any(|s| s["state"] == "forgotten" && s["source_id"] == source.to_string())
    );
    assert_eq!(
        f.operations.canonical_evidence_detail(f.project, &body)?["state"],
        "unavailable"
    );
    // A corrupt read dependency fails; it is never a successful empty detail page.
    fs::write(
        f.operations.layout().canonical_store(),
        b"unreadable canonical store",
    )?;
    assert!(f
        .operations
        .canonical_evidence_detail(f.project, &request)
        .is_err());
    Ok(())
}
