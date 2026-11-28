use std::{fs, os::unix::fs::PermissionsExt, sync::Mutex};
use tempfile::TempDir;
use volicord_context::{Principal, PrincipalKind, SourceId, TimestampMicros};
use volicord_operations::{
    BackgroundProviderOperationDraft, ConfirmationDecision, ConfirmationRejection,
    GuardedOperationOutcome, GuardedProviderPreparation, GuardedProviderPreparationOutcome,
    LocalOperations, RequestingProvenance, RuntimeLayout,
};
use volicord_privacy::{
    BackgroundSemanticProvider, ProviderAvailability, ProviderDeletionOutcome,
    ProviderDeletionRequest, ProviderExecution, ProviderIdentity, ProviderIntentProvenance,
    ProviderInvocation, ProviderOptInPolicy, ProviderRequestOutcome, ProviderRetentionPolicy,
    ScopeOutcome, SecretFilteringPolicy, SourceExclusionPolicy, TransmissionOutcome,
};

struct Fixture {
    _temporary: TempDir,
    operations: LocalOperations,
    project: volicord_context::ProjectId,
    provider: String,
    model: String,
}

static CONFIG_ENV_LOCK: Mutex<()> = Mutex::new(());

impl Fixture {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Self::new_with_provider("fixture-provider", "fixture-model")
    }

    fn new_with_provider(provider: &str, model: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Self::new_with_sources(provider, model, false)
    }

    fn new_with_sources(
        provider: &str,
        model: &str,
        multiple: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let temporary = tempfile::tempdir()?;
        let repository = temporary.path().join("repository");
        fs::create_dir_all(repository.join("src"))?;
        fs::write(
            repository.join("src/lib.rs"),
            "// SECRET=fixture\npub fn answer() -> u32 { 42 }\n",
        )?;
        if multiple {
            fs::write(
                repository.join("src/other.rs"),
                "pub fn longer_answer() -> u32 { 100 }\n",
            )?;
            fs::write(repository.join("src/excluded.rs"), "// SECRET=excluded\n")?;
        }
        let operations =
            LocalOperations::new(RuntimeLayout::new(temporary.path().join("runtime"))?);
        let project = operations
            .initialize_project("Guarded Provider", Some(&repository))?
            .project
            .id;
        operations.analyze(project, Vec::new())?;
        let source = operations.record_user_source(
            project,
            "codex".into(),
            "privacy-session".into(),
            "enable fixture provider for src/lib.rs".into(),
        )?;
        operations.enable_provider(
            ProviderOptInPolicy {
                project_id: project,
                provider: provider.into(),
                model: model.into(),
                purpose: "background semantic analysis".into(),
                requested_capability: "semantic".into(),
                allowed_source_scopes: if multiple {
                    vec!["src".into()]
                } else {
                    vec!["src/lib.rs".into()]
                },
                exclusions: SourceExclusionPolicy {
                    path_prefixes: if multiple {
                        vec!["src/excluded.rs".into()]
                    } else {
                        Vec::new()
                    },
                    file_classes: Vec::new(),
                    basis: "fixture exclusion policy".into(),
                },
                filtering: SecretFilteringPolicy {
                    enabled: true,
                    line_markers: vec!["SECRET".into()],
                    replacement: "[filtered]".into(),
                    known_limits: vec!["marker filtering is incomplete".into()],
                },
                retention: ProviderRetentionPolicy {
                    local_annotation_retained_until: None,
                    local_basis: "until explicit deletion".into(),
                    provider_expectation: "fixture provider policy".into(),
                    provider_known_limits: Vec::new(),
                },
            },
            ProviderIntentProvenance {
                actor: Principal {
                    kind: PrincipalKind::User,
                    identity: "current-host-user".into(),
                },
                host: "codex".into(),
                session: "privacy-session".into(),
                user_turn_source: source_id(&source.identity)?,
                basis: "explicit fixture opt-in".into(),
            },
        )?;
        Ok(Self {
            _temporary: temporary,
            operations,
            project,
            provider: provider.into(),
            model: model.into(),
        })
    }

    fn prepare(&self) -> Result<GuardedProviderPreparation, Box<dyn std::error::Error>> {
        self.prepare_paths(vec!["src/lib.rs".into()])
    }

    fn prepare_paths(
        &self,
        source_paths: Vec<String>,
    ) -> Result<GuardedProviderPreparation, Box<dyn std::error::Error>> {
        match self.operations.prepare_guarded_provider_operation(
            BackgroundProviderOperationDraft {
                project_id: self.project,
                provider: self.provider.clone(),
                model: self.model.clone(),
                purpose: "background semantic analysis".into(),
                requested_capability: "semantic".into(),
                source_paths,
                expires_at: TimestampMicros::from_unix_micros(9_000_000_000_000_000),
                requesting_provenance: RequestingProvenance {
                    actor: Principal {
                        kind: PrincipalKind::Agent,
                        identity: "codex".into(),
                    },
                    host: Some("codex".into()),
                    session: Some("provider-session".into()),
                    basis: vec!["fixture background request".into()],
                },
            },
        )? {
            GuardedProviderPreparationOutcome::Ready(preparation) => Ok(*preparation),
            GuardedProviderPreparationOutcome::Rejected(record) => {
                Err(format!("unexpected preparation rejection: {:?}", record.outcome).into())
            }
        }
    }

    fn confirm(
        &self,
        preparation: &GuardedProviderPreparation,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.operations.record_confirmation(
            preparation.candidate.confirmation_request_identity,
            preparation.candidate.request_revision,
            &preparation.candidate.effect_fingerprint,
            ConfirmationDecision::Confirmed,
            "codex".into(),
            "provider-session".into(),
            "confirm this exact filtered source transmission".into(),
        )?;
        Ok(())
    }
}

struct FixtureProvider {
    execution: ProviderExecution,
    calls: usize,
    invocations: Vec<ProviderInvocation>,
    failed_transmission: TransmissionOutcome,
}

impl BackgroundSemanticProvider for FixtureProvider {
    fn identity(&self) -> ProviderIdentity {
        ProviderIdentity {
            provider: "fixture-provider".into(),
            model: "fixture-model".into(),
        }
    }

    fn availability(&self) -> ProviderAvailability {
        ProviderAvailability::Available
    }

    fn invoke(&mut self, request: ProviderInvocation) -> ProviderExecution {
        self.calls += 1;
        self.invocations.push(request);
        self.execution.clone()
    }

    fn transmission_observation(&self, result: &ProviderExecution) -> TransmissionOutcome {
        match result {
            ProviderExecution::Failed { .. } => self.failed_transmission,
            _ => TransmissionOutcome::Transmitted,
        }
    }

    fn delete(&mut self, _request: ProviderDeletionRequest) -> ProviderDeletionOutcome {
        panic!("this generation fixture has no provider deletion intent")
    }
}

#[test]
fn local_operations_preserve_no_dispatch_exact_confirmation_and_single_use(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = Fixture::new()?;
    let mut preparation = fixture.prepare()?;
    assert!(preparation.candidate.scope.contains(&format!(
        "provider_request:{}",
        preparation.provider_request.id
    )));
    let mut provider = FixtureProvider {
        execution: ProviderExecution::Completed {
            annotations: Vec::new(),
            diagnostic: None,
        },
        calls: 0,
        invocations: Vec::new(),
        failed_transmission: TransmissionOutcome::Unconfirmed,
    };
    let revision = preparation.candidate.request_revision;
    let fingerprint = preparation.candidate.effect_fingerprint.clone();

    let missing = fixture.operations.dispatch_guarded_provider(
        &mut preparation,
        revision,
        &fingerprint,
        &mut provider,
    )?;
    assert!(matches!(
        missing.outcome,
        GuardedOperationOutcome::NotDispatched {
            rejection: Some(ConfirmationRejection::Missing),
            confirmation_consumed: false,
            ..
        }
    ));
    assert_eq!(provider.calls, 0);
    fixture.confirm(&preparation)?;

    let completed = fixture.operations.dispatch_guarded_provider(
        &mut preparation,
        revision,
        &fingerprint,
        &mut provider,
    )?;
    assert!(matches!(
        completed.outcome,
        GuardedOperationOutcome::DispatchedAndCompleted { .. }
    ));
    assert_eq!(provider.calls, 1);
    assert_eq!(provider.invocations[0].sources.len(), 1);
    assert!(!provider.invocations[0].sources[0]
        .filtered_body
        .contains("SECRET"));

    let inspected = fixture.operations.inspect_guarded_provider_operation(
        fixture.project,
        completed.operation_identity,
        preparation.provider_request.id,
    )?;
    assert_eq!(inspected.operation, completed);
    assert_eq!(
        inspected.provider_request.outcome,
        ProviderRequestOutcome::Completed
    );
    assert!(inspected
        .provider_request
        .manifest
        .iter()
        .any(|entry| entry.transmission_outcome == TransmissionOutcome::Transmitted));

    let reused = fixture.operations.dispatch_guarded_provider(
        &mut preparation,
        revision,
        &fingerprint,
        &mut provider,
    )?;
    assert!(matches!(
        reused.outcome,
        GuardedOperationOutcome::NotDispatched {
            rejection: Some(ConfirmationRejection::Reused),
            ..
        }
    ));
    assert_eq!(provider.calls, 1);
    Ok(())
}

#[test]
fn guarded_repository_sources_preserve_transmission_per_locator(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = Fixture::new_with_sources("fixture-provider", "fixture-model", true)?;
    let mut preparation = fixture.prepare_paths(vec![
        "src/lib.rs".into(),
        "src/other.rs".into(),
        "src/excluded.rs".into(),
    ])?;
    let manifest = &preparation.provider_request.manifest;
    assert_eq!(manifest.len(), 3);
    assert!(manifest
        .iter()
        .all(|entry| entry.source == manifest[0].source));
    assert!(manifest
        .iter()
        .all(|entry| entry.transmission_outcome == TransmissionOutcome::NotTransmitted));
    let mut provider = FixtureProvider {
        execution: ProviderExecution::Completed {
            annotations: Vec::new(),
            diagnostic: None,
        },
        calls: 0,
        invocations: Vec::new(),
        failed_transmission: TransmissionOutcome::Unconfirmed,
    };
    let revision = preparation.candidate.request_revision;
    let fingerprint = preparation.candidate.effect_fingerprint.clone();
    let missing = fixture.operations.dispatch_guarded_provider(
        &mut preparation,
        revision,
        &fingerprint,
        &mut provider,
    )?;
    assert!(matches!(
        missing.outcome,
        GuardedOperationOutcome::NotDispatched { .. }
    ));
    assert_eq!(provider.calls, 0);
    fixture.confirm(&preparation)?;
    let completed = fixture.operations.dispatch_guarded_provider(
        &mut preparation,
        revision,
        &fingerprint,
        &mut provider,
    )?;
    assert!(matches!(
        completed.outcome,
        GuardedOperationOutcome::DispatchedAndCompleted { .. }
    ));
    assert_eq!(provider.calls, 1);
    let sent = &provider.invocations[0].sources;
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].locator, "src/lib.rs");
    assert_eq!(sent[1].locator, "src/other.rs");
    assert_eq!(sent[0].source, sent[1].source);
    assert_ne!(sent[0].filtered_body.len(), sent[1].filtered_body.len());
    assert!(!sent[0].filtered_body.contains("SECRET"));
    // Local Operations opens the durable stores again for inspection.
    let inspected = fixture.operations.inspect_guarded_provider_operation(
        fixture.project,
        completed.operation_identity,
        preparation.provider_request.id,
    )?;
    assert_eq!(
        inspected.provider_request.outcome,
        ProviderRequestOutcome::Completed
    );
    for entry in &inspected.provider_request.manifest {
        match sent.iter().find(|source| source.locator == entry.locator) {
            Some(source) => {
                assert_eq!(entry.transmission_outcome, TransmissionOutcome::Transmitted);
                assert_eq!(entry.transmitted_bytes, source.filtered_body.len() as u64);
            }
            None => {
                assert_eq!(entry.locator, "src/excluded.rs");
                assert_eq!(entry.scope_outcome, ScopeOutcome::Excluded);
                assert_eq!(
                    entry.transmission_outcome,
                    TransmissionOutcome::NotTransmitted
                );
                assert_eq!(entry.transmitted_bytes, 0);
            }
        }
    }
    Ok(())
}

#[test]
fn configured_adapter_unavailability_is_truthful_and_local_work_continues(
) -> Result<(), Box<dyn std::error::Error>> {
    let _environment = CONFIG_ENV_LOCK
        .lock()
        .map_err(|_| "environment lock poisoned")?;
    std::env::remove_var(volicord_operations::CODEX_EXECUTABLE_ENV);
    let fixture = Fixture::new()?;
    let mut preparation = fixture.prepare()?;
    fixture.confirm(&preparation)?;
    let revision = preparation.candidate.request_revision;
    let fingerprint = preparation.candidate.effect_fingerprint.clone();
    let result = fixture
        .operations
        .dispatch_guarded_provider_with_configured_adapter(
            &mut preparation,
            revision,
            &fingerprint,
        )?;
    assert!(matches!(
        result.outcome,
        GuardedOperationOutcome::NotDispatched {
            rejection: None,
            confirmation_consumed: true,
            ..
        }
    ));
    let inspected = fixture.operations.inspect_guarded_provider_operation(
        fixture.project,
        result.operation_identity,
        preparation.provider_request.id,
    )?;
    assert_eq!(
        inspected.provider_request.outcome,
        ProviderRequestOutcome::ProviderUnavailable
    );
    assert!(inspected
        .provider_request
        .manifest
        .iter()
        .all(|entry| entry.transmission_outcome == TransmissionOutcome::NotTransmitted));

    let local = fixture.operations.record_user_source(
        fixture.project,
        "codex".into(),
        "local-continuity".into(),
        "continue local canonical work".into(),
    )?;
    assert_eq!(local.record_kind, "source");
    assert!(!fixture
        .operations
        .canonical_basis(fixture.project)?
        .sources
        .is_empty());
    Ok(())
}

#[test]
fn configured_codex_adapter_completes_the_guarded_production_path(
) -> Result<(), Box<dyn std::error::Error>> {
    let _environment = CONFIG_ENV_LOCK
        .lock()
        .map_err(|_| "environment lock poisoned")?;
    let fixture = Fixture::new_with_provider("openai-codex", "fixture-model")?;
    let executable = fixture._temporary.path().join("codex-fixture");
    fs::write(
        &executable,
        r#"#!/bin/sh
set -eu
if [ "${1:-}" = login ]; then exit 0; fi
output=''
arguments="$*"
while [ "$#" -gt 0 ]; do
  if [ "$1" = '--output-last-message' ]; then
    shift
    output="$1"
  fi
  shift
done
payload=$(sed -n '1,$p')
case "$payload" in
  *'pub fn answer()'*) ;;
  *) exit 41 ;;
esac
case "$payload" in
  *'SECRET=fixture'*) exit 42 ;;
  *) ;;
esac
case "$arguments" in
  *'pub fn answer()'*) exit 43 ;;
  *) ;;
esac
printf '%s' '{"outcome":"completed","diagnostic":"","annotations":[{"included_source_locators":["src/lib.rs"],"text":"The bounded fixture exposes answer.","uncertainty":"low","uncertainty_reasons":["fixture transport"]}]}' > "$output"
printf '%s\n' '{"type":"turn.completed"}'
"#,
    )?;
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700))?;
    std::env::set_var(volicord_operations::CODEX_EXECUTABLE_ENV, &executable);

    let result = (|| -> Result<_, Box<dyn std::error::Error>> {
        let mut preparation = fixture.prepare()?;
        fixture.confirm(&preparation)?;
        let revision = preparation.candidate.request_revision;
        let fingerprint = preparation.candidate.effect_fingerprint.clone();
        let operation = fixture
            .operations
            .dispatch_guarded_provider_with_configured_adapter(
                &mut preparation,
                revision,
                &fingerprint,
            )?;
        let inspection = fixture.operations.inspect_guarded_provider_operation(
            fixture.project,
            operation.operation_identity,
            preparation.provider_request.id,
        )?;
        Ok((operation, inspection))
    })();
    std::env::remove_var(volicord_operations::CODEX_EXECUTABLE_ENV);
    let (operation, inspection) = result?;

    assert!(matches!(
        operation.outcome,
        GuardedOperationOutcome::DispatchedAndCompleted { .. }
    ));
    assert_eq!(
        inspection.provider_request.outcome,
        ProviderRequestOutcome::Completed
    );
    assert!(inspection
        .provider_request
        .manifest
        .iter()
        .any(|entry| entry.transmission_outcome == TransmissionOutcome::Transmitted));
    let runtime_bytes = fs::read(fixture.operations.layout().privacy_store())?;
    assert!(!String::from_utf8_lossy(&runtime_bytes).contains("SECRET=fixture"));
    assert!(!fixture
        .operations
        .layout()
        .artifacts_dir()
        .read_dir()?
        .any(|entry| entry
            .ok()
            .is_some_and(|entry| entry.file_name().to_string_lossy().starts_with("provider-"))));
    Ok(())
}

#[test]
fn provider_execution_failure_remains_dispatched_and_failed(
) -> Result<(), Box<dyn std::error::Error>> {
    for transmission in [
        TransmissionOutcome::Transmitted,
        TransmissionOutcome::Unconfirmed,
        TransmissionOutcome::NotTransmitted,
    ] {
        let fixture = Fixture::new()?;
        let mut preparation = fixture.prepare()?;
        fixture.confirm(&preparation)?;
        let mut provider = FixtureProvider {
            execution: ProviderExecution::Failed {
                diagnostic: "fixture provider rejected the request".into(),
            },
            calls: 0,
            invocations: Vec::new(),
            failed_transmission: transmission,
        };
        let revision = preparation.candidate.request_revision;
        let fingerprint = preparation.candidate.effect_fingerprint.clone();
        let result = fixture.operations.dispatch_guarded_provider(
            &mut preparation,
            revision,
            &fingerprint,
            &mut provider,
        )?;
        match transmission {
            TransmissionOutcome::Transmitted => assert!(matches!(
                result.outcome,
                GuardedOperationOutcome::DispatchedAndFailed { .. }
            )),
            TransmissionOutcome::Unconfirmed => assert!(matches!(
                result.outcome,
                GuardedOperationOutcome::ExecutionOutcomeIndeterminate { .. }
            )),
            TransmissionOutcome::NotTransmitted => assert!(matches!(
                result.outcome,
                GuardedOperationOutcome::NotDispatched { .. }
            )),
        }
        let inspected = fixture.operations.inspect_guarded_provider_operation(
            fixture.project,
            result.operation_identity,
            preparation.provider_request.id,
        )?;
        assert_eq!(
            inspected.provider_request.outcome,
            ProviderRequestOutcome::ProviderFailed
        );
        assert_eq!(
            inspected.provider_request.manifest[0].transmission_outcome,
            transmission
        );
        assert_eq!(provider.calls, 1);
    }
    Ok(())
}

#[test]
fn revoked_privacy_authority_is_rechecked_after_guarded_confirmation(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = Fixture::new()?;
    let mut preparation = fixture.prepare()?;
    fixture.confirm(&preparation)?;
    let revoke_source = fixture.operations.record_user_source(
        fixture.project,
        "codex".into(),
        "privacy-revoke".into(),
        "revoke provider before dispatch".into(),
    )?;
    fixture.operations.revoke_provider(
        fixture.project,
        ProviderIntentProvenance {
            actor: Principal {
                kind: PrincipalKind::User,
                identity: "current-host-user".into(),
            },
            host: "codex".into(),
            session: "privacy-revoke".into(),
            user_turn_source: source_id(&revoke_source.identity)?,
            basis: "explicit revoke before Guarded dispatch".into(),
        },
    )?;
    let mut provider = FixtureProvider {
        execution: ProviderExecution::Completed {
            annotations: Vec::new(),
            diagnostic: None,
        },
        calls: 0,
        invocations: Vec::new(),
        failed_transmission: TransmissionOutcome::Unconfirmed,
    };
    let revision = preparation.candidate.request_revision;
    let fingerprint = preparation.candidate.effect_fingerprint.clone();
    let result = fixture.operations.dispatch_guarded_provider(
        &mut preparation,
        revision,
        &fingerprint,
        &mut provider,
    )?;
    assert!(matches!(
        result.outcome,
        GuardedOperationOutcome::NotDispatched {
            rejection: None,
            confirmation_consumed: true,
            ..
        }
    ));
    assert_eq!(provider.calls, 0);
    let inspected = fixture.operations.inspect_guarded_provider_operation(
        fixture.project,
        result.operation_identity,
        preparation.provider_request.id,
    )?;
    assert_eq!(
        inspected.provider_request.outcome,
        ProviderRequestOutcome::NotAuthorized
    );
    assert!(inspected
        .provider_request
        .manifest
        .iter()
        .all(|entry| entry.transmission_outcome == TransmissionOutcome::NotTransmitted));
    Ok(())
}

fn source_id(value: &str) -> Result<SourceId, Box<dyn std::error::Error>> {
    if value.len() != 32 {
        return Err("invalid Source identity length".into());
    }
    let mut bytes = [0_u8; 16];
    for (index, pair) in value.as_bytes().chunks_exact(2).enumerate() {
        bytes[index] = u8::from_str_radix(std::str::from_utf8(pair)?, 16)?;
    }
    Ok(SourceId::from_bytes(bytes))
}

#[test]
fn generated_annotations_can_be_deleted_without_revocation_canonical_loss_or_recollection(
) -> Result<(), Box<dyn std::error::Error>> {
    use volicord_operations::AnnotationDeletionRequest;
    use volicord_privacy::{ManagedDerivedState, ProviderGeneratedAnnotation};
    let fixture = Fixture::new()?;
    let mut preparation = fixture.prepare()?;
    fixture.confirm(&preparation)?;
    let source = preparation
        .provider_request
        .manifest
        .iter()
        .find(|e| e.scope_outcome == ScopeOutcome::Included)
        .ok_or("Source")?
        .source
        .identity();
    let mut provider = FixtureProvider {
        execution: ProviderExecution::Completed {
            annotations: vec![ProviderGeneratedAnnotation {
                included_sources: vec![source],
                text: "producer-to-deletion fixture annotation".into(),
                uncertainty: volicord_repository_intelligence::Uncertainty::none(),
            }],
            diagnostic: None,
        },
        calls: 0,
        invocations: vec![],
        failed_transmission: TransmissionOutcome::Unconfirmed,
    };
    let revision = preparation.candidate.request_revision;
    let fingerprint = preparation.candidate.effect_fingerprint.clone();
    fixture.operations.dispatch_guarded_provider(
        &mut preparation,
        revision,
        &fingerprint,
        &mut provider,
    )?;
    let before = fixture.operations.privacy_status(fixture.project)?;
    let canonical = fixture.operations.canonical_basis(fixture.project)?;
    let id = before
        .managed_derived
        .iter()
        .find(|r| r.kind == volicord_privacy::ManagedDerivedKind::SemanticAnnotation)
        .ok_or("annotation")?
        .id;
    let plan = fixture
        .operations
        .annotation_deletion_plan(fixture.project, &[id], false)?;
    let result = fixture
        .operations
        .delete_semantic_annotations_with_provider(
            AnnotationDeletionRequest {
                project_id: fixture.project,
                ids: vec![id],
                expected_fingerprint: plan.fingerprint,
                basis: "explicit local annotation removal".into(),
                request_provider_deletion: false,
            },
            Some(&mut provider),
        )?;
    assert_eq!(result["local_cleanup_completed"], true);
    assert_eq!(result["provider_step"], "not_requested");
    assert_eq!(provider.calls, 1);
    let after = fixture.operations.privacy_status(fixture.project)?;
    assert_eq!(after.current_opt_in, before.current_opt_in);
    assert_eq!(after.requests, before.requests);
    assert_eq!(after.managed_derived[0].state, ManagedDerivedState::Deleted);
    assert!(after.managed_derived[0].semantic_annotation().is_none());
    assert_eq!(
        fixture.operations.canonical_basis(fixture.project)?,
        canonical
    );
    let restarted = LocalOperations::new(fixture.operations.layout().clone());
    restarted.analyze(fixture.project, vec![])?;
    assert!(
        restarted.privacy_status(fixture.project)?.managed_derived[0]
            .content
            .is_none()
    );
    assert_eq!(
        restarted.privacy_status(fixture.project)?.current_opt_in,
        before.current_opt_in
    );
    Ok(())
}

#[test]
fn failed_dispatch_marker_reports_known_non_dispatch() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = Fixture::new()?;
    let mut preparation = fixture.prepare()?;
    fixture.confirm(&preparation)?;
    let connection = rusqlite::Connection::open(fixture.operations.layout().privacy_store())?;
    connection.execute_batch(
        "CREATE TRIGGER fail_start BEFORE UPDATE ON provider_requests
         BEGIN SELECT RAISE(FAIL, 'fixture dispatch marker write refused'); END;",
    )?;
    let mut provider = FixtureProvider {
        execution: ProviderExecution::Completed {
            annotations: Vec::new(),
            diagnostic: None,
        },
        calls: 0,
        invocations: Vec::new(),
        failed_transmission: TransmissionOutcome::Unconfirmed,
    };
    let revision = preparation.candidate.request_revision;
    let fingerprint = preparation.candidate.effect_fingerprint.clone();
    let result = fixture.operations.dispatch_guarded_provider(
        &mut preparation,
        revision,
        &fingerprint,
        &mut provider,
    )?;
    assert!(matches!(
        result.outcome,
        GuardedOperationOutcome::NotDispatched {
            confirmation_consumed: true,
            ..
        }
    ));
    assert_eq!(provider.calls, 0);
    let inspected = fixture.operations.inspect_guarded_provider_operation(
        fixture.project,
        result.operation_identity,
        preparation.provider_request.id,
    )?;
    assert_eq!(
        inspected.provider_request.manifest[0].transmission_outcome,
        TransmissionOutcome::NotTransmitted
    );
    Ok(())
}

#[test]
fn unrelated_writes_and_revocation_progress_while_provider_is_waiting(
) -> Result<(), Box<dyn std::error::Error>> {
    use std::{sync::mpsc, thread, time::Duration};
    struct HeldProvider {
        entered: mpsc::Sender<()>,
        release: mpsc::Receiver<()>,
    }
    impl BackgroundSemanticProvider for HeldProvider {
        fn identity(&self) -> ProviderIdentity {
            ProviderIdentity {
                provider: "fixture-provider".into(),
                model: "fixture-model".into(),
            }
        }
        fn availability(&self) -> ProviderAvailability {
            ProviderAvailability::Available
        }
        fn invoke(&mut self, request: ProviderInvocation) -> ProviderExecution {
            self.entered.send(()).expect("provider entered");
            self.release
                .recv_timeout(Duration::from_secs(8))
                .expect("provider release");
            ProviderExecution::Completed {
                annotations: vec![volicord_privacy::ProviderGeneratedAnnotation {
                    text: "late fixture annotation".into(),
                    uncertainty: volicord_repository_intelligence::Uncertainty::none(),
                    included_sources: vec![request.sources[0].source.identity()],
                }],
                diagnostic: None,
            }
        }
        fn delete(&mut self, _: ProviderDeletionRequest) -> ProviderDeletionOutcome {
            panic!("outside fixture scope")
        }
    }
    let fixture = Fixture::new()?;
    let mut preparation = fixture.prepare()?;
    fixture.confirm(&preparation)?;
    let other = fixture
        .operations
        .initialize_project("Unrelated Project", None)?
        .project
        .id;
    let revoke = fixture.operations.record_user_source(
        fixture.project,
        "codex".into(),
        "privacy-session".into(),
        "revoke fixture provider".into(),
    )?;
    let revoke_intent = ProviderIntentProvenance {
        actor: Principal {
            kind: PrincipalKind::User,
            identity: "current-host-user".into(),
        },
        host: "codex".into(),
        session: "privacy-session".into(),
        user_turn_source: source_id(&revoke.identity)?,
        basis: "fixture authorization revoked".into(),
    };
    let (entered, active) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let (updated, updates) = mpsc::channel();
    let revision = preparation.candidate.request_revision;
    let fingerprint = preparation.candidate.effect_fingerprint.clone();
    let id = preparation.provider_request.id;
    let runtime = fixture.operations.layout().root().to_path_buf();
    let (progress, result) = thread::scope(|scope| {
        let dispatcher_runtime = runtime.clone();
        let dispatcher = scope.spawn(move || {
            let ops =
                LocalOperations::new(RuntimeLayout::new(dispatcher_runtime).expect("same runtime"));
            ops.dispatch_guarded_provider(
                &mut preparation,
                revision,
                &fingerprint,
                &mut HeldProvider {
                    entered,
                    release: released,
                },
            )
        });
        active
            .recv_timeout(Duration::from_secs(5))
            .expect("provider invoked");
        let writer = scope.spawn(move || {
            let ops = LocalOperations::new(RuntimeLayout::new(runtime).expect("same runtime"));
            ops.record_user_source(
                other,
                "codex".into(),
                "other".into(),
                "ordinary local note".into(),
            )
            .expect("unrelated write");
            ops.revoke_provider(fixture.project, revoke_intent)
                .expect("revoke while waiting");
            updated.send(()).expect("progress signal");
        });
        let progress = updates.recv_timeout(Duration::from_secs(3));
        release
            .send(())
            .expect("release provider even if the writer stalled");
        writer.join().expect("writer completed");
        (progress, dispatcher.join().expect("dispatch completed"))
    });
    progress?;
    let result = result?;
    assert!(result.completed_at > result.started_at);
    let inspection = fixture.operations.inspect_guarded_provider_operation(
        fixture.project,
        result.operation_identity,
        id,
    )?;
    assert_eq!(
        inspection.provider_request.manifest[0].transmission_outcome,
        TransmissionOutcome::Transmitted
    );
    assert_eq!(
        inspection.provider_request.outcome,
        ProviderRequestOutcome::ProviderFailed
    );
    assert!(!fixture
        .operations
        .privacy_status(fixture.project)?
        .managed_derived
        .iter()
        .any(|record| record.content.as_deref() == Some("late fixture annotation")));
    Ok(())
}

#[test]
fn provider_preparation_reports_file_and_aggregate_input_limits(
) -> Result<(), Box<dyn std::error::Error>> {
    let fixture = Fixture::new()?;
    let repository = fixture._temporary.path().join("repository");
    let file_limit = volicord_privacy::BACKGROUND_SOURCE_BYTE_LIMIT;
    let full_body = vec![b'x'; file_limit];
    fs::write(repository.join("oversized.txt"), vec![b'x'; file_limit + 1])?;
    let paths: Vec<_> = (0..5).map(|index| format!("bounded-{index}.txt")).collect();
    for path in &paths {
        fs::write(repository.join(path), &full_body)?;
    }
    fixture.operations.analyze(fixture.project, Vec::new())?;
    assert!(fixture
        .prepare_paths(vec!["oversized.txt".into()])
        .err()
        .ok_or("the oversized file must be refused")?
        .to_string()
        .contains("2097152 byte file limit"));
    assert!(fixture
        .prepare_paths(paths)
        .err()
        .ok_or("the aggregate must be refused")?
        .to_string()
        .contains("8388608 byte Source-body limit"));
    Ok(())
}
